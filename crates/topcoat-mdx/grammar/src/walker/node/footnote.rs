//! Footnote references and the document-end footnote section.

use markdown::mdast::FootnoteReference;
use topcoat_view_grammar::{
    attributes::Attributes,
    view::{Node, Nodes},
};

use super::common::{is_tag, plain};
use crate::walker::{
    Tag, WalkContext,
    helpers::{attributes, normal_element_with_attrs, text_node},
    walk_nodes,
};

/// Builds `<a attributes>text</a>`.
fn text_link(attributes: Attributes, text: &str) -> Node {
    Node::Element(Box::new(normal_element_with_attrs(
        Tag::A,
        attributes,
        Nodes::from(vec![text_node(text)]),
    )))
}

/// Walks a footnote reference: `[^id]` rendered as a superscript link.
///
/// Records the identifier in `ctx.footnote_order` on first use (GFM numbers
/// footnotes in first-reference order) and emits
/// `<sup><a id="fnref-{id}" href="#fn-{id}">{id}</a></sup>`. The `id` is the
/// target of the back-reference link in the footnote section.
pub(crate) fn walk_footnote_reference(ctx: &WalkContext, foot_ref: &FootnoteReference) -> Node {
    let id = &foot_ref.identifier;
    {
        let mut order = ctx.footnote_order.borrow_mut();
        if !order.contains(id) {
            // The context outlives this borrow of the mdast, so it owns a copy.
            order.push(id.clone());
        }
    }
    let anchor_id = format!("fnref-{id}");
    let href = format!("#fn-{id}");
    let anchor = text_link(attributes(ctx, [("id", &*anchor_id), ("href", &*href)]), id);
    plain(Tag::Sup, vec![anchor])
}

/// Renders the footnote section: an `<ol>` of footnote items.
///
/// Called after the main walk. Each `<li id="fn-{id}">` holds the footnote
/// content (wrapped in a `<p>` unless it already is one) followed by a
/// back-reference link. Items follow the first-reference order; an identifier
/// with no definition yields an item with an empty paragraph. Returns `None`
/// when the document referenced no footnote.
pub(crate) fn walk_footnote_section(ctx: &WalkContext) -> Option<Node> {
    let order = ctx.footnote_order.take();
    if order.is_empty() {
        return None;
    }
    let items = order.iter().map(|id| footnote_item(ctx, id)).collect();
    Some(plain(Tag::Ol, items))
}

fn footnote_item(ctx: &WalkContext, id: &str) -> Node {
    let content = ctx
        .definitions
        .footnotes
        .iter()
        .find(|(footnote_id, _)| footnote_id == id)
        .map_or_else(Nodes::default, |(_, children)| walk_nodes(ctx, children));
    let mut children = if content.len() == 1 && is_tag(&content[0], Tag::P) {
        content.into_vec()
    } else {
        vec![plain(Tag::P, content.into_vec())]
    };

    let back_href = format!("#fnref-{id}");
    children.push(text_link(attributes(ctx, [("href", &*back_href)]), id));

    let item_id = format!("fn-{id}");
    Node::Element(Box::new(normal_element_with_attrs(
        Tag::Li,
        attributes(ctx, [("id", &*item_id)]),
        Nodes::from(children),
    )))
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;

    const WITH_NOTE: &str = "See note[^1].\n\n[^1]: This is a footnote.";

    #[test]
    fn reference_renders_superscript_anchor_with_targets() {
        let view = walk_view(WITH_NOTE);
        let p = find(&view.nodes, Tag::P).expect("paragraph");
        let sup = find(p.children(), Tag::Sup).expect("sup");
        let anchor = find(sup.children(), Tag::A).expect("anchor");
        assert_eq!(attr(anchor, "id").as_deref(), Some("fnref-1"));
        assert_eq!(attr(anchor, "href").as_deref(), Some("#fn-1"));
    }

    #[test]
    fn section_follows_body_with_back_reference() {
        let view = walk_view(WITH_NOTE);
        assert_eq!(view.nodes.len(), 2);
        let ol = find(&view.nodes, Tag::Ol).expect("footnote section");
        let li = find(ol.children(), Tag::Li).expect("footnote item");
        assert_eq!(attr(li, "id").as_deref(), Some("fn-1"));
        assert!(find(li.children(), Tag::P).is_some());
        let back_ref = find(li.children(), Tag::A).expect("back-reference");
        assert_eq!(attr(back_ref, "href").as_deref(), Some("#fnref-1"));
    }

    #[test]
    fn items_follow_first_reference_order() {
        let view = walk_view("B[^b] then A[^a].\n\n[^a]: Note a.\n\n[^b]: Note b.");
        let ol = find(&view.nodes, Tag::Ol).expect("footnote section");
        let ids: Vec<_> = find_all(ol.children(), Tag::Li)
            .into_iter()
            .map(|li| attr(li, "id"))
            .collect();
        assert_eq!(ids, [Some("fn-b".to_owned()), Some("fn-a".to_owned())]);
    }

    #[test]
    fn repeated_reference_is_numbered_once() {
        let view = walk_view("One[^1] two[^1].\n\n[^1]: Note.");
        let ol = find(&view.nodes, Tag::Ol).expect("footnote section");
        assert_eq!(find_all(ol.children(), Tag::Li).len(), 1);
    }

    #[test]
    fn unreferenced_definition_renders_no_section() {
        let view = walk_view("Body text.\n\n[^1]: Footnote content.");
        assert_eq!(view.nodes.len(), 1);
        assert!(is_tag(&view.nodes[0], Tag::P));
    }
}
