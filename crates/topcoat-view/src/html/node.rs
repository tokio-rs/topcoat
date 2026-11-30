use std::borrow::Cow;

#[cfg(feature = "http")]
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use topcoat_core::context::Cx;

use crate::{Formatter, Rendered, Unescaped};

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
    /// Writes this value.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);
}

/// Renders nothing.
impl NodeFragment for () {
    #[inline]
    fn fmt(self, _cx: &Cx, _f: &mut Formatter<'_>) {}
}

/// Writes the HTML verbatim and declares its status code and headers.
impl NodeFragment for Rendered {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.html);
        #[cfg(feature = "http")]
        {
            if let Some(status_code) = self.status_code {
                f.write_status_code(status_code);
            }
            f.write_headers(self.headers);
        }
    }
}

macro_rules! impl_primitive {
    ($ty:ty, $method:ident) => {
        impl NodeFragment for $ty {
            #[inline]
            fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
                f.$method(self);
            }
        }
    };
    ($ty:ty, $method:ident, ref) => {
        impl_primitive!($ty, $method);

        impl NodeFragment for &$ty {
            #[inline]
            fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
                (*self).fmt(cx, f)
            }
        }
    };
}

impl_primitive!(bool, write_bool, ref);
impl_primitive!(char, write_char, ref);
impl_primitive!(i8, write_i8, ref);
impl_primitive!(i16, write_i16, ref);
impl_primitive!(i32, write_i32, ref);
impl_primitive!(i64, write_i64, ref);
impl_primitive!(i128, write_i128, ref);
impl_primitive!(isize, write_isize, ref);
impl_primitive!(u8, write_u8, ref);
impl_primitive!(u16, write_u16, ref);
impl_primitive!(u32, write_u32, ref);
impl_primitive!(u64, write_u64, ref);
impl_primitive!(u128, write_u128, ref);
impl_primitive!(usize, write_usize, ref);
impl_primitive!(f32, write_f32, ref);
impl_primitive!(f64, write_f64, ref);

impl NodeFragment for String {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl NodeFragment for Cow<'static, str> {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl NodeFragment for &str {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self);
    }
}

impl NodeFragment for Unescaped<String> {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.0);
    }
}

impl NodeFragment for Unescaped<&'static str> {
    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(self.0);
    }
}

impl NodeFragment for &String {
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
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_headers(self);
    }
}

/// Adds a single response header; renders no content.
///
/// Equivalent to a [`HeaderMap`] holding just this entry.
#[cfg(feature = "http")]
impl NodeFragment for (HeaderName, HeaderValue) {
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
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        (*self).fmt(cx, f);
    }
}

impl<T> NodeFragment for Option<T>
where
    T: NodeFragment,
{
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
