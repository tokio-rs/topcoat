use std::{future::poll_fn, pin::Pin};

use topcoat_core::error::Result;

use super::{Answer, Join};
use crate::{Liveness, View};

/// The child views of a body.
///
/// The body waits for them with [`ready`](Self::ready), writes each of them
/// at its place with [`fmt`](Self::fmt), and ends with
/// [`updates`](Self::updates).
pub struct Children<'a, const N: usize> {
    views: [Pin<&'a mut (dyn View + 'a)>; N],
    join: Join<[Option<Liveness>; N]>,
}

impl<'a, const N: usize> Children<'a, N> {
    /// Collects the child views of a body.
    #[must_use]
    pub fn new(views: [Pin<&'a mut (dyn View + 'a)>; N]) -> Self {
        Self {
            views,
            join: Join::new([None; N]),
        }
    }

    /// Waits until the first content of every child is ready, then pauses
    /// the body until it is written.
    ///
    /// `own_size_hint` is roughly how many bytes the body writes around its
    /// children.
    ///
    /// # Errors
    ///
    /// Returns the error of the first child that fails.
    pub async fn ready(&mut self, own_size_hint: usize) -> Result<()> {
        let mut first = poll_fn(|cx| self.join.poll_first(&mut self.views, cx)).await?;
        first.size_hint += own_size_hint;
        Answer::First(first).give().await;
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
        while self.join.any_live() {
            Answer::pause().await;
            let swap = poll_fn(|cx| self.join.poll_swap(&mut self.views, cx)).await?;
            let Some((index, swap)) = swap else {
                break;
            };
            Answer::Swap(swap).give().await;
            self.views[index].as_mut().fmt_swap();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{pin::pin, task::Poll};

    use super::*;
    use crate::{
        Rendered,
        internal::{
            BlockView,
            testing::{
                Fails, Leaf, first_size_hint, fmt_first, fmt_swap, poll_first, poll_swap, region,
                swap_size_hint,
            },
        },
    };

    /// A body that writes `[`, its two children separated by `|`, and `]`.
    fn pair<'a>(first: impl View + 'a, second: impl View + 'a) -> impl View + 'a {
        BlockView::new(async move {
            let first = pin!(first);
            let second = pin!(second);
            let mut children = Children::new([first, second]);

            children.ready(3).await?;

            Rendered::write(|f| f.write_str("["));
            children.fmt(0);
            Rendered::write(|f| f.write_str("|"));
            children.fmt(1);
            Rendered::write(|f| f.write_str("]"));

            children.updates().await
        })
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
            children.ready(1).await?;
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

    #[test]
    fn the_size_hint_of_a_body_covers_its_own_content_and_its_children() {
        let inner = pair(Leaf::new("bb").pending(1), Leaf::new("ccc"));
        let mut view = pin!(pair(Leaf::new("a"), inner));
        assert!(poll_first(view.as_mut()).is_pending());
        let written = "[a|[bb|ccc]]".len();
        assert_eq!(first_size_hint(view.as_mut()), written);
    }

    #[test]
    fn a_replacement_keeps_the_size_hint_of_its_child() {
        let mut view = pin!(pair(Leaf::new("a"), Leaf::new("bb").live(region(1), 1)));
        assert!(poll_first(view.as_mut()).is_ready());
        fmt_first(view.as_mut());
        assert_eq!(swap_size_hint(view.as_mut()), "bb!".len());
    }
}
