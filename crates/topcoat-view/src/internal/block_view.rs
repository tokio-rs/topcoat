use std::{
    cell::Cell,
    future::{Ready, poll_fn},
    mem,
    pin::Pin,
    task::{Context, Poll, Waker},
};

use pin_project_lite::pin_project;
use topcoat_core::error::Result;

use crate::{First, Liveness, Swap, View};

thread_local! {
    /// The answer of the body polled last on the current thread, until the
    /// view polling it takes it.
    static ANSWER: Cell<Option<Answer>> = const { Cell::new(None) };
}

/// What a paused body tells the [`BlockView`] polling it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Answer {
    /// The first content is ready to be written.
    First(First),
    /// A region has a replacement ready to be written.
    Swap(Swap),
}

impl Answer {
    /// Leaves this answer for the view polling the body and pauses the body
    /// until its next poll.
    pub(crate) async fn give(self) {
        ANSWER.set(Some(self));
        Self::pause().await;
    }

    /// Pauses the body until its next poll without leaving an answer.
    pub(crate) async fn pause() {
        let mut paused = false;
        poll_fn(|_| {
            if mem::replace(&mut paused, true) {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }
}

pin_project! {
    /// A [`View`] written as an async body.
    ///
    /// The body evaluates its values, waits until its content is ready,
    /// writes it, and then passes on replacements. It pauses between these
    /// steps, and each method of the view resumes it for one step.
    pub struct BlockView<Fut> {
        #[pin]
        body: Fut,
    }
}

impl<Fut> BlockView<Fut>
where
    Fut: Future<Output = Result<()>>,
{
    /// Wraps a body.
    pub fn new(body: Fut) -> Self {
        Self { body }
    }
}

impl BlockView<Ready<Result<()>>> {
    /// Makes `view` the whole content of a body.
    ///
    /// The view is driven where it is pinned. Taking it by value would copy
    /// all of it into this future.
    ///
    /// The future resolves once the view is done changing.
    ///
    /// # Errors
    ///
    /// Returns the error of the view.
    pub async fn drive<V: View + ?Sized>(mut view: Pin<&mut V>) -> Result<()> {
        let first = poll_fn(|cx| view.as_mut().poll_first(cx)).await?;
        Answer::First(first).give().await;
        view.as_mut().fmt_first();

        if first.liveness == Liveness::Live {
            loop {
                Answer::pause().await;
                let Some(swap) = poll_fn(|cx| view.as_mut().poll_swap(cx)).await? else {
                    break;
                };
                Answer::Swap(swap).give().await;
                view.as_mut().fmt_swap();
            }
        }
        Ok(())
    }
}

impl<Fut> View for BlockView<Fut>
where
    Fut: Future<Output = Result<()>> + Send,
{
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        let poll = self.project().body.poll(cx);
        match (poll, ANSWER.take()) {
            (Poll::Pending, None) => Poll::Pending,
            (Poll::Pending, Some(Answer::First(first))) => Poll::Ready(Ok(first)),
            (Poll::Ready(Err(error)), _) => Poll::Ready(Err(error)),
            (Poll::Pending, Some(Answer::Swap(_))) | (Poll::Ready(Ok(())), _) => {
                panic!("a view body went on before its first content was ready")
            }
        }
    }

    fn fmt_first(self: Pin<&mut Self>) {
        let poll = self
            .project()
            .body
            .poll(&mut Context::from_waker(Waker::noop()));
        assert!(
            !matches!(poll, Poll::Ready(Err(_))),
            "a view body failed while it wrote its first content"
        );
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        let poll = self.project().body.poll(cx);
        match (poll, ANSWER.take()) {
            (Poll::Pending, None) => Poll::Pending,
            (Poll::Pending, Some(Answer::Swap(swap))) => Poll::Ready(Ok(Some(swap))),
            (Poll::Ready(result), _) => Poll::Ready(result.map(|()| None)),
            (Poll::Pending, Some(Answer::First(_))) => {
                panic!("a view body reported first content a second time")
            }
        }
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        let poll = self
            .project()
            .body
            .poll(&mut Context::from_waker(Waker::noop()));
        assert!(
            poll.is_pending(),
            "a view body finished while it wrote a replacement"
        );
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;

    use super::*;
    use crate::internal::testing::{
        Fails, Leaf, first_size_hint, fmt_first, fmt_swap, poll_first, poll_swap, region,
        swap_size_hint,
    };

    #[test]
    fn a_driven_view_is_the_whole_content_of_its_body() {
        let mut view = pin!(BlockView::new(async {
            BlockView::drive(pin!(Leaf::new("a").pending(1).live(region(1), 1))).await
        }));
        assert!(poll_first(view.as_mut()).is_pending());
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), "a");

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected a replacement from the driven view");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "a!");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn a_driven_view_passes_on_its_size_hints() {
        let mut view = pin!(BlockView::new(async {
            BlockView::drive(pin!(Leaf::new("abc").live(region(1), 1))).await
        }));
        assert_eq!(first_size_hint(view.as_mut()), 3);
        fmt_first(view.as_mut());
        assert_eq!(swap_size_hint(view.as_mut()), 4);
    }

    #[test]
    fn a_driven_static_view_makes_its_body_static() {
        let mut view = pin!(BlockView::new(async {
            BlockView::drive(pin!(Leaf::new("a"))).await
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "a");
    }

    #[test]
    fn a_driven_view_that_fails_fails_its_body() {
        let mut view = pin!(BlockView::new(async {
            BlockView::drive(pin!(Fails)).await
        }));
        assert!(matches!(poll_first(view.as_mut()), Poll::Ready(Err(_))));
    }
}
