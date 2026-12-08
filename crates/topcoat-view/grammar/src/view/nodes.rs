use std::ops::Deref;

use syn::parse::{Parse, ParseStream};
use topcoat_core_grammar::common::ParseOption;

use crate::view::{
    ClosingTag, Node,
    hir::{LowerView, ViewBuilder},
};

/// A sequence of sibling [`Node`]s: the shared building block used by both a
/// top-level [`View`](super::View), a [`Component`](super::Component)'s
/// children, and any view-position template body. Owns the node list and the
/// formatting rules for laying out siblings.
#[derive(Default)]
pub struct Nodes(Vec<Node>);

impl Nodes {
    /// Consumes `self` and returns the inner `Vec<Node>`.
    #[must_use]
    pub fn into_vec(self) -> Vec<Node> {
        self.0
    }
}

impl From<Vec<Node>> for Nodes {
    fn from(nodes: Vec<Node>) -> Self {
        Self(nodes)
    }
}

impl Deref for Nodes {
    type Target = [Node];

    fn deref(&self) -> &[Node] {
        &self.0
    }
}

impl<'a> IntoIterator for &'a Nodes {
    type Item = &'a Node;
    type IntoIter = std::slice::Iter<'a, Node>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl Parse for Nodes {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut nodes = Vec::new();
        while !input.is_empty() && !ClosingTag::peek(input) {
            nodes.push(input.parse()?);
        }
        Ok(Self(nodes))
    }
}

impl LowerView for Nodes {
    fn lower(&self, builder: &mut ViewBuilder) {
        for node in self {
            node.lower(builder);
        }
    }
}

#[cfg(feature = "pretty")]
impl topcoat_core_grammar::common::pretty::PrettyPrint for Nodes {
    fn pretty_print(&self, printer: &mut topcoat_core_grammar::common::pretty::Printer<'_>) {
        for (index, node) in self.iter().enumerate() {
            node.pretty_print(printer);
            if index < self.len() - 1 {
                printer.scan_same_line_trivia();
                printer.scan_break();
                " ".pretty_print(printer);
                printer.scan_trivia(true, true);
            }
        }
        if self.len() > 1 {
            printer.scan_force_break();
        }
    }
}

#[cfg(test)]
mod tests {
    use syn::parse::Parser;

    use super::*;

    fn parse(source: &str) -> Nodes {
        syn::parse_str(source).unwrap()
    }

    #[test]
    fn parses_empty_input() {
        assert!(parse("").is_empty());
    }

    #[test]
    fn collects_sibling_nodes_in_order() {
        let nodes = parse(r#""a" (b) <span>"c"</span>"#);
        assert_eq!(nodes.len(), 3);
        assert!(matches!(nodes[0], Node::Text(_)));
        assert!(matches!(nodes[1], Node::Expr(_)));
        assert!(matches!(nodes[2], Node::Element(_)));
    }

    #[test]
    fn stops_at_closing_tag_without_consuming_it() {
        let parser = |input: syn::parse::ParseStream| -> syn::Result<(Nodes, ClosingTag)> {
            let nodes = input.parse::<Nodes>()?;
            let closing = input.parse::<ClosingTag>()?;
            Ok((nodes, closing))
        };
        let (nodes, closing) = parser.parse_str(r#""a" "b" </div>"#).unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(closing.name.string_name().as_deref(), Some("div"));
    }
}
