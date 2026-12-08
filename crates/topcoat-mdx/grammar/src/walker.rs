//! mdast-to-view AST walker.
//!
//! Transforms `markdown-rs` mdast nodes into Topcoat `view!` AST types
//! (`Node`, `Element`, `Nodes`), enabling markdown content to be rendered
//! through the same code generation pipeline as handwritten templates.

use std::{borrow::Cow, cell::RefCell, collections::HashMap};

use markdown::mdast;
use proc_macro2::Span;
use syn::Path;
use topcoat_view_grammar::{
    attributes::Attributes,
    view::{Node, Nodes},
};

mod definitions;
mod helpers;
mod jsx;
mod node;
mod tag;

pub use definitions::*;
pub use tag::*;

/// Context threaded through the walker so element handlers can look up
/// registered components, resolve references and report diagnostics.
pub struct WalkContext<'a> {
    /// Component registry: tag-name to Rust path pairs.
    components: &'a [(String, Path)],
    /// HTML element override registry: tag-name to Rust path pairs.
    /// A tag registered here is emitted as a `Node::Component` instead of a
    /// `Node::Element`.
    overrides: &'a [(Tag, Path)],
    /// Span used for generated literals. Prefer the span from the
    /// `compile_mdx!` file-path argument so diagnostics point to the
    /// invocation site rather than `call_site()`.
    span: Span,
    /// Definitions collected before the main walk, so that reference nodes
    /// can be resolved.
    definitions: Definitions,
    /// Error messages collected during the walk, returned by
    /// [`WalkContext::finish`].
    errors: RefCell<Vec<String>>,
    /// Footnote identifiers in first-reference order (GFM spec), filled during
    /// the walk and used to number the footnote section at the document end.
    footnote_order: RefCell<Vec<String>>,
    /// Ids already given to headings.
    heading_ids: HeadingIds,
}

impl<'a> WalkContext<'a> {
    /// Creates a context with the given registries and the definitions found
    /// by [`Definitions::collect`].
    #[must_use]
    pub fn new(
        components: &'a [(String, Path)],
        overrides: &'a [(Tag, Path)],
        span: Span,
        definitions: Definitions,
    ) -> Self {
        Self {
            components,
            overrides,
            span,
            definitions,
            errors: RefCell::new(Vec::new()),
            footnote_order: RefCell::new(Vec::new()),
            heading_ids: HeadingIds::default(),
        }
    }

    /// Creates a context with no components, overrides or definitions.
    #[must_use]
    pub fn empty() -> Self {
        Self::new(&[], &[], Span::call_site(), Definitions::default())
    }

    /// Creates a context with the given registries and no definitions.
    #[cfg(test)]
    pub(crate) fn with_registry(
        components: &'a [(String, Path)],
        overrides: &'a [(Tag, Path)],
    ) -> Self {
        Self::new(
            components,
            overrides,
            Span::call_site(),
            Definitions::default(),
        )
    }

    /// Walks `body`, then appends the footnote section when the document
    /// referenced any footnote.
    ///
    /// The diagnostics collected on the way come back with the nodes, in the
    /// order they were found. The macro layer turns each into a compile
    /// error.
    #[must_use]
    pub fn walk(self, body: &[mdast::Node]) -> Walked {
        let mut nodes = walk_nodes(&self, body).into_vec();
        nodes.extend(node::walk_footnote_section(&self));
        Walked {
            nodes: nodes.into(),
            errors: self.errors.into_inner(),
        }
    }

    /// Takes the diagnostics recorded so far.
    #[cfg(test)]
    fn take_errors(&self) -> Vec<String> {
        self.errors.take()
    }

    /// Records a diagnostic for the macro layer to report.
    fn report(&self, message: impl Into<String>) {
        self.errors.borrow_mut().push(message.into());
    }

