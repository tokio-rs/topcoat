use std::{
    cell::RefCell,
    future::{Ready, poll_fn},
    pin::{Pin, pin},
    task::{Context, Poll},
};

use pin_project_lite::pin_project;
use topcoat_core::error::Result;

use crate::{EmitToken, First, Formatter, HoistView, Liveness, RegionId, Rendered, Swap, View};

thread_local! {
    /// The emission handed over by the live body polled on the current
    /// thread, until the view polling it takes it.
    static EMITTED: RefCell<Option<Emission>> = const { RefCell::new(None) };
}

/// Content a live body hands to the view polling it.
#[derive(Debug)]
struct Emission {
    /// The region the content is for.
    region: RegionId,
    content: Rendered,
}

impl Emission {
    /// Hands the emission over and pauses the body until its next poll.
    ///
    /// One emission is handed over per poll of the body. While another one
    /// is waiting to be taken, this one waits its turn.
    async fn give(self) {
        let mut emission = Some(self);
        poll_fn(|cx| {
            let Some(waiting) = emission.take() else {
                return Poll::Ready(());
            };
            EMITTED.with_borrow_mut(|slot| {
                if slot.is_none() {
                    *slot = Some(waiting);
                } else {
                    emission = Some(waiting);
                }
            });
            cx.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
    }
}

pin_project! {
    /// A `live!` region whose body hands over its content through `emit!`.
    ///
    /// The first emission is written in place. If the body goes on after it,
    /// region markers surround that content and later emissions replace it.
    pub struct LiveView<Fut> {
        #[pin]
        body: Fut,
        region: RegionId,
        // Whether the body is still running.
        live: bool,
        // The content written next.
        next: Option<Rendered>,
        // An emission handed over while checking whether the body goes on
        // after its first one.
        early: Option<Emission>,
    }
}

impl<Fut> LiveView<Fut>
where
    Fut: Future<Output = Result<EmitToken>>,
{
    /// Creates a live body whose later emissions replace `region`.
    #[doc(hidden)]
    pub fn new(region: RegionId, body: Fut) -> Self {
        Self {
            body,
            region,
            live: false,
            next: None,
            early: None,
        }
    }

    /// Polls the body once and takes the emission it handed over.
    fn poll_body(
        body: Pin<&mut Fut>,
        cx: &mut Context<'_>,
    ) -> (Poll<Result<EmitToken>>, Option<Emission>) {
        // An emission that is already waiting belongs to an outer live body.
        let outer = EMITTED.take();
        let poll = body.poll(cx);
        (poll, EMITTED.replace(outer))
    }
}

impl LiveView<Ready<Result<EmitToken>>> {
    /// Emits `view` from a live body into `region`.
    ///
    /// The first content of the view is the next emission of the body.
    /// Replacements from the view keep their own regions. The future
    /// resolves once the view is done changing.
    ///
    /// # Errors
    ///
    /// Returns the error of the view, so the body can handle it.
    pub async fn drive<V: View>(region: RegionId, view: V) -> Result<EmitToken> {
        let mut view = pin!(HoistView::new(view));

        let first = poll_fn(|cx| view.as_mut().poll_first(cx)).await?;
        Emission {
            region,
            content: Rendered::capture_with_capacity(first.size_hint, || {
                view.as_mut().fmt_first();
            }),
        }
        .give()
        .await;

        if first.liveness == Liveness::Live {
            while let Some(swap) = poll_fn(|cx| view.as_mut().poll_swap(cx)).await? {
                Emission {
                    region: swap.region,
                    content: Rendered::capture_with_capacity(swap.size_hint, || {
                        view.as_mut().fmt_swap();
                    }),
                }
                .give()
                .await;
            }
        }
        Ok(EmitToken)
    }
}

impl<Fut> View for LiveView<Fut>
where
    Fut: Future<Output = Result<EmitToken>> + Send,
{
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        let mut this = self.project();
        let first = match Self::poll_body(this.body.as_mut(), cx) {
            (Poll::Pending, Some(first)) => first,
            (Poll::Pending, None) => return Poll::Pending,
            (Poll::Ready(Err(error)), _) => return Poll::Ready(Err(error)),
            (Poll::Ready(Ok(_)), _) => panic!("a live body finished without emitting"),
        };

        // Only another poll tells whether the body goes on after its first
        // emission.
        let (poll, early) = Self::poll_body(this.body, cx);
        if let Poll::Ready(Err(error)) = poll {
            return Poll::Ready(Err(error));
        }
        *this.live = poll.is_pending();
        let content = first.content.html.len();
        *this.next = Some(first.content);
        *this.early = early;
        Poll::Ready(Ok(if *this.live {
            First {
                liveness: Liveness::Live,
                size_hint: content + Formatter::REGION_MARKERS_LEN,
            }
        } else {
            First {
                liveness: Liveness::Static,
                size_hint: content,
            }
        }))
    }

    fn fmt_first(self: Pin<&mut Self>) {
        let this = self.project();
        let content = this
            .next
            .take()
            .expect("the first content is written once, after it is ready");
        let (region, live) = (*this.region, *this.live);
        Rendered::write(|f| {
            if live {
                f.write_region_start(region);
            }
            f.write_rendered(content);
            if live {
                f.write_region_end(region);
            }
        });
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        let this = self.project();
        if !*this.live {
            return Poll::Ready(Ok(None));
        }

        let emission = match this.early.take() {
            Some(emission) => emission,
            None => match Self::poll_body(this.body, cx) {
                (Poll::Pending, Some(emission)) => emission,
                (Poll::Pending, None) => return Poll::Pending,
                (Poll::Ready(result), _) => {
                    *this.live = false;
                    return Poll::Ready(result.map(|_| None));
                }
            },
        };
        let swap = Swap {
            region: emission.region,
            size_hint: emission.content.html.len(),
        };
        *this.next = Some(emission.content);
        Poll::Ready(Ok(Some(swap)))
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        let content = self
            .project()
            .next
            .take()
            .expect("a replacement is written once, after it was reported");
        Rendered::write(|f| f.write_rendered(content));
    }
}

#[cfg(test)]
mod tests {
    use futures_util::future::join;
    use topcoat_core::error::Error;

