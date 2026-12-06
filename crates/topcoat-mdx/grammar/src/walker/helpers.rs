//! Helper functions for constructing `view!` AST elements and attributes.

use heck::ToKebabCase;
use markdown::mdast::Code;
use proc_macro2::Span;
use syn::{Ident, LitStr, parse_quote};
use topcoat_view_grammar::{
    attributes::{Attribute, AttributeKey, AttributeNode, AttributeValue, Attributes},
    view::{
        ClosingTag, Element, ElementName, HtmlIdent, HtmlIdentPart, HtmlIdentSegment,
        HtmlIdentSeparator, Node, Nodes, OpeningTag, SelfClosingTag,
    },
};

use super::{Tag, WalkContext};

/// Constructs a `Node::Text` from a string.
pub(crate) fn text_node(content: &str) -> Node {
    Node::Text(LitStr::new(content, Span::call_site()))
}

/// Creates an `Ident` from `name`, which can be a Rust keyword (e.g. "type",
/// "for").
///
/// Returns `None` when `name` is not a valid identifier: it is empty, starts
/// with a digit or contains a character an identifier cannot hold.
pub(crate) fn make_ident(name: &str) -> Option<Ident> {
    // `Ident::new` panics on an invalid name, so the name is checked first.
    // Keywords fail `syn::parse_str::<Ident>`, but not with a trailing
    // underscore, which does not change whether the rest is a valid identifier.
    let is_valid = !name.is_empty()
        && name.chars().all(|c| c == '_' || c.is_alphanumeric())
        && syn::parse_str::<Ident>(&format!("{name}_")).is_ok();
    is_valid.then(|| Ident::new(name, Span::call_site()))
}

/// Constructs an `ElementName` from a tag name string.
fn element_name(tag: Tag) -> ElementName {
    ElementName::Ident(HtmlIdent {
        // Every tag name is a valid identifier.
        first: Ident::new(tag.as_str(), Span::call_site()),
        rest: Vec::new(),
    })
}

fn opening_tag(tag: Tag, attributes: Attributes) -> OpeningTag {
    OpeningTag {
        lt: parse_quote!(<),
        name: element_name(tag),
        attributes,
        gt: parse_quote!(>),
    }
}

/// Constructs a normal HTML element without attributes, wrapped in a `Node`.
pub(crate) fn html_element(tag: Tag, children: Nodes) -> Node {
    Node::Element(Box::new(normal_element_with_attrs(
        tag,
        Attributes::default(),
        children,
    )))
}

/// Constructs a normal HTML element with opening and closing tags.
pub(crate) fn normal_element_with_attrs(
    tag: Tag,
    attributes: Attributes,
    children: Nodes,
) -> Element {
    Element::Normal {
        opening_tag: opening_tag(tag, attributes),
        children,
        closing_tag: ClosingTag {
            lt: parse_quote!(<),
            slash: parse_quote!(/),
            name: element_name(tag),
            gt: parse_quote!(>),
        },
    }
}

/// Constructs a void HTML element (no closing tag, no children).
pub(crate) fn void_element(tag: Tag) -> Element {
    void_element_with_attrs(tag, Attributes::default())
}

/// Constructs a void HTML element with custom attributes.
pub(crate) fn void_element_with_attrs(tag: Tag, attributes: Attributes) -> Element {
    Element::Void {
        tag: opening_tag(tag, attributes),
    }
}

/// Constructs a self-closing element (`<tag ... />`).
pub(crate) fn self_closing_element(tag: Tag, attributes: Attributes) -> Element {
    Element::SelfClosing {
        tag: SelfClosingTag {
            lt: parse_quote!(<),
            name: element_name(tag),
            attributes,
            slash: parse_quote!(/),
            gt: parse_quote!(>),
        },
    }
}

fn string_attribute(key: HtmlIdent, value: &str) -> Attribute {
    Attribute {
        key: AttributeKey::Ident(key),
        eq: parse_quote!(=),
        value: AttributeValue::LitStr(LitStr::new(value, Span::call_site())),
    }
}

/// Creates a key=value attribute whose key may contain hyphens
/// (e.g. `data-lang`).
///
/// The key is split on `-` into the first segment and dash-separated
/// segments. A trailing empty segment is dropped. Returns `None` when a
/// segment is not a valid identifier, see [`make_ident`].
pub(crate) fn create_attribute(key: &str, value: &str) -> Option<Attribute> {
    let mut segments = key.split('-');
    let first = make_ident(segments.next().unwrap_or_default())?;
    let rest = segments
        .filter(|segment| !segment.is_empty())
        .map(|segment| {
            Some(HtmlIdentSegment {
                separator: HtmlIdentSeparator::Dash(parse_quote!(-)),
                part: HtmlIdentPart::Ident(make_ident(segment)?),
            })
        })
        .collect::<Option<_>>()?;
    Some(string_attribute(HtmlIdent { first, rest }, value))
}

