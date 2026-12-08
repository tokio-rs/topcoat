use proc_macro2::TokenStream;

use crate::view::hir::emit::{Body, Emit};

/// A `let pat = expr;` binding, in scope for the nodes that follow it.
pub(crate) struct Local {
    pub tokens: TokenStream,
}

impl Emit for Local {
    fn emit(&self, body: &mut Body) {
        body.evaluate(self.tokens.clone());
    }
}
