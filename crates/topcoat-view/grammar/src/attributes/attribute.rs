use quote::quote;
use syn::{
    Ident, Token,
    ext::IdentExt,
    parse::{Parse, ParseStream},
    token::Paren,
};
use topcoat_core_grammar::common::{ParseOption, paths::topcoat_view};
use topcoat_view::HtmlContext;

use crate::{
    attributes::{
        AttributeKey, AttributeValue,
        hir::{AttributeBuilder, LowerAttribute},
    },
    view::hir::{ExprKind, LowerView, ViewBuilder},
};

/// A `name=value` attribute on an element, or an entry in an
/// [`Attributes`](super::Attributes) list.
///
/// The key may be a static [`HtmlIdent`](super::super::view::HtmlIdent) or a
/// parenthesized Rust expression; the value may be a string literal or a
/// parenthesized expression.
pub struct Attribute {
    pub key: AttributeKey,
    pub eq: Token![=],
    pub value: AttributeValue,
}

impl LowerView for Attribute {
    fn lower(&self, builder: &mut ViewBuilder) {
        match self.value {
            AttributeValue::LitStr(_) => {
                builder.str_unescaped(" ");
                self.key.lower(builder);
                builder.str_unescaped("=\"");
                self.value.lower(builder);
                builder.str_unescaped("\"");
            }
            AttributeValue::Expr(_) | AttributeValue::Runtime(_) => {
                let value = &self.value;
                match &self.key {
                    key @ AttributeKey::Expr(_) => {
                        builder.expr(
                            ExprKind::Attributes,
                            quote! { #topcoat_view::Attribute::new(#key, #value) },
                        );
                    }
                    AttributeKey::Ident(ident) => {
                        // The value decides at run time whether the attribute
                        // is present, so its opening cannot join the markup
                        // around it. It is still a single literal.
                        let key = ident.to_string();
                        let opening = format!(" {key}=\"");
                        builder.expr(ExprKind::Attribute { opening, key }, quote! { #value });
                    }
                }
            }
        }
    }
}

impl LowerAttribute for Attribute {
    fn lower(&self, builder: &mut AttributeBuilder) {
        // A literal key is a valid identifier and a literal value is escaped
        // here, so both are inserted as trusted strings. The collection
        // captures them without checking or escaping them again.
        let key = match &self.key {
            AttributeKey::Ident(ident) => {
                let ident = ident.to_string();
                quote! { #topcoat_view::Unescaped::new_unchecked(#ident) }
            }
            key @ AttributeKey::Expr(_) => quote! { #key },
        };
        let value = match &self.value {
            AttributeValue::LitStr(lit) => {
                let mut escaped = String::new();
                HtmlContext::AttributeValue.escape(&lit.value(), &mut escaped);
                quote! { #topcoat_view::Unescaped::new_unchecked(#escaped) }
            }
            value @ (AttributeValue::Expr(_) | AttributeValue::Runtime(_)) => quote! { #value },
        };
        builder.insert(key, value);
    }
}

impl Parse for Attribute {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            key: input.parse()?,
            eq: input.parse()?,
            value: input.parse()?,
        })
    }
}

impl ParseOption for Attribute {
    fn peek(input: ParseStream) -> bool {
        input.peek(Ident::peek_any) || input.peek(Paren)
    }
}

#[cfg(feature = "pretty")]
impl topcoat_core_grammar::common::pretty::PrettyPrint for Attribute {
    fn pretty_print(&self, printer: &mut topcoat_core_grammar::common::pretty::Printer<'_>) {
        self.key.pretty_print(printer);
        self.eq.pretty_print(printer);
        self.value.pretty_print(printer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Attribute {
        syn::parse_str(source).unwrap()
    }

    fn parse_err(source: &str) -> String {
        match syn::parse_str::<Attribute>(source) {
            Ok(_) => panic!("expected parse error for `{source}`"),
            Err(err) => err.to_string(),
        }
    }

    #[test]
    fn parses_literal_key_and_value() {
        let attr = parse(r#"class="button""#);
        assert!(matches!(attr.key, AttributeKey::Ident(_)));
        assert!(matches!(attr.value, AttributeValue::LitStr(_)));
    }

    #[test]
    fn parses_expression_value() {
        let attr = parse(r"href=(url)");
        assert!(matches!(attr.value, AttributeValue::Expr(_)));
    }

    #[test]
    fn parses_expression_key_and_value() {
        let attr = parse(r"(name)=(value)");
        assert!(matches!(attr.key, AttributeKey::Expr(_)));
        assert!(matches!(attr.value, AttributeValue::Expr(_)));
    }

    #[test]
    fn parses_html_ident_key() {
        let attr = parse(r#"data-post-id="42""#);
        assert_eq!(attr.key.to_string(), "data-post-id");
    }

    #[test]
    fn requires_equals_sign() {
        assert!(parse_err("class").contains("expected `=`"));
    }

    fn lowered(attr: &Attribute) -> String {
        let mut builder = AttributeBuilder::new();
        LowerAttribute::lower(attr, &mut builder);
        builder.finish().emit().to_string()
    }

    fn lowered_view(attr: &Attribute) -> String {
        let mut builder = ViewBuilder::new();
        LowerView::lower(attr, &mut builder);
        builder.finish().emit_view().to_string()
    }

    #[test]
    fn literal_key_with_expression_value_has_one_opening_literal() {
        let out = lowered_view(&parse("data-post-id=(id)"));
        assert!(
            out.contains(r#"__f . attribute (cx , " data-post-id=\"" , __expr0)"#),
            "{out}"
        );
    }

    #[test]
    fn expression_key_and_value_are_written_as_one_attribute() {
        let out = lowered_view(&parse("(name)=(value)"));
        assert!(
            out.contains("let __expr0 = :: topcoat_view :: Attribute :: new (name , value) ;"),
            "{out}"
        );
        assert!(out.contains("__f . attributes (cx , __expr0)"), "{out}");
    }

    #[test]
    fn literal_key_and_value_are_inserted_as_trusted_strings() {
        let out = lowered(&parse(r#"title="a \"b\" & c""#));
        assert!(out.contains("new_unchecked (\"title\")"), "{out}");
        assert!(
            out.contains("new_unchecked (\"a &quot;b&quot; &amp; c\")"),
            "{out}"
        );
    }

    #[test]
    fn expression_key_and_value_are_inserted_as_is() {
        let out = lowered(&parse("(name)=(value)"));
        assert!(out.contains("insert (cx , name , value)"));
    }
}
