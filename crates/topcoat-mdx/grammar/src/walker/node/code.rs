//! Fenced code blocks.

use markdown::mdast::Code;
use topcoat_view_grammar::view::{Node, Nodes};

use super::common::or_override;
use crate::walker::{
    Tag, WalkContext,
    helpers::{CodeMeta, attributes, normal_element_with_attrs, text_node},
};

/// Walks a fenced code block: `<pre><code class="language-{lang}">...</code></pre>`.
///
/// The info string (language, line ranges, title, emphasis) becomes
/// `data-lang`, `data-lines`, `data-title` and `data-emphasis` attributes on
/// the `<pre>` element for downstream syntax highlighting components. The
/// override lookup applies to `<pre>`, the outermost element.
pub(crate) fn walk_code_block(ctx: &WalkContext, code: &Code) -> Node {
    let meta = CodeMeta::from(code);

    let lines = (!meta.lines.is_empty()).then(|| meta.lines.join(","));
    let emphasis = (!meta.emphasis.is_empty()).then(|| meta.emphasis.join(","));
    let data = attributes(
        ctx,
        [
            meta.lang.map(|lang| ("data-lang", lang)),
            lines.as_deref().map(|lines| ("data-lines", lines)),
            meta.title.map(|title| ("data-title", title)),
            emphasis
                .as_deref()
                .map(|emphasis| ("data-emphasis", emphasis)),
        ]
        .into_iter()
        .flatten(),
    );

    // `class="language-{lang}"` on <code> for backward compatibility.
    let class = meta.lang.map(|lang| format!("language-{lang}"));
    let code_attrs = attributes(ctx, class.as_deref().map(|class| ("class", class)));
    let code_el = normal_element_with_attrs(
        Tag::Code,
        code_attrs,
        Nodes::from(vec![text_node(&code.value)]),
    );

    or_override(
        ctx,
        Tag::Pre,
        data,
        Nodes::from(vec![Node::Element(Box::new(code_el))]),
    )
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;

    #[test]
    fn code_block_with_language_renders_pre_code() {
        let nodes = walk("```rust\nfn main() {}\n```");
        assert_eq!(nodes.len(), 1);
        let pre = find(&nodes, Tag::Pre).expect("pre");
        let code = find(pre.children(), Tag::Code).expect("code");
        assert_eq!(attr(code, "class").as_deref(), Some("language-rust"));
    }

    #[test]
    fn code_block_without_language_has_no_data_or_class_attributes() {
        let nodes = walk("```\nno lang\n```");
        let pre = find(&nodes, Tag::Pre).expect("pre");
        assert!(pre.attributes().items.is_empty());
        let code = find(pre.children(), Tag::Code).expect("code");
        assert!(code.attributes().items.is_empty());
    }

    #[test]
    fn code_block_meta_becomes_data_attributes() {
        let view =
            walk_view("```rust {1,3} {5-7} title=\"file.rs\" /sudo/ /rm/\nfn main() {}\n```");
        let pre = find(&view.nodes, Tag::Pre).expect("pre");
        assert_eq!(attr(pre, "data-lang").as_deref(), Some("rust"));
        assert_eq!(attr(pre, "data-lines").as_deref(), Some("1,3,5-7"));
        assert_eq!(attr(pre, "data-title").as_deref(), Some("file.rs"));
        assert_eq!(attr(pre, "data-emphasis").as_deref(), Some("sudo,rm"));
    }

    #[test]
    fn code_block_language_only_emits_only_data_lang() {
        let view = walk_view("```python\nprint()\n```");
        let pre = find(&view.nodes, Tag::Pre).expect("pre");
        assert_eq!(attr(pre, "data-lang").as_deref(), Some("python"));
        assert_eq!(pre.attributes().items.len(), 1);
    }

    #[test]
    fn code_block_keeps_source_text() {
        let nodes = walk("```\nline one\nline two\n```");
        let pre = find(&nodes, Tag::Pre).expect("pre");
        let code = find(pre.children(), Tag::Code).expect("code");
        assert!(
            matches!(&code.children()[0], topcoat_view_grammar::view::Node::Text(t) if t.value() == "line one\nline two")
        );
    }

    #[test]
    fn inline_code_renders_code_inside_paragraph() {
        let nodes = walk("`inline`");
        let p = find(&nodes, Tag::P).expect("paragraph");
        assert!(find(p.children(), Tag::Code).is_some());
    }
}
