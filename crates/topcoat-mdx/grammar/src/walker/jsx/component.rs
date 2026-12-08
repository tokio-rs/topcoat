//! MDX JSX elements that name a registered component.

use markdown::mdast::{AttributeContent, AttributeValue, MdxJsxFlowElement, MdxJsxTextElement};
use syn::token::Paren;
use topcoat_view_grammar::view::{Component, NamedArg, Node};

use super::prop::{PropValue, named_arg};
use crate::walker::{WalkContext, helpers::make_ident, walk_nodes};

/// What an MDX JSX tag name refers to.
enum JsxName<'a> {
    /// `<>...</>`: no name at all.
    Fragment,
    /// A lowercase name such as `div`. Not a component.
    Html,
    /// An uppercase name such as `Callout`, looked up in the registry.
    Component(&'a str),
}

impl<'a> From<Option<&'a str>> for JsxName<'a> {
    fn from(name: Option<&'a str>) -> Self {
        match name {
            None => Self::Fragment,
            Some(name) if name.starts_with(char::is_uppercase) => Self::Component(name),
            Some(_) => Self::Html,
        }
    }
}

/// Walks a flow-level JSX element into a component node.
///
/// Returns `None` for fragments, for lowercase names (HTML, not components),
/// and for unregistered `PascalCase` names; the last case also reports
/// `unknown component` to `ctx.errors`.
pub(crate) fn walk_jsx_element(ctx: &WalkContext, element: &MdxJsxFlowElement) -> Option<Node> {
    walk_component(
        ctx,
        element.name.as_deref(),
        &element.attributes,
        &element.children,
    )
}

/// Walks a text-level (inline) JSX element into a component node.
///
/// Behaves like [`walk_jsx_element`].
pub(crate) fn walk_jsx_text_element(
    ctx: &WalkContext,
    element: &MdxJsxTextElement,
) -> Option<Node> {
    walk_component(
        ctx,
        element.name.as_deref(),
        &element.attributes,
        &element.children,
    )
}

/// Shared body of the flow and text element walkers.
fn walk_component(
    ctx: &WalkContext,
    name: Option<&str>,
    attributes: &[AttributeContent],
    children: &[markdown::mdast::Node],
) -> Option<Node> {
    let name = match JsxName::from(name) {
        JsxName::Fragment | JsxName::Html => return None,
        JsxName::Component(name) => name,
    };
    let Some(path) = ctx.component_path(name) else {
        ctx.report(format!("unknown component '{name}'"));
        return None;
    };
    Some(Node::Component(Component {
        path: path.clone(),
        paren_token: Paren::default(),
        named_args: walk_jsx_attributes(ctx, attributes),
        children: walk_nodes(ctx, children),
    }))
}

