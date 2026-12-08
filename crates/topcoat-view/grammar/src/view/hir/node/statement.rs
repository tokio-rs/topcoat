use proc_macro2::TokenStream;

use crate::view::hir::emit::{Body, Emit};

/// A verbatim Rust statement.
pub(crate) struct Statement {
    pub tokens: TokenStream,
}

impl Emit for Statement {
    fn emit(&self, body: &mut Body) {
        body.evaluate(self.tokens.clone());
    }
}
