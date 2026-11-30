use proc_macro2::{Span, TokenStream};
use quote::quote;
use topcoat_core_grammar::common::{lenient, paths::topcoat_view};

use crate::view::hir::{
    Bindings, Scope,
    emit::{Body, Emit},
};

/// An `if`/`else` whose branches are lowered into nested scopes.
pub(crate) struct IfElse {
    pub expr: lenient::Expr,
    pub then_branch: Scope,
    pub else_branch: Scope,
}

impl Emit for IfElse {
    fn emit(&self, body: &mut Body) {
        let ident = body.fresh_ident();
        let Self {
            expr,
            then_branch,
            else_branch,
        } = self;

        // The branches are views of different types, which `EitherView`
        // unifies. The then branch owns the bindings of the condition's
        // `let` patterns. The else branch binds nothing.
        let then_branch =
            then_branch.emit_captured(&Bindings::of_condition(expr), &TokenStream::new());
        let else_branch = else_branch.emit_borrowed();

        let view = quote! {
            if #expr {
                #topcoat_view::internal::EitherView::left(#then_branch)
            } else {
                #topcoat_view::internal::EitherView::right(#else_branch)
            }
        };
        body.child(Span::call_site(), &ident, &view);
    }
}

#[cfg(test)]
mod tests {
    use crate::view::hir::ViewBuilder;

    fn rendered(builder: ViewBuilder) -> String {
        builder.finish().emit_view().to_string()
    }

    #[test]
    fn the_taken_branch_is_a_child_of_the_body() {
        let mut builder = ViewBuilder::new();
        builder.if_else(&syn::parse_quote!(cond), |then_branch, else_branch| {
            then_branch.str_unescaped("yes");
            else_branch.str_unescaped("no");
        });
        let out = rendered(builder);
        assert!(
            out.contains("let __expr0 = :: core :: pin :: pin ! (if cond {"),
            "{out}"
        );
        assert!(
            out.contains(
                "EitherView :: left (:: topcoat_view :: internal :: BlockView :: new (async {"
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "EitherView :: right (:: topcoat_view :: internal :: BlockView :: new (async {"
            ),
            "{out}"
        );
        assert!(out.contains("Children :: new ([__expr0])"), "{out}");
    }

    #[test]
    fn a_missing_else_branch_is_the_empty_view() {
        let mut builder = ViewBuilder::new();
        builder.if_else(&syn::parse_quote!(cond), |then_branch, _| {
            then_branch.str_unescaped("yes");
        });
        let out = rendered(builder);
        assert!(out.contains("EitherView :: right (())"), "{out}");
    }

    #[test]
    fn an_if_let_branch_owns_the_bindings_of_its_condition() {
        let mut builder = ViewBuilder::new();
        builder.if_else(
            &syn::parse_quote!(let Some(status) = value),
            |then_branch, else_branch| {
                then_branch.str_unescaped("yes");
                else_branch.str_unescaped("no");
            },
        );
        let out = rendered(builder);
        assert!(out.contains("Capture ((status ,))"), "{out}");
        assert!(
            out.contains("let (status ,) = __captured . take ()"),
            "{out}"
        );
        // The else branch binds nothing.
        assert_eq!(out.matches("Capture (").count(), 1, "{out}");
    }

    #[test]
    fn a_branch_without_bindings_captures_nothing() {
        let mut builder = ViewBuilder::new();
        builder.if_else(&syn::parse_quote!(cond), |then_branch, _| {
            then_branch.str_unescaped("yes");
        });
        let out = rendered(builder);
        assert!(!out.contains("Capture"), "{out}");
    }
}
