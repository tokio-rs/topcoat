//! The expansion of each macro, from parsed input to generated tokens.

use proc_macro2::TokenStream;
use quote::quote;

use crate::{
    compile::{MdxDocument, Wrapper, emit_view},
    input::CompileMdxInput,
    source::{MacroKind, ManifestDir, read_to_string, track_file},
};

/// Expands `compile_mdx!` into a view expression.
pub(crate) fn compile_mdx(input: &CompileMdxInput) -> syn::Result<TokenStream> {
    let kind = MacroKind::CompileMdx;
    let span = input.path.span();
    let path = ManifestDir::current(kind, span)?.resolve_file(&input.path.value(), kind, span)?;
    let document = MdxDocument::parse(&read_to_string(&path, kind, span)?, kind, span)?;
    let body = document.walk(&input.registry, span)?;
    let wrapper = input.wrapper.as_ref().map(|path| Wrapper { path });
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

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;
    use quote::quote;

    use super::compile_mdx;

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
}