/// Builds string attributes from `(key, value)` pairs.
///
/// A key that is not a valid identifier is reported to `ctx` and skipped.
pub(crate) fn attributes<'a>(
    ctx: &WalkContext,
    pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Attributes {
    with_attributes(
        pairs
            .into_iter()
            .filter_map(|(key, value)| {
                let attribute = create_attribute(key, value);
                if attribute.is_none() {
                    ctx.report(format!("attribute '{key}' is not a valid Rust identifier"));
                }
                attribute
            })
            .collect(),
    )
}

/// Wraps a vec of `Attribute`s into an `Attributes` value.
pub(crate) fn with_attributes(attrs: Vec<Attribute>) -> Attributes {
    Attributes {
        items: attrs.into_iter().map(AttributeNode::Attribute).collect(),
    }
}

/// Generates a kebab-case slug from heading text for use as an HTML `id`.
///
/// Converts the text to lowercase kebab-case using `heck`, collapsing
/// consecutive dashes and trimming leading and trailing dashes. Empty or
/// punctuation-only input produces an empty string.
pub(crate) fn slugify(text: &str) -> String {
    text.to_kebab_case()
        .replace("--", "-")
        .trim_matches('-')
        .to_owned()
}

/// Parsed metadata from a fenced code block's info string.
///
/// `lang` comes from `Code.lang` (the first token). The remaining fields
/// come from `Code.meta` (everything after the language identifier):
/// `{1,3}` line ranges, `title="..."`, and `/term/` emphasis. All fields
/// borrow from the mdast node.
#[derive(Debug, Default)]
pub(crate) struct CodeMeta<'a> {
    /// The language identifier (first token of the fence info string).
    pub(crate) lang: Option<&'a str>,
    /// Line highlight ranges (e.g. `1,3` and `5-7` from `{1,3} {5-7}`).
    pub(crate) lines: Vec<&'a str>,
    /// Title string (e.g. `file.rs` from `title="file.rs"`); the last one wins.
    pub(crate) title: Option<&'a str>,
    /// Term emphasis patterns (e.g. `keyword` from `/keyword/`).
    pub(crate) emphasis: Vec<&'a str>,
}

