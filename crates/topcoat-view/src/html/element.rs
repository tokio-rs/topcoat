use topcoat_core::context::Cx;

use crate::{Formatter, PromotedStr, StaticStr, Unescaped};

/// Converts a value used as an element name into view parts.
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
    /// Appends this element name to the view being built.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);
}

impl ElementNameFragment for String {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl ElementNameFragment for &str {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self);
    }
}

impl ElementNameFragment for Unescaped<String> {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.0);
    }
}

impl ElementNameFragment for Unescaped<&'static str> {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(self.0);
    }
}

impl ElementNameFragment for &String {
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
