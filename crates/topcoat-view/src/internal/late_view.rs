use std::{
    pin::Pin,
    task::{Context, Poll, ready},
};

use pin_project_lite::pin_project;
use topcoat_core::error::Result;

use crate::{First, HoistView, Liveness, RegionId, Swap, View};

pin_project! {
    /// A [`View`] whose first content may be ready only after the content
    /// around it was written.
    ///
    /// Polled for a replacement before its first content was written, it
    /// reports its region once that content is ready, and writes the content
    /// as the replacement. Parts hoisted while the view is polled are
    /// written ahead of its own content.
    pub(crate) struct LateView<V> {
        #[pin]
        view: HoistView<V>,
        region: RegionId,
        stage: Stage,
    }
}

impl<V: View> LateView<V> {
    /// Wraps `view`, whose first content replaces `region` when it is late.
    pub(crate) fn new(region: RegionId, view: V) -> Self {
        Self {
            view: HoistView::new(view),
            region,
            stage: Stage::Pending,
        }
    }
}

impl<V: View> View for LateView<V> {
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        let this = self.project();
        let first = ready!(this.view.poll_first(cx))?;
        *this.stage = Stage::Shown(first.liveness);
        Poll::Ready(Ok(first))
    }

    fn fmt_first(self: Pin<&mut Self>) {
        self.project().view.fmt_first();
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        let this = self.project();
        match *this.stage {
            Stage::Pending => {
                let first = ready!(this.view.poll_first(cx))?;
                *this.stage = Stage::Arrived(first.liveness);
                Poll::Ready(Ok(Some(Swap {
                    region: *this.region,
                    size_hint: first.size_hint,
                })))
            }
            Stage::Arrived(_) => {
                panic!("polled a view for a replacement before the last one was written")
            }
            Stage::Shown(Liveness::Live) => {
                let swap = ready!(this.view.poll_swap(cx))?;
                if swap.is_none() {
                    *this.stage = Stage::Shown(Liveness::Static);
                }
                Poll::Ready(Ok(swap))
            }
            Stage::Shown(Liveness::Static) => Poll::Ready(Ok(None)),
        }
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        let this = self.project();
        match *this.stage {
            Stage::Pending => panic!("wrote a replacement before one was ready"),
            Stage::Arrived(liveness) => {
                this.view.fmt_first();
                *this.stage = Stage::Shown(liveness);
            }
            Stage::Shown(_) => this.view.fmt_swap(),
        }
    }
}

/// How far a [`LateView`] has come.
#[derive(Debug, Clone, Copy)]
enum Stage {
    /// The first content is not ready.
    Pending,
    /// The first content is ready and is the next replacement.
    Arrived(Liveness),
    /// The first content is shown.
    Shown(Liveness),
}

#[cfg(test)]
mod tests {
    use std::pin::pin;

    use super::*;
    use crate::{
        Rendered,
        internal::testing::{
            Leaf, fmt_first, fmt_swap, poll_first, poll_swap, region, swap_size_hint,
        },
    };

    /// A view whose content never changes. It panics when asked for a
    /// replacement.
    struct Settled;

    impl View for Settled {
        fn poll_first(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<First>> {
            Poll::Ready(Ok(First {
                liveness: Liveness::Static,
                size_hint: 1,
            }))
        }

        fn fmt_first(self: Pin<&mut Self>) {
            Rendered::write(|f| f.write_str("a"));
        }

        fn poll_swap(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
            panic!("a settled view has no replacements");
        }

        fn fmt_swap(self: Pin<&mut Self>) {
            panic!("a settled view has no replacements");
        }
    }

    #[test]
    fn a_view_in_time_behaves_like_itself() {
        let mut view = pin!(LateView::new(region(1), Leaf::new("a").live(region(2), 1)));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), "a");

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected a replacement");
        };
        assert_eq!(reported, region(2));
        assert_eq!(fmt_swap(view.as_mut()), "a!");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn the_first_content_of_a_late_view_replaces_its_region() {
        let mut view = pin!(LateView::new(region(1), Leaf::new("a").pending(1)));
        assert!(poll_swap(view.as_mut()).is_pending());

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the first content as a replacement");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "a");
    }

    #[test]
    fn a_late_first_content_keeps_its_size_hint_as_a_replacement() {
        let mut view = pin!(LateView::new(region(1), Leaf::new("abc")));
        assert_eq!(swap_size_hint(view.as_mut()), 3);
    }

    #[test]
    fn a_late_live_view_passes_on_its_own_replacements() {
        let mut view = pin!(LateView::new(region(1), Leaf::new("a").live(region(2), 1)));
        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the first content as a replacement");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "a");

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected a replacement");
        };
        assert_eq!(reported, region(2));
        assert_eq!(fmt_swap(view.as_mut()), "a!");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn a_late_settled_view_is_not_asked_for_replacements() {
        let mut view = pin!(LateView::new(region(1), Settled));
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(Some(_)))));
        assert_eq!(fmt_swap(view.as_mut()), "a");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }
}
