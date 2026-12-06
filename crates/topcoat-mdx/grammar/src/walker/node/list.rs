//! Lists and list items.

use markdown::mdast::{List, ListItem};
use topcoat_view_grammar::{attributes::Attributes, view::Node};

use super::common::or_override;
use crate::walker::{Tag, WalkContext, walk_nodes};

/// Walks a list: `<ul>` or `<ol>` with `<li>` children.
pub(crate) fn walk_list(ctx: &WalkContext, list: &List) -> Node {
    let tag = if list.ordered { Tag::Ol } else { Tag::Ul };
    let children = walk_nodes(ctx, &list.children);
    or_override(ctx, tag, Attributes::default(), children)
}

/// Walks a list item: `<li>`.
pub(crate) fn walk_list_item(ctx: &WalkContext, item: &ListItem) -> Node {
    or_override(
        ctx,
        Tag::Li,
        Attributes::default(),
        walk_nodes(ctx, &item.children),
    )
}

#[cfg(test)]
mod tests {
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
    fn regular_item_has_no_checkbox() {
        let nodes = walk("- regular item");
        let li = find(find(&nodes, Tag::Ul).expect("ul").children(), Tag::Li).expect("li");
        assert!(find(li.children(), Tag::Input).is_none());
    }
}
