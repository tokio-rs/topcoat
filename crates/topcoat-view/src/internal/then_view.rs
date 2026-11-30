use std::{
    pin::Pin,
    task::{Context, Poll, ready},
};

use pin_project_lite::pin_project;
use topcoat_core::error::Result;

use crate::{Liveness, RegionId, View};

pin_project! {
    /// A [`View`] built from a [`Future`] that resolves to one.
    ///
    /// The view awaits the future first and then polls the view it resolved
    /// to in place. A component invocation becomes one: the component's
    /// body is a future returning its view.
    #[project = ThenViewProj]
    pub enum ThenView<F, V> {
        Future { #[pin] future: F },
        View { #[pin] view: V },
    }
}

impl<F, V> ThenView<F, V>
where
    F: Future<Output = Result<V>>,
{
    #[must_use]
    pub fn new(future: F) -> Self {
        Self::Future { future }
    }

    /// Returns the view the future resolved to.
    ///
    /// # Panics
    ///
    /// Panics if the future has not resolved.
    fn view(self: Pin<&mut Self>) -> Pin<&mut V> {
        match self.project() {
            ThenViewProj::Future { .. } => {
                panic!("used a `ThenView` before its first content was ready")
            }
            ThenViewProj::View { view } => view,
        }
    }
}

impl<F, V> View for ThenView<F, V>
where
    F: Future<Output = Result<V>> + Send,
    V: View,
{
    fn poll_first(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
        loop {
            match self.as_mut().project() {
                ThenViewProj::Future { future } => {
                    let view = ready!(future.poll(cx))?;
                    self.as_mut().set(Self::View { view });
                }
                ThenViewProj::View { view } => return view.poll_first(cx),
            }
        }
    }

    fn fmt_first(self: Pin<&mut Self>) {
        self.view().fmt_first();
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<RegionId>>> {
        self.view().poll_swap(cx)
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        self.view().fmt_swap();
    }
}
