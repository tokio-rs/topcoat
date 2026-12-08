use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use topcoat_core_grammar::common::paths::topcoat_runtime;

/// The expression passed to `expr!`, kept exactly as it was written.
///
/// The expansion evaluates these tokens unchanged, so the compiler and
/// editors work on the user's own code. Use [`expr`](Self::expr) to inspect
/// it.
pub struct ExprInput {
    pub tokens: TokenStream,
}

impl ExprInput {
    /// Parses the tokens as an expression.
    ///
    /// # Errors
    ///
    /// Returns an error if the tokens are not a valid expression.
    pub fn expr(&self) -> syn::Result<syn::Expr> {
        syn::parse2(self.tokens.clone())
    }
}

impl Parse for ExprInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            tokens: input.parse()?,
        })
    }
}

/// Expands to an `Expr` that holds the value of the expression.
impl ToTokens for ExprInput {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let expr = &self.tokens;
        quote! { #topcoat_runtime::Expr::new(#expr) }.to_tokens(tokens);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expansion_holds_the_expression_as_written() {
        // The last one is not valid Rust. An expression that is still being
        // typed must reach the compiler and the editor unchanged as well.
        for source in [
            "count.get() + 1",
            "|e| count.set(count.get() + 1)",
            "|e| count.",
        ] {
            let input: ExprInput = syn::parse_str(source).unwrap();
            let written: TokenStream = source.parse().unwrap();
            assert_eq!(
                input.to_token_stream().to_string(),
                quote! { #topcoat_runtime::Expr::new(#written) }.to_string(),
                "{source}",
            );
        }
    }

    #[test]
    fn expr_is_parsed_from_the_tokens() {
        let input: ExprInput = syn::parse_str("async |e| save(title.get()).await").unwrap();
        assert!(matches!(input.expr(), Ok(syn::Expr::Closure(_))));

        let input: ExprInput = syn::parse_str("|e| count.").unwrap();
        assert!(input.expr().is_err());
    }
}
