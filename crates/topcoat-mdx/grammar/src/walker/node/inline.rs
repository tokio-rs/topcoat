//! Inline nodes that map to a single wrapper element.

use markdown::mdast::Delete;
use topcoat_view_grammar::view::Node;

use super::common::plain;
use crate::walker::{Tag, WalkContext, walk_nodes};

/// Walks a delete (strikethrough) node: `<del>...</del>`.
pub(crate) fn walk_delete(ctx: &WalkContext, delete: &Delete) -> Node {
    plain(Tag::Del, walk_nodes(ctx, &delete.children).into_vec())
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;

    #[test]
    fn strikethrough_renders_del_inside_paragraph() {
        let nodes = walk("~~deleted~~");
        let p = find(&nodes, Tag::P).expect("paragraph");
        assert!(find(p.children(), Tag::Del).is_some());
    }
}
