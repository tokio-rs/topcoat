//! Turning a parsed MDX document into view tokens.

use markdown::mdast;
use proc_macro2::{Span, TokenStream};
use quote::ToTokens;
use syn::{Path, spanned::Spanned, token::Paren};
use topcoat_mdx_grammar::{
    parse::get_parse_options,
    walker::{Definitions, WalkContext, Walked},
};
use topcoat_view_grammar::view::{Component, Node, Nodes, View};

use crate::{input::Registry, source::MacroKind};

/// A parsed MDX file.
pub(crate) struct MdxDocument {
    root: mdast::Node,
}

impl MdxDocument {
    /// Parses `content` with the MDX and GFM extensions on.
    ///
    /// # Errors
    ///
    /// Returns an error at `span` when the markdown parser rejects the file.
    pub(crate) fn parse(content: &str, kind: MacroKind, span: Span) -> syn::Result<Self> {
        let root = markdown::to_mdast(content, &get_parse_options()).map_err(|error| {
            syn::Error::new(span, format!("{} parse error: {error}", kind.name()))
        })?;
        Ok(Self { root })
    }

    /// Walks the document body into view nodes.
    ///
    /// # Errors
    ///
    /// Returns every diagnostic the walker collected, each at `span`.
    pub(crate) fn walk(&self, registry: &Registry, span: Span) -> syn::Result<Nodes> {
        // First pass: collect link, image and footnote definitions so that
        // reference nodes met during the walk can resolve against them.
        let definitions = match &self.root {
            mdast::Node::Root(root) => Definitions::collect(root),
            _ => Definitions::default(),
        };
        let ctx = WalkContext::new(&registry.components, &registry.overrides, span, definitions);

        let body = match &self.root {
            mdast::Node::Root(root) => root.children.as_slice(),
            _ => &[],
        };

        // Second pass: footnote definitions render as a numbered section at
        // the end of the document, in first-reference order.
        let Walked { nodes, errors } = ctx.walk(body);
        let mut errors = errors
            .into_iter()
            .map(|message| syn::Error::new(span, message));
        if let Some(mut combined) = errors.next() {
            errors.for_each(|error| combined.combine(error));
            return Err(combined);
        }
        Ok(nodes)
    }
}

/// A component that a document body is passed to as its `child` prop.
pub(crate) struct Wrapper<'a> {
    /// The component's path, as written in the macro input.
    pub(crate) path: &'a Path,
}

impl Wrapper<'_> {
    /// Wraps `body` in a call to the component.
    fn wrap(&self, body: Nodes) -> Nodes {
        // Spanned at the wrapper argument, so a wrapper that cannot take the
        // body reports the error where the author named it.
        let span = self.path.span();
        Nodes::from(vec![Node::Component(Component {
            path: self.path.clone(),
            paren_token: Paren(span),
            named_args: Vec::new(),
            children: body,
        })])
    }
}

/// Turns a document body into the tokens of a view expression, wrapped in
/// `wrapper` when there is one.
///
/// The expression captures the `cx` in scope, like `view!`.
pub(crate) fn emit_view(body: Nodes, wrapper: Option<&Wrapper>) -> TokenStream {
    let nodes = match wrapper {
        Some(wrapper) => wrapper.wrap(body),
        None => body,
    };
    View { nodes }.into_token_stream()
}

#[cfg(test)]
mod tests {
    use proc_macro2::Span;

    use super::MdxDocument;
    use crate::{input::Registry, source::MacroKind};

    fn document(content: &str) -> MdxDocument {
        MdxDocument::parse(content, MacroKind::CompileMdx, Span::call_site())
            .expect("fixture parses")
    }

    #[test]
    fn walker_diagnostics_are_all_reported() {
        let Err(error) =
            document("<Missing /> and <Absent />").walk(&Registry::default(), Span::call_site())
        else {
            panic!("components are not registered");
        };
        assert!(error.into_iter().count() >= 2);
    }
}
