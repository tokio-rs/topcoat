//! Lists, list items and task-list checkboxes.

use markdown::mdast::{List, ListItem};
use topcoat_view_grammar::{
    attributes::Attributes,
    view::{Node, Nodes},
};

use super::common::or_override;
use crate::walker::{
    Tag, WalkContext,
    helpers::{attributes, self_closing_element},
    walk_nodes,
};

/// Walks a list: `<ul>` or `<ol>` with `<li>` children.
pub(crate) fn walk_list(ctx: &WalkContext, list: &List) -> Node {
    let tag = if list.ordered { Tag::Ol } else { Tag::Ul };
    let children = walk_nodes(ctx, &list.children);
    or_override(ctx, tag, Attributes::default(), children)
}

/// Walks a list item: `<li>`, preceded by a disabled checkbox for task lists.
pub(crate) fn walk_list_item(ctx: &WalkContext, item: &ListItem) -> Node {
    let mut children: Vec<Node> = item
        .checked
        .map(|checked| checkbox(ctx, checked))
        .into_iter()
        .collect();
    children.extend(walk_nodes(ctx, &item.children).into_vec());
    or_override(ctx, Tag::Li, Attributes::default(), Nodes::from(children))
}

/// Builds `<input type="checkbox" [checked] disabled />`.
fn checkbox(ctx: &WalkContext, checked: bool) -> Node {
    let attributes = attributes(
        ctx,
        [("type", "checkbox")]
            .into_iter()
            .chain(checked.then_some(("checked", "")))
            .chain([("disabled", "")]),
    );
    Node::Element(Box::new(self_closing_element(Tag::Input, attributes)))
}

#[cfg(test)]
mod tests {
    use topcoat_view_grammar::view::{Element, Node};

    use super::super::test_util::*;

    #[test]
    fn ordered_list_renders_ol() {
        let nodes = walk("1. first\n2. second");
        assert_eq!(nodes.len(), 1);
        let ol = find(&nodes, Tag::Ol).expect("ol");
        assert_eq!(find_all(ol.children(), Tag::Li).len(), 2);
    }

    #[test]
    fn unordered_list_renders_ul_with_items() {
        let nodes = walk("- a\n- b\n- c");
        let ul = find(&nodes, Tag::Ul).expect("ul");
        assert_eq!(find_all(ul.children(), Tag::Li).len(), 3);
    }

    #[test]
    fn checked_task_item_has_checked_disabled_checkbox_first() {
        let nodes = walk("- [x] done");
        let li = find(find(&nodes, Tag::Ul).expect("ul").children(), Tag::Li).expect("li");
        let Some(Node::Element(input)) = li.children().first() else {
            panic!("expected a leading element");
        };
        assert!(matches!(input.as_ref(), Element::SelfClosing { .. }));
        assert_eq!(attr(input, "type").as_deref(), Some("checkbox"));
        assert_eq!(attr(input, "checked").as_deref(), Some(""));
        assert_eq!(attr(input, "disabled").as_deref(), Some(""));
    }

    #[test]
    fn unchecked_task_item_has_no_checked_attribute() {
        let nodes = walk("- [ ] pending");
        let li = find(find(&nodes, Tag::Ul).expect("ul").children(), Tag::Li).expect("li");
        let input = find(li.children(), Tag::Input).expect("input");
        assert_eq!(attr(input, "type").as_deref(), Some("checkbox"));
        assert_eq!(attr(input, "checked"), None);
        assert_eq!(attr(input, "disabled").as_deref(), Some(""));
    }

    #[test]
    fn regular_item_has_no_checkbox() {
        let nodes = walk("- regular item");
        let li = find(find(&nodes, Tag::Ul).expect("ul").children(), Tag::Li).expect("li");
        assert!(find(li.children(), Tag::Input).is_none());
    }
}
