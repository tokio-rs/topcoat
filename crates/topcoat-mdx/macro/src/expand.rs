//! The expansion of each macro, from parsed input to generated tokens.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{LitStr, Path as SynPath, spanned::Spanned};
use topcoat_core_grammar::common::{QuoteOption, paths::topcoat_mdx};

use crate::{
    compile::{MdxDocument, Wrapper, emit_view},
    diagnostics::Diagnostics,
    input::{CompileMdxInput, MdxPageInput, MdxPagesInput},
    page::PageRegistration,
    pages::{
        IndexEntry, IndexFields, IndexNames, MetaStatic, Page, check_route_collisions,
        discover_pages,
    },
    source::{MacroKind, ManifestDir, read_to_string, track_file},
};

/// Rejects `frontmatter = Type` when the runtime support it expands into is
/// not compiled in.
///
/// Deserializing frontmatter into a caller's type happens at runtime, unlike
/// the rest of MDX compilation, so it lives behind a feature the caller opts
/// into. Without this check the generated code fails on a missing module,
/// which says nothing about the feature.
fn check_frontmatter_feature(frontmatter: Option<&SynPath>) -> syn::Result<()> {
    match frontmatter {
        Some(path) if !cfg!(feature = "frontmatter") => Err(syn::Error::new(
            path.span(),
            "`frontmatter = Type` needs the `mdx-frontmatter` feature of `topcoat` \
             (or the `frontmatter` feature of `topcoat-mdx`); reading `frontmatter_raw` \
             from the index works without it",
        )),
        _ => Ok(()),
    }
}

/// Expands `compile_mdx!` into a view expression.
///
/// Frontmatter is parsed to keep it out of the rendered body, but an
/// expression macro has nowhere to hand it back. Read frontmatter through
/// `mdx_pages!` and `MdxIndexEntry` instead.
pub(crate) fn compile_mdx(input: &CompileMdxInput) -> syn::Result<TokenStream> {
    let kind = MacroKind::CompileMdx;
    let span = input.path.span();
    let path = ManifestDir::current(kind, span)?.resolve_file(&input.path.value(), kind, span)?;
    let document = MdxDocument::parse(read_to_string(&path, kind, span)?, kind, span)?;
    let body = document.walk(&input.registry, span)?;
    let wrapper = input
        .wrapper
        .as_ref()
        .map(|path| Wrapper { path, meta: None });
    let rendered = emit_view(body, wrapper.as_ref());
    // A block keeps the expansion a single expression, wherever it is used.
    let track_source = track_file(&path);
    Ok(quote! {
        {
            #track_source
            #rendered
        }
    })
}

