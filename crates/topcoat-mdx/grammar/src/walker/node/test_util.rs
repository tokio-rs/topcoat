//! Helpers for inspecting walked view nodes in tests.

use topcoat_view_grammar::{
    attributes::{AttributeKey, AttributeNode, AttributeValue},
    view::{Element, HtmlIdentPart, Node, Nodes, View},
};

pub(super) use super::common::is_tag;
pub(super) use crate::walker::Tag;
use crate::{
    parse::get_parse_options,
    walker::{WalkContext, mdx_to_view, walk_nodes},
};

/// Walks `content` with an empty context, without footnote or definition
/// pre-scanning.
pub(super) fn walk(content: &str) -> Nodes {
    let root = markdown::to_mdast(content, &get_parse_options()).expect("markdown should parse");
    walk_nodes(&WalkContext::empty(), std::slice::from_ref(&root))
}

/// Walks `content` through the full two-pass pipeline.
pub(super) fn walk_view(content: &str) -> View {
    mdx_to_view(&WalkContext::empty(), content).expect("markdown should parse")
}

/// Returns the first element in `nodes` named `tag`.
pub(super) fn find(nodes: &[Node], tag: Tag) -> Option<&Element> {
    find_all(nodes, tag).into_iter().next()
}

/// Returns the first element in `nodes` with the given tag name.
pub(super) fn find_tag<'a>(nodes: &'a [Node], tag: &str) -> Option<&'a Element> {
    nodes.iter().find_map(|node| match node {
        Node::Element(element) if element.name().string_name().as_deref() == Some(tag) => {
            Some(element.as_ref())
        }
        _ => None,
    })
}

/// Returns every element in `nodes` named `tag`.
pub(super) fn find_all(nodes: &[Node], tag: Tag) -> Vec<&Element> {
    nodes
        .iter()
        .filter_map(|node| match node {
            Node::Element(element) if is_tag(node, tag) => Some(element.as_ref()),
            _ => None,
        })
        .collect()
}

/// Returns the string value of the attribute `name` on `element`.
///
/// Hyphenated keys such as `data-lang` are matched by their joined name.
pub(super) fn attr(element: &Element, name: &str) -> Option<String> {
    element.attributes().items.iter().find_map(|item| {
        let AttributeNode::Attribute(attribute) = item else {
            return None;
        };
        let AttributeKey::Ident(key) = &attribute.key else {
            return None;
        };
        let mut joined = key.first.to_string();
        for segment in &key.rest {
            joined.push('-');
            match &segment.part {
                HtmlIdentPart::Ident(ident) => joined.push_str(&ident.to_string()),
                HtmlIdentPart::Int(int) => joined.push_str(int.base10_digits()),
            }
        }
        match &attribute.value {
            AttributeValue::LitStr(value) if joined == name => Some(value.value()),
            _ => None,
        }
    })
}
