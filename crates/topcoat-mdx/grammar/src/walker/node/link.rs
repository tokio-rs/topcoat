//! Links, images and their reference forms.
//!
//! Every URL is checked with [`is_safe_url`] before an element is built, so
//! dangerous URLs never reach an override component.

use markdown::mdast::{Image, ImageReference, Link, LinkReference, Node as MdNode};
use topcoat_view_grammar::view::Node;

use super::common::{or_override, plain, void_or_override};
use crate::walker::{
    Tag, WalkContext,
    helpers::{attributes, text_node},
    walk_nodes,
};

/// Schemes that can run script when followed or loaded.
///
/// All `data:` URIs are blocked, including `data:image/svg+xml`, which can
/// execute script through SVG event handlers.
const BLOCKED_SCHEMES: [&str; 3] = ["javascript:", "vbscript:", "data:"];

/// Reports whether `url` is free of the schemes in [`BLOCKED_SCHEMES`].
///
/// Control characters are ignored and case is folded, matching how browsers
/// normalize a URL before reading its scheme.
pub(crate) fn is_safe_url(url: &str) -> bool {
    let normalized = url
        .chars()
        .filter(|c| !c.is_control())
        .skip_while(|c| c.is_whitespace())
        .map(|c| c.to_ascii_lowercase());
    // The schemes are ASCII, so their byte length is their char count.
    !BLOCKED_SCHEMES
        .iter()
        .any(|scheme| normalized.clone().take(scheme.len()).eq(scheme.chars()))
}

/// The two reference forms, named in diagnostics.
#[derive(Debug, Clone, Copy)]
enum ReferenceKind {
    Link,
    Image,
}

impl ReferenceKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Image => "image",
        }
    }
}

/// Looks up a reference identifier in the definitions collected before the
/// walk, returning the URL and optional title.
fn resolve<'c>(ctx: &'c WalkContext, identifier: &str) -> Option<(&'c str, Option<&'c str>)> {
    ctx.definitions
        .links
        .get(&identifier.trim().to_lowercase())
        .map(|(url, title)| (url.as_str(), title.as_deref()))
}

fn report_unknown_reference(ctx: &WalkContext, kind: ReferenceKind, identifier: &str) {
    ctx.report(format!(
        "unknown reference {} target: '{identifier}'",
        kind.as_str()
    ));
}

/// Builds `<a href title>` around `children`, or a bare `<span>` when the
/// URL is unsafe.
fn anchor(ctx: &WalkContext, url: &str, title: Option<&str>, children: &[MdNode]) -> Node {
    let children = walk_nodes(ctx, children);
    if !is_safe_url(url) {
        return plain(Tag::Span, children.into_vec());
    }
    let attributes = attributes(
        ctx,
        [("href", url)]
            .into_iter()
            .chain(title.map(|t| ("title", t))),
    );
    or_override(ctx, Tag::A, attributes, children)
}

/// Builds `<img src alt title>`, or a `<span>` holding only the alt text when
/// the URL is unsafe.
fn picture(ctx: &WalkContext, url: &str, alt: &str, title: Option<&str>) -> Node {
    if !is_safe_url(url) {
        return plain(Tag::Span, vec![text_node(alt)]);
    }
    let attributes = attributes(
        ctx,
        [("src", url), ("alt", alt)]
            .into_iter()
            .chain(title.map(|t| ("title", t))),
    );
    void_or_override(ctx, Tag::Img, attributes)
}

/// Walks a link node: `<a href="url" title="...">...</a>`.
pub(crate) fn walk_link(ctx: &WalkContext, link: &Link) -> Node {
    anchor(ctx, &link.url, link.title.as_deref(), &link.children)
}

/// Walks an image node: `<img src="url" alt="alt" title="...">`.
pub(crate) fn walk_image(ctx: &WalkContext, image: &Image) -> Node {
    picture(ctx, &image.url, &image.alt, image.title.as_deref())
}

/// Walks a link reference (`[text][ref]`) using the collected definitions.
///
/// An unknown identifier pushes an error to `ctx.errors` and renders the
/// children in a `<span>`, or the identifier text when there are none.
pub(crate) fn walk_link_reference(ctx: &WalkContext, link_ref: &LinkReference) -> Node {
    if let Some((url, title)) = resolve(ctx, &link_ref.identifier) {
        return anchor(ctx, url, title, &link_ref.children);
    }
    report_unknown_reference(ctx, ReferenceKind::Link, &link_ref.identifier);
    let children = walk_nodes(ctx, &link_ref.children);
    if children.is_empty() {
        text_node(&link_ref.identifier)
    } else {
        plain(Tag::Span, children.into_vec())
    }
}