    /// The path of the component registered under `name`.
    fn component_path(&self, name: &str) -> Option<&'a Path> {
        self.components
            .iter()
            .find_map(|(tag, path)| (tag == name).then_some(path))
    }

    /// The path of the component that replaces HTML element `tag`.
    fn override_path(&self, tag: Tag) -> Option<&'a Path> {
        self.overrides
            .iter()
            .find_map(|(registered, path)| (*registered == tag).then_some(path))
    }
}

/// The outcome of [`WalkContext::walk`].
pub struct Walked {
    /// The document body as view nodes, footnote section included.
    pub nodes: Nodes,
    /// One message per problem found, in document order.
    pub errors: Vec<String>,
}

/// Hands out unique heading ids.
///
/// The counter is shared across heading levels, so `# Hello` and `## Hello`
/// get `hello` and `hello-1`. Some implementations (GitHub, Jekyll) keep one
/// counter per level; the shared form avoids collisions between levels. It
/// sits behind a `RefCell` because the walk only holds `&WalkContext`.
#[derive(Default)]
struct HeadingIds(RefCell<HashMap<String, u32>>);

impl HeadingIds {
    /// Returns `slug` the first time it is seen, then `slug-1`, `slug-2`, ...
    fn claim(&self, slug: String) -> String {
        let mut seen = self.0.borrow_mut();
        if let Some(count) = seen.get_mut(&slug) {
            let id = format!("{slug}-{count}");
            *count += 1;
            id
        } else {
            // The map keeps its own copy of the key; the caller gets the slug.
            seen.insert(slug.clone(), 1);
            slug
        }
    }
}

/// Format of the frontmatter extracted from an MDX document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum FrontmatterFormat {
    /// YAML frontmatter (between `---` delimiters).
    Yaml,
    /// TOML frontmatter (between `+++` delimiters).
    Toml,
}

/// Extracts YAML or TOML frontmatter from the mdast root node.
///
/// Only the first child of the root can be frontmatter. Returns the raw
/// frontmatter text and its format, or `None` when the first child is not a
/// `Yaml` or `Toml` node.
///
/// `MdxjsEsm` frontmatter is not extracted: it holds JavaScript expressions
/// that cannot be deserialized into Rust types.
#[must_use]
pub fn extract_frontmatter(root: &mdast::Node) -> Option<(String, FrontmatterFormat)> {
    let mdast::Node::Root(root) = root else {
        return None;
    };
    match root.children.first()? {
        mdast::Node::Yaml(y) => Some((y.value.clone(), FrontmatterFormat::Yaml)),
        mdast::Node::Toml(t) => Some((t.value.clone(), FrontmatterFormat::Toml)),
        _ => None,
    }
}

/// Parses MDX and walks it into a `View`.
///
/// Two passes: first the definitions and footnote definitions are collected
/// from the root, then the remaining nodes are walked with them. Errors found
/// during the walk are added to `ctx.errors`.
///
/// # Errors
///
/// Returns the parser message if `markdown-rs` rejects the input.
#[cfg(test)]
pub(crate) fn mdx_to_view(
    ctx: &WalkContext,
    mdx_content: &str,
) -> Result<topcoat_view_grammar::view::View, markdown::message::Message> {
    let root = markdown::to_mdast(mdx_content, &crate::parse::get_parse_options())?;
    let nodes = match root {
        mdast::Node::Root(root) => {
            let walk_ctx = WalkContext::new(
                ctx.components,
                ctx.overrides,
                ctx.span,
                Definitions::collect(&root),
            );
            let Walked { nodes, mut errors } = walk_ctx.walk(&root.children);
            ctx.errors.borrow_mut().append(&mut errors);
            nodes
        }
        _ => Nodes::default(),
    };
    Ok(topcoat_view_grammar::view::View { nodes })
}

/// Collects the plain text of heading children into `out`.
///
/// Recurses into emphasis and strong nodes; other nodes contribute nothing.
fn push_heading_text(out: &mut String, nodes: &[mdast::Node]) {
    for node in nodes {
        match node {
            mdast::Node::Text(t) => out.push_str(&t.value),
            mdast::Node::InlineCode(c) => out.push_str(&c.value),
            mdast::Node::Emphasis(e) => push_heading_text(out, &e.children),
            mdast::Node::Strong(s) => push_heading_text(out, &s.children),
            _ => {}
        }
    }
}