/// Converts JSX attributes into component props.
///
/// A bare attribute becomes `true` and a literal one is typed by
/// [`PropValue::parse`]. Namespaced names, expression values and spreads are
/// unsupported, and so are names that are not Rust identifiers (`data-id`):
/// each is reported to `ctx.errors` and skipped.
fn walk_jsx_attributes(ctx: &WalkContext, attributes: &[AttributeContent]) -> Vec<NamedArg> {
    attributes
        .iter()
        .filter_map(|content| match content {
            AttributeContent::Property(attribute) => {
                if attribute.name.contains(':') {
                    ctx.report(format!(
                        "namespaced attribute '{}' not supported",
                        attribute.name
                    ));
                    return None;
                }
                let Some(ident) = make_ident(&attribute.name) else {
                    ctx.report(format!(
                        "attribute '{}' is not a valid Rust identifier",
                        attribute.name
                    ));
                    return None;
                };
                let value = match &attribute.value {
                    Some(AttributeValue::Literal(text)) => PropValue::parse(text),
                    None => PropValue::Bool(true),
                    Some(AttributeValue::Expression(_)) => {
                        ctx.report(format!(
                            "expression attribute '{}' not supported",
                            attribute.name
                        ));
                        return None;
                    }
                };
                Some(named_arg(ident, value.into_expr(ctx.span)))
            }
            AttributeContent::Expression(_) => {
                ctx.report("spread attributes not supported");
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use markdown::mdast::{MdxJsxAttribute, MdxJsxExpressionAttribute};
    use syn::{Lit, LitBool, Path};

    use super::{super::prop::literal_of, *};
    use crate::{parse::get_parse_options, walker::WalkContext};

    fn registry(entries: &[(&str, Path)]) -> Vec<(String, Path)> {
        entries
            .iter()
            .map(|(name, path)| ((*name).to_string(), path.clone()))
            .collect()
    }

    fn flow(name: Option<&str>, attributes: Vec<AttributeContent>) -> MdxJsxFlowElement {
        MdxJsxFlowElement {
            children: Vec::new(),
            position: None,
            name: name.map(str::to_string),
            attributes,
        }
    }

    fn text(name: Option<&str>) -> MdxJsxTextElement {
        MdxJsxTextElement {
            children: Vec::new(),
            position: None,
            name: name.map(str::to_string),
            attributes: Vec::new(),
        }
    }

    fn property(name: &str, value: Option<AttributeValue>) -> AttributeContent {
        AttributeContent::Property(MdxJsxAttribute {
            name: name.to_string(),
            value,
        })
    }

    fn last_segment(component: &Component) -> String {
        component
            .path
            .segments
            .last()
            .expect("path has a segment")
            .ident
            .to_string()
    }

    fn walk_markdown(ctx: &WalkContext, content: &str) -> Vec<Node> {
        let root = markdown::to_mdast(content, &get_parse_options()).expect("valid markdown");
        match root {
            markdown::mdast::Node::Root(root) => walk_nodes(ctx, &root.children).into_vec(),
            other => panic!("expected root, got {other:?}"),
        }
    }

    #[test]
    fn unregistered_component_reports_error_for_flow_and_text() {
        let ctx = WalkContext::empty();
        assert!(walk_jsx_element(&ctx, &flow(Some("Unknown"), Vec::new())).is_none());
        assert!(walk_jsx_text_element(&ctx, &text(Some("Unknown"))).is_none());
        assert_eq!(
            *ctx.errors.borrow(),
            ["unknown component 'Unknown'", "unknown component 'Unknown'"]
        );
    }

    #[test]
    fn lowercase_and_fragment_are_skipped_silently() {
        let ctx = WalkContext::empty();
        assert!(walk_jsx_element(&ctx, &flow(Some("div"), Vec::new())).is_none());
        assert!(walk_jsx_element(&ctx, &flow(None, Vec::new())).is_none());
        assert!(walk_jsx_text_element(&ctx, &text(Some("span"))).is_none());
        assert!(walk_jsx_text_element(&ctx, &text(None)).is_none());
        assert!(ctx.errors.borrow().is_empty());
    }

    #[test]
    fn registered_component_keeps_its_path() {
        let components = registry(&[("Callout", syn::parse_quote!(components::callout))]);
        let ctx = WalkContext::with_registry(&components, &[]);
        let Some(Node::Component(component)) =
            walk_jsx_element(&ctx, &flow(Some("Callout"), Vec::new()))
        else {
            panic!("expected a component");
        };
        assert_eq!(last_segment(&component), "callout");
        assert!(component.named_args.is_empty());
        assert!(component.children.is_empty());

        let Some(Node::Component(inline)) = walk_jsx_text_element(&ctx, &text(Some("Callout")))
        else {
            panic!("expected an inline component");
        };
        assert_eq!(last_segment(&inline), "callout");
        assert!(ctx.errors.borrow().is_empty());
    }

    #[test]
    fn bare_attribute_becomes_true() {
        let ctx = WalkContext::empty();
        let args = walk_jsx_attributes(&ctx, &[property("disabled", None)]);
        assert_eq!(args.len(), 1);
        assert_eq!(args[0].ident.to_string(), "disabled");
        assert!(matches!(
            literal_of(&args[0].value),
            Some(Lit::Bool(LitBool { value: true, .. }))
        ));
    }

    #[test]
    fn literal_attribute_is_typed() {
        let ctx = WalkContext::empty();
        let literal = |text: &str| Some(AttributeValue::Literal(text.to_string()));
        let args = walk_jsx_attributes(
            &ctx,
            &[
                property("label", literal("hello")),
                property("count", literal("3")),
            ],
        );
        assert!(matches!(
            literal_of(&args[0].value),
            Some(Lit::Str(s)) if s.value() == "hello"
        ));
        assert!(matches!(literal_of(&args[1].value), Some(Lit::Int(_))));
    }

    #[test]
    fn unsupported_attributes_are_reported_and_skipped() {
        let ctx = WalkContext::empty();
        let args = walk_jsx_attributes(
            &ctx,
            &[
                AttributeContent::Expression(MdxJsxExpressionAttribute {
                    value: "...props".to_string(),
                    stops: Vec::new(),
                }),
                property("xml:lang", Some(AttributeValue::Literal("en".to_string()))),
                property(
                    "value",
                    Some(AttributeValue::Expression(
                        markdown::mdast::AttributeValueExpression {
                            value: "1 + 1".to_string(),
                            stops: Vec::new(),
                        },
                    )),
                ),
            ],
        );
        assert!(args.is_empty());
        assert_eq!(
            *ctx.errors.borrow(),
            [
                "spread attributes not supported",
                "namespaced attribute 'xml:lang' not supported",
                "expression attribute 'value' not supported",
            ]
        );
    }

    #[test]
    fn hyphenated_attribute_name_is_an_error_not_a_panic() {
        let components = registry(&[("Callout", syn::parse_quote!(components::callout))]);
        let ctx = WalkContext::with_registry(&components, &[]);
        let nodes = walk_markdown(&ctx, r#"<Callout data-x="1" />"#);
        let [Node::Component(component)] = nodes.as_slice() else {
            panic!("expected a single component");
        };
        assert!(component.named_args.is_empty());
        assert_eq!(
            *ctx.errors.borrow(),
            ["attribute 'data-x' is not a valid Rust identifier"]
        );
    }

    #[test]
    fn flow_jsx_without_children_round_trips() {
        let components = registry(&[("Callout", syn::parse_quote!(components::callout))]);
        let ctx = WalkContext::with_registry(&components, &[]);
        let nodes = walk_markdown(&ctx, r#"<Callout type="info"></Callout>"#);
        let [Node::Component(component)] = nodes.as_slice() else {
            panic!("expected a single component");
        };
        assert_eq!(last_segment(component), "callout");
        assert_eq!(component.named_args.len(), 1);
        assert_eq!(component.named_args[0].ident.to_string(), "type");
        assert!(matches!(
            literal_of(&component.named_args[0].value),
            Some(Lit::Str(s)) if s.value() == "info"
        ));
        assert!(component.children.is_empty());
        assert!(ctx.errors.borrow().is_empty());
    }

    #[test]
    fn self_closing_jsx_is_a_component_not_html() {
        let components = registry(&[("Widget", syn::parse_quote!(my::widget))]);
        let ctx = WalkContext::with_registry(&components, &[]);
        let nodes = walk_markdown(&ctx, "<Widget />");
        let [Node::Component(component)] = nodes.as_slice() else {
            panic!("expected a single component");
        };
        assert_eq!(last_segment(component), "widget");
        assert!(component.children.is_empty());
        assert!(ctx.errors.borrow().is_empty());
    }

    #[test]
    fn jsx_with_content_is_an_inline_component_in_a_paragraph() {
        let components = registry(&[("Widget", syn::parse_quote!(my::widget))]);
        let ctx = WalkContext::with_registry(&components, &[]);
        let nodes = walk_markdown(&ctx, "<Widget>text</Widget>");
        let [Node::Element(paragraph)] = nodes.as_slice() else {
            panic!("expected a single paragraph");
        };
        assert_eq!(paragraph.name().string_name().as_deref(), Some("p"));
        let [Node::Component(component)] = paragraph.children() else {
            panic!("expected the inline component inside the paragraph");
        };
        assert_eq!(component.children.len(), 1);
    }

    #[test]
    fn raw_html_does_not_become_an_element() {
        let ctx = WalkContext::empty();
        let nodes = walk_markdown(&ctx, "<div>content</div>");
        let has_div = nodes.iter().any(|node| {
            matches!(node, Node::Element(e) if e.name().string_name().as_deref() == Some("div"))
        });
        assert!(!has_div, "raw html must not render as a <div>");
    }
}
