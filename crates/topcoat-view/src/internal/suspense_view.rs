use std::{
    pin::Pin,
    task::{Context, Poll, ready},
};

use pin_project_lite::pin_project;
use topcoat_core::error::Result;

use super::LateView;
use crate::{First, Formatter, Liveness, RegionId, Rendered, Swap, View};

pin_project! {
    /// A [`View`] that shows a fallback until its child content is ready.
    ///
    /// If the child's first content is ready in time, it is written in
    /// place. Otherwise the fallback is written inside a region, and the
    /// child's first content replaces it later.
    ///
    /// With `wait` enabled, the boundary waits for the child's first content
    /// and writes it in place. It never polls the fallback.
    ///
    /// The fallback can change while the child is pending. Once the child is
    /// shown, only its replacements pass through. Errors from either view
    /// propagate to the caller.
    pub struct SuspenseView<F, C> {
        #[pin]
        fallback: F,
        #[pin]
        child: LateView<C>,
        region: RegionId,
        wait: bool,
        shown: Shown,
    }
}

impl<F, C: View> SuspenseView<F, C> {
    /// Creates a boundary whose fallback is replaced at `region` when needed.
    ///
    /// Set `wait` to delay the boundary's first content until the child is
    /// ready, without showing the fallback.
    #[doc(hidden)]
    pub fn new(region: RegionId, fallback: F, child: C, wait: bool) -> Self {
        Self {
            fallback,
            child: LateView::new(region, child),
            region,
            wait,
            shown: Shown::Nothing,
        }
    }
}

impl<F, C> View for SuspenseView<F, C>
where
    F: View,
    C: View,
{
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        let this = self.project();
        match this.child.poll_first(cx) {
            Poll::Ready(Ok(first)) => {
                *this.shown = Shown::Child;
                return Poll::Ready(Ok(first));
            }
            Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
            Poll::Pending if *this.wait => return Poll::Pending,
            Poll::Pending => {}
        }

        let fallback = ready!(this.fallback.poll_first(cx))?;
        *this.shown = Shown::Fallback(fallback.liveness);
        Poll::Ready(Ok(First {
            liveness: Liveness::Live,
            size_hint: fallback.size_hint + Formatter::REGION_MARKERS_LEN,
        }))
    }

    fn fmt_first(self: Pin<&mut Self>) {
        let this = self.project();
        match *this.shown {
            Shown::Nothing => panic!("wrote a suspense view before its first content was ready"),
            Shown::Fallback(_) => {
                let region = *this.region;
                Rendered::write(|f| f.write_region_start(region));
                this.fallback.fmt_first();
                Rendered::write(|f| f.write_region_end(region));
            }
            Shown::Child => this.child.fmt_first(),
        }
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        let this = self.project();
        match *this.shown {
            Shown::Nothing => {
                panic!("polled a suspense view for a replacement before its first content")
            }
            Shown::Fallback(liveness) => {
                match this.child.poll_swap(cx) {
                    Poll::Pending => {}
                    ready @ Poll::Ready(_) => {
                        *this.shown = Shown::Child;
                        return ready;
                    }
                }

                // The child is still pending, so the fallback can keep
                // changing.
                if liveness == Liveness::Static {
                    return Poll::Pending;
                }
                match this.fallback.poll_swap(cx) {
                    Poll::Ready(Ok(None)) => {
                        *this.shown = Shown::Fallback(Liveness::Static);
                        Poll::Pending
                    }
                    swap => swap,
                }
            }
            Shown::Child => this.child.poll_swap(cx),
        }
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        let this = self.project();
        match *this.shown {
            Shown::Nothing => panic!("wrote a replacement before one was ready"),
            Shown::Fallback(_) => this.fallback.fmt_swap(),
            Shown::Child => this.child.fmt_swap(),
        }
    }
}

/// What a [`SuspenseView`] shows.
#[derive(Debug, Clone, Copy)]
enum Shown {
    /// Nothing is ready.
    Nothing,
    /// The fallback, while the child is pending. The liveness says whether
    /// the fallback itself can still change.
    Fallback(Liveness),
    /// The child.
    Child,
}

#[cfg(test)]
mod tests {
    use std::{mem, pin::pin};

    use topcoat_core::error::Error;

    use super::*;
    use crate::{
        Hoist, HoistView,
        internal::testing::{
            Fails, Leaf, first_size_hint, fmt_first, fmt_swap, marked, poll_first, poll_swap,
            region, swap_size_hint,
        },
    };

    /// A view that is pending on its first poll. On its second it is ready
    /// with the content `c`, or fails.
    struct Slow {
        polled: bool,
        fails: bool,
        hoists: bool,
    }

    impl Slow {
        /// A slow view that hoists a comment on its first poll.
        fn hoisting() -> Self {
            Self {
                polled: false,
                fails: false,
                hoists: true,
            }
        }

