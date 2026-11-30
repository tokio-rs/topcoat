mod attributes;
mod collector;
mod key;
mod value;

pub use attributes::*;
pub(crate) use collector::*;
pub use key::*;
use topcoat_core::context::Cx;
pub use value::*;

use crate::{HtmlContext, Formatter};

/// A single HTML attribute.
///
/// The value decides whether the attribute is present. For example, `None`
/// and `false` values omit the attribute.
#[derive(Debug, Clone)]
pub struct Attribute<K, V> {
    key: K,
    value: V,
}

impl<K, V> Attribute<K, V> {
    /// Creates an attribute from a key and value.
    #[inline]
    pub fn new(key: K, value: V) -> Self {
        Self { key, value }
    }
}

/// Converts one or more attributes into view parts.
///
/// Implement this trait to spread a type's attributes into an element in
/// [`view!`](https://docs.rs/topcoat/latest/topcoat/view/macro.view.html):
///
/// ```rust
/// # use topcoat::{context::Cx, view::{Attributes, View, component, view}};
/// # #[component]
/// # async fn example(cx: &Cx) -> topcoat::Result<impl View> {
/// # let my_value = Attributes::new();
/// Ok(view! {
///     <input (my_value)>
/// })
/// # }
/// ```
///
/// The emitted view parts must contain a leading space for each attribute to separate them from
/// the element name or preceding attributes.
pub trait AttributeFragment {
    /// Appends zero or more attributes to the view being built.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);
}

impl<K, V> AttributeFragment for Attribute<K, V>
where
    K: AttributeKeyFragment,
    V: AttributeValueFragment,
{
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        if self.value.attribute_present() {
            f.write_str_unescaped(" ");
            f.in_context(HtmlContext::AttributeKey, |f| {
                self.key.fmt(cx, f);
            });
            f.write_str_unescaped("=\"");
            f.in_context(HtmlContext::AttributeValue, |f| {
                self.value.fmt(cx, f);
            });
            f.write_str_unescaped("\"");
        }
    }
}

impl<T> AttributeFragment for Option<T>
where
    T: AttributeFragment,
{
    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        if let Some(value) = self {
            value.fmt(cx, f);
        }
    }
}

impl<T> AttributeFragment for Vec<T>
where
    T: AttributeFragment,
{
    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        for value in self {
            value.fmt(cx, f);
        }
    }
}

impl<'b, T: ?Sized> AttributeFragment for &&'b T
where
    &'b T: AttributeFragment,
{
    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        (*self).fmt(cx, f);
    }
}

macro_rules! impl_tuple {
    ($($ty:ident),+) => {
        impl<$($ty),+> AttributeFragment for ($($ty,)+)
        where
            $($ty: AttributeFragment,)+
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::internal::Builder;

    fn render(attribute: impl AttributeFragment) -> String {
        let cx = Cx::new();
        Builder::build(&cx, |b| b.attributes(attribute)).render(&cx)
    }

    #[test]
    fn renders_key_and_escaped_value() {
        let rendered = render(Attribute::new("data-x", "a\"b<c"));
        assert_eq!(rendered, " data-x=\"a&quot;b<c\"");
    }

    #[test]
    fn omits_absent_value() {
        assert_eq!(render(Attribute::new("disabled", false)), "");
    }

    #[test]
    fn dynamic_key_is_validated() {
        let rendered = render(Attribute::new(String::from("data-x"), "y"));
        assert_eq!(rendered, " data-x=\"y\"");
    }

    #[test]
    #[should_panic(expected = "invalid attribute key")]
    fn dynamic_key_rejects_breakout() {
        render(Attribute::new(String::from("x onmouseover"), "y"));
    }
}
