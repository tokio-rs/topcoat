use std::{
    pin::Pin,
    task::{Context, Poll, ready},
};

use topcoat_core::error::Result;

use super::Join;
use crate::{First, Liveness, Swap, View};

/// The bodies of a `for` loop in node position, as one [`View`].
///
/// The bodies are polled together and written in iteration order.
pub struct LoopView<B> {
    bodies: Vec<Pin<Box<B>>>,
    join: Join<Vec<Option<Liveness>>>,
    /// The body whose replacement is written next.
    reported: Option<usize>,
}

impl<B> LoopView<B> {
    /// Creates a loop without bodies.
    #[must_use]
    pub fn new() -> Self {
        Self {
            bodies: Vec::new(),
            join: Join::new(Vec::new()),
            reported: None,
        }
    }

    /// Adds the body of the next iteration.
    ///
    /// The body arrives in its box, so the caller can build it there.
    pub fn push(&mut self, body: Pin<Box<B>>) {
        self.bodies.push(body);
        self.join.push();
    }
}

impl<B> Default for LoopView<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: View> View for LoopView<B> {
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        let this = self.get_mut();
        this.join.poll_first(&mut this.bodies, cx)
    }

    fn fmt_first(self: Pin<&mut Self>) {
        for body in &mut self.get_mut().bodies {
            body.as_mut().fmt_first();
        }
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        let this = self.get_mut();
        let swap = ready!(this.join.poll_swap(&mut this.bodies, cx))?;
        Poll::Ready(Ok(swap.map(|(index, swap)| {
            this.reported = Some(index);
            swap
        })))
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        let this = self.get_mut();
        let index = this
            .reported
            .take()
            .expect("a replacement is written after it was reported");
        this.bodies[index].as_mut().fmt_swap();
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;

    use super::*;
    use crate::internal::testing::{
        Leaf, first_size_hint, fmt_first, fmt_swap, poll_first, poll_swap, region,
    };

    fn looped(bodies: impl IntoIterator<Item = Leaf>) -> LoopView<Leaf> {
        let mut view = LoopView::new();
        for body in bodies {
            view.push(Box::pin(body));
        }
        view
    }

    #[test]
    fn bodies_are_written_in_iteration_order() {
        let mut view = pin!(looped([
            Leaf::new("a").pending(1),
            Leaf::new("b"),
            Leaf::new("c")
        ]));
        assert!(poll_first(view.as_mut()).is_pending());
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "abc");
    }

    #[test]
    fn a_loop_without_bodies_writes_nothing() {
        let mut view = pin!(looped([]));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "");
    }

    #[test]
    fn the_size_hint_of_a_loop_covers_every_body() {
        let mut view = pin!(looped([
            Leaf::new("a").pending(1),
            Leaf::new("bb"),
            Leaf::new("ccc")
        ]));
        assert!(poll_first(view.as_mut()).is_pending());
        assert_eq!(first_size_hint(view.as_mut()), "abbccc".len());
    }

    #[test]
    fn live_bodies_take_turns() {
        let mut view = pin!(looped([
            Leaf::new("a").live(region(1), 2),
            Leaf::new("b"),
            Leaf::new("c").live(region(2), 1),
        ]));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), "abc");

        let mut written = Vec::new();
        while let Poll::Ready(Ok(Some(_))) = poll_swap(view.as_mut()) {
            written.push(fmt_swap(view.as_mut()));
        }
        assert_eq!(written, ["a!", "c!", "a!"]);
    }
}
