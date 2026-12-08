//! Component prop values and names.

use std::fmt::Write;

use proc_macro2::Span;
use quote::ToTokens;
use syn::{Expr, ExprLit, Ident, Lit, LitBool, LitFloat, LitInt, LitStr, token::Colon};
use topcoat_core_grammar::common::lenient;
use topcoat_view_grammar::view::{HtmlIdent, HtmlIdentPart, NamedArg, NamedArgValue};

use crate::walker::helpers::make_ident;

/// A literal MDX attribute value, typed by how it reads.
///
/// MDX attribute values are always strings, but component props are typed
/// Rust values. [`PropValue::parse`] picks the narrowest literal that the
/// text spells out.
#[derive(Debug)]
pub(super) enum PropValue<'a> {
    /// `true` or `false`.
    Bool(bool),
    /// A decimal integer without a leading zero.
    Int(LitInt),
    /// A float literal.
    Float(LitFloat),
    /// Anything else, kept verbatim.
    Str(&'a str),
}

impl<'a> PropValue<'a> {
    /// Types an attribute value.
    ///
    /// Leading-zero digit strings such as `"007"` stay strings: `syn` would
    /// accept them as integers, which silently drops the zeros.
    pub(super) fn parse(value: &'a str) -> Self {
        match value {
            "true" => return Self::Bool(true),
            "false" => return Self::Bool(false),
            _ => {}
        }
        if !(value.len() > 1 && value.starts_with('0'))
            && let Ok(lit) = syn::parse_str::<LitInt>(value)
        {
            return Self::Int(lit);
        }
        if let Ok(lit) = syn::parse_str::<LitFloat>(value) {
            return Self::Float(lit);
        }
        Self::Str(value)
    }

    /// Builds the Rust expression for this value.
    ///
    /// `span` is given to string literals so that diagnostics point at the
    /// macro invocation instead of `call_site()`.
    pub(super) fn into_expr(self, span: Span) -> Expr {
        let lit = match self {
            Self::Bool(value) => Lit::Bool(LitBool::new(value, Span::call_site())),
            Self::Int(lit) => Lit::Int(lit),
            Self::Float(lit) => Lit::Float(lit),
            Self::Str(value) => Lit::Str(LitStr::new(value, span)),
        };
        Expr::Lit(ExprLit {
            attrs: Vec::new(),
            lit,
        })
    }
}

/// Builds the named argument `ident: value`.
pub(super) fn named_arg(ident: Ident, value: Expr) -> NamedArg {
    NamedArg {
        colon: Colon::default(),
        value: NamedArgValue::Expr(lenient::Expr {
            tokens: value.into_token_stream(),
            span: ident.span(),
        }),
        ident,
    }
}

/// Turns an HTML attribute name into a prop identifier.
///
/// Every separator (`-`, `:`, `.`) becomes `_`, so `data-lang` is passed as
/// `data_lang`. A single-segment name is reused as it is. Returns `None` when
/// the joined name is not a valid identifier, see [`make_ident`].
pub(super) fn prop_ident(key: &HtmlIdent) -> Option<Ident> {
    if key.rest.is_empty() {
        return Some(key.first.clone());
    }
    let mut name = key.first.to_string();
    for segment in &key.rest {
        name.push('_');
        match &segment.part {
            // Writing to a `String` cannot fail.
            HtmlIdentPart::Ident(part) => {
                let _ = write!(name, "{part}");
            }
            HtmlIdentPart::Int(part) => name.push_str(part.base10_digits()),
        }
    }
    make_ident(&name)
}

/// The literal a prop value is written as, in tests.
#[cfg(test)]
pub(super) fn literal_of(value: &NamedArgValue) -> Option<Lit> {
    let NamedArgValue::Expr(expr) = value else {
        return None;
    };
    match syn::parse2(expr.tokens.clone()) {
        Ok(Expr::Lit(ExprLit { lit, .. })) => Some(lit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use syn::parse_quote;
    use topcoat_view_grammar::{attributes::AttributeKey, view::HtmlIdent};

    use super::*;
    use crate::walker::helpers::create_attribute;

    fn expr(value: &str) -> Expr {
        PropValue::parse(value).into_expr(Span::call_site())
    }

    #[test]
    fn parse_picks_the_narrowest_literal() {
        let cases = [
            ("true", "bool"),
            ("false", "bool"),
            ("42", "int"),
            ("0", "int"),
            ("3.14", "float"),
            ("0.5", "float"),
            ("hello", "str"),
            ("", "str"),
            ("007", "str"),
            ("-5", "int"),
            ("1e3", "float"),
        ];
        for (input, expected) in cases {
            let kind = match PropValue::parse(input) {
                PropValue::Bool(_) => "bool",
                PropValue::Int(_) => "int",
                PropValue::Float(_) => "float",
                PropValue::Str(_) => "str",
            };
            assert_eq!(kind, expected, "input: {input:?}");
        }
    }

    #[test]
    fn into_expr_keeps_the_literal_value() {
        assert!(matches!(
            expr("true"),
            Expr::Lit(ExprLit {
                lit: Lit::Bool(LitBool { value: true, .. }),
                ..
            })
        ));
        assert!(matches!(
            expr("false"),
            Expr::Lit(ExprLit {
                lit: Lit::Bool(LitBool { value: false, .. }),
                ..
            })
        ));
        assert!(matches!(
            expr("42"),
            Expr::Lit(ExprLit { lit: Lit::Int(i), .. }) if i.base10_digits() == "42"
        ));
        assert!(matches!(
            expr("3.14"),
            Expr::Lit(ExprLit { lit: Lit::Float(f), .. }) if f.base10_digits() == "3.14"
        ));
        assert!(matches!(
            expr("hello"),
            Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) if s.value() == "hello"
        ));
        assert!(matches!(
            expr("007"),
            Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) if s.value() == "007"
        ));
    }

    #[test]
    fn prop_ident_reuses_single_segment() {
        let key: HtmlIdent = parse_quote!(href);
        assert_eq!(prop_ident(&key).expect("valid").to_string(), "href");
    }

    #[test]
    fn prop_ident_joins_segments_with_underscores() {
        let attribute = create_attribute("data-lang", "rust").expect("valid key");
        let AttributeKey::Ident(key) = &attribute.key else {
            panic!("expected an identifier key");
        };
        assert_eq!(prop_ident(key).expect("valid").to_string(), "data_lang");
    }
}
