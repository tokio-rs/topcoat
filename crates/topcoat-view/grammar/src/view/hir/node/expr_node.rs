use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::Ident;
use topcoat_core_grammar::common::paths::topcoat_view;

use crate::view::hir::emit::{Body, Emit};

/// A dynamic expression, evaluated once and written at its position.
pub(crate) struct ExprNode {
    pub kind: ExprKind,
    pub tokens: TokenStream,
}

impl Emit for ExprNode {
    fn emit(&self, body: &mut Body) {
        let ident = body.fresh_ident();
        let tokens = &self.tokens;

        match &self.kind {
            ExprKind::Node => {
                // The type of the value decides what it is. A fragment is
                // written at the position and comes with the empty view. A
                // view is a child of the body and comes with the empty
                // fragment.
                let fragment = format_ident!("{ident}_fragment");
                body.evaluate(quote! {
                    let (#fragment, #ident) =
                        #topcoat_view::internal::NodeClassify::classify(#tokens);
                });
                body.write(Self::SIZE_HINT, quote! { __f.node(cx, #fragment); });
                body.child(Span::call_site(), &ident, &quote! { #ident });
            }
            ExprKind::Attribute { opening } => {
                body.evaluate(quote! { let #ident = #tokens; });
                // The closing quote follows the value.
                body.write(
                    opening.len() + Self::SIZE_HINT + 1,
                    quote! { __f.attribute(cx, #opening, #ident); },
                );
            }
            kind => {
                let method = kind.formatter_method();
                body.evaluate(quote! { let #ident = #tokens; });
                body.write(Self::SIZE_HINT, quote! { __f.#method(cx, #ident); });
            }
        }
    }
}

impl ExprNode {
    /// Roughly how many bytes the value of an expression takes when it is
    /// written.
    ///
    /// The real size is only known once the value is written. This number
    /// is generous for short values like names and numbers, because asking
    /// for too little room costs more than asking for too much.
    const SIZE_HINT: usize = 32;
}

/// The position an [`ExprNode`] is written in.
#[derive(Clone)]
pub(crate) enum ExprKind {
    /// A node, which is either a fragment or a view.
    Node,
    ElementName,
    /// The value of an attribute with a literal name. The opening is the
    /// leading space, the name and `="` of the attribute.
    Attribute {
        opening: String,
    },
    AttributeKey,
    AttributeValue,
    /// A value that covers whole attributes.
    Attributes,
}

impl ExprKind {
    /// Returns the formatter method that writes a value in this position.
    ///
    /// # Panics
    ///
    /// Panics for a node and for the value of an attribute with a literal
    /// name, which are not written by a single method on the value.
    fn formatter_method(&self) -> Ident {
        let name = match self {
            Self::Node | Self::Attribute { .. } => {
                panic!("the position is not written by a method on the value alone")
            }
            Self::ElementName => "element_name",
            Self::AttributeKey => "attribute_key",
            Self::AttributeValue => "attribute_value",
            Self::Attributes => "attributes",
        };
        Ident::new(name, Span::call_site())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::hir::ViewBuilder;

    fn rendered(kind: ExprKind) -> String {
        let mut builder = ViewBuilder::new();
        builder.expr(kind, quote! { value });
        builder.finish().emit_view().to_string()
    }

    #[test]
    fn a_node_is_split_into_a_fragment_and_a_child() {
        let out = rendered(ExprKind::Node);
        assert!(
            out.contains(
                "let (__expr0_fragment , __expr0) = \
                 :: topcoat_view :: internal :: NodeClassify :: classify (value)"
            ),
            "{out}"
        );
        assert!(out.contains("Children :: new ([__expr0])"), "{out}");
        assert!(out.contains("__f . node (cx , __expr0_fragment)"), "{out}");
        assert!(out.contains("__children . fmt ("), "{out}");
    }

    #[test]
    fn the_value_of_a_named_attribute_is_written_with_its_opening() {
        let out = rendered(ExprKind::Attribute {
            opening: " id=\"".to_owned(),
        });
        assert!(out.contains("let __expr0 = value ;"), "{out}");
        assert!(
            out.contains(r#"__f . attribute (cx , " id=\"" , __expr0)"#),
            "{out}"
        );
        assert!(out.contains("Children :: new ([])"), "{out}");
    }

    #[test]
    fn a_position_is_written_by_its_formatter_method() {
        for (kind, method) in [
            (ExprKind::ElementName, "element_name"),
            (ExprKind::AttributeKey, "attribute_key"),
            (ExprKind::AttributeValue, "attribute_value"),
            (ExprKind::Attributes, "attributes"),
        ] {
            let out = rendered(kind);
            let expected = format!("__f . {method} (cx , __expr0)");
            assert!(out.contains(&expected), "expected `{expected}` in {out}");
            assert!(out.contains("Children :: new ([])"), "{out}");
        }
    }
}
