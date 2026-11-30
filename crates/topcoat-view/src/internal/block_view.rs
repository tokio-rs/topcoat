use std::{
    cell::Cell,
    future::poll_fn,
    mem,
    pin::Pin,
    task::{Context, Poll, Waker},
};

use pin_project_lite::pin_project;
use topcoat_core::error::Result;

use crate::{Liveness, RegionId, View};

thread_local! {
    /// The answer of the body polled last on the current thread, until the
    /// view polling it takes it.
    static ANSWER: Cell<Option<Answer>> = const { Cell::new(None) };
}

/// What a paused body tells the [`BlockView`] polling it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Answer {
    /// The first content is ready to be written.
    First(Liveness),
    /// A region has a replacement ready to be written.
    Swap(RegionId),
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

impl<Fut> View for BlockView<Fut>
where
    Fut: Future<Output = Result<()>> + Send,
{
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
        let poll = self.project().body.poll(cx);
        match (poll, ANSWER.take()) {
            (Poll::Pending, None) => Poll::Pending,
            (Poll::Pending, Some(Answer::First(liveness))) => Poll::Ready(Ok(liveness)),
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

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<RegionId>>> {
        let poll = self.project().body.poll(cx);
        match (poll, ANSWER.take()) {
            (Poll::Pending, None) => Poll::Pending,
            (Poll::Pending, Some(Answer::Swap(region))) => Poll::Ready(Ok(Some(region))),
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
