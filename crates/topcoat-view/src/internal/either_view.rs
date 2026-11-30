use std::{
    pin::Pin,
    task::{Context, Poll},
};

use pin_project_lite::pin_project;
use topcoat_core::error::Result;

use crate::{Liveness, RegionId, View};

pin_project! {
    /// Unifies the branch values of an `if`/`else` or `match` in node
    /// position: the branches build different types, but only the taken one
    /// is driven.
    ///
    /// `match` arms nest `EitherView`s in a balanced tree to give every arm
    /// a distinct position in one type.
    #[project = EitherViewProj]
    pub enum EitherView<A, B> {
        Left { #[pin] view: A },
        Right { #[pin] view: B },
    }
}

impl<A, B> EitherView<A, B> {
    #[must_use]
    pub fn left(view: A) -> Self {
        Self::Left { view }
    }

    #[must_use]
    pub fn right(view: B) -> Self {
        Self::Right { view }
    }
}

impl<A, B> View for EitherView<A, B>
where
    A: View,
    B: View,
{
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
        match self.project() {
            EitherViewProj::Left { view } => view.poll_first(cx),
            EitherViewProj::Right { view } => view.poll_first(cx),
        }
    }

    fn fmt_first(self: Pin<&mut Self>) {
        match self.project() {
            EitherViewProj::Left { view } => view.fmt_first(),
            EitherViewProj::Right { view } => view.fmt_first(),
        }
    }

    fn poll_swap(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Option<RegionId>>> {
        match self.project() {
            EitherViewProj::Left { view } => view.poll_swap(cx),
            EitherViewProj::Right { view } => view.poll_swap(cx),
        }
    }

    fn fmt_swap(self: Pin<&mut Self>) {
        match self.project() {
            EitherViewProj::Left { view } => view.fmt_swap(),
            EitherViewProj::Right { view } => view.fmt_swap(),
        }
    }
}
