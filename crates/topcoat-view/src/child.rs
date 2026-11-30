use std::{
    pin::Pin,
    task::{Context, Poll},
};

use topcoat_core::error::Result;

use crate::{
    BoxView, Liveness, RegionId, View,
    internal::{BlockView, LiveView},
};

/// Child content passed to a component.
///
/// Interpolate this value into the component's template to render the
/// children there. They render concurrently with the surrounding content.
/// Children that are never rendered do not run.
pub struct Child<'a> {
    repr: Repr<'a>,
}

/// Where child content lives.
enum Repr<'a> {
    /// In a view the caller keeps.
    Borrowed(Pin<&'a mut (dyn View + 'a)>),
    /// In a view the child owns.
    Boxed(BoxView<'a>),
}

impl<'a> Child<'a> {
    /// Wraps a view as a component's child content.
    #[must_use]
    pub fn new(view: impl View + 'a) -> Self {
        Self {
            repr: Repr::Boxed(Box::pin(view)),
        }
    }

    /// Wraps a view the caller keeps as a component's child content.
    #[doc(hidden)]
    #[must_use]
    pub fn borrowed(view: Pin<&'a mut (dyn View + 'a)>) -> Self {
        Self {
            repr: Repr::Borrowed(view),
        }
    }

    /// Returns the wrapped view.
    fn view(self: Pin<&mut Self>) -> Pin<&mut (dyn View + 'a)> {
        match &mut self.get_mut().repr {
            Repr::Borrowed(view) => view.as_mut(),
            Repr::Boxed(view) => view.as_mut(),
        }
    }
}

/// No child content: renders nothing, like a component invoked without
/// children.
impl Default for Child<'_> {
    fn default() -> Self {
        Self::new(())
    }
}

/// An already boxed view becomes child content without boxing again.
impl<'a> From<BoxView<'a>> for Child<'a> {
    fn from(view: BoxView<'a>) -> Self {
        Self {
            repr: Repr::Boxed(view),
        }
    }
}

/// Implements the conversion from a view type into child content, so a
/// view-typed prop declared as `Child` accepts the type through `#[into]`.
macro_rules! child_from_view {
    ($(#[$doc:meta])* impl<$($param:tt),*> for $ty:ty) => {
        $(#[$doc])*
        impl<'a, $($param),*> From<$ty> for Child<'a>
        where
            $ty: View + 'a,
        {
            fn from(view: $ty) -> Self {
                Self::new(view)
            }
        }
    };
}

child_from_view! {
    /// A `live!` region passes as child content.
    impl<Fut> for LiveView<Fut>
}

child_from_view! {
    /// A `view!` template passes as child content.
    impl<Fut> for BlockView<Fut>
}

/// Child content forwards to the view it wraps.
impl View for Child<'_> {
    fn poll_first(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<Liveness>> {
        self.view().poll_first(cx)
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
