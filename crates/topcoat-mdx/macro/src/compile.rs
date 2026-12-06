//! Turning a parsed MDX document into view tokens.

use markdown::mdast;
use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::{
    Ident, Path,
    spanned::Spanned,
    token::{Colon, Paren},
};
use topcoat_core_grammar::common::{lenient, paths::topcoat_mdx};
use topcoat_mdx_grammar::{
    parse::get_parse_options,
    walker::{Definitions, FrontmatterFormat, WalkContext, Walked, extract_frontmatter},
};
use topcoat_view_grammar::view::{Component, NamedArg, NamedArgValue, Node, Nodes, View};

use crate::{input::Registry, source::MacroKind};

/// Frontmatter as written in the file, with the syntax it used.
pub(crate) struct Frontmatter {
    pub(crate) source: String,
    pub(crate) format: FrontmatterFormat,
}

impl Frontmatter {
    /// The runtime function that deserializes this frontmatter into the
    /// caller's type.
    pub(crate) fn deserializer(&self) -> TokenStream {
        match self.format {
            FrontmatterFormat::Yaml => quote! { #topcoat_mdx::__private::parse_yaml },
            FrontmatterFormat::Toml => quote! { #topcoat_mdx::__private::parse_toml },
        }
    }
}

/// A parsed MDX file.
pub(crate) struct MdxDocument {
    content: String,
    root: mdast::Node,
    frontmatter: Option<Frontmatter>,
}

impl MdxDocument {
    /// Parses `content` with the MDX, GFM and frontmatter extensions on.
    ///
    /// # Errors
    ///
    /// Returns an error at `span` when the markdown parser rejects the file.
    pub(crate) fn parse(content: String, kind: MacroKind, span: Span) -> syn::Result<Self> {
        let root = markdown::to_mdast(&content, &get_parse_options()).map_err(|error| {
            syn::Error::new(span, format!("{} parse error: {error}", kind.name()))
        })?;
        let frontmatter =
            extract_frontmatter(&root).map(|(source, format)| Frontmatter { source, format });
        Ok(Self {
            content,
            root,
            frontmatter,
        })
    }

    /// The frontmatter block, when the file starts with one.
    pub(crate) const fn frontmatter(&self) -> Option<&Frontmatter> {
        self.frontmatter.as_ref()
    }

    /// The number of whitespace-separated words after the frontmatter.
    pub(crate) fn body_word_count(&self) -> usize {
        // The frontmatter node spans its delimiters too, so its end offset is
        // where the body starts.
        let body_start = match &self.root {
            mdast::Node::Root(root) if self.frontmatter.is_some() => root
                .children
                .first()
                .and_then(mdast::Node::position)
                .map_or(0, |position| position.end.offset),
            _ => 0,
        };
        self.content
            .get(body_start..)
            .map_or(0, |body| body.split_whitespace().count())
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

        let skipped = usize::from(self.frontmatter.is_some());
        let body = match &self.root {
            mdast::Node::Root(root) => root.children.get(skipped..).unwrap_or_default(),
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
    /// The expression passed to the component's `meta` prop. Absent when the
    /// component takes none.
    pub(crate) meta: Option<TokenStream>,
}

impl Wrapper<'_> {
    /// Wraps `body` in a call to the component.
    fn wrap(&self, body: Nodes) -> Nodes {
        // Spanned at the wrapper argument, so a component without a `meta`
        // prop reports the error where the author named it.
        let span = self.path.span();
        let named_args = self
            .meta
            .iter()
            .map(|meta| NamedArg {
                ident: Ident::new("meta", span),
                colon: Colon(span),
                value: NamedArgValue::Expr(lenient::Expr {
                    tokens: meta.clone(),
                    span,
                }),
            })
            .collect();
        Nodes::from(vec![Node::Component(Component {
            path: self.path.clone(),
            paren_token: Paren(span),
            named_args,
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

    use super::{MdxDocument, emit_view};
    use crate::{input::Registry, source::MacroKind};

    fn document(content: &str) -> MdxDocument {
        MdxDocument::parse(content.to_owned(), MacroKind::CompileMdx, Span::call_site())
            .expect("fixture parses")
    }

    #[test]
    fn word_count_excludes_frontmatter() {
        let doc = document("---\ntitle: A long title here\n---\n\none two three\n");
        assert_eq!(doc.body_word_count(), 3);
    }

    #[test]
    fn word_count_without_frontmatter_counts_everything() {
        assert_eq!(document("one two\n\nthree").body_word_count(), 3);
    }

    #[test]
    fn frontmatter_is_not_rendered() {
        let with =
            document("---\ntitle: T\n---\n\nbody").walk(&Registry::default(), Span::call_site());
        let without = document("body").walk(&Registry::default(), Span::call_site());
        assert_eq!(
            emit_view(with.expect("walks"), None).to_string(),
            emit_view(without.expect("walks"), None).to_string()
        );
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
