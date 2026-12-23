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

/// Expands to an `Expr` that holds the value of the expression. The
/// expression is also encoded into the binary as text.
impl ToTokens for ExprInput {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let expr = &self.tokens;
        let source = expr.to_string();
        // The encoded bytes get a block of their own, so the names in it
        // cannot be seen by the expression.
        quote! {
            #topcoat_runtime::Expr::new(
                {
                    const SOURCE: &str = #source;
                    const LEN: usize = #topcoat_runtime::RawClient::encoded_len(
                        ::core::module_path!(),
                        SOURCE,
                    );
                    static ENCODED: [u8; LEN] = #topcoat_runtime::RawClient::encode(
                        #topcoat_runtime::ClientKind::Expr,
                        ::core::module_path!(),
                        SOURCE,
                    );
                    &ENCODED
                },
                #expr
            )
        }
        .to_tokens(tokens);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Splits an expansion into the block that encodes the expression and
    /// the tokens passed as its value.
    fn expansion(input: &ExprInput) -> (syn::Block, TokenStream) {
        let parse = |stream: ParseStream| {
            stream.parse::<syn::Path>()?;
            let arguments;
            syn::parenthesized!(arguments in stream);
            let block = arguments.parse()?;
            arguments.parse::<syn::Token![,]>()?;
            Ok((block, arguments.parse()?))
        };
        syn::parse::Parser::parse2(parse, input.to_token_stream()).unwrap()
    }

    #[test]
    fn expansion_evaluates_the_expression_as_written() {
        // The last one is not valid Rust. An expression that is still being
        // typed must reach the compiler and the editor unchanged as well.
        for source in [
            "count.get() + 1",
            "|e| count.set(count.get() + 1)",
            "|e| count.",
        ] {
            let input: ExprInput = syn::parse_str(source).unwrap();
            let written: TokenStream = source.parse().unwrap();
            let (_, value) = expansion(&input);
            assert_eq!(value.to_string(), written.to_string(), "{source}");
        }
    }

    #[test]
    fn expansion_encodes_the_expression_as_text() {
        let input: ExprInput = syn::parse_str("count.get() + 1").unwrap();
        let (block, _) = expansion(&input);

        // The text must read back as the same expression.
        let text = block
            .stmts
            .iter()
            .find_map(|stmt| match stmt {
                syn::Stmt::Item(syn::Item::Const(item)) => match &*item.expr {
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(text),
                        ..
                    }) => Some(text.value()),
                    _ => None,
                },
                _ => None,
            })
            .expect("the expansion has no source text");
        assert_eq!(
            text.parse::<TokenStream>().unwrap().to_string(),
            input.tokens.to_string(),
        );

        // The bytes are a static, so they exist once in the binary.
        assert!(
            block
                .stmts
                .iter()
                .any(|stmt| matches!(stmt, syn::Stmt::Item(syn::Item::Static(_)))),
        );
    }

    #[test]
    fn expr_is_parsed_from_the_tokens() {
        let input: ExprInput = syn::parse_str("async |e| save(title.get()).await").unwrap();
        assert!(matches!(input.expr(), Ok(syn::Expr::Closure(_))));

        let input: ExprInput = syn::parse_str("|e| count.").unwrap();
        assert!(input.expr().is_err());
    }
}