/// Walks a slice of mdast nodes into a `Nodes` collection.
pub(crate) fn walk_nodes(ctx: &WalkContext, mdast_nodes: &[mdast::Node]) -> Nodes {
    mdast_nodes
        .iter()
        .flat_map(|node| walk_node(ctx, node))
        .collect::<Vec<_>>()
        .into()
}

/// Builds `<tag>children</tag>`, or its override component.
fn plain_element(ctx: &WalkContext, tag: Tag, children: Nodes) -> Node {
    jsx::element_or_override(ctx, tag, Attributes::default(), children)
}

/// Walks a heading into `<hN id="slug">`, or its override component.
fn walk_heading(ctx: &WalkContext, heading: &mdast::Heading) -> Node {
    let tag = Tag::heading(heading.depth);
    let children = walk_nodes(ctx, &heading.children);
    // The id is a kebab-case slug of the heading text, for anchor links.
    let mut text = String::new();
    push_heading_text(&mut text, &heading.children);
    let slug = helpers::slugify(&text);
    let id: Cow<str> = if slug.is_empty() {
        Cow::Borrowed(tag.as_str())
    } else {
        Cow::Owned(ctx.heading_ids.claim(slug))
    };
    let attributes = helpers::attributes(ctx, [("id", &*id)]);
    jsx::element_or_override(ctx, tag, attributes, children)
}

