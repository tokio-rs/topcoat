use crate::{
    BoxView, Child, NodeFragment, View,
    internal::{BlockView, LiveView},
};

/// Splits a value in node position into a fragment to write and a view to
/// poll.
///
/// A [`NodeFragment`] value supplies the fragment and an empty view. A view
/// supplies an empty fragment and itself. Both forms keep the node's
/// position in the template.
pub trait NodeClassify {
    /// The fragment written at the position.
    type Fragment: NodeFragment;
    /// The view polled and written at the position.
    type View: View;

    /// Splits the value into its fragment and its view.
    fn classify(self) -> (Self::Fragment, Self::View);
}

impl<T: NodeFragment> NodeClassify for T {
    type Fragment = T;
    type View = ();

    #[inline]
    fn classify(self) -> (Self::Fragment, Self::View) {
        (self, ())
    }
}

/// Implements [`NodeClassify`] for a view type: the view is the view half,
/// and the fragment half is empty.
macro_rules! classify_view {
    ($(#[$doc:meta])* impl<$($param:tt),*> for $ty:ty) => {
        $(#[$doc])*
        impl<$($param),*> NodeClassify for $ty
        where
            $ty: View,
        {
            type Fragment = ();
            type View = Self;

            #[inline]
            fn classify(self) -> (Self::Fragment, Self::View) {
                ((), self)
            }
        }
    };
}

classify_view! {
    impl<'a> for Child<'a>
}

classify_view! {
    impl<'a> for BoxView<'a>
}

classify_view! {
    impl<Fut> for LiveView<Fut>
}

classify_view! {
    impl<Fut> for BlockView<Fut>
}