impl<'a> From<&'a Code> for CodeMeta<'a> {
    /// Reads `code.lang` for the language and tokenizes `code.meta` for line
    /// ranges, title, and term emphasis. Unrecognized tokens are ignored.
    fn from(code: &'a Code) -> Self {
        let mut meta = Self {
            lang: code.lang.as_deref(),
            ..Self::default()
        };
        for token in code.meta.iter().flat_map(|meta| meta.split_whitespace()) {
            if let Some(range) = token.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
                meta.lines.push(range);
            } else if let Some(title) = token
                .strip_prefix("title=\"")
                .and_then(|t| t.strip_suffix('"'))
                .or_else(|| {
                    token
                        .strip_prefix("title='")
                        .and_then(|t| t.strip_suffix('\''))
                })
            {
                meta.title = Some(title);
            } else if let Some(term) = token.strip_prefix('/').and_then(|t| t.strip_suffix('/')) {
                meta.emphasis.push(term);
            }
        }
        meta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- slugify tests ----

    #[test]
    fn slugify_simple_word() {
        assert_eq!(slugify("Hello"), "hello");
    }

    #[test]
    fn slugify_multiple_words() {
        assert_eq!(
            slugify("Setup and Configuration"),
            "setup-and-configuration"
        );
    }

    #[test]
    fn slugify_strips_punctuation() {
        assert_eq!(slugify("Hello, World!"), "hello-world");
    }

    #[test]
    fn slugify_with_numbers() {
        assert_eq!(slugify("Step 1: Start"), "step-1-start");
    }

    #[test]
    fn slugify_empty() {
        assert_eq!(slugify(""), "");
    }

    #[test]
    fn slugify_only_punctuation() {
        assert_eq!(slugify("-_!"), "");
    }

    // ---- attribute tests ----

    fn key_and_value(attr: &Attribute) -> (String, String) {
        let AttributeKey::Ident(id) = &attr.key else {
            panic!("expected an identifier key");
        };
        let mut key = id.first.to_string();
        for segment in &id.rest {
            let HtmlIdentPart::Ident(part) = &segment.part else {
                panic!("expected an identifier segment");
            };
            key.push('-');
            key.push_str(&part.to_string());
        }
        let AttributeValue::LitStr(value) = &attr.value else {
            panic!("expected a string literal value");
        };
        (key, value.value())
    }

    #[test]
    fn create_attribute_builds_key_value() {
        let attr = create_attribute("href", "https://example.com").expect("valid key");
        assert_eq!(
            key_and_value(&attr),
            ("href".to_owned(), "https://example.com".to_owned())
        );
    }

    #[test]
    fn create_attribute_accepts_keyword_names() {
        let attr = create_attribute("type", "checkbox").expect("valid key");
        assert_eq!(
            key_and_value(&attr),
            ("type".to_owned(), "checkbox".to_owned())
        );
    }

    #[test]
    fn create_attribute_splits_on_every_dash() {
        let cases = [
            ("data-lang", "data-lang"),
            ("data-code-title", "data-code-title"),
            ("data", "data"),
            ("data-", "data"),
        ];
        for (key, expected) in cases {
            let attr = create_attribute(key, "v").expect("valid key");
            assert_eq!(
                key_and_value(&attr),
                (expected.to_owned(), "v".to_owned()),
                "key: {key:?}"
            );
        }
    }

    #[test]
    fn create_attribute_rejects_invalid_keys() {
        for key in ["", "-x", "data-1x", "a b", "a.b", "1st", "x:y"] {
            assert!(create_attribute(key, "v").is_none(), "key: {key:?}");
        }
    }

    #[test]
    fn make_ident_accepts_identifiers_and_keywords() {
        for name in ["label", "type", "_x", "_", "a1", "caf\u{e9}"] {
            assert_eq!(
                make_ident(name).map(|ident| ident.to_string()).as_deref(),
                Some(name)
            );
        }
    }

    #[test]
    fn make_ident_rejects_other_names() {
        for name in ["", "data-id", "1st", "a b", "a.b", "r#x", "a#"] {
            assert!(make_ident(name).is_none(), "name: {name:?}");
        }
    }

    #[test]
    fn attributes_report_and_skip_invalid_keys() {
        let ctx = WalkContext::empty();
        let built = attributes(&ctx, [("id", "a"), ("1st", "b"), ("href", "c")]);
        assert_eq!(built.items.len(), 2);
        assert_eq!(
            ctx.take_errors(),
            ["attribute '1st' is not a valid Rust identifier"]
        );
    }

    #[test]
    fn with_attributes_wraps_into_attribute_nodes() {
        let attrs = with_attributes(vec![create_attribute("class", "btn").expect("valid key")]);
        assert_eq!(attrs.items.len(), 1);
        assert!(matches!(attrs.items[0], AttributeNode::Attribute(_)));
    }

    // ---- element tests ----

    #[test]
    fn element_builders_produce_expected_shapes() {
        let normal = normal_element_with_attrs(Tag::P, Attributes::default(), Nodes::default());
        assert!(matches!(normal, Element::Normal { .. }));
        assert_eq!(normal.name().string_name().as_deref(), Some("p"));
        let void = void_element(Tag::Br);
        assert!(matches!(void, Element::Void { .. }));
        assert_eq!(void.name().string_name().as_deref(), Some("br"));
        let closing = self_closing_element(Tag::Input, Attributes::default());
        assert!(matches!(closing, Element::SelfClosing { .. }));
        assert_eq!(closing.name().string_name().as_deref(), Some("input"));
    }

    // ---- CodeMeta tests ----

    fn code(lang: Option<&str>, meta: Option<&str>) -> Code {
        Code {
            position: None,
            lang: lang.map(str::to_owned),
            meta: meta.map(str::to_owned),
            value: String::new(),
        }
    }

    #[test]
    fn code_meta_language_only() {
        let code = code(Some("rust"), None);
        let meta = CodeMeta::from(&code);
        assert_eq!(meta.lang, Some("rust"));
        assert_eq!(meta.lines, Vec::<&str>::new());
        assert_eq!(meta.title, None);
        assert_eq!(meta.emphasis, Vec::<&str>::new());
    }

    #[test]
    fn code_meta_with_line_ranges() {
        let code = code(Some("python"), Some("{1,3} {5-7}"));
        let meta = CodeMeta::from(&code);
        assert_eq!(meta.lang, Some("python"));
        assert_eq!(meta.lines, ["1,3", "5-7"]);
    }

    #[test]
    fn code_meta_with_title() {
        for (info, expected) in [
            ("title=\"main.rs\"", Some("main.rs")),
            ("title='main.rs'", Some("main.rs")),
            ("title=main.rs", None),
            ("title=\"a\" title=\"b\"", Some("b")),
        ] {
            let code = code(Some("rust"), Some(info));
            assert_eq!(CodeMeta::from(&code).title, expected, "meta: {info:?}");
        }
    }

    #[test]
    fn code_meta_with_emphasis() {
        let code = code(Some("bash"), Some("/sudo/ /password/ / x"));
        let meta = CodeMeta::from(&code);
        assert_eq!(meta.emphasis, ["sudo", "password"]);
    }

    #[test]
    fn code_meta_combined() {
        let code = code(Some("rust"), Some("{1,3} title=\"file.rs\" /TODO/"));
        let meta = CodeMeta::from(&code);
        assert_eq!(meta.lang, Some("rust"));
        assert_eq!(meta.lines, ["1,3"]);
        assert_eq!(meta.title, Some("file.rs"));
        assert_eq!(meta.emphasis, ["TODO"]);
    }

    #[test]
    fn code_meta_no_language() {
        let code = code(None, None);
        let meta = CodeMeta::from(&code);
        assert_eq!(meta.lang, None);
        assert_eq!(meta.lines, Vec::<&str>::new());
        assert_eq!(meta.title, None);
    }
}
