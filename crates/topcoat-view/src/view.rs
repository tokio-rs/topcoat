use std::{
    future::poll_fn,
    ops::DerefMut,
    pin::{Pin, pin},
    task::{Context, Poll},
};

use topcoat_core::error::Result;

use crate::{RegionId, Rendered};

/// Whether the first content of a view can change afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    /// The content never changes.
    Static,
    /// The content can change.
    Live,
}

/// The first content of a view, ready to be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct First {
    /// Whether the content can change afterwards.
    pub liveness: Liveness,
    /// Roughly how many bytes the content takes.
    ///
    /// The room for the content is reserved from this number, so it is
    /// better too high than too low.
    pub size_hint: usize,
}

/// A replacement for a region, ready to be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swap {
    /// The region the replacement is for.
    pub region: RegionId,
    /// Roughly how many bytes the replacement takes.
    ///
    /// The room for the replacement is reserved from this number, so it is
    /// better too high than too low.
    pub size_hint: usize,
}

/// The return token for a live region's body.
///
/// `emit!` returns a [`Result`] containing this token, so a `live!` body can
/// end with an emission. Constructing the token directly does not emit
/// content. The body must still emit at least once.
#[derive(Debug)]
pub struct EmitToken;

/// A piece of HTML that can keep changing while a response streams.
///
/// A view is used in two alternating steps: polling waits until content is
/// ready, and formatting writes that content. Poll
/// [`poll_first`](Self::poll_first) until it is ready, then call
/// [`fmt_first`](Self::fmt_first) once. If the first content is live, poll
/// [`poll_swap`](Self::poll_swap) and call [`fmt_swap`](Self::fmt_swap)
/// once for every replacement it reports, until it reports `None`.
///
/// The `view!` and `live!` macros build implementations of this trait;
/// application code composes those rather than implementing it by hand.
pub trait View: Send {
    /// Waits until the first content is ready to be written.
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>>;

    /// Writes the first content.
    ///
    /// # Panics
    ///
    /// May panic if the first content is not ready or was written before.
    fn fmt_first(self: Pin<&mut Self>);

    /// Waits until a region of the first content has a replacement ready to
    /// be written and returns it, or `None` when the view is done changing.
    ///
    /// Only meaningful after the first content was written and is live.
    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>>;

    /// Writes the replacement [`poll_swap`](Self::poll_swap) reported last.
    ///
    /// # Panics
    ///
    /// May panic if no replacement is ready or it was written before.
    fn fmt_swap(self: Pin<&mut Self>);
}

/// Methods available on every [`View`].
pub trait ViewExt: View {
    /// Resolves the view's first content and discards the view.
    ///
    /// Later updates from a live view are discarded.
    fn first(self) -> impl Future<Output = Result<Rendered>> + Send
    where
        Self: Sized,
    {
        async move {
            let mut view = pin!(self);
            let first = poll_fn(|cx| view.as_mut().poll_first(cx)).await?;
            Ok(Rendered::capture_with_capacity(first.size_hint, || {
                view.as_mut().fmt_first();
            }))
        }
    }

    /// Resolves the content of a view that has no live updates.
    ///
    /// # Panics
    ///
    /// Panics if the view's first content is live.
    fn single(self) -> impl Future<Output = Result<Rendered>> + Send
    where
        Self: Sized,
    {
        async move {
            let mut view = pin!(self);
            let first = poll_fn(|cx| view.as_mut().poll_first(cx)).await?;
            assert!(
                first.liveness == Liveness::Static,
                "used `.single()` on a View that is live"
            );
            Ok(Rendered::capture_with_capacity(first.size_hint, || {
                view.as_mut().fmt_first();
            }))
        }
    }

    /// Boxes the view to give different view types a common return type.
    ///
    /// Use this when a function returns different `view!` expressions, or
    /// when a recursive component needs a view type with a known size.
    fn boxed<'a>(self) -> BoxView<'a>
    where
        Self: Sized + 'a,
    {
        Box::pin(self)
    }
}

impl<V: View + ?Sized> ViewExt for V {}

/// The empty view: renders nothing and never changes.
impl View for () {
    fn poll_first(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<First>> {
        Poll::Ready(Ok(First {
            liveness: Liveness::Static,
            size_hint: 0,
        }))
    }

    fn fmt_first(self: Pin<&mut Self>) {}

    fn poll_swap(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        Poll::Ready(Ok(None))
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        panic!("the empty view has no replacement to write");
    }
}

/// A [`View`] with its concrete type erased, built with [`ViewExt::boxed`].
pub type BoxView<'a> = Pin<Box<dyn View + 'a>>;

/// A pinned pointer to a view, like a [`BoxView`], forwards to the view it
/// points at.
impl<P> View for Pin<P>
where
    P: DerefMut + Unpin + Send,
    P::Target: View,
{
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<First>> {
        self.get_mut().as_mut().poll_first(cx)
    }

    fn fmt_first(self: Pin<&mut Self>) {
        self.get_mut().as_mut().fmt_first();
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<Swap>>> {
        self.get_mut().as_mut().poll_swap(cx)
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        self.get_mut().as_mut().fmt_swap();
    }
}
