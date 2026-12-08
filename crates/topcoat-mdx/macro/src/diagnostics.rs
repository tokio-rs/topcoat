//! Collecting several compile errors into one.

/// Errors gathered so far, reported together so an author sees every problem
/// in one build instead of one per rebuild.
#[derive(Default)]
pub(crate) struct Diagnostics(Option<syn::Error>);

impl Diagnostics {
    /// Records `error`.
    pub(crate) fn push(&mut self, error: syn::Error) {
        match &mut self.0 {
            Some(combined) => combined.combine(error),
            None => self.0 = Some(error),
        }
    }

    /// Unwraps `result`, recording its error and returning `None` on failure.
    pub(crate) fn ok<T>(&mut self, result: syn::Result<T>) -> Option<T> {
        result.map_err(|error| self.push(error)).ok()
    }

    /// Fails with every recorded error, or succeeds when there are none.
    pub(crate) fn finish(self) -> syn::Result<()> {
        self.0.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use proc_macro2::Span;

    use super::Diagnostics;

    #[test]
    fn empty_diagnostics_succeed() {
        assert!(Diagnostics::default().finish().is_ok());
    }

    #[test]
    fn every_error_is_kept() {
        let mut diagnostics = Diagnostics::default();
        assert_eq!(
            diagnostics.ok::<()>(Err(syn::Error::new(Span::call_site(), "one"))),
            None
        );
        diagnostics.push(syn::Error::new(Span::call_site(), "two"));
        assert_eq!(diagnostics.ok(Ok(7)), Some(7));
        let messages: Vec<_> = diagnostics
            .finish()
            .expect_err("two errors were recorded")
            .into_iter()
            .map(|error| error.to_string())
            .collect();
        assert_eq!(messages, ["one", "two"]);
    }
}
