use std::{
    ops::DerefMut,
    pin::Pin,
    task::{Context, Poll},
};

use topcoat_core::error::Result;

use crate::{Liveness, RegionId, View};

/// What is known about a list of views that are polled together.
///
/// The owner of the views keeps them and passes the whole list to every
/// poll, in the same order.
#[derive(Debug)]
pub(crate) struct Join<L> {
    /// One entry per view. `None` until the first content of the view is
    /// ready. A live view turns static once it is done changing.
    liveness: L,
    /// The view polled first for the next replacement. It moves past each
    /// view that reported one, so a busy view cannot starve the others.
    next: usize,
}

impl<L> Join<L>
where
    L: AsRef<[Option<Liveness>]> + AsMut<[Option<Liveness>]>,
{
    /// Creates the state for a list of views from one empty entry per view.
    pub(crate) fn new(liveness: L) -> Self {
        Self { liveness, next: 0 }
    }

    /// Returns whether a view can still change.
    pub(crate) fn any_live(&self) -> bool {
        self.liveness.as_ref().contains(&Some(Liveness::Live))
    }

    /// Polls every view whose first content is not ready, and resolves once
    /// none is left.
    pub(crate) fn poll_first<P>(
        &mut self,
        views: &mut [Pin<P>],
        cx: &mut Context<'_>,
    ) -> Poll<Result<Liveness>>
    where
        P: DerefMut,
        P::Target: View,
    {
        let mut waiting = false;
        for (view, liveness) in views.iter_mut().zip(self.liveness.as_mut()) {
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

    /// Polls the live views for a replacement and resolves to the first one
    /// found with the index of its view, or to `None` once every view is
    /// done changing.
    pub(crate) fn poll_swap<P>(
        &mut self,
        views: &mut [Pin<P>],
        cx: &mut Context<'_>,
    ) -> Poll<Result<Option<(usize, RegionId)>>>
    where
        P: DerefMut,
        P::Target: View,
    {
        let len = views.len();
        for offset in 0..len {
            let index = (self.next + offset) % len;
            let liveness = &mut self.liveness.as_mut()[index];
            if *liveness != Some(Liveness::Live) {
                continue;
            }
            match views[index].as_mut().poll_swap(cx) {
                Poll::Ready(Ok(Some(region))) => {
                    self.next = (index + 1) % len;
                    return Poll::Ready(Ok(Some((index, region))));
                }
                Poll::Ready(Ok(None)) => *liveness = Some(Liveness::Static),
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

impl Join<Vec<Option<Liveness>>> {
    /// Adds the entry for one more view at the end of the list.
    pub(crate) fn push(&mut self) {
        self.liveness.push(None);
    }
}
