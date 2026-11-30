use proc_macro2::{Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::Path;
use topcoat_core_grammar::common::paths::{topcoat_context, topcoat_core, topcoat_view};

use crate::view::{
    NamedArg,
    hir::{
        Scope,
        emit::{Body, Emit},
    },
};

/// A component invocation, emitted through the props builder.
pub(crate) struct Component {
    pub path: Path,
    pub named_args: Vec<NamedArg>,
    /// Numbers this invocation site within the expansion. Every site key in
    /// one expansion resolves to the `view!` invocation's location, so the
    /// ordinal is what tells the sites apart.
    pub ordinal: u32,
    pub children: Option<Scope>,
    /// The span of the invocation's opening parenthesis, which every
    /// generated token carries apart from the path.
    ///
    /// Editors resolve each generated token mapped onto a source token, and
    /// also each one whose span contains it. A single-character span keeps
    /// errors such as a missing prop next to the component name while
    /// leaving go-to-definition on the name, and on anything inside the
    /// parentheses, with only that token's own definition.
    pub span: Span,
}

impl Component {
    /// Returns the site key expression naming this invocation site.
    ///
    /// `file!`, `line!`, and `column!` carry call-site spans, so they
    /// resolve to the `view!` invocation's location; the ordinal tells the
    /// sites within one expansion apart.
    fn site(&self) -> TokenStream {
        let ordinal = self.ordinal;
        quote! {
            const {
                #topcoat_core::identity::SiteKey::new(
                    ::core::file!(),
                    ::core::line!(),
                    ::core::column!(),
                    #ordinal,
                )
            }
        }
    }
}

impl Emit for Component {
    fn emit(&self, body: &mut Body) {
        let ident = body.fresh_ident();
        let span = self.span;

        let site = self.site();
        let path = &self.path;
        let setters = self.named_args.iter().map(|arg| {
            let ident = &arg.ident;
            let value = &arg.value;
            quote! { .#ident(#value) }
        });
        // The content between the tags is a view of its own, passed to the
        // component in a box. The box is allocated before the view is built,
        // so the view is written into it directly. `Box::pin` builds the
        // view first and then copies all of it.
        let child = self.children.as_ref().map(|scope| {
            let content = scope.emit_borrowed();
            quote! {
                .child(#topcoat_view::Child::from(
                    ::std::boxed::Box::into_pin(
                        ::std::boxed::Box::write(::std::boxed::Box::new_uninit(), #content),
                    ) as #topcoat_view::BoxView<'_>,
                ))
            }
        });

        // The arguments are evaluated with the expressions around them. The
        // component itself runs in a body of its own, which owns the
        // context and the props the rendered view borrows.
        let view = quote_spanned! {span=>
            {
                use #topcoat_view::Component;
                let __props = #path::props_builder()#(#setters)*;
                let cx = #topcoat_context::with_identity(
                    cx.clone(), #topcoat_context::identity_raw(cx).child(#site),
                );
                let __captured = #topcoat_view::internal::Capture((cx, __props));
                #topcoat_view::HoistView::new(
                    #topcoat_view::internal::BlockView::new(async {
                        let (cx, __props) = __captured.take();
                        let cx = &cx;
                        let __props = __props #child.build();
                        // The rendered view goes straight into its pinned
                        // place and is driven there, so it is not copied
                        // again.
                        let __view = ::core::pin::pin!(
                            Component::render(#path::default(), cx, __props).await?
                        );
                        #topcoat_view::internal::BlockView::drive(__view).await
                    }),
                )
            }
        };
        body.child(span, &ident, &view);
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

    fn rendered(builder: ViewBuilder) -> String {
        builder.finish().emit_view().to_string()
    }

    #[test]
    fn a_component_is_a_child_that_drives_its_rendered_view() {
        let mut builder = ViewBuilder::new();
        add_component(&mut builder, "solo", &syn::parse_quote!());
        let out = rendered(builder);
        assert!(
            out.contains(
                "HoistView :: new (:: topcoat_view :: internal :: BlockView :: new (async {"
            ),
            "{out}"
        );
        assert!(
            out.contains("Component :: render (solo :: default ()"),
            "{out}"
        );
        assert!(out.contains("BlockView :: drive (__view) . await"), "{out}");
        assert!(out.contains("Children :: new ([__expr0])"), "{out}");
        assert!(!out.contains("Child :: from"), "{out}");
    }

    #[test]
    fn content_between_the_tags_is_written_into_its_box_and_passed_as_a_child() {
        let mut builder = ViewBuilder::new();
        add_component(&mut builder, "wrapper", &syn::parse_quote!(inner()));
        let out = rendered(builder);
        assert!(
            out.contains(
                ". child (:: topcoat_view :: Child :: from (:: std :: boxed :: Box :: into_pin \
                 (:: std :: boxed :: Box :: write (:: std :: boxed :: Box :: new_uninit () ,"
            ),
            "{out}"
        );
    }

    #[test]
    fn sibling_components_are_children_in_source_order() {
        let mut builder = ViewBuilder::new();
        add_component(&mut builder, "first", &syn::parse_quote!());
        add_component(&mut builder, "second", &syn::parse_quote!());
        let out = rendered(builder);
        assert!(
            out.contains("Children :: new ([__expr0 , __expr1])"),
            "{out}"
        );
        let first = out.find("first :: props_builder").expect(&out);
        let second = out.find("second :: props_builder").expect(&out);
        assert!(first < second, "{out}");
    }

    #[test]
    fn a_component_derives_its_identity_at_the_invocation_site() {
        let mut builder = ViewBuilder::new();
        add_component(&mut builder, "solo", &syn::parse_quote!());
        let out = rendered(builder);
        assert!(out.contains("identity_raw (cx) . child ("), "{out}");
        assert!(out.contains("SiteKey :: new"), "{out}");
        assert!(out.contains("file ! ()"), "{out}");
    }
}
