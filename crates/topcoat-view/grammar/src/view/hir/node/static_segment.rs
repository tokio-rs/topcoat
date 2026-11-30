use quote::quote;

use crate::view::hir::emit::{Body, Emit, SizeHint};

/// Literal markup, emitted verbatim.
pub(crate) struct StaticSegment {
    pub string: String,
}

impl Emit for StaticSegment {
    fn emit(&self, body: &mut Body) {
        let string = &self.string;
        body.write(
            SizeHint::Bytes(string.len()),
            quote! { __f.write_str_unescaped(#string); },
        );
    }
}
