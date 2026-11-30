use proc_macro2::TokenStream;
use quote::quote;
use topcoat_core_grammar::common::paths::{topcoat_context, topcoat_view};

use super::{
    Bindings, Node,
    emit::{Body, Emit},
};

/// The lowered form of a `view!` invocation: the HIR between the view AST and
/// the emitted `TokenStream`. Built by [`ViewBuilder`](super::ViewBuilder).
pub(crate) struct Scope {
    nodes: Vec<Node>,
}

impl Scope {
    pub(super) fn new(nodes: Vec<Node>) -> Self {
        Self { nodes }
    }

    /// Emits the view of a whole `view!` invocation.
    ///
    /// Its body owns everything it captures, so the view can leave the
    /// function it was built in.
    pub fn emit_view(&self) -> TokenStream {
        let body = self.emit_body();
        quote! {
            #topcoat_view::internal::BlockView::new(async move {
                let cx: &#topcoat_context::Cx = &cx;
                #body
            })
        }
    }

    /// Emits the view of a scope nested in another body.
    ///
    /// Its body borrows everything it captures from the body around it.
    pub(crate) fn emit_borrowed(&self) -> TokenStream {
        self.emit_captured(&Bindings::empty(), &TokenStream::new())
    }

    /// Emits the view of a scope nested in a branch or iteration of another
    /// body.
    ///
    /// Its body owns `bindings`, the variables bound by the pattern of the
    /// branch or iteration, and borrows everything else it captures. The
    /// statements in `prelude` run first, with the bindings in scope.
    pub(crate) fn emit_captured(&self, bindings: &Bindings, prelude: &TokenStream) -> TokenStream {
        if self.nodes.is_empty() {
            return quote! { () };
        }

        let body = self.emit_body();
        bindings.emit_capture(&quote! {
            #prelude
            #body
        })
    }

    /// Emits the statements of the scope's body.
    fn emit_body(&self) -> TokenStream {
        let mut body = Body::new();
        for node in &self.nodes {
            node.emit(&mut body);
        }
        body.finish()
    }
}

#[cfg(test)]
mod tests {
    use quote::quote;

    use super::*;
    use crate::view::hir::ViewBuilder;

    /// Returns a scope with some content.
    fn scope() -> Scope {
        let mut builder = ViewBuilder::new();
        builder.str_unescaped("<hr>");
        builder.finish()
    }

    #[test]
    fn a_root_view_owns_its_captures_and_borrows_the_context() {
        let out = scope().emit_view().to_string();
        assert!(
            out.starts_with(":: topcoat_view :: internal :: BlockView :: new (async move {"),
            "{out}"
        );
        assert!(out.contains("Cx = & cx ;"), "{out}");
    }

    #[test]
    fn an_empty_root_view_is_still_a_block() {
        let out = ViewBuilder::new().finish().emit_view().to_string();
        assert!(out.contains("BlockView :: new (async move"), "{out}");
    }

    #[test]
    fn a_nested_view_borrows_its_captures() {
        let out = scope().emit_borrowed().to_string();
        assert!(out.contains("BlockView :: new (async {"), "{out}");
        assert!(!out.contains("move"), "{out}");
        assert!(!out.contains("Capture"), "{out}");
    }

    #[test]
    fn a_nested_view_owns_the_bindings_of_its_pattern() {
        let bindings = Bindings::of_pattern(&syn::parse_quote!(Some(status)));
        let out = scope()
            .emit_captured(&bindings, &quote! { let cx = &inner; })
            .to_string();
        assert!(out.contains("Capture ((status ,))"), "{out}");
        // The body takes the bindings back before anything else runs.
        let rebind = out
            .find("let (status ,) = __captured . take ()")
            .expect(&out);
        let prelude = out.find("let cx = & inner ;").expect(&out);
        let ready = out.find("__children . ready ()").expect(&out);
        assert!(rebind < prelude && prelude < ready, "{out}");
        assert!(!out.contains("async move"), "{out}");
    }

    #[test]
    fn an_empty_nested_scope_is_the_empty_view() {
        let scope = ViewBuilder::new().finish();
        assert_eq!(scope.emit_borrowed().to_string(), "()");

        let bindings = Bindings::of_pattern(&syn::parse_quote!(x));
        let out = scope.emit_captured(&bindings, &quote! { let cx = &inner; });
        assert_eq!(out.to_string(), "()");
    }
}
