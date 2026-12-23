mod captures;

pub use captures::*;
use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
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
/// expression is also encoded into the binary as text, together with the
/// variables it captures and their types.
impl ToTokens for ExprInput {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let expr = &self.tokens;
        let source = expr.to_string();
        // Code that does not parse still expands, so that editors can complete
        // it.
        let (captures, error) = match self.expr() {
            Ok(expr) => (Captures::collect(&expr), None),
            Err(error) => (Vec::new(), Some(error.to_compile_error())),
        };
        let names = captures.iter().map(ToString::to_string);
        let types: Vec<_> = (0..captures.len())
            .map(|index| format_ident!("__T{index}"))
            .collect();
        let generics = types
            .iter()
            .map(|ty| quote! { #ty: #topcoat_runtime::ClientValue });
        let params: Vec<_> = (0..captures.len())
            .map(|index| format_ident!("__v{index}"))
            .collect();
        let args = if params.is_empty() {
            quote! { ::std::string::String::new() }
        } else {
            let encode = params.iter().enumerate().map(|(index, param)| {
                let comma = (index > 0).then(|| quote! { __args.push(','); });
                quote! { #comma #topcoat_runtime::ClientValue::encode(#param, &mut __args); }
            });
            quote! {{
                let mut __args = ::std::string::String::new();
                #(#encode)*
                __args
            }}
        };
        // Only the compiler knows the types, so it infers them from a call.
        // The captures are read before the expression, which may move them.
        quote! {
            #topcoat_runtime::Expr::new(
                {
                    #error
                    fn __encoded<#(#generics),*>(
                        #(#params: &#types),*
                    ) -> (&'static #topcoat_runtime::EncodedExpr, ::std::string::String) {
                        const SOURCE: &str = #source;
                        const NAMES: &[&str] = &[#(#names),*];
                        const LEN: usize = #topcoat_runtime::RawExpr::encoded_len(SOURCE, NAMES);
                        let __encoded = const {
                            &#topcoat_runtime::EncodedExpr {
                                bytes: &#topcoat_runtime::RawExpr::encode::<LEN>(
                                    #topcoat_runtime::ExprId::new(
                                        ::core::module_path!(),
                                        ::core::line!(),
                                        ::core::column!(),
                                        SOURCE,
                                        &[#(#types::TYPE),*],
                                    ),
                                    SOURCE,
                                    NAMES,
                                    &[#(#types::TYPE),*],
                                ),
                                types: &[#(#types::encoded),*],
                            }
                        };
                        (__encoded, #args)
                    }
                    __encoded(#(&#captures),*)
                },
                #expr
            )
        }
        .to_tokens(tokens);
    }
}

#[cfg(feature = "pretty")]
impl topcoat_core_grammar::common::pretty::PrettyPrint for ExprInput {
    fn pretty_print(&self, printer: &mut topcoat_core_grammar::common::pretty::Printer<'_>) {
        topcoat_core_grammar::common::lenient::Expr {
            span: syn::spanned::Spanned::span(&self.tokens),
            tokens: self.tokens.clone(),
        }
        .pretty_print(printer);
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
    fn captures_are_borrowed_before_the_expression() {
        let input: ExprInput = syn::parse_str("items.len() + step").unwrap();
        let (block, _) = expansion(&input);
        let Some(syn::Stmt::Expr(syn::Expr::Call(call), None)) = block.stmts.last() else {
            panic!("expected a call that receives the captures");
        };
        let args: Vec<_> = call
            .args
            .iter()
            .map(|arg| arg.to_token_stream().to_string())
            .collect();
        assert_eq!(args, ["& items", "& step"]);
    }

    #[test]
    fn code_that_does_not_parse_is_reported() {
        let expanded = |source: &str| {
            let input: ExprInput = syn::parse_str(source).unwrap();
            input.to_token_stream().to_string()
        };
        assert!(!expanded("count + 1").contains("compile_error"));
        assert!(expanded("count.").contains("compile_error"));
    }

    #[test]
    fn expr_is_parsed_from_the_tokens() {
        let input: ExprInput = syn::parse_str("async |e| save(title.get()).await").unwrap();
        assert!(matches!(input.expr(), Ok(syn::Expr::Closure(_))));

        let input: ExprInput = syn::parse_str("|e| count.").unwrap();
        assert!(input.expr().is_err());
    }
}