/// Expands `mdx_page!` into a single page registration.
pub(crate) fn mdx_page(input: MdxPageInput) -> syn::Result<TokenStream> {
    check_frontmatter_feature(input.frontmatter.as_ref())?;

    let kind = MacroKind::MdxPage;
    let span = input.file.span();
    let file = input.file.value();
    let path = ManifestDir::current(kind, span)?.resolve_file(&file, kind, span)?;
    let document = MdxDocument::parse(read_to_string(&path, kind, span)?, kind, span)?;
    let body = document.walk(&input.registry, span)?;

    // With `frontmatter = Type`, the page's frontmatter is deserialized once
    // on first use and handed to the wrapper. The prop is passed whenever a
    // frontmatter type was named, so a wrapper written for one page works for
    // a page without frontmatter too.
    let (meta_items, meta) = match (&input.frontmatter, document.frontmatter()) {
        (Some(ty), Some(frontmatter)) => {
            let source = &frontmatter.source;
            let deserialize = frontmatter.deserializer();
            (
                Some(quote! {
                    static META: ::std::sync::LazyLock<#ty> =
                        ::std::sync::LazyLock::new(|| #deserialize(#source, #file));
                }),
                Some(quote! { ::core::option::Option::Some(&*META) }),
            )
        }
        (Some(_), None) => (None, Some(quote! { ::core::option::Option::None })),
        (None, _) => (None, None),
    };

    let wrapper = input.wrapper.as_ref().map(|path| Wrapper { path, meta });
    let view = emit_view(body, wrapper.as_ref());

    Ok(PageRegistration {
        source: &path,
        route: input.route,
        view: &view,
        meta_items,
    }
    .into_token_stream())
}

/// Expands `mdx_pages!` into a route per discovered page plus a content index.
pub(crate) fn mdx_pages(input: &MdxPagesInput) -> syn::Result<TokenStream> {
    check_frontmatter_feature(input.frontmatter.as_ref())?;

    let kind = MacroKind::MdxPages;
    let span = input.directory.span();
    let directory = input.directory.value();
    let prefix = input.prefix.as_ref().map(LitStr::value);
    let manifest = ManifestDir::current(kind, span)?;
    let scan_dir = manifest.resolve_dir(&directory, kind, span)?;

    // Every page is read and parsed up front, so a file that fails to load
    // is reported alongside the others rather than hiding them.
    let mut diagnostics = Diagnostics::default();
    let pages: Vec<Page> = discover_pages(&scan_dir, &manifest, span)?
        .into_iter()
        .filter_map(|path| diagnostics.ok(Page::load(path, &scan_dir, prefix.as_deref(), span)))
        .collect();
    diagnostics.finish()?;

    // Two files can derive one route, through an index file next to a
    // same-named sibling or through kebab-casing. Reject that before
    // registering anything, so the outcome does not depend on walk order.
    check_route_collisions(
        pages.iter().map(|page| (&page.route, page.path.as_path())),
        span,
    )?;

    let mut diagnostics = Diagnostics::default();
    let mut routes = TokenStream::new();
    let mut entries = Vec::with_capacity(pages.len());
    let mut meta_statics = Vec::new();

    for (position, page) in pages.iter().enumerate() {
        // The statics name the parsed frontmatter, which both the index entry
        // and the wrapper of the registered route are handed.
        let meta_static = input
            .frontmatter
            .as_ref()
            .and_then(|ty| MetaStatic::new(position, ty, page));
        let meta_reader = meta_static.as_ref().map(MetaStatic::reader);

        // A wrapper's prop shape follows the macro argument, not the
        // individual page: with `frontmatter = Type` every page passes a
        // `meta` prop, and a page without frontmatter passes `None`. One
        // wrapper then serves a directory whose pages do not all carry
        // frontmatter.
        let meta = input.frontmatter.as_ref().map(|_| {
            QuoteOption::new(meta_reader.as_ref().map(|reader| quote! { #reader() }))
                .into_token_stream()
        });

        let fields = page.document.frontmatter().map_or_else(
            || Some(IndexFields::default()),
            |frontmatter| diagnostics.ok(IndexFields::parse(frontmatter, &page.path, span)),
        );
        let body = diagnostics.ok(page.document.walk(&input.registry, span));
        let (Some(fields), Some(body)) = (fields, body) else {
            continue;
        };
        let wrapper = input.wrapper.as_ref().map(|path| Wrapper { path, meta });
        let view = emit_view(body, wrapper.as_ref());

        PageRegistration {
            source: &page.path,
            route: LitStr::new(&page.route.to_string(), span),
            view: &view,
            meta_items: None,
        }
        .to_tokens(&mut routes);
        entries.push(IndexEntry {
            page,
            fields,
            meta_reader,
        });
        meta_statics.extend(meta_static);
    }
    diagnostics.finish()?;

    // Without `frontmatter = Type` the entries carry no parsed metadata, and
    // the index is `MdxIndexEntry<()>` through the type parameter's default.
    let entry_type = input.frontmatter.as_ref().map_or_else(
        || quote! { #topcoat_mdx::MdxIndexEntry },
        |ty| quote! { #topcoat_mdx::MdxIndexEntry<#ty> },
    );
    let IndexNames { constant, accessor } = IndexNames::for_directory(&directory, span);

    Ok(quote! {
        #routes

        #(#meta_statics)*

        #[allow(clippy::approx_constant)]
        const #constant: &'static [#entry_type] = &[#(#entries),*];

        #[allow(clippy::approx_constant)]
        fn #accessor() -> &'static [#entry_type] {
            #constant
        }
    })
}

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;
    use quote::quote;

    use super::{compile_mdx, mdx_page, mdx_pages};

    /// The files the expansion embeds with `include_bytes!`.
    fn tracked_files(tokens: &TokenStream) -> Vec<String> {
        tokens
            .to_string()
            .split(":: core :: include_bytes ! (")
            .skip(1)
            .filter_map(|call| call.split(')').next())
            .map(|literal| literal.trim().trim_matches('"').replace("\\\\", "/"))
            .collect()
    }

    #[test]
    fn compile_mdx_tracks_its_file_inside_one_expression() {
        let input = syn::parse2(quote! { "tests/fixtures/tracer.mdx" }).expect("valid input");
        let tokens = compile_mdx(&input).expect("fixture compiles");
        let tracked = tracked_files(&tokens);
        assert_eq!(tracked.len(), 1, "{tokens}");
        assert!(
            tracked[0].ends_with("tests/fixtures/tracer.mdx"),
            "{tokens}"
        );
        assert!(
            syn::parse2::<syn::Expr>(tokens.clone()).is_ok(),
            "expansion is an expression: {tokens}"
        );
    }

    #[test]
    fn mdx_page_tracks_its_file() {
        let input =
            syn::parse2(quote! { "/trace", "tests/fixtures/tracer.mdx" }).expect("valid input");
        let tokens = mdx_page(input).expect("fixture compiles");
        let tracked = tracked_files(&tokens);
        assert_eq!(tracked.len(), 1, "{tokens}");
        assert!(
            tracked[0].ends_with("tests/fixtures/tracer.mdx"),
            "{tokens}"
        );
    }

    #[test]
    fn mdx_pages_tracks_every_page() {
        let input = syn::parse2(quote! { "tests/fixtures/tagged-pages" }).expect("valid input");
        let tokens = mdx_pages(&input).expect("fixtures compile");
        let tracked = tracked_files(&tokens);
        let names: Vec<_> = tracked
            .iter()
            .filter_map(|path| path.rsplit('/').next())
            .collect();
        assert_eq!(names, ["multi-tag.mdx", "single-tag.mdx"], "{tokens}");
    }
}