/// Walks an image reference (`![alt][ref]`) using the collected definitions.
///
/// An unknown identifier pushes an error to `ctx.errors` and renders the alt
/// text in a `<span>`.
pub(crate) fn walk_image_reference(ctx: &WalkContext, img_ref: &ImageReference) -> Node {
    if let Some((url, title)) = resolve(ctx, &img_ref.identifier) {
        return picture(ctx, url, &img_ref.alt, title);
    }
    report_unknown_reference(ctx, ReferenceKind::Image, &img_ref.identifier);
    plain(Tag::Span, vec![text_node(&img_ref.alt)])
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use markdown::mdast::{ReferenceKind as MdReferenceKind, Text};
    use proc_macro2::Span;

    use super::{super::test_util::*, *};
    use crate::walker::Definitions;

    #[test]
    fn is_safe_url_allows_web_and_relative_urls() {
        for url in [
            "https://example.com",
            "http://example.com",
            "/path/to/page",
            "image.png",
            "./relative.md",
            "mailto:a@example.com",
            "#anchor",
            "",
        ] {
            assert!(is_safe_url(url), "url: {url:?}");
        }
    }

    #[test]
    fn is_safe_url_blocks_script_schemes_in_any_disguise() {
        for url in [
            "javascript:alert(1)",
            "  javascript:alert(1)",
            "JavaScript:alert(1)",
            "vbscript:msgBox(1)",
            "\x00javascript:alert(1)",
            "java\x00script:alert(1)",
            "\x00\x00vbscript:msgBox(1)",
            "\x00data:text/html,<script>",
            "java\tscript:alert(1)",
            "java\rscript:alert(1)",
            "java\nscript:alert(1)",
            "\tjavascript:alert(1)",
            "\rvbscript:msgBox(1)",
            "\ndata:text/html,evil",
        ] {
            assert!(!is_safe_url(url), "url: {url:?}");
        }
    }

    #[test]
    fn is_safe_url_blocks_all_data_uris() {
        for url in [
            "data:text/html,<script>alert(1)</script>",
            "data:image/svg+xml,<svg onload=alert(1)>",
            "data:image/svg+xml;base64,PHN2ZyBvbmxvYWQ+",
            "data:text/plain,hello",
        ] {
            assert!(!is_safe_url(url), "url: {url:?}");
        }
    }

    #[test]
    fn is_safe_url_only_checks_the_scheme_prefix() {
        assert!(is_safe_url("/docs/javascript:intro"));
        assert!(is_safe_url("https://example.com/?next=data:x"));
    }

    #[test]
    fn link_renders_anchor_with_href_and_title() {
        let nodes = walk("[text](https://example.com \"Example\")");
        let p = find(&nodes, Tag::P).expect("paragraph");
        let a = find(p.children(), Tag::A).expect("anchor");
        assert_eq!(attr(a, "href").as_deref(), Some("https://example.com"));
        assert_eq!(attr(a, "title").as_deref(), Some("Example"));
    }

    #[test]
    fn link_without_title_has_no_title_attribute() {
        let nodes = walk("[text](https://example.com)");
        let a = find(find(&nodes, Tag::P).expect("paragraph").children(), Tag::A).expect("anchor");
        assert_eq!(attr(a, "title"), None);
    }

    #[test]
    fn javascript_link_degrades_to_span_without_href() {
        let nodes = walk("[click](javascript:alert(1))");
        let p = find(&nodes, Tag::P).expect("paragraph");
        assert!(find(p.children(), Tag::A).is_none());
        let span = find(p.children(), Tag::Span).expect("span");
        assert_eq!(attr(span, "href"), None);
    }

    #[test]
    fn image_renders_img_with_src_and_alt() {
        let nodes = walk("![Photo](photo.png \"Caption\")");
        let p = find(&nodes, Tag::P).expect("paragraph");
        let img = find(p.children(), Tag::Img).expect("img");
        assert!(matches!(
            img,
            topcoat_view_grammar::view::Element::Void { .. }
        ));
        assert_eq!(attr(img, "src").as_deref(), Some("photo.png"));
        assert_eq!(attr(img, "alt").as_deref(), Some("Photo"));
        assert_eq!(attr(img, "title").as_deref(), Some("Caption"));
    }

    #[test]
    fn data_uri_image_degrades_to_alt_text_span() {
        let nodes = walk("![x](data:image/svg+xml;base64,PHN2Zw==)");
        let p = find(&nodes, Tag::P).expect("paragraph");
        assert!(find(p.children(), Tag::Img).is_none());
        assert!(find(p.children(), Tag::Span).is_some());
    }

    #[test]
    fn reference_link_resolves_to_anchor() {
        let view = walk_view("[click here][example]\n\n[example]: https://example.com \"T\"");
        let p = find(&view.nodes, Tag::P).expect("paragraph");
        let a = find(p.children(), Tag::A).expect("anchor");
        assert_eq!(attr(a, "href").as_deref(), Some("https://example.com"));
        assert_eq!(attr(a, "title").as_deref(), Some("T"));
    }

    #[test]
    fn reference_image_resolves_to_img() {
        let view = walk_view("![photo][img-ref]\n\n[img-ref]: photo.png");
        let p = find(&view.nodes, Tag::P).expect("paragraph");
        let img = find(p.children(), Tag::Img).expect("img");
        assert_eq!(attr(img, "src").as_deref(), Some("photo.png"));
        assert_eq!(attr(img, "alt").as_deref(), Some("photo"));
    }

    #[test]
    fn reference_link_blocks_unsafe_definition() {
        let view = walk_view("[xss][bad]\n\n[bad]: javascript:alert(1)");
        let p = find(&view.nodes, Tag::P).expect("paragraph");
        assert!(find(p.children(), Tag::A).is_none());
        assert!(find(p.children(), Tag::Span).is_some());
    }

    #[test]
    fn definition_is_not_rendered() {
        let view = walk_view("[example]: https://example.com\n\nBody text");
        assert_eq!(view.nodes.len(), 1);
        assert!(is_tag(&view.nodes[0], Tag::P));
    }

    fn ctx_with_other_definition() -> WalkContext<'static> {
        let links = HashMap::from([("other".to_owned(), ("https://other.com".to_owned(), None))]);
        let definitions = Definitions {
            links,
            ..Definitions::default()
        };
        WalkContext::new(&[], &[], Span::call_site(), definitions)
    }

    fn text(value: &str) -> MdNode {
        MdNode::Text(Text {
            position: None,
            value: value.to_owned(),
        })
    }

    // markdown-rs turns an unresolved reference into literal text, so the
    // walker only sees these nodes with a definition missing from the context
    // map. The defensive path is exercised with hand-built nodes.

    #[test]
    fn unknown_link_reference_reports_error_and_keeps_children() {
        let ctx = ctx_with_other_definition();
        let link_ref = LinkReference {
            children: vec![text("click")],
            position: None,
            reference_kind: MdReferenceKind::Full,
            identifier: "missing".to_owned(),
            label: None,
        };
        let node = walk_link_reference(&ctx, &link_ref);
        assert_eq!(
            *ctx.errors.borrow(),
            ["unknown reference link target: 'missing'"]
        );
        assert!(is_tag(&node, Tag::Span));
    }

    #[test]
    fn unknown_link_reference_without_children_falls_back_to_identifier() {
        let ctx = ctx_with_other_definition();
        let link_ref = LinkReference {
            children: Vec::new(),
            position: None,
            reference_kind: MdReferenceKind::Full,
            identifier: "missing".to_owned(),
            label: None,
        };
        assert!(
            matches!(walk_link_reference(&ctx, &link_ref), Node::Text(t) if t.value() == "missing")
        );
    }

    #[test]
    fn unknown_image_reference_reports_error_and_renders_alt() {
        let ctx = ctx_with_other_definition();
        let img_ref = ImageReference {
            position: None,
            alt: "photo".to_owned(),
            reference_kind: MdReferenceKind::Full,
            identifier: "missing".to_owned(),
            label: None,
        };
        let node = walk_image_reference(&ctx, &img_ref);
        assert_eq!(
            *ctx.errors.borrow(),
            ["unknown reference image target: 'missing'"]
        );
        assert!(is_tag(&node, Tag::Span));
    }

    #[test]
    fn reference_identifier_lookup_is_trimmed_and_case_folded() {
        let ctx = ctx_with_other_definition();
        assert_eq!(resolve(&ctx, "  OTHER "), Some(("https://other.com", None)));
        assert_eq!(resolve(&ctx, "missing"), None);
    }
}
