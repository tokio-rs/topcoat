use std::cell::RefCell;

#[cfg(feature = "http")]
use http::{HeaderMap, StatusCode};

use crate::Formatter;

thread_local! {
    /// The output being captured on the current thread, if any.
    static CAPTURING: RefCell<Option<Rendered>> = const { RefCell::new(None) };
}

/// Rendered HTML with the status code and response headers declared in it.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct Rendered {
    /// The rendered HTML.
    pub html: String,
    /// The first status code declared, if any.
    #[cfg(feature = "http")]
    pub status_code: Option<StatusCode>,
    /// The declared response headers.
    ///
    /// Each name carries the values of the first declaration that mentioned
    /// it.
    #[cfg(feature = "http")]
    pub headers: HeaderMap,
}

impl Rendered {
    /// Runs `f` and returns what its [`write`](Self::write) blocks write.
    ///
    /// A capture inside `f` collects its own output. The blocks after it
    /// write to this capture again.
    ///
    /// # Panics
    ///
    /// Panics inside a [`write`](Self::write) block.
    #[doc(hidden)]
    #[track_caller]
    pub fn capture(f: impl FnOnce()) -> Self {
        Self::capture_with_capacity(0, f)
    }

    /// Runs `f` and returns what its [`write`](Self::write) blocks write,
    /// with room for `capacity` bytes of HTML reserved up front.
    ///
    /// A capture inside `f` collects its own output. The blocks after it
    /// write to this capture again.
    ///
    /// # Panics
    ///
    /// Panics inside a [`write`](Self::write) block.
    #[doc(hidden)]
    #[track_caller]
    pub fn capture_with_capacity(capacity: usize, f: impl FnOnce()) -> Self {
        let rendered = Self {
            html: String::with_capacity(capacity),
            ..Self::default()
        };
        let restore = RestoreCapturing {
            outer: Self::capturing(|capturing| capturing.replace(rendered)),
        };
        f();
        let rendered = Self::capturing(Option::take);
        drop(restore);
        rendered.expect("the output stays in place while it is captured")
    }

    /// Runs `f` with a formatter that appends to the output being captured.
    ///
    /// # Panics
    ///
    /// Panics outside of [`capture`](Self::capture), and inside another
    /// `write` block.
    #[doc(hidden)]
    #[inline]
    #[track_caller]
    pub fn write<R>(f: impl FnOnce(&mut Formatter<'_>) -> R) -> R {
        Self::capturing(|capturing| {
            let Some(rendered) = capturing else {
                panic!("opened a `Rendered::write` block outside of `Rendered::capture`");
            };
            f(&mut Formatter::new(rendered))
        })
    }

    /// Runs `f` on the output being captured on the current thread, if any.
    ///
    /// # Panics
    ///
    /// Panics inside a [`write`](Self::write) block.
    #[track_caller]
    fn capturing<R>(f: impl FnOnce(&mut Option<Self>) -> R) -> R {
        CAPTURING.with(|capturing| {
            let Ok(mut capturing) = capturing.try_borrow_mut() else {
                panic!("used the captured output inside a `Rendered::write` block");
            };
            f(&mut capturing)
        })
    }
}

/// Puts the output of the outer capture back in place on drop, also when the
/// captured code panics.
struct RestoreCapturing {
    outer: Option<Rendered>,
}

impl Drop for RestoreCapturing {
    fn drop(&mut self) {
        Rendered::capturing(|capturing| *capturing = self.outer.take());
    }
}

#[cfg(test)]
mod tests {
    use std::panic::catch_unwind;

    use super::*;

    #[test]
    fn a_write_block_appends_to_the_capture() {
        let out = Rendered::capture(|| {
            Rendered::write(|f| f.write_str("a"));
            Rendered::write(|f| f.write_str("<"));
        });
        assert_eq!(out.html, "a&lt;");
    }

    #[test]
    fn a_nested_capture_collects_its_own_output() {
        let mut inner = None;
        let outer = Rendered::capture(|| {
            Rendered::write(|f| f.write_str("a"));
            inner = Some(Rendered::capture(|| {
                Rendered::write(|f| f.write_str("b"));
            }));
            Rendered::write(|f| f.write_str("c"));
        });
        assert_eq!(outer.html, "ac");
        assert_eq!(inner.unwrap().html, "b");
    }

    #[test]
    fn a_capture_that_panics_leaves_the_outer_capture_in_place() {
        let outer = Rendered::capture(|| {
            Rendered::write(|f| f.write_str("a"));
            let inner = catch_unwind(|| {
                Rendered::capture(|| {
                    Rendered::write(|f| f.write_str("b"));
                    panic!("boom");
                })
            });
            assert!(inner.is_err());
            Rendered::write(|f| f.write_str("c"));
        });
        assert_eq!(outer.html, "ac");
    }

    #[test]
    fn a_write_block_that_panics_leaves_the_capture_usable() {
        let panicked = catch_unwind(|| {
            Rendered::capture(|| Rendered::write(|_| panic!("boom")));
        });
        assert!(panicked.is_err());

        let out = Rendered::capture(|| Rendered::write(|f| f.write_str("a")));
        assert_eq!(out.html, "a");
    }

    #[test]
    #[should_panic(expected = "outside of")]
    fn a_write_block_outside_of_a_capture_panics() {
        Rendered::write(|f| f.write_str("a"));
    }

    #[test]
    #[should_panic(expected = "inside a")]
    fn a_write_block_inside_another_panics() {
        Rendered::capture(|| {
            Rendered::write(|_| Rendered::write(|f| f.write_str("a")));
        });
    }
}
