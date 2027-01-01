use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::Block;

use super::js::Js;
use crate::expr::{Expr, name_resolver::NameResolver};

impl Expr {
    /// Lowers the contents of a `{ ... }` block. The trailing expression (a
    /// statement without a semicolon) becomes the block's value.
    pub(super) fn block(
        block: &Block,
        rust: &mut TokenStream,
        js: &mut Js,
        names: &mut NameResolver,
    ) -> syn::Result<()> {
        js.push_str("{ ");
        names.push_scope();

        let mut stmts = TokenStream::new();
        let last = block.stmts.len().wrapping_sub(1);
        for (i, stmt) in block.stmts.iter().enumerate() {
            Self::stmt(stmt, &mut stmts, js, names, i == last)?;
        }

        names.pop_scope();
        js.push_str(" }");
        quote! { { #stmts } }.to_tokens(rust);
        Ok(())
    }

    /// Lowers a block whose value is discarded, such as a branch of a
    /// statement-position `if`. The trailing expression is emitted as a
    /// statement instead of a JavaScript `return`.
    pub(super) fn block_discarded(
        block: &Block,
        rust: &mut TokenStream,
        js: &mut Js,
        names: &mut NameResolver,
    ) -> syn::Result<()> {
        js.push_str("{ ");
        names.push_scope();

        let mut stmts = TokenStream::new();
        for stmt in &block.stmts {
            Self::stmt(stmt, &mut stmts, js, names, false)?;
        }

        names.pop_scope();
        js.push_str(" }");
        quote! { { #stmts } }.to_tokens(rust);
        Ok(())
    }

}
