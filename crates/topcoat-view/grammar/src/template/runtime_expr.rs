use proc_macro2::{Delimiter, TokenStream};
use quote::{ToTokens, quote};
use syn::{
    Token, bracketed, parenthesized,
    parse::{Parse, ParseStream},
};
use topcoat_core_grammar::common::{ParseOption, lenient, paths::topcoat_runtime_macro};

use crate::view::hir::{ExprKind, LowerView, ViewBuilder};

mod kw {
    syn::custom_keyword!(client);
}

/// A `#[client] ...` runtime expression, lowered through
/// `runtime::client_expr!`.
///
/// The expression ends at the first token that cannot continue it.
#[derive(Debug, Clone)]
pub struct RuntimeExpr {
    pub pound: Token![#],
    pub bracket: syn::token::Bracket,
    pub client: kw::client,
    pub expr: TokenStream,
}

impl PartialEq for RuntimeExpr {
    fn eq(&self, other: &Self) -> bool {
        syn::Expr::Verbatim(self.expr.clone()) == syn::Expr::Verbatim(other.expr.clone())
    }
}

impl Parse for RuntimeExpr {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let attribute;
        Ok(Self {
            pound: input.parse()?,
            bracket: bracketed!(attribute in input),
            client: attribute.parse()?,
            expr: input.parse::<lenient::Expr>()?.tokens,
        })
    }
}

impl ParseOption for RuntimeExpr {
    fn peek(input: ParseStream) -> bool {
        input.peek(Token![#]) && input.peek2(syn::token::Bracket)
    }
}

impl ToTokens for RuntimeExpr {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let expr = &self.expr;
        quote! {
            #topcoat_runtime_macro::client_expr! { #expr }
        }
        .to_tokens(tokens);
    }
}

#[cfg(feature = "pretty")]
impl topcoat_core_grammar::common::pretty::PrettyPrint for RuntimeExpr {
    fn pretty_print(&self, printer: &mut topcoat_core_grammar::common::pretty::Printer<'_>) {
        "#[client]".pretty_print(printer);
        if !self.expr.is_empty() {
            " ".pretty_print(printer);
        }
        syn::parse2::<syn::Expr>(self.expr.clone())
            .unwrap_or_else(|_| syn::Expr::Verbatim(self.expr.clone()))
            .pretty_print(printer);
    }
}

/// A [`RuntimeExpr`] in parentheses, such as `(#[client] count.get())`.
///
/// The parentheses mark where the expression ends, so every token after the
/// marker is kept as written.
#[derive(Debug, Clone)]
pub struct RuntimeExprParen {
    pub paren: syn::token::Paren,
    pub expr: RuntimeExpr,
}

impl PartialEq for RuntimeExprParen {
    fn eq(&self, other: &Self) -> bool {
        self.expr == other.expr
    }
}

impl LowerView for RuntimeExprParen {
    fn lower(&self, builder: &mut ViewBuilder) {
        builder.expr(ExprKind::Node, self.to_token_stream());
    }
}

impl Parse for RuntimeExprParen {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let content;
        let attribute;
        Ok(Self {
            paren: parenthesized!(content in input),
            expr: RuntimeExpr {
                pound: content.parse()?,
                bracket: bracketed!(attribute in content),
                client: attribute.parse()?,
                expr: content.parse()?,
            },
        })
    }
}

impl ParseOption for RuntimeExprParen {
    fn peek(input: ParseStream) -> bool {
        input
            .cursor()
            .group(Delimiter::Parenthesis)
            .and_then(|(content, _, _)| content.punct())
            .is_some_and(|(punct, rest)| {
                punct.as_char() == '#' && rest.group(Delimiter::Bracket).is_some()
            })
    }
}

/// Expands to the expression in its parentheses.
impl ToTokens for RuntimeExprParen {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.expr.to_tokens(tokens);
    }
}

#[cfg(feature = "pretty")]
impl topcoat_core_grammar::common::pretty::PrettyPrint for RuntimeExprParen {
    fn pretty_print(&self, printer: &mut topcoat_core_grammar::common::pretty::Printer<'_>) {
        "(".pretty_print(printer);
        self.expr.pretty_print(printer);
        ")".pretty_print(printer);
    }
}

#[cfg(test)]
mod tests {
    use quote::{ToTokens, quote};

    use super::*;

    #[test]
    fn tokens_wrap_expression() {
        let expr = syn::parse_str::<RuntimeExprParen>("(#[client] value + 1)").unwrap();
        assert_eq!(
            expr.to_token_stream().to_string(),
            quote! { #topcoat_runtime_macro::client_expr! { value + 1 } }.to_string(),
        );
    }

    #[test]
    fn forwards_unparsed_tokens() {
        for input in [quote! { |e: Event| e. }, quote! {}, quote! { value, }] {
            let expr = syn::parse2::<RuntimeExprParen>(quote! { (#[client] #input) }).unwrap();
            assert_eq!(
                expr.to_token_stream().to_string(),
                quote! { #topcoat_runtime_macro::client_expr! { #input } }.to_string(),
            );
        }
    }

    #[test]
    fn without_parentheses_ends_where_a_plain_expression_does() {
        let parse = |input: ParseStream| {
            let expr: RuntimeExpr = input.parse()?;
            Ok((expr, input.parse::<TokenStream>()?))
        };
        let (expr, rest) =
            syn::parse::Parser::parse_str(parse, "#[client] count.get() + 1, size: 2").unwrap();
        assert_eq!(
            expr.to_token_stream().to_string(),
            quote! { #topcoat_runtime_macro::client_expr! { count.get() + 1 } }.to_string(),
        );
        assert_eq!(rest.to_string(), quote! { , size: 2 }.to_string());
    }

    #[test]
    fn peeks_only_parentheses_that_start_with_the_marker() {
        let peek = |source: &str| {
            syn::parse::Parser::parse_str(
                |input: ParseStream| {
                    let peeked = RuntimeExprParen::peek(input);
                    input.parse::<TokenStream>()?;
                    Ok(peeked)
                },
                source,
            )
            .unwrap()
        };
        assert!(peek("(#[client] value)"));
        assert!(!peek("(value)"));
        assert!(!peek("(value + #[client] other)"));
        assert!(!peek("#[client] value"));
    }

    #[test]
    fn rejects_other_attributes() {
        assert!(syn::parse_str::<RuntimeExprParen>("(#[server] value)").is_err());
        assert!(syn::parse_str::<RuntimeExpr>("#[server] value").is_err());
    }

    #[test]
    fn view_accepts_incomplete_runtime_expression() {
        let view = syn::parse_str::<crate::view::View>("<input @input=(#[client] |e: Event| e.)>")
            .unwrap();
        let expanded = view.to_token_stream().to_string();
        let runtime = quote! { #topcoat_runtime_macro::client_expr! { |e: Event| e. } }.to_string();
        assert!(expanded.contains(&runtime));
    }

    #[cfg(feature = "pretty")]
    #[test]
    fn formats_runtime_tokens() {
        use topcoat_core_grammar::common::pretty::{Registry, pretty_print_str};

        let mut registry = Registry::new();
        registry.register_function_like::<crate::view::View>("view");
        for (input, expected) in [
            ("|e:Event|e.target", "|e: Event| e.target"),
            ("|e: Event| e.", "|e: Event| e."),
        ] {
            let source = format!("view! {{ <input @input=(#[client] {input})> }}");
            let formatted = pretty_print_str(&registry, &source).unwrap();
            assert!(formatted.contains(&format!("(#[client] {expected})")));
            assert_eq!(pretty_print_str(&registry, &formatted).unwrap(), formatted);
        }
    }
}
