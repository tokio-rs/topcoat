//! HTML element overrides: registered components that replace a tag.

use syn::{Expr, Path, token::Paren};
use topcoat_view_grammar::{
    attributes::{AttributeKey, AttributeNode, AttributeValue, Attributes},
    view::{Component, NamedArg, Node, Nodes},
};

use super::prop::{PropValue, named_arg, prop_ident};
use crate::walker::{
    Tag, WalkContext,
    helpers::{normal_element_with_attrs, void_element_with_attrs},
};

/// Builds a normal (non-void) element for `tag`, or the registered override
/// component when one exists.
pub(crate) fn element_or_override(
    ctx: &WalkContext,
    tag: Tag,
    attributes: Attributes,
    children: Nodes,
) -> Node {
    match ctx.override_path(tag) {
        Some(path) => override_component(ctx, path, &attributes, children),
        None => Node::Element(Box::new(normal_element_with_attrs(
            tag, attributes, children,
        ))),
    }
}

/// Same as [`element_or_override`], for void elements (no children).
pub(crate) fn void_element_or_override(
    ctx: &WalkContext,
    tag: Tag,
    attributes: Attributes,
) -> Node {
    match ctx.override_path(tag) {
        Some(path) => override_component(ctx, path, &attributes, Nodes::default()),
        None => Node::Element(Box::new(void_element_with_attrs(tag, attributes))),
    }
}

/// Builds the component that replaces an element.
///
/// Each plain attribute becomes a prop named after it. String values are typed
/// like JSX attributes (see [`PropValue::parse`]); expression values become
/// `true`, and attributes with an expression key are dropped. A name that
/// cannot be a prop identifier is reported to `ctx` and skipped.
fn override_component(
    ctx: &WalkContext,
    path: &Path,
    attributes: &Attributes,
    children: Nodes,
) -> Node {
    let named_args: Vec<NamedArg> = attributes
        .items
        .iter()
        .filter_map(|node| {
            let AttributeNode::Attribute(attribute) = node else {
                return None;
            };
            let AttributeKey::Ident(key) = &attribute.key else {
                return None;
            };
            let Some(ident) = prop_ident(key) else {
                ctx.report(format!("attribute '{key}' is not a valid Rust identifier"));
                return None;
            };
            let value: Expr = match &attribute.value {
                AttributeValue::LitStr(text) => PropValue::parse(&text.value()).into_expr(ctx.span),
                AttributeValue::Expr(_) => PropValue::Bool(true).into_expr(ctx.span),
            };
            Some(named_arg(ident, value))
        })
        .collect();

    Node::Component(Component {
        // The registry outlives the walk and is shared by every use of the
        // tag, so each component takes its own copy of the path.
        path: path.clone(),
        paren_token: Paren::default(),
        named_args,
        children,
    })
}

#[cfg(test)]
mod tests {
    use super::{super::prop::literal_of, *};
    use crate::{
        parse::get_parse_options,
        walker::{
            helpers::{create_attribute, text_node, with_attributes},
            walk_nodes,
        },
    };

    fn overrides(entries: &[(Tag, &str)]) -> Vec<(Tag, Path)> {
        entries
            .iter()
            .map(|(tag, path)| (*tag, syn::parse_str(path).expect("valid path")))
            .collect()
    }

    fn walk_markdown(ctx: &WalkContext, content: &str) -> Nodes {
        let root = markdown::to_mdast(content, &get_parse_options()).expect("valid markdown");
        match root {
            markdown::mdast::Node::Root(root) => walk_nodes(ctx, &root.children),
            other => panic!("expected root, got {other:?}"),
        }
    }

    fn is_element(node: &Node, tag: &str) -> bool {
        matches!(node, Node::Element(e) if e.name().string_name().as_deref() == Some(tag))
    }

    /// Depth-first search through elements and components.
    fn any_node(nodes: &[Node], predicate: &impl Fn(&Node) -> bool) -> bool {
        nodes.iter().any(|node| {
            predicate(node)
                || match node {
                    Node::Element(element) => any_node(element.children(), predicate),
                    Node::Component(component) => any_node(&component.children, predicate),
                    _ => false,
                }
        })
    }

    fn component_named(node: &Node, name: &str) -> bool {
        matches!(
            node,
            Node::Component(c) if c.path.segments.last().is_some_and(|s| s.ident == name)
        )
    }

    #[test]
    fn element_or_override_replaces_registered_tag() {
        let registry = overrides(&[(Tag::P, "components::custom_p")]);
        let ctx = WalkContext::with_registry(&[], &registry);
        let children = Nodes::from(vec![text_node("hi")]);
        let node = element_or_override(&ctx, Tag::P, Attributes::default(), children);
        assert!(component_named(&node, "custom_p"));
        let Node::Component(component) = node else {
            unreachable!()
        };
        assert_eq!(
            component.children.len(),
            1,
            "children move into the component"
        );
    }

    #[test]
    fn element_or_override_keeps_unregistered_tag() {
        let ctx = WalkContext::empty();
        let children = Nodes::from(vec![text_node("hi")]);
        let node = element_or_override(&ctx, Tag::P, Attributes::default(), children);
        assert!(is_element(&node, "p"));
    }

    #[test]
    fn void_element_or_override_hit_and_miss() {
        let registry = overrides(&[(Tag::Hr, "components::custom_hr")]);
        let ctx = WalkContext::with_registry(&[], &registry);
        let hit = void_element_or_override(&ctx, Tag::Hr, Attributes::default());
        assert!(component_named(&hit, "custom_hr"));

        let plain = WalkContext::empty();
        let miss = void_element_or_override(&plain, Tag::Hr, Attributes::default());
        assert!(is_element(&miss, "hr"));
    }