/// Walks a single mdast node into zero or more view `Node`s.
#[expect(
    clippy::match_same_arms,
    reason = "the empty arms document why each node renders nothing"
)]
pub(crate) fn walk_node(ctx: &WalkContext, node: &mdast::Node) -> Vec<Node> {
    match node {
        mdast::Node::Root(r) => walk_nodes(ctx, &r.children).into_vec(),
        mdast::Node::Paragraph(p) => vec![plain_element(ctx, Tag::P, walk_nodes(ctx, &p.children))],
        mdast::Node::Heading(h) => vec![walk_heading(ctx, h)],
        mdast::Node::Text(t) => vec![helpers::text_node(&t.value)],
        mdast::Node::Emphasis(e) => {
            vec![helpers::html_element(Tag::Em, walk_nodes(ctx, &e.children))]
        }
        mdast::Node::Strong(s) => {
            vec![plain_element(
                ctx,
                Tag::Strong,
                walk_nodes(ctx, &s.children),
            )]
        }
        mdast::Node::InlineCode(c) => vec![plain_element(
            ctx,
            Tag::Code,
            Nodes::from(vec![helpers::text_node(&c.value)]),
        )],
        mdast::Node::Blockquote(b) => {
            vec![plain_element(
                ctx,
                Tag::Blockquote,
                walk_nodes(ctx, &b.children),
            )]
        }
        mdast::Node::ThematicBreak(_) => vec![jsx::void_element_or_override(
            ctx,
            Tag::Hr,
            Attributes::default(),
        )],
        mdast::Node::Break(_) => vec![Node::Element(Box::new(helpers::void_element(Tag::Br)))],
        mdast::Node::Link(l) => vec![node::walk_link(ctx, l)],
        mdast::Node::Image(i) => vec![node::walk_image(ctx, i)],
        mdast::Node::Code(c) => vec![node::walk_code_block(ctx, c)],
        mdast::Node::List(l) => vec![node::walk_list(ctx, l)],
        mdast::Node::ListItem(li) => vec![node::walk_list_item(ctx, li)],
        mdast::Node::Table(t) => vec![node::walk_table(ctx, t)],
        mdast::Node::Delete(d) => vec![node::walk_delete(ctx, d)],
        mdast::Node::LinkReference(lr) => vec![node::walk_link_reference(ctx, lr)],
        mdast::Node::ImageReference(ir) => vec![node::walk_image_reference(ctx, ir)],
        mdast::Node::FootnoteReference(fr) => vec![node::walk_footnote_reference(ctx, fr)],
        mdast::Node::MdxJsxFlowElement(el) => jsx::walk_jsx_element(ctx, el).into_iter().collect(),
        mdast::Node::MdxJsxTextElement(el) => {
            jsx::walk_jsx_text_element(ctx, el).into_iter().collect()
        }
        // Nodes that produce no output:
        // - Html: never produced, html_flow and html_text are off in get_parse_options()
        // - MdxjsEsm: JavaScript expressions, not Rust-deserializable
        // - Definition: a declaration, resolved through ctx.definitions instead
        // - FootnoteDefinition: rendered at document end, not inline
        //
        // Handled elsewhere:
        // - Yaml, Toml: extracted by extract_frontmatter() before the walk
        // - TableRow, TableCell: handled internally by walk_table
        //
        // Not yet supported:
        // - MdxFlowExpression, MdxTextExpression: MDX expressions
        // - InlineMath, Math: LaTeX math, not enabled in parse options
        mdast::Node::Html(_)
        | mdast::Node::MdxjsEsm(_)
        | mdast::Node::Definition(_)
        | mdast::Node::FootnoteDefinition(_) => Vec::new(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::get_parse_options;

    fn parse_to_root(content: &str) -> mdast::Node {
        markdown::to_mdast(content, &get_parse_options()).expect("should parse valid markdown")
    }

    fn root_of(content: &str) -> mdast::Root {
        match parse_to_root(content) {
            mdast::Node::Root(root) => root,
            other => panic!("expected root, got {other:?}"),
        }
    }

    // ---- Frontmatter extraction ----

    #[test]
    fn extract_frontmatter_reads_yaml_and_toml() {
        let cases = [
            (
                "---\ntitle: Hello\ndate: 2024-01-01\n---\n\n# Body",
                Some(("title: Hello\ndate: 2024-01-01", FrontmatterFormat::Yaml)),
            ),
            (
                "---\nkey: value\n---",
                Some(("key: value", FrontmatterFormat::Yaml)),
            ),
            (
                "+++\ntitle = \"Hello\"\n[nested]\nkey = \"value\"\n+++\n\n# Body",
                Some((
                    "title = \"Hello\"\n[nested]\nkey = \"value\"",
                    FrontmatterFormat::Toml,
                )),
            ),
        ];
        for (content, expected) in cases {
            let expected = expected.map(|(value, format)| (value.to_string(), format));
            assert_eq!(
                extract_frontmatter(&parse_to_root(content)),
                expected,
                "content: {content:?}"
            );
        }
    }

    #[test]
    fn extract_frontmatter_keeps_custom_fields_verbatim() {
        let content = "---\ntitle: \"T\"\nsubtitle: \"S\"\npublishDate: \"2025-01-01\"\nkeywords: [a, b]\n---\n\n# Body";
        let (value, format) =
            extract_frontmatter(&parse_to_root(content)).expect("frontmatter present");
        assert_eq!(format, FrontmatterFormat::Yaml);
        for field in ["subtitle:", "publishDate:", "keywords:"] {
            assert!(value.contains(field), "missing {field} in {value:?}");
        }
    }

    #[test]
    fn extract_frontmatter_ignores_other_first_children() {
        let cases = [
            "# Heading\n\nPlain text",
            "# heading",
            "```js\nexport const title = \"Hello\";\n```\n\n# Body",
            "# Heading\n\n---\nkey: value\n---",
        ];
        for content in cases {
            assert_eq!(
                extract_frontmatter(&parse_to_root(content)),
                None,
                "content: {content:?}"
            );
        }
    }

    #[test]
    fn extract_frontmatter_requires_a_root() {
        let text = mdast::Node::Text(mdast::Text {
            value: "---".to_string(),
            position: None,
        });
        assert_eq!(extract_frontmatter(&text), None);
    }

    // ---- WalkContext ----

    #[test]
    fn context_looks_up_components_and_overrides() {
        let components = [(
            "Callout".to_string(),
            syn::parse_quote!(components::callout),
        )];
        let overrides = [(Tag::A, syn::parse_quote!(components::link))];
        let ctx = WalkContext::with_registry(&components, &overrides);
        assert!(ctx.component_path("Callout").is_some());
        assert!(ctx.component_path("callout").is_none());
        assert!(ctx.override_path(Tag::A).is_some());
        assert!(ctx.override_path(Tag::P).is_none());
    }

    #[test]
    fn context_report_collects_messages_in_order() {
        let ctx = WalkContext::empty();
        ctx.report("first");
        ctx.report(String::from("second"));
        assert_eq!(*ctx.errors.borrow(), ["first", "second"]);
    }

    #[test]
    fn heading_ids_number_repeated_slugs() {
        let ids = HeadingIds::default();
        let claimed: Vec<String> = ["hello", "world", "hello", "hello"]
            .into_iter()
            .map(|slug| ids.claim(slug.to_string()))
            .collect();
        assert_eq!(claimed, ["hello", "world", "hello-1", "hello-2"]);
    }

    // ---- Walking ----

    fn first_heading_id(ctx: &WalkContext, content: &str) -> Option<String> {
        let nodes = walk_nodes(ctx, &root_of(content).children);
        let Some(Node::Element(heading)) = nodes.first() else {
            panic!("expected a heading element");
        };
        heading.attributes().items.iter().find_map(|node| {
            let topcoat_view_grammar::attributes::AttributeNode::Attribute(attribute) = node else {
                return None;
            };
            match &attribute.value {
                topcoat_view_grammar::attributes::AttributeValue::LitStr(id) => Some(id.value()),
                topcoat_view_grammar::attributes::AttributeValue::Expr(_) => None,
            }
        })
    }

    #[test]
    fn heading_without_slug_falls_back_to_its_tag() {
        let ctx = WalkContext::empty();
        assert_eq!(first_heading_id(&ctx, "## !!!"), Some("h2".to_string()));
    }

    #[test]
    fn heading_id_uses_inline_text_only() {
        let ctx = WalkContext::empty();
        assert_eq!(
            first_heading_id(&ctx, "# Hello *big* `code` [link](x)"),
            Some("hello-big-code".to_string())
        );
    }

    #[test]
    fn text_is_escaped_in_the_emitted_view() {
        use quote::ToTokens;

        let ctx = WalkContext::empty();
        let view = mdx_to_view(&ctx, "a < b").expect("should parse valid markdown");
        let tokens = view.to_token_stream().to_string();
        assert!(tokens.contains("a &lt; b"), "tokens: {tokens}");
    }

    #[test]
    fn walk_appends_the_footnote_section_and_collects_errors() {
        let root = root_of("Text[^1]\n\n<Nope />\n\n[^1]: Note");
        let ctx = WalkContext::new(&[], &[], Span::call_site(), Definitions::collect(&root));
        let walked = ctx.walk(&root.children);
        assert_eq!(walked.nodes.len(), 2, "paragraph plus footnote section");
        assert_eq!(walked.errors, ["unknown component 'Nope'"]);
    }

    // ---- mdx_to_view ----

    #[test]
    fn mdx_to_view_produces_view() {
        let ctx = WalkContext::empty();
        let view = mdx_to_view(&ctx, "# Test").expect("should parse valid markdown");
        assert_eq!(view.nodes.len(), 1);
    }

    #[test]
    fn mdx_to_view_appends_footnotes_and_forwards_errors() {
        let ctx = WalkContext::empty();
        let view = mdx_to_view(&ctx, "Text[^1]\n\n<Nope />\n\n[^1]: Note").expect("should parse");
        assert_eq!(view.nodes.len(), 2, "paragraph plus footnote section");
        assert_eq!(*ctx.errors.borrow(), ["unknown component 'Nope'"]);
    }

    #[test]
    fn mdx_to_view_reports_parse_errors() {
        let ctx = WalkContext::empty();
        assert!(mdx_to_view(&ctx, "<div></span>").is_err());
    }
}
