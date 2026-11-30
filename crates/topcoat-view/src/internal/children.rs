use std::{
    future::poll_fn,
    pin::Pin,
    task::{Context, Poll},
};

use topcoat_core::error::Result;

use super::Answer;
use crate::{Liveness, RegionId, View};

/// The child views of a body.
///
/// The body waits for them with [`ready`](Self::ready), writes each of them
/// at its place with [`fmt`](Self::fmt), and ends with
/// [`updates`](Self::updates).
pub struct Children<'a, const N: usize> {
    views: [Pin<&'a mut (dyn View + 'a)>; N],
    /// `None` until the first content of the child is ready. A live child
    /// turns static once it is done changing.
    liveness: [Option<Liveness>; N],
    /// The child polled first for the next replacement. It moves past each
    /// child that reported one, so a busy child cannot starve the others.
    next: usize,
}

impl<'a, const N: usize> Children<'a, N> {
    /// Collects the child views of a body.
    #[must_use]
    pub fn new(views: [Pin<&'a mut (dyn View + 'a)>; N]) -> Self {
        Self {
            views,
            liveness: [None; N],
            next: 0,
        }
    }

    /// Waits until the first content of every child is ready, then pauses
    /// the body until it is written.
    ///
    /// # Errors
    ///
    /// Returns the error of the first child that fails.
    pub async fn ready(&mut self) -> Result<()> {
        let liveness = poll_fn(|cx| self.poll_first(cx)).await?;
        Answer::First(liveness).give().await;
        Ok(())
    }

    /// Writes the first content of the child at `index`.
    pub fn fmt(&mut self, index: usize) {
        self.views[index].as_mut().fmt_first();
    }

    /// Passes on the replacements of the live children, one at a time,
    /// until every child is done changing.
    ///
    /// # Errors
    ///
    /// Returns the error of the first child that fails.
    pub async fn updates(&mut self) -> Result<()> {
        while self.any_live() {
            Answer::pause().await;
            let Some((index, region)) = poll_fn(|cx| self.poll_swap(cx)).await? else {
                break;
            };
            Answer::Swap(region).give().await;
            self.views[index].as_mut().fmt_swap();
        }
        Ok(())
    }

    /// Returns whether a child can still change.
    fn any_live(&self) -> bool {
        self.liveness.contains(&Some(Liveness::Live))
    }

    /// Polls every child whose first content is not ready, and resolves
    /// once none is left.
    fn poll_first(&mut self, cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
        let mut waiting = false;
        for (view, liveness) in self.views.iter_mut().zip(&mut self.liveness) {
            if liveness.is_none() {
                match view.as_mut().poll_first(cx) {
                    Poll::Ready(Ok(ready)) => *liveness = Some(ready),
                    Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                    Poll::Pending => waiting = true,
                }
            }
        }
        if waiting {
            Poll::Pending
        } else if self.any_live() {
            Poll::Ready(Ok(Liveness::Live))
        } else {
            Poll::Ready(Ok(Liveness::Static))
        }
    }

    /// Polls the live children for a replacement and resolves to the first
    /// one found with the index of its child, or to `None` once every child
    /// is done changing.
    fn poll_swap(&mut self, cx: &mut Context<'_>) -> Poll<Result<Option<(usize, RegionId)>>> {
        for offset in 0..N {
            let index = (self.next + offset) % N;
            if self.liveness[index] != Some(Liveness::Live) {
                continue;
            }
            match self.views[index].as_mut().poll_swap(cx) {
                Poll::Ready(Ok(Some(region))) => {
                    self.next = (index + 1) % N;
                    return Poll::Ready(Ok(Some((index, region))));
                }
                Poll::Ready(Ok(None)) => self.liveness[index] = Some(Liveness::Static),
                Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                Poll::Pending => {}
            }
        }
        if self.any_live() {
            Poll::Pending
        } else {
            Poll::Ready(Ok(None))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{pin::pin, task::Waker};

    use topcoat_core::{
        error::Error,
        identity::{Identity, SiteKey},
    };

    use super::*;
    use crate::{Rendered, internal::BlockView};

    fn region(ordinal: u32) -> RegionId {
        RegionId::new(Identity::ROOT, SiteKey::new(file!(), 0, 0, ordinal))
    }

    /// A view that writes `text`, and `text` followed by `!` for each of
    /// its replacements.
    struct Leaf {
        text: &'static str,
        /// The polls that return pending before the first content is ready.
        pending: usize,
        /// The replacements left, or `None` for a static leaf.
        replacements: Option<usize>,
        region: RegionId,
    }

    impl Leaf {
        fn new(text: &'static str) -> Self {
            Self {
                text,
                pending: 0,
                replacements: None,
                region: region(0),
            }
        }

        fn pending(mut self, polls: usize) -> Self {
            self.pending = polls;
            self
        }

        fn live(mut self, region: RegionId, replacements: usize) -> Self {
            self.region = region;
            self.replacements = Some(replacements);
            self
        }
    }

    impl View for Leaf {
        fn poll_first(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
            if self.pending > 0 {
                self.pending -= 1;
                return Poll::Pending;
            }
            Poll::Ready(Ok(match self.replacements {
                Some(_) => Liveness::Live,
                None => Liveness::Static,
            }))
        }

        fn fmt_first(self: Pin<&mut Self>) {
            Rendered::write(|f| f.write_str(self.text));
        }

        fn poll_swap(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Result<Option<RegionId>>> {
            match &mut self.replacements {
                Some(left) if *left > 0 => {
                    *left -= 1;
                    Poll::Ready(Ok(Some(self.region)))
                }
                _ => Poll::Ready(Ok(None)),
            }
        }

        fn fmt_swap(self: Pin<&mut Self>) {
            Rendered::write(|f| {
                f.write_str(self.text);
                f.write_str("!");
            });
        }
    }

    /// A view that fails.
    struct Fails;

    impl View for Fails {
        fn poll_first(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
            Poll::Ready(Err(Error::msg("boom")))
        }

        fn fmt_first(self: Pin<&mut Self>) {}

        fn poll_swap(
            self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Result<Option<RegionId>>> {
            Poll::Ready(Ok(None))
        }

        fn fmt_swap(self: Pin<&mut Self>) {}
    }

    /// A body that writes `[`, its two children separated by `|`, and `]`.
    fn pair<'a>(first: impl View + 'a, second: impl View + 'a) -> impl View + 'a {
        BlockView::new(async move {
            let first = pin!(first);
            let second = pin!(second);
            let mut children = Children::new([first, second]);

            children.ready().await?;

            Rendered::write(|f| f.write_str("["));
            children.fmt(0);
            Rendered::write(|f| f.write_str("|"));
            children.fmt(1);
            Rendered::write(|f| f.write_str("]"));

            children.updates().await
        })
    }

    fn poll_first(view: Pin<&mut impl View>) -> Poll<Result<Liveness>> {
        view.poll_first(&mut Context::from_waker(Waker::noop()))
    }

    fn poll_swap(view: Pin<&mut impl View>) -> Poll<Result<Option<RegionId>>> {
        view.poll_swap(&mut Context::from_waker(Waker::noop()))
    }

    fn fmt_first(mut view: Pin<&mut impl View>) -> String {
        Rendered::capture(|| view.as_mut().fmt_first()).html
    }

    fn fmt_swap(mut view: Pin<&mut impl View>) -> String {
        Rendered::capture(|| view.as_mut().fmt_swap()).html
    }

    #[test]
    fn a_body_writes_its_children_at_their_places() {
        let mut view = pin!(pair(Leaf::new("a"), Leaf::new("b")));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "[a|b]");
    }

    #[test]
    fn a_body_without_children_is_ready_at_once() {
        let mut view = pin!(BlockView::new(async {
            let mut children = Children::new([]);
            children.ready().await?;
            Rendered::write(|f| f.write_str("a"));
            children.updates().await
        }));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "a");
    }

    #[test]
    fn a_body_is_ready_once_every_child_is() {
        let mut view = pin!(pair(Leaf::new("a").pending(2), Leaf::new("b").pending(1)));
        assert!(poll_first(view.as_mut()).is_pending());
        assert!(poll_first(view.as_mut()).is_pending());
        assert!(poll_first(view.as_mut()).is_ready());
        assert_eq!(fmt_first(view.as_mut()), "[a|b]");
    }

    #[test]
    fn a_failing_child_fails_the_body() {
        let mut view = pin!(pair(Leaf::new("a").pending(1), Fails));
        assert!(matches!(poll_first(view.as_mut()), Poll::Ready(Err(_))));
    }

    #[test]
    fn a_nested_body_is_written_inside_its_parent() {
        let inner = pair(Leaf::new("b").pending(1), Leaf::new("c"));
        let mut view = pin!(pair(Leaf::new("a"), inner));
        assert!(poll_first(view.as_mut()).is_pending());
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Static))
        ));
        assert_eq!(fmt_first(view.as_mut()), "[a|[b|c]]");
    }

    #[test]
    fn a_body_passes_on_the_replacements_of_a_live_child() {
        let live = Leaf::new("b").live(region(1), 2);
        let mut view = pin!(pair(Leaf::new("a"), live));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), "[a|b]");

        for _ in 0..2 {
            let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
                panic!("expected a replacement");
            };
            assert_eq!(reported, region(1));
            assert_eq!(fmt_swap(view.as_mut()), "b!");
        }
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn a_nested_body_passes_on_the_replacements_of_its_live_child() {
        let inner = pair(Leaf::new("b").live(region(1), 1), Leaf::new("c"));
        let mut view = pin!(pair(Leaf::new("a"), inner));
        assert!(matches!(
            poll_first(view.as_mut()),
            Poll::Ready(Ok(Liveness::Live))
        ));
        assert_eq!(fmt_first(view.as_mut()), "[a|[b|c]]");

        let Poll::Ready(Ok(Some(reported))) = poll_swap(view.as_mut()) else {
            panic!("expected a replacement");
        };
        assert_eq!(reported, region(1));
        assert_eq!(fmt_swap(view.as_mut()), "b!");
        assert!(matches!(poll_swap(view.as_mut()), Poll::Ready(Ok(None))));
    }

    #[test]
    fn live_children_take_turns() {
        let a = Leaf::new("a").live(region(1), 2);
        let b = Leaf::new("b").live(region(2), 2);
        let mut view = pin!(pair(a, b));
        assert!(poll_first(view.as_mut()).is_ready());
        fmt_first(view.as_mut());

        let mut written = Vec::new();
        while let Poll::Ready(Ok(Some(_))) = poll_swap(view.as_mut()) {
            written.push(fmt_swap(view.as_mut()));
        }
        assert_eq!(written, ["a!", "b!", "a!", "b!"]);
    }
}