    #[test]
    fn attributes_become_typed_props() {
        let registry = overrides(&[(Tag::A, "components::custom_link")]);
        let ctx = WalkContext::with_registry(&[], &registry);
        let attributes = with_attributes(vec![
            create_attribute("href", "https://example.com").expect("valid key"),
            create_attribute("tabindex", "3").expect("valid key"),
            create_attribute("data-lang", "rust").expect("valid key"),
        ]);
        let Node::Component(component) =
            element_or_override(&ctx, Tag::A, attributes, Nodes::default())
        else {
            panic!("expected a component");
        };
        let names: Vec<String> = component
            .named_args
            .iter()
            .map(|arg| arg.ident.to_string())
            .collect();
        assert_eq!(names, ["href", "tabindex", "data_lang"]);
        assert!(matches!(
            literal_of(&component.named_args[1].value),
            Some(syn::Lit::Int(_))
        ));
    }

    /// (tag, markdown that produces it)
    const TAGS: &[(Tag, &str)] = &[
        (Tag::P, "Plain text"),
        (Tag::H1, "# Hello"),
        (Tag::H2, "## Hello"),
        (Tag::H3, "### Hello"),
        (Tag::H4, "#### Hello"),
        (Tag::H5, "##### Hello"),
        (Tag::H6, "###### Hello"),
        (Tag::Strong, "**bold**"),
        (Tag::Em, "*italic*"),
        (Tag::Blockquote, "> quoted"),
        (Tag::Code, "`inline`"),
        (Tag::Pre, "```rust\nfn main() {}\n```"),
        (Tag::Ul, "- item"),
        (Tag::Ol, "1. item"),
        (Tag::Li, "- item"),
        (Tag::Table, "| A |\n|---|\n| 1 |"),
        (Tag::Th, "| A |\n|---|\n| 1 |"),
        (Tag::Td, "| A |\n|---|\n| 1 |"),
        (Tag::A, "[link](https://example.com)"),
        (Tag::Img, "![alt text](photo.png)"),
        // "***" rather than "---" to avoid frontmatter ambiguity.
        (Tag::Hr, "\n***\n"),
    ];

    #[test]
    fn every_overridable_tag_is_exercised() {
        for tag in Tag::OVERRIDABLE {
            assert!(TAGS.iter().any(|&(covered, _)| covered == tag), "{tag}");
        }
    }

    #[test]
    fn registered_tag_is_replaced_by_its_component() {
        for &(tag, content) in TAGS {
            // `em` is not overridable: it never goes through the registry.
            if tag == Tag::Em {
                continue;
            }
            let registry = overrides(&[(tag, "components::custom")]);
            let ctx = WalkContext::with_registry(&[], &registry);
            let nodes = walk_markdown(&ctx, content);
            assert!(
                any_node(&nodes, &|n| component_named(n, "custom")),
                "{tag}: expected the override component in {content:?}"
            );
            assert!(
                !any_node(&nodes, &|n| is_element(n, tag.as_str())),
                "{tag}: the plain element must be gone for {content:?}"
            );
        }
    }

    #[test]
    fn unregistered_tag_stays_an_element() {
        for &(tag, content) in TAGS {
            let ctx = WalkContext::empty();
            let nodes = walk_markdown(&ctx, content);
            assert!(
                any_node(&nodes, &|n| is_element(n, tag.as_str())),
                "{tag}: expected a plain element for {content:?}"
            );
            assert!(
                !any_node(&nodes, &|n| matches!(n, Node::Component(_))),
                "{tag}: no component without an override for {content:?}"
            );
        }
    }

    #[test]
    fn override_for_another_tag_does_not_apply() {
        let registry = overrides(&[(Tag::A, "components::custom_link")]);
        let ctx = WalkContext::with_registry(&[], &registry);
        let nodes = walk_markdown(&ctx, "# No override here");
        assert!(matches!(nodes.as_ref(), [n] if is_element(n, "h1")));
    }

    #[test]
    fn cell_override_keeps_the_table_element() {
        let registry = overrides(&[(Tag::Th, "components::header_cell")]);
        let ctx = WalkContext::with_registry(&[], &registry);
        let nodes = walk_markdown(&ctx, "| A |\n|---|\n| 1 |");
        assert!(any_node(&nodes, &|n| is_element(n, "table")));
        assert!(any_node(&nodes, &|n| is_element(n, "td")));
        assert!(!any_node(&nodes, &|n| is_element(n, "th")));
    }

    #[test]
    fn unsafe_link_ignores_the_link_override() {
        let registry = overrides(&[(Tag::A, "components::custom_link")]);
        let ctx = WalkContext::with_registry(&[], &registry);
        let nodes = walk_markdown(&ctx, "[xss](javascript:alert(1))");
        assert!(!any_node(&nodes, &|n| matches!(n, Node::Component(_))));
        assert!(any_node(&nodes, &|n| is_element(n, "span")));
    }

    #[test]
    fn override_receives_the_heading_id() {
        let registry = overrides(&[(Tag::H1, "components::heading")]);
        let ctx = WalkContext::with_registry(&[], &registry);
        let nodes = walk_markdown(&ctx, "# Hello World");
        let [Node::Component(component)] = nodes.as_ref() else {
            panic!("expected one component");
        };
        let args: Vec<String> = component
            .named_args
            .iter()
            .map(|arg| arg.ident.to_string())
            .collect();
        assert_eq!(args, ["id"]);
    }
}