        /// A slow view that fails.
        fn failing() -> Self {
            Self {
                polled: false,
                fails: true,
                hoists: false,
            }
        }
    }

    impl View for Slow {
        fn poll_first(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<First>> {
            if !mem::replace(&mut self.polled, true) {
                if self.hoists {
                    Hoist::write(|f| f.write_comment(|f| f.write_str("part")));
                }
                return Poll::Pending;
            }
            if self.fails {
                return Poll::Ready(Err(Error::msg("boom")));
            }
            Poll::Ready(Ok(First {
                liveness: Liveness::Static,
                size_hint: 1,
            }))
        }

        fn fmt_first(self: Pin<&mut Self>) {
            Rendered::write(|f| f.write_str("c"));
        }

        fn poll_swap(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
            Poll::Ready(Ok(None))
        }

        fn fmt_swap(self: Pin<&mut Self>) {}
    }

    #[test]
    fn a_ready_child_is_written_in_place() {
        let mut view = pin!(SuspenseView::new(
            region(1),
            Leaf::new("f"),
            Leaf::new("c"),
            false,
        ));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "c");
    }

    #[test]
    fn a_pending_child_replaces_the_fallback_once_ready() {
        let mut view = pin!(SuspenseView::new(
            region(1),
            Leaf::new("f"),
            Leaf::new("c").pending(1),
            false,
        ));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "f"));

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the child to replace the fallback");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "c");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn the_size_hints_cover_the_fallback_and_then_the_child() {
        let mut view = pin!(SuspenseView::new(
            region(1),
            Leaf::new("ff"),
            Leaf::new("ccc").pending(1),
            false,
        ));
        assert_eq!(
            first_size_hint(view.as_mut()),
            marked(region(1), "ff").len()
        );
        fmt_first(view.as_mut());
        assert_eq!(swap_size_hint(view.as_mut()), "ccc".len());
    }

    #[test]
    fn a_waiting_boundary_never_shows_the_fallback() {
        let mut view = pin!(SuspenseView::new(
            region(1),
            Leaf::new("f"),
            Leaf::new("c").pending(1),
            true,
        ));
        assert!(poll_first(view.as_mut()).is_pending());
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "c");
    }

    #[test]
    fn a_live_fallback_changes_until_the_child_is_ready() {
        let mut view = pin!(SuspenseView::new(
            region(1),
            Leaf::new("f").live(region(2), 5),
            Leaf::new("c").pending(2),
            false,
        ));
        assert!(poll_first(view.as_mut()).is_ready());
        fmt_first(view.as_mut());

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected a replacement from the fallback");
        };
        assert_eq!(reported, region(2));
        assert_eq!(fmt_swap(view.as_mut()), "f!");

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the child to replace the fallback");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "c");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn a_fallback_done_changing_keeps_waiting_for_the_child() {
        let mut view = pin!(SuspenseView::new(
            region(1),
            Leaf::new("f").live(region(2), 0),
            Leaf::new("c").pending(2),
            false,
        ));
        assert!(poll_first(view.as_mut()).is_ready());
        fmt_first(view.as_mut());

        assert!(poll_swap(view.as_mut()).is_pending());
        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the child to replace the fallback");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "c");
    }

    #[test]
    fn a_late_live_child_passes_on_its_replacements() {
        let mut view = pin!(SuspenseView::new(
            region(1),
            Leaf::new("f"),
            Leaf::new("c").pending(1).live(region(3), 1),
            false,
        ));
        assert!(poll_first(view.as_mut()).is_ready());
        fmt_first(view.as_mut());

        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(Some(_)))));
        assert_eq!(fmt_swap(view.as_mut()), "c");

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected a replacement from the child");
        };
        assert_eq!(reported, region(3));
        assert_eq!(fmt_swap(view.as_mut()), "c!");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn a_child_that_fails_in_time_fails_the_boundary() {
        let mut view = pin!(SuspenseView::new(region(1), Leaf::new("f"), Fails, false));
        assert!(matches!(poll_first(view.as_mut()), Poll::Ready(Err(_))));
    }

    #[test]
    fn a_child_that_fails_behind_the_fallback_fails_the_boundary() {
        let mut view = pin!(SuspenseView::new(
            region(1),
            Leaf::new("f"),
            Slow::failing(),
            false,
        ));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        fmt_first(view.as_mut());
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Err(_))));
    }

    #[test]
    fn parts_hoisted_by_a_late_child_are_written_with_its_content() {
        let mut view = pin!(HoistView::new(SuspenseView::new(
            region(1),
            Leaf::new("f"),
            Slow::hoisting(),
            false,
        )));
        assert!(poll_first(view.as_mut()).is_ready());
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "f"));

        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(Some(_)))));
        assert_eq!(fmt_swap(view.as_mut()), "<!--part-->c");
    }
}
