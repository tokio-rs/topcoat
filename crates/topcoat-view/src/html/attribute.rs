mod attributes;
mod key;
mod value;

pub use attributes::*;
pub use key::*;
use topcoat_core::context::Cx;
pub use value::*;

use crate::Formatter;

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

/// One or more attributes that can be spread into an element.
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
/// Each attribute must be written with a leading space to separate it from the element name or
/// preceding attributes.
pub trait AttributeFragment {
    /// Returns roughly how many bytes these attributes take when written.
    ///
    /// The room for the content is reserved from this number before the
    /// attributes are written, so it is better too high than too low. The
    /// default suits a single short attribute.
    #[inline]
    fn size_hint(&self) -> usize {
        32
    }

    /// Writes zero or more attributes.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);
}

impl<K, V> AttributeFragment for Attribute<K, V>
where
    K: AttributeKeyFragment + Clone,
    V: AttributeValueFragment,
{
    fn size_hint(&self) -> usize {
        if self.value.attribute_present() {
            // The space before the key, `="` and the closing quote.
            self.key.size_hint() + self.value.size_hint() + 4
        } else {
            0
        }
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.value.extra_attributes(&self.key).fmt(cx, f);
        if self.value.attribute_present() {
            f.write_str_unescaped(" ");
            f.attribute_key(cx, self.key);
            f.write_str_unescaped("=\"");
            f.attribute_value(cx, self.value);
            f.write_str_unescaped("\"");
        }
    }
}

impl<T> AttributeFragment for Option<T>
where
    T: AttributeFragment,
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

impl<T> AttributeFragment for Vec<T>
where
    T: AttributeFragment,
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

impl<'b, T: ?Sized> AttributeFragment for &&'b T
where
    &'b T: AttributeFragment,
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
        impl<$($ty),+> AttributeFragment for ($($ty,)+)
        where
            $($ty: AttributeFragment,)+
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
    use crate::{Rendered, Unescaped};

    fn render(attribute: impl AttributeFragment) -> String {
        let mut out = Rendered::default();
        attribute.fmt(&Cx::new(), &mut Formatter::new(&mut out));
        out.html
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
    fn the_size_hint_covers_the_key_the_value_and_what_is_around_them() {
        let attribute = Attribute::new("id", Unescaped::new_unchecked("main"));
        assert_eq!(attribute.size_hint(), render(attribute).len());
    }

    #[test]
    fn an_absent_attribute_takes_no_room() {
        assert_eq!(Attribute::new("disabled", false).size_hint(), 0);
        assert_eq!(Option::<Attribute<&str, &str>>::None.size_hint(), 0);
    }

    #[test]
    fn the_size_hint_of_several_attributes_is_their_sum() {
        let one = Attribute::new("id", "main").size_hint();
        let two = Attribute::new("class", "wide").size_hint();
        let both = (
            Attribute::new("id", "main"),
            Attribute::new("class", "wide"),
        );
        assert_eq!(both.size_hint(), one + two);
    }

    /// A value that asks for an attribute next to its own.
    struct Live(bool);

    impl AttributeValueFragment for Live {
        fn attribute_present(&self) -> bool {
            self.0
        }

        fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
            f.write_str("on");
        }

        fn extra_attributes<K>(&self, key: &K) -> impl AttributeFragment
        where
            K: AttributeKeyFragment + Clone,
        {
            Attribute::new(("data-live:", key.clone()), "yes")
        }
    }

    #[test]
    fn extra_attributes_are_written_before_the_attribute() {
        assert_eq!(
            render(Attribute::new("hidden", Live(true))),
            " data-live:hidden=\"yes\" hidden=\"on\"",
        );
    }

    #[test]
    fn extra_attributes_are_written_for_an_absent_attribute() {
        assert_eq!(
            render(Attribute::new("hidden", Live(false))),
            " data-live:hidden=\"yes\"",
        );
    }

    #[test]
    fn an_optional_value_keeps_its_extra_attributes() {
        assert_eq!(
            render(Attribute::new("hidden", Some(Live(false)))),
            " data-live:hidden=\"yes\"",
        );
        assert_eq!(render(Attribute::new("hidden", None::<Live>)), "");
    }

    #[test]
    fn a_literal_opening_writes_the_same_as_a_key() {
        for present in [true, false] {
            let mut out = Rendered::default();
            Formatter::new(&mut out).attribute(&Cx::new(), " hidden=\"", "hidden", Live(present));
            assert_eq!(out.html, render(Attribute::new("hidden", Live(present))));
        }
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
