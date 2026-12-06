//! Link, image and footnote definitions collected before the main walk.

use std::collections::HashMap;

use markdown::mdast;

/// The definitions of a document, so that reference nodes can be resolved
/// while walking.
#[derive(Debug, Default, PartialEq)]
pub struct Definitions {
    /// Link and image definitions: normalized identifier to `(url, title)`.
    pub(crate) links: HashMap<String, (String, Option<String>)>,
    /// Footnote definitions: `(identifier, children)` in document order.
    pub(crate) footnotes: Vec<(String, Vec<mdast::Node>)>,
}

impl Definitions {
    /// Collects the link, image and footnote definitions of `root`.
    ///
    /// Definition identifiers are normalized to lowercase per `CommonMark`
    /// case-folding rules.
    ///
    /// Only direct root children are scanned. A definition nested inside
    /// another structure (for example a blockquote) is missed, and references
    /// to it fail with an "unknown reference" error.
    #[must_use]
    pub fn collect(root: &mdast::Root) -> Self {
        let mut definitions = Self::default();
        for node in &root.children {
            match node {
                mdast::Node::Definition(d) => {
                    let id = d.identifier.trim().to_lowercase();
                    definitions
                        .links
                        .insert(id, (d.url.clone(), d.title.clone()));
                }
                mdast::Node::FootnoteDefinition(f) => {
                    definitions
                        .footnotes
                        .push((f.identifier.clone(), f.children.clone()));
                }
                _ => {}
            }
        }
        definitions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::get_parse_options;

    fn collect(content: &str) -> Definitions {
        let root = markdown::to_mdast(content, &get_parse_options()).expect("valid markdown");
        match root {
            mdast::Node::Root(root) => Definitions::collect(&root),
            other => panic!("expected root, got {other:?}"),
        }
    }

    #[test]
    fn finds_link_definitions() {
        let definitions = collect("[example]: https://example.com \"Example\"\n\nText");
        assert_eq!(definitions.footnotes, []);
        assert_eq!(
            definitions.links.get("example"),
            Some(&(
                "https://example.com".to_string(),
                Some("Example".to_string())
            ))
        );
        assert_eq!(definitions.links.len(), 1);
    }

    #[test]
    fn normalizes_identifier_case() {
        let definitions = collect("[MyLabel]: https://example.com");
        assert!(definitions.links.contains_key("mylabel"));
        assert!(!definitions.links.contains_key("MyLabel"));
    }

    #[test]
    fn finds_footnote_definitions() {
        let definitions = collect("[^1]: This is a footnote\n\nText[^1]");
        assert_eq!(definitions.footnotes.len(), 1);
        assert_eq!(definitions.footnotes[0].0, "1");
        assert_ne!(definitions.footnotes[0].1, Vec::new());
    }

    #[test]
    fn is_empty_without_definitions() {
        assert_eq!(collect("# Just a heading"), Definitions::default());
    }
}
