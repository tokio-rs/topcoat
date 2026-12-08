use topcoat_core::context::Cx;

use crate::{Formatter, Unescaped};

/// A value that can be written as an element name.
///
/// Implement this trait to use a type as a dynamic element name in
/// [`view!`](https://docs.rs/topcoat/latest/topcoat/view/macro.view.html):
///
/// ```rust
/// # use topcoat::{context::Cx, view::{View, component, view}};
/// # #[component]
/// # async fn example(cx: &Cx) -> topcoat::Result<impl View> {
/// # let tag_name = "div";
/// Ok(view! {
///     <(tag_name)></(tag_name)>
/// })
/// # }
/// ```
pub trait ElementNameFragment {
    /// Returns roughly how many bytes this name takes when written.
    ///
    /// The room for the content is reserved from this number before the
    /// name is written, so it is better too high than too low. The default
    /// suits a short name.
    #[inline]
    fn size_hint(&self) -> usize {
        32
    }

    /// Writes this element name.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);
}

impl ElementNameFragment for String {
    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl ElementNameFragment for &str {
    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self);
    }
}

impl ElementNameFragment for Unescaped<String> {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.0);
    }
}

impl ElementNameFragment for Unescaped<&'static str> {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(self.0);
    }
}

impl ElementNameFragment for &String {
    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.as_str().fmt(cx, f);
    }
}

impl<'b, T: ?Sized> ElementNameFragment for &&'b T
where
    &'b T: ElementNameFragment,
{
    #[inline]
    fn size_hint(&self) -> usize {
        (**self).size_hint()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        (*self).fmt(cx, f);
    }
}

macro_rules! impl_tuple {
    ($($ty:ident),+) => {
        impl<$($ty),+> ElementNameFragment for ($($ty,)+)
        where
            $($ty: ElementNameFragment,)+
        {
            #[inline]
            #[allow(non_snake_case)]
            fn size_hint(&self) -> usize {
                let ($($ty,)+) = self;
                0 $(+ $ty.size_hint())+
            }

            #[inline]
            #[allow(non_snake_case)]
            fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
                let ($($ty,)+) = self;
                $($ty.fmt(cx, f);)+
            }
        }
    };
}

impl_tuple!(T1);
impl_tuple!(T1, T2);
impl_tuple!(T1, T2, T3);
impl_tuple!(T1, T2, T3, T4);
impl_tuple!(T1, T2, T3, T4, T5);
impl_tuple!(T1, T2, T3, T4, T5, T6);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11);
impl_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12);
