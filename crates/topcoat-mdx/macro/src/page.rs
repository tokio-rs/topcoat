//! Code generation for one registered page route.

use std::path::Path;

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::LitStr;
use topcoat_core_grammar::common::paths::{
    topcoat_context, topcoat_inventory, topcoat_router, topcoat_view,
};

use crate::source::track_file;

/// A page route: a GET handler that renders compiled MDX.
///
/// Expands to a `const _` block holding a marker type that implements
/// [`Page`](topcoat_router::Page), so several pages can sit in one module
/// without their helper names meeting.
pub(crate) struct PageRegistration<'a> {
    /// The file the page was compiled from. The registration tracks it, so
    /// editing the file rebuilds the crate.
    pub(crate) source: &'a Path,
    /// The URL path the page answers on.
    pub(crate) route: LitStr,
    /// The compiled view expression. It reads the `cx` the render function
    /// binds.
    pub(crate) view: &'a TokenStream,
    /// Items the view's expressions need in scope.
    pub(crate) meta_items: Option<TokenStream>,
}

impl ToTokens for PageRegistration<'_> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let route = &self.route;
        let meta_items = &self.meta_items;
        let view = self.view;
        let track_source = track_file(self.source);
        // Only submit to the link-time inventory when discovery is enabled, so
        // the macros also compile without the `discover` feature.
        let submit = cfg!(feature = "discover")
            .then(|| quote! { #topcoat_inventory::submit! { &MdxPage as &'static dyn #topcoat_router::Page } });

        quote! {
            const _: () = {
                #track_source

                #meta_items

                static ID: ::std::sync::LazyLock<#topcoat_router::RouteId> =
                    ::std::sync::LazyLock::new(#topcoat_router::RouteId::new);

                struct MdxPage;

                impl #topcoat_router::Page for MdxPage {
                    fn id(&self) -> #topcoat_router::RouteId {
                        *ID
                    }

                    fn methods(&self) -> #topcoat_router::Methods<'_> {
                        const METHODS: #topcoat_router::Methods<'static> =
                            #topcoat_router::Methods::Only(&[#topcoat_router::Method::GET]);
                        METHODS
                    }

                    fn path(&self) -> &#topcoat_router::Path {
                        const PATH: &#topcoat_router::Path = #topcoat_router::Path::new(#route);
                        PATH
                    }

                    fn render<'a>(
                        &'a self,
                        cx: &'a #topcoat_context::Cx,
                        body: #topcoat_router::Body,
                    ) -> #topcoat_view::BoxView<'a> {
                        // A page has no use for the request body.
                        ::core::mem::drop(body);
                        // The box is allocated before the view is built, so the
                        // view is written into it directly.
                        ::std::boxed::Box::into_pin(::std::boxed::Box::write(
                            ::std::boxed::Box::new_uninit(),
                            #topcoat_view::HoistView::new(#view),
                        ))
                    }
                }

                #submit
            };
        }
        .to_tokens(tokens);
    }
}