    use super::*;
    use crate::{
        Hoist,
        internal::testing::{
            Fails, Leaf, first_size_hint, fmt_first, fmt_swap, marked, poll_first, poll_swap,
            region, swap_size_hint,
        },
    };

    /// Emits `view` into the region of the live views under test.
    fn emit(view: impl View) -> impl Future<Output = Result<EmitToken>> {
        LiveView::drive(region(1), view)
    }

    /// Is pending for `polls` polls.
    async fn wait(mut polls: usize) {
        poll_fn(|_| {
            if polls == 0 {
                Poll::Ready(())
            } else {
                polls -= 1;
                Poll::Pending
            }
        })
        .await;
    }

    /// A view with the content `a` that hoists a comment when polled.
    struct Hoists;

    impl View for Hoists {
        fn poll_first(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<First>> {
            Hoist::write(|f| f.write_comment(|f| f.write_str("part")));
            Poll::Ready(Ok(First {
                liveness: Liveness::Static,
                size_hint: 1,
            }))
        }

        fn fmt_first(self: Pin<&mut Self>) {
            Rendered::write(|f| f.write_str("a"));
        }

        fn poll_swap(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
            Poll::Ready(Ok(None))
        }

        fn fmt_swap(self: Pin<&mut Self>) {}
    }

    #[test]
    fn a_body_that_emits_once_is_static() {
        let mut view = pin!(LiveView::new(region(1), async {
            emit(Leaf::new("a")).await
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "a");
    }

    #[test]
    fn a_later_emission_replaces_the_region() {
        let mut view = pin!(LiveView::new(region(1), async {
            emit(Leaf::new("a")).await?;
            wait(1).await;
            emit(Leaf::new("b")).await
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "a"));

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the second emission");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "b");

        // A finished body is not polled again.
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn the_size_hints_are_the_sizes_of_the_emissions() {
        let mut view = pin!(LiveView::new(region(1), async {
            emit(Leaf::new("aa")).await?;
            wait(1).await;
            emit(Leaf::new("bbb")).await
        }));
        assert_eq!(
            first_size_hint(view.as_mut()),
            marked(region(1), "aa").len()
        );
        fmt_first(view.as_mut());
        assert_eq!(swap_size_hint(view.as_mut()), "bbb".len());
    }

    #[test]
    fn an_emission_ready_right_after_the_first_is_delivered() {
        let mut view = pin!(LiveView::new(region(1), async {
            emit(Leaf::new("a")).await?;
            emit(Leaf::new("b")).await
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "a"));

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the second emission");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "b");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn replacements_of_an_emitted_view_keep_their_region() {
        let mut view = pin!(LiveView::new(region(1), async {
            emit(Leaf::new("a").live(region(2), 1)).await
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "a"));

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected a replacement from the emitted view");
        };
        assert_eq!(reported, region(2));
        assert_eq!(fmt_swap(view.as_mut()), "a!");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn joined_emissions_both_arrive() {
        let mut view = pin!(LiveView::new(region(1), async {
            let (a, b) = join(emit(Leaf::new("a")), emit(Leaf::new("b"))).await;
            a?;
            b
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "a"));

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the second emission");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "b");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn a_live_view_in_an_emission_keeps_its_emissions_to_itself() {
        // The emission `a` is waiting to be taken while the inner live view
        // is polled.
        let mut view = pin!(LiveView::new(region(1), async {
            let inner = LiveView::new(region(2), async {
                LiveView::drive(region(2), Leaf::new("x")).await
            });
            let (a, b) = join(emit(Leaf::new("a")), emit(inner)).await;
            a?;
            b
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "a"));

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected the emission of the inner live view");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "x");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn a_body_that_fails_before_emitting_fails_the_view() {
        let mut view = pin!(LiveView::new(region(1), async { emit(Fails).await }));
        assert!(matches!(poll_first(view.as_mut()), Poll::Ready(Err(_))));
    }

    #[test]
    fn a_body_that_fails_right_after_its_first_emission_fails_the_view() {
        let mut view = pin!(LiveView::new(region(1), async {
            emit(Leaf::new("a")).await?;
            Err(Error::msg("boom"))
        }));
        assert!(matches!(poll_first(view.as_mut()), Poll::Ready(Err(_))));
    }

    #[test]
    fn a_body_that_fails_later_fails_the_view() {
        let mut view = pin!(LiveView::new(region(1), async {
            emit(Leaf::new("a")).await?;
            wait(1).await;
            emit(Fails).await
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        fmt_first(view.as_mut());
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Err(_))));
    }

    #[test]
    #[should_panic(expected = "emitting")]
    fn a_body_that_finishes_without_emitting_panics() {
        let mut view = pin!(LiveView::new(region(1), async { Ok(EmitToken) }));
        let _ = poll_first(view.as_mut());
    }

    #[test]
    fn parts_hoisted_by_an_emission_are_written_with_its_content() {
        let mut view = pin!(HoistView::new(LiveView::new(region(1), async {
            let token = emit(Hoists).await?;
            wait(1).await;
            Ok(token)
        })));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        // The part is inside the region, so it is replaced with the content
        // it belongs to.
        assert_eq!(fmt_first(view.as_mut()), marked(region(1), "<!--part-->a"));
    }
}
