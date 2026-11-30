//! Drives a view by hand, one step at a time.

use std::{future::poll_fn, pin::Pin, task::Poll};

use topcoat::{
    Result,
    view::{Liveness, RegionId, Rendered, View},
};

/// A view driven as the outermost view of a response.
pub struct Root<V> {
    view: Pin<Box<V>>,
}

impl<V: View> Root<V> {
    pub fn new(view: V) -> Self {
        Self {
            view: Box::pin(view),
        }
    }

    /// Writes the first content, which is ready with `liveness`.
    fn write_first(&mut self, liveness: Liveness) -> First {
        First {
            live: liveness == Liveness::Live,
            html: Rendered::capture(|| self.view.as_mut().fmt_first()).html,
        }
    }
}

/// The first content of a [`Root`].
pub struct First {
    pub live: bool,
    pub html: String,
}

/// A replacement of a region of a [`Root`].
pub struct Swap {
    pub region: RegionId,
    pub html: String,
}

/// Waits for the first content of `root` and writes it.
pub async fn first<V: View>(root: &mut Root<V>) -> Result<First> {
    let liveness = poll_fn(|cx| root.view.as_mut().poll_first(cx)).await?;
    Ok(root.write_first(liveness))
}

/// Polls `root` for its first content once and returns the result, including
/// `Pending`.
pub async fn poll_first_once<V: View>(root: &mut Root<V>) -> Poll<Result<First>> {
    let poll = poll_fn(|cx| Poll::Ready(root.view.as_mut().poll_first(cx))).await;
    poll.map_ok(|liveness| root.write_first(liveness))
}

/// Waits for the next replacement of `root` and writes it.
pub async fn next_swap<V: View>(root: &mut Root<V>) -> Result<Option<Swap>> {
    let region = poll_fn(|cx| root.view.as_mut().poll_swap(cx)).await?;
    Ok(region.map(|region| Swap {
        region,
        html: Rendered::capture(|| root.view.as_mut().fmt_swap()).html,
    }))
}
