use std::{
    pin::Pin,
    task::{Context, Poll, ready},
};

use pin_project_lite::pin_project;
use topcoat_core::error::{Error, Result};

use super::LateView;
use crate::{First, Formatter, Liveness, RegionId, Rendered, Swap, View};

pin_project! {
    /// A [`View`] that replaces its child content with a fallback when any
    /// part of the child fails.
    ///
    /// A static child is written in place. A live child is written inside a
    /// region, so a later failure can replace all of its content.
    ///
    /// The fallback closure runs once, on the first error of the child. The
    /// failed child is dropped and the view the closure returns takes its
    /// place, including any replacements of its own. Errors from the closure
    /// and from its view propagate to the caller.
    #[project = ErrorBoundaryViewProj]
    pub enum ErrorBoundaryView<C, F, V> {
        /// The child is shown and the fallback has not been used.
        Child {
            #[pin]
            child: C,
            // Taken once, when the child fails.
            fallback: Option<F>,
            region: RegionId,
            // Whether the child is written inside the region.
            live: bool,
        },
        /// The child failed and the fallback is shown in its place.
        Fallback {
            #[pin]
            view: LateView<V>,
        },
    }
}

impl<C, F, V> ErrorBoundaryView<C, F, V>
where
    F: FnOnce(Error) -> Result<V>,
    V: View,
{
    /// Guards `child`, replacing `region` with the view `fallback` returns
    /// when the child fails after it was written.
    ///
    /// When the child fails before it was written, that view is written in
    /// place.
    #[doc(hidden)]
    pub fn new(region: RegionId, fallback: F, child: C) -> Self {
        Self::Child {
            child,
            fallback: Some(fallback),
            region,
            live: false,
        }
    }

    /// Replaces the failed child with the fallback built from `error`.
    fn catch(mut self: Pin<&mut Self>, error: Error) -> Result<()> {
        let ErrorBoundaryViewProj::Child {
            fallback, region, ..
        } = self.as_mut().project()
        else {
            unreachable!("only a failed child is replaced");
        };
        let fallback = fallback.take().expect("the fallback runs once");
        let view = LateView::new(*region, fallback(error)?);
        self.set(Self::Fallback { view });
        Ok(())
    }
}

impl<C, F, V> View for ErrorBoundaryView<C, F, V>
where
    C: View,
    F: FnOnce(Error) -> Result<V> + Send,
    V: View,
{
    fn poll_first(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        loop {
            let error = match self.as_mut().project() {
                ErrorBoundaryViewProj::Child { child, live, .. } => {
                    match ready!(child.poll_first(cx)) {
                        Ok(mut first) => {
                            *live = first.liveness == Liveness::Live;
                            if *live {
                                first.size_hint += Formatter::REGION_MARKERS_LEN;
                            }
                            return Poll::Ready(Ok(first));
                        }
                        Err(error) => error,
                    }
                }
                ErrorBoundaryViewProj::Fallback { view } => return view.poll_first(cx),
            };
            self.as_mut().catch(error)?;
        }
    }

    fn fmt_first(self: Pin<&mut Self>) {
        match self.project() {
            ErrorBoundaryViewProj::Child {
                child,
                region,
                live,
                ..
            } => {
                // A static child cannot fail anymore, so it needs no region
                // for the fallback to replace.
                if *live {
                    let region = *region;
                    Rendered::write(|f| f.write_region_start(region));
                    child.fmt_first();
                    Rendered::write(|f| f.write_region_end(region));
                } else {
                    child.fmt_first();
                }
            }
            ErrorBoundaryViewProj::Fallback { view } => view.fmt_first(),
        }
    }

    fn poll_swap(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        loop {
            let error = match self.as_mut().project() {
                ErrorBoundaryViewProj::Child { child, .. } => match ready!(child.poll_swap(cx)) {
                    Ok(swap) => return Poll::Ready(Ok(swap)),
                    Err(error) => error,
                },
                ErrorBoundaryViewProj::Fallback { view } => return view.poll_swap(cx),
            };
            self.as_mut().catch(error)?;
        }
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        match self.project() {
            ErrorBoundaryViewProj::Child { child, .. } => child.fmt_swap(),
            ErrorBoundaryViewProj::Fallback { view } => view.fmt_swap(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        pin::pin,
        sync::atomic::{AtomicBool, Ordering},
    };

    use super::*;
    use crate::internal::testing::{
        Fails, Leaf, first_size_hint, fmt_first, fmt_swap, marked, poll_first, poll_swap, region,
    };

    const LATE_FAILURE: &str = "late failure";

    /// A live view with the content `c` that fails when polled for a
    /// replacement, and records that it was dropped.
    struct Breaks<'a> {
        dropped: &'a AtomicBool,
    }

    impl View for Breaks<'_> {
        fn poll_first(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<First>> {
            Poll::Ready(Ok(First {
                liveness: Liveness::Live,
                size_hint: 1,
            }))
        }

        fn fmt_first(self: Pin<&mut Self>) {
            Rendered::write(|f| f.write_str("c"));
        }

        fn poll_swap(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
            Poll::Ready(Err(Error::msg(LATE_FAILURE)))
        }

        fn fmt_swap(self: Pin<&mut Self>) {}
    }

    impl Drop for Breaks<'_> {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::Relaxed);
        }
    }

    #[test]
    fn a_static_child_is_written_without_a_region() {
        let mut view = pin!(ErrorBoundaryView::new(
            region(1),
            |_| Ok(Leaf::new("f")),
            Leaf::new("c"),
        ));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "c");
    }

    #[test]
    fn a_live_child_is_written_inside_the_region() {
        let mut view = pin!(ErrorBoundaryView::new(
            region(1),
            |_| Ok(Leaf::new("f")),
            Leaf::new("c").live(region(2), 1),
        ));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "c"));

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected a replacement from the child");
        };
        assert_eq!(reported, region(2));
        assert_eq!(fmt_swap(view.as_mut()), "c!");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn the_size_hint_of_a_live_child_covers_its_region() {
        let mut view = pin!(ErrorBoundaryView::new(
            region(1),
            |_| Ok(Leaf::new("f")),
            Leaf::new("cc").live(region(2), 1),
        ));
        assert_eq!(
            first_size_hint(view.as_mut()),
            marked(region(1), "cc").len()
        );
    }

    #[test]
    fn a_child_that_fails_in_time_is_replaced_in_place() {
        let mut view = pin!(ErrorBoundaryView::new(
            region(1),
            |_| Ok(Leaf::new("f")),
            Fails,
        ));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "f");
    }

    #[test]
    fn a_child_that_fails_after_it_was_written_is_dropped_and_replaced() {
        let dropped = AtomicBool::new(false);
        let mut view = pin!(ErrorBoundaryView::new(
            region(1),
            |error: Error| {
                assert_eq!(error.to_string(), LATE_FAILURE);
                Ok(Leaf::new("f"))
            },
            Breaks { dropped: &dropped },
        ));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "c"));
        assert!(!dropped.load(Ordering::Relaxed));

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the fallback to replace the child");
        };
        assert_eq!(reported, region(1));
        assert!(dropped.load(Ordering::Relaxed));
        assert_eq!(fmt_swap(view.as_mut()), "f");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn an_error_from_the_fallback_fails_the_boundary() {
        let mut view = pin!(ErrorBoundaryView::new(
            region(1),
            |error: Error| Err::<Leaf, _>(error),
            Fails,
        ));
        assert!(matches!(poll_first(view.as_mut()), Poll::Ready(Err(_))));
    }
}
