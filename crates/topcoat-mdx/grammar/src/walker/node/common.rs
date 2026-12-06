//! Building blocks shared by the node walkers.

use topcoat_view_grammar::{
    attributes::Attributes,
    view::{Node, Nodes},
};

use crate::walker::{
    Tag, WalkContext,
    helpers::html_element,
    jsx::{element_or_override, void_element_or_override},
};

/// Builds `<tag>children</tag>` with no attributes and no override lookup.
pub(super) fn plain(tag: Tag, children: Vec<Node>) -> Node {
    html_element(tag, Nodes::from(children))
}

/// Builds `tag` with the registered override component if there is one.
pub(super) fn or_override(
    ctx: &WalkContext,
    tag: Tag,
    attributes: Attributes,
    children: Nodes,
) -> Node {
    element_or_override(ctx, tag, attributes, children)
}

/// Builds the void element `tag` with the registered override if there is one.
pub(super) fn void_or_override(ctx: &WalkContext, tag: Tag, attributes: Attributes) -> Node {
    void_element_or_override(ctx, tag, attributes)
}

/// Reports whether `node` is an element named `tag`.
#[cfg(test)]
pub(super) fn is_tag(node: &Node, tag: Tag) -> bool {
    matches!(node, Node::Element(element) if element.name().string_name().as_deref() == Some(tag.as_str()))
}
