use std::borrow::Cow;

#[cfg(feature = "http")]
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use topcoat_core::context::Cx;

use crate::{Formatter, HtmlContext, Rendered, Unescaped};

/// A value that can be written in node position.
///
/// Implement this trait to interpolate a type as content in
/// [`view!`](https://docs.rs/topcoat/latest/topcoat/view/macro.view.html):
///
/// ```rust
/// # use topcoat::{context::Cx, view::{View, component, view}};
/// # #[component]
/// # async fn example(cx: &Cx) -> topcoat::Result<impl View> {
/// # let my_value = "value";
/// Ok(view! {
///     <div>(my_value)</div>
/// })
/// # }
/// ```
pub trait NodeFragment {
    /// Returns roughly how many bytes this value takes when written.
    ///
    /// The room for the content is reserved from this number before the
    /// value is written, so it is better too high than too low. The default
    /// suits a short value.
    #[inline]
    fn size_hint(&self) -> usize {
        32
    }

    /// Writes this value.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);
}

/// Renders nothing.
impl NodeFragment for () {
    #[inline]
    fn size_hint(&self) -> usize {
        0
    }

    #[inline]
    fn fmt(self, _cx: &Cx, _f: &mut Formatter<'_>) {}
}

/// Writes the HTML verbatim and declares its status code and headers.
impl NodeFragment for Rendered {
    #[inline]
    fn size_hint(&self) -> usize {
        self.html.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_rendered(self);
    }
}

/// Implements [`NodeFragment`] for a primitive and for a reference to it.
/// `$size_hint` is the most bytes a value of the type usually takes.
macro_rules! impl_primitive {
    ($ty:ty, $method:ident, $size_hint:expr) => {
        impl NodeFragment for $ty {
            #[inline]
            fn size_hint(&self) -> usize {
                $size_hint
            }

            #[inline]
            fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
                f.$method(self);
            }
        }

        impl NodeFragment for &$ty {
            #[inline]
            fn size_hint(&self) -> usize {
                $size_hint
            }

            #[inline]
            fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
                (*self).fmt(cx, f)
            }
        }
    };
}

impl_primitive!(bool, write_bool, "false".len());
impl_primitive!(char, write_char, "&quot;".len());
impl_primitive!(i8, write_i8, "-128".len());
impl_primitive!(i16, write_i16, "-32768".len());
impl_primitive!(i32, write_i32, "-2147483648".len());
impl_primitive!(i64, write_i64, 20);
impl_primitive!(i128, write_i128, 40);
impl_primitive!(isize, write_isize, 20);
impl_primitive!(u8, write_u8, "255".len());
impl_primitive!(u16, write_u16, "65535".len());
impl_primitive!(u32, write_u32, "4294967295".len());
impl_primitive!(u64, write_u64, 20);
impl_primitive!(u128, write_u128, 39);
impl_primitive!(usize, write_usize, 20);
impl_primitive!(f32, write_f32, 24);
impl_primitive!(f64, write_f64, 24);

impl NodeFragment for String {
    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::Text.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl NodeFragment for Cow<'static, str> {
    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::Text.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl NodeFragment for &str {
    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::Text.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self);
    }
}

impl NodeFragment for Unescaped<String> {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.0);
    }
}

impl NodeFragment for Unescaped<&'static str> {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(self.0);
    }
}

impl NodeFragment for Unescaped<Cow<'static, str>> {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.0);
    }
}

impl NodeFragment for &String {
    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::Text.size_hint(self)
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.as_str().fmt(cx, f);
    }
}

/// Sets the response status code; renders no content.
///
/// Competing status codes resolve by render order: the first one rendered
/// wins. Place a status code before nested content to override whatever the
/// content declares, or after it to provide a fallback. To display a status
/// code as text instead, render one of its accessors, such as
/// [`as_u16`](StatusCode::as_u16).
#[cfg(feature = "http")]
impl NodeFragment for StatusCode {
    #[inline]
    fn size_hint(&self) -> usize {
        0
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_status_code(self);
    }
}

/// Adds response headers; renders no content.
///
/// Competing headers resolve by render order: the first part that mentions a
/// header name provides all of that name's values. Place headers before
/// nested content to override the entries the content declares, or after it
/// to provide fallbacks.
#[cfg(feature = "http")]
impl NodeFragment for HeaderMap {
    #[inline]
    fn size_hint(&self) -> usize {
        0
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_headers(self);
    }
}

/// Adds a single response header; renders no content.
///
/// Equivalent to a [`HeaderMap`] holding just this entry.
#[cfg(feature = "http")]
impl NodeFragment for (HeaderName, HeaderValue) {
    #[inline]
    fn size_hint(&self) -> usize {
        0
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        let (name, value) = self;
        let mut headers = HeaderMap::with_capacity(1);
        headers.insert(name, value);
        headers.fmt(cx, f);
    }
}

impl<'b, T: ?Sized> NodeFragment for &&'b T
where
    &'b T: NodeFragment,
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

impl<T> NodeFragment for Option<T>
where
    T: NodeFragment,
{
    #[inline]
    fn size_hint(&self) -> usize {
        self.as_ref().map_or(0, T::size_hint)
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        if let Some(value) = self {
            value.fmt(cx, f);
        }
    }
}

impl<T> NodeFragment for Vec<T>
where
    T: NodeFragment,
{
    #[inline]
    fn size_hint(&self) -> usize {
        self.iter().map(T::size_hint).sum()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        for value in self {
            value.fmt(cx, f);
        }
    }
}

macro_rules! impl_tuple {
    ($($ty:ident),+) => {
        impl<$($ty),+> NodeFragment for ($($ty,)+)
        where
            $($ty: NodeFragment,)+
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns what `value` writes in node position.
    fn written(value: impl NodeFragment) -> String {
        let mut out = Rendered::default();
        Formatter::new(&mut out).node(&Cx::new(), value);
        out.html
    }

    #[test]
    fn the_size_hint_of_a_number_covers_its_longest_value() {
        assert!(i8::MIN.size_hint() >= written(i8::MIN).len());
        assert!(u64::MAX.size_hint() >= written(u64::MAX).len());
        assert!(i128::MIN.size_hint() >= written(i128::MIN).len());
    }

    #[test]
    fn the_size_hint_of_a_string_grows_with_the_string() {
        let long = "a".repeat(1000);
        assert!(long.as_str().size_hint() >= 1000);
        assert!("a".size_hint() < 1000);
    }

    #[test]
    fn unescaped_content_takes_exactly_its_length() {
        let html = Unescaped::new_unchecked("<b>bold</b>");
        assert_eq!(html.size_hint(), written(html).len());
    }

    #[test]
    fn nothing_takes_no_room() {
        assert_eq!(().size_hint(), 0);
        assert_eq!(Option::<&str>::None.size_hint(), 0);
        assert_eq!(Vec::<&str>::new().size_hint(), 0);
    }

    #[test]
    fn the_size_hint_of_several_values_is_their_sum() {
        let parts = "ab".size_hint() + 7_u8.size_hint();
        assert_eq!(("ab", 7_u8).size_hint(), parts);
        assert_eq!(vec!["ab", "ab"].size_hint(), 2 * "ab".size_hint());
    }
}
