use std::cell::RefCell;

use crate::{Formatter, Rendered};

thread_local! {
    static SCOPE: RefCell<ViewScope> = const { RefCell::new(ViewScope { output: None }) };
}

/// What the views on the current thread share while they are polled and
/// written.
#[doc(hidden)]
#[derive(Debug)]
pub struct ViewScope {
    /// The output being captured, if any.
    output: Option<Rendered>,
}

impl ViewScope {
    /// Runs `f` on the scope of the current thread.
    ///
    /// # Panics
    ///
    /// Panics inside a [`write`](Self::write) block.
    #[track_caller]
    fn with<R>(f: impl FnOnce(&mut Self) -> R) -> R {
        SCOPE.with(|scope| {
            let Ok(mut scope) = scope.try_borrow_mut() else {
                panic!("used the view scope inside a `ViewScope::write` block");
            };
            f(&mut scope)
        })
    }

    /// Runs `f` and returns what its [`write`](Self::write) blocks write.
    ///
    /// A capture inside `f` collects its own output. The blocks after it
    /// write to this capture again.
    ///
    /// # Panics
    ///
    /// Panics inside a [`write`](Self::write) block.
    #[track_caller]
    pub fn capture(f: impl FnOnce()) -> Rendered {
        let restore = RestoreOutput {
            outer: Self::with(|scope| scope.output.replace(Rendered::default())),
        };
        f();
        let output = Self::with(|scope| scope.output.take());
        drop(restore);
        output.expect("the output stays in place while it is captured")
    }

    /// Runs `f` with a formatter that appends to the output being captured.
    ///
    /// # Panics
    ///
    /// Panics outside of [`capture`](Self::capture), and inside another
    /// `write` block.
    #[inline]
    #[track_caller]
    pub fn write<R>(f: impl FnOnce(&mut Formatter<'_>) -> R) -> R {
        Self::with(|scope| {
            let Some(output) = scope.output.as_mut() else {
                panic!("opened a `ViewScope::write` block outside of `ViewScope::capture`");
            };
            f(&mut Formatter::new(output))
        })
    }
}

/// Puts the output of the outer capture back in place on drop, also when the
/// captured code panics.
struct RestoreOutput {
    outer: Option<Rendered>,
}

impl Drop for RestoreOutput {
    fn drop(&mut self) {
        ViewScope::with(|scope| scope.output = self.outer.take());
    }
}

#[cfg(test)]
mod tests {
    use std::panic::catch_unwind;

    use super::*;

    #[test]
    fn a_write_block_appends_to_the_capture() {
        let out = ViewScope::capture(|| {
            ViewScope::write(|f| f.write_str("a"));
            ViewScope::write(|f| f.write_str("<"));
        });
        assert_eq!(out.html, "a&lt;");
    }

    #[test]
    fn a_nested_capture_collects_its_own_output() {
        let mut inner = None;
        let outer = ViewScope::capture(|| {
            ViewScope::write(|f| f.write_str("a"));
            inner = Some(ViewScope::capture(|| {
                ViewScope::write(|f| f.write_str("b"));
            }));
            ViewScope::write(|f| f.write_str("c"));
        });
        assert_eq!(outer.html, "ac");
        assert_eq!(inner.unwrap().html, "b");
    }

    #[test]
    fn a_capture_that_panics_leaves_the_outer_capture_in_place() {
        let outer = ViewScope::capture(|| {
            ViewScope::write(|f| f.write_str("a"));
            let inner = catch_unwind(|| {
                ViewScope::capture(|| {
                    ViewScope::write(|f| f.write_str("b"));
                    panic!("boom");
                })
            });
            assert!(inner.is_err());
            ViewScope::write(|f| f.write_str("c"));
        });
        assert_eq!(outer.html, "ac");
    }

    #[test]
    fn a_write_block_that_panics_leaves_the_scope_usable() {
        let panicked = catch_unwind(|| {
            ViewScope::capture(|| ViewScope::write(|_| panic!("boom")));
        });
        assert!(panicked.is_err());

        let out = ViewScope::capture(|| ViewScope::write(|f| f.write_str("a")));
        assert_eq!(out.html, "a");
    }

    #[test]
    #[should_panic(expected = "outside of")]
    fn a_write_block_outside_of_a_capture_panics() {
        ViewScope::write(|f| f.write_str("a"));
    }

    #[test]
    #[should_panic(expected = "inside a")]
    fn a_write_block_inside_another_panics() {
        ViewScope::capture(|| {
            ViewScope::write(|_| ViewScope::write(|f| f.write_str("a")));
        });
    }
}
