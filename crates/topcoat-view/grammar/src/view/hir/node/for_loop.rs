use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::Pat;
use topcoat_core_grammar::common::{
    lenient,
    paths::{topcoat_context, topcoat_core, topcoat_view},
};

use crate::view::hir::{
    Bindings, Scope,
    emit::{Body, Emit},
};

/// A `for` loop whose body is lowered into a nested scope.
pub(crate) struct ForLoop {
    pub pat: Pat,
    pub expr: lenient::Expr,
    pub key: Option<lenient::Expr>,
    pub ordinal: u32,
    pub body: Scope,
}

impl ForLoop {
    /// Derives this iteration's identity from the enclosing context.
    fn identity(&self) -> TokenStream {
        let ordinal = self.ordinal;
        let site = quote! {
            const {
                #topcoat_core::identity::SiteKey::new(
                    ::core::file!(),
                    ::core::line!(),
                    ::core::column!(),
                    #ordinal,
                )
            }
        };
        if let Some(key) = &self.key {
            quote! {
                #topcoat_context::identity_raw(cx).keyed_child(#site, &(#key))
            }
        } else {
            quote! {
                #topcoat_context::identity_raw(cx).ambiguous_child(
                    #site,
                    ::core::concat!(
                        "`for` loop at ",
                        ::core::file!(), ":", ::core::line!(), ":", ::core::column!(),
                    ),
                )
            }
        }
    }
}

impl Emit for ForLoop {
    fn emit(&self, body: &mut Body) {
        let ident = body.fresh_ident();
        let Self { pat, expr, .. } = self;
        let identity = self.identity();
        let context = quote! {
            #topcoat_context::with_identity(cx.clone(), #identity)
        };

        // A keyed iteration has an identity of its own, derived from the
        // bindings of the pattern. Unkeyed iterations share one ambiguous
        // identity, so their context is built once, ahead of the loop.
        let (shared, prelude) = if self.key.is_some() {
            (None, quote! { let cx = &#context; })
        } else {
            let shared = format_ident!("{ident}_cx");
            (
                Some(quote! { let #shared = #context; }),
                quote! { let cx = &#shared; },
            )
        };
        let iteration = self
            .body
            .emit_captured(&Bindings::of_pattern(pat), &prelude);

        if let Some(shared) = shared {
            body.evaluate(shared);
        }
        let view = quote! {
            {
                let mut __loop = #topcoat_view::internal::LoopView::new();
                for #pat in #expr {
                    // The box is allocated before the iteration's view is
                    // built, so the view is written into it directly.
                    // `Box::pin` builds the view first and then copies all
                    // of it.
                    __loop.push(::std::boxed::Box::into_pin(
                        ::std::boxed::Box::write(::std::boxed::Box::new_uninit(), #iteration),
                    ));
                }
                __loop
            }
        };
        body.child(Span::call_site(), &ident, &view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{Nodes, hir::ViewBuilder};

    fn add_component(builder: &mut ViewBuilder, name: &str, children: &Nodes) {
        let path = syn::parse_str(name).unwrap();
        builder.component(&path, Vec::new(), children, Span::call_site());
    }

    /// Renders `for x in xs` around the body `f` builds.
    fn rendered(key: Option<lenient::Expr>, f: impl FnOnce(&mut ViewBuilder)) -> String {
        let mut builder = ViewBuilder::new();
        builder.for_loop(&syn::parse_quote!(x), &syn::parse_quote!(xs), key, f);
        builder.finish().emit_view().to_string()
    }

    #[test]
    fn each_iteration_is_written_into_its_box_and_pushed() {
        let out = rendered(None, |body| body.str_unescaped("<br>"));
        assert!(out.contains("LoopView :: new ()"), "{out}");
        assert!(out.contains("for x in xs {"), "{out}");
        assert!(
            out.contains(
                "__loop . push (:: std :: boxed :: Box :: into_pin (:: std :: boxed :: Box :: \
                 write (:: std :: boxed :: Box :: new_uninit () ,"
            ),
            "{out}"
        );
        assert!(out.contains("Children :: new ([__expr0])"), "{out}");
    }

    #[test]
    fn an_iteration_owns_the_loop_bindings_and_borrows_everything_else() {
        let out = rendered(None, |body| body.str_unescaped("<br>"));
        assert!(out.contains("Capture ((x ,))"), "{out}");
        assert!(out.contains("let (x ,) = __captured . take ()"), "{out}");
        // Only the root view owns everything it captures.
        assert_eq!(out.matches("async move").count(), 1, "{out}");
    }

    #[test]
    fn a_keyed_loop_derives_an_identity_per_iteration() {
        let out = rendered(Some(syn::parse_quote!(x.id)), |body| {
            body.str_unescaped("<br>");
        });
        let iteration = out.find("for x in xs {").expect(&out);
        let identity = out.find(". keyed_child (").expect(&out);
        assert!(iteration < identity, "{out}");
        assert!(out.contains("& (x . id)"), "{out}");
        assert!(!out.contains(". ambiguous_child ("), "{out}");
    }

    #[test]
    fn an_unkeyed_loop_derives_one_ambiguous_identity_ahead_of_the_loop() {
        let out = rendered(None, |body| body.str_unescaped("<br>"));
        let identity = out.find(". ambiguous_child (").expect(&out);
        let iteration = out.find("for x in xs {").expect(&out);
        assert!(identity < iteration, "{out}");
        assert_eq!(out.matches(". ambiguous_child (").count(), 1, "{out}");
        assert!(out.contains("\"`for` loop at \""), "{out}");
        assert!(out.contains("let cx = & __expr0_cx ;"), "{out}");
    }

    #[test]
    fn components_in_a_loop_derive_below_the_iteration() {
        let out = rendered(None, |body| {
            add_component(body, "wrapper", &syn::parse_quote!(inner()));
        });
        // The loop introduces the ambiguity. Both components derive their
        // identities as they do anywhere else.
        assert_eq!(out.matches(". ambiguous_child (").count(), 1, "{out}");
        assert_eq!(
            out.matches("identity_raw (cx) . child (").count(),
            2,
            "{out}"
        );
    }
}
