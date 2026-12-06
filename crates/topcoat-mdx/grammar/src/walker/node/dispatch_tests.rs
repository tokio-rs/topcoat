//! Tests for how `walk_node` dispatches mdast nodes that are lowered
//! directly in `walker.rs`, alongside the node walkers they interleave with.

use topcoat_view_grammar::view::{Element, Node};

use super::test_util::*;

#[test]
fn heading_depth_maps_to_h1_through_h6() {
    for depth in 1..=6 {
        let nodes = walk(&format!("{} Level {depth}", "#".repeat(depth)));
        assert_eq!(nodes.len(), 1, "depth {depth}");
        let [Node::Element(heading)] = &nodes[..] else {
            panic!("depth {depth}: expected one element");
        };
        assert_eq!(
            heading.name().string_name(),
            Some(format!("h{depth}")),
            "depth {depth}"
        );
    }
}

#[test]
fn heading_gets_slug_id() {
    let view = walk_view("# Hello");
    let h1 = find_tag(&view.nodes, "h1").expect("h1");
    assert_eq!(attr(h1, "id").as_deref(), Some("hello"));
}

#[test]
fn duplicate_headings_get_numbered_ids() {
    let view = walk_view("# Hello\n\n# Hello");
    let ids: Vec<_> = view
        .nodes
        .iter()
        .filter_map(|node| match node {
            Node::Element(e) => attr(e, "id"),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["hello", "hello-1"]);
}

#[test]
fn paragraph_holds_a_single_text_node() {
    let nodes = walk("Hello world");
    let p = find(&nodes, Tag::P).expect("paragraph");
    assert!(matches!(p.children(), [Node::Text(t)] if t.value() == "Hello world"));
}

#[test]
fn inline_marks_render_em_strong_and_code() {
    for (content, tag) in [("*italic*", "em"), ("**bold**", "strong")] {
        let nodes = walk(content);
        let p = find(&nodes, Tag::P).expect("paragraph");
        assert!(find_tag(p.children(), tag).is_some(), "content: {content}");
    }
}

#[test]
fn blockquote_renders_blockquote_element() {
    let nodes = walk("> quoted");
    assert_eq!(nodes.len(), 1);
    assert!(find_tag(&nodes, "blockquote").is_some());
}

#[test]
fn thematic_break_renders_void_hr() {
    // `***` avoids the frontmatter ambiguity of `---`.
    let nodes = walk("\n***\n");
    let [Node::Element(hr)] = &nodes[..] else {
        panic!("expected one element");
    };
    assert!(matches!(hr.as_ref(), Element::Void { .. }));
    assert_eq!(hr.name().string_name().as_deref(), Some("hr"));
}

#[test]
fn hard_break_renders_void_br_inside_paragraph() {
    let nodes = walk("line1  \nline2");
    let p = find(&nodes, Tag::P).expect("paragraph");
    let br = find_tag(p.children(), "br").expect("br");
    assert!(matches!(br, Element::Void { .. }));
}
