//! Proc-macro crate for `topcoat-mdx`.
//!
//! Provides the `compile_mdx!` macro that reads `.mdx` or `.md` files at compile time,
//! parses them with `markdown-rs`, walks the mdast into `view!` AST nodes,
//! and emits tokens. Also provides `mdx_page!` for registering `.mdx` or `.md` files
//! as page routes, and `mdx_pages!` for registering a directory of them.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod compile;
mod diagnostics;
mod expand;
mod input;
mod page;
mod pages;
mod source;

use proc_macro::TokenStream;
use syn::parse::Parse;

/// Parses a macro's input, expands it, and turns either failure into a
/// compile error spanned at the offending tokens.
fn run<I: Parse>(
    tokens: TokenStream,
    usage: &str,
    expand: impl FnOnce(I) -> syn::Result<proc_macro2::TokenStream>,
) -> TokenStream {
    syn::parse::<I>(tokens)
        .map_err(|error| syn::Error::new(error.span(), format!("{usage}: {error}")))
        .and_then(expand)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[doc = include_str!("../docs/compile_mdx.md")]
#[proc_macro]
pub fn compile_mdx(tokens: TokenStream) -> TokenStream {
    run(
        tokens,
        "compile_mdx! expects: [registry,] [overrides = { ... },] [wrapper = Path,] file_path",
        |input| expand::compile_mdx(&input),
    )
}

#[doc = include_str!("../docs/mdx_page.md")]
#[proc_macro]
pub fn mdx_page(tokens: TokenStream) -> TokenStream {
    run(
        tokens,
        "mdx_page! expects: route_path, file_path [, key = value]...",
        expand::mdx_page,
    )
}

#[doc = include_str!("../docs/mdx_pages.md")]
#[proc_macro]
pub fn mdx_pages(tokens: TokenStream) -> TokenStream {
    run(
        tokens,
        "mdx_pages! expects: directory_path [, key = value]...",
        |input| expand::mdx_pages(&input),
    )
}
