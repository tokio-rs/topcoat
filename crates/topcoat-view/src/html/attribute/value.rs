use std::borrow::Cow;

use topcoat_core::context::Cx;

use crate::{
    Attribute, AttributeFragment, AttributeKeyFragment, ClassFragment, Formatter, HtmlContext,
    Rendered, Unescaped,
};

/// A value that can be written as an attribute value.
///
/// Implement this trait to use a type as an attribute value in
/// [`view!`](https://docs.rs/topcoat/latest/topcoat/view/macro.view.html):
///
/// ```rust
/// # use topcoat::{context::Cx, view::{View, component, view}};
/// # #[component]
/// # async fn example(cx: &Cx) -> topcoat::Result<impl View> {
/// # let my_value = "primary";
/// Ok(view! {
///     <div class=(my_value)></div>
/// })
/// # }
/// ```
///
/// For [boolean HTML attributes], a false value must be omitted from the markup entirely.
/// [`attribute_present`](Self::attribute_present) is the hook that makes that decision.
/// The built-in `bool` and `Option<T>` implementations use this so `false` and `None` omit the
/// whole attribute, while `true` renders the attribute with an empty value (`disabled=""`).
///
/// [boolean HTML attributes]: https://developer.mozilla.org/en-US/docs/Glossary/Boolean/HTML
pub trait AttributeValueFragment {
    /// Returns whether the containing attribute should be rendered.
    ///
    /// For [boolean HTML attributes], a false value must be omitted from the markup entirely.
    ///
    /// [boolean HTML attributes]: https://developer.mozilla.org/en-US/docs/Glossary/Boolean/HTML
    fn attribute_present(&self) -> bool;

    /// Returns roughly how many bytes this value takes when written.
    ///
    /// The room for the content is reserved from this number before the
    /// value is written, so it is better too high than too low. The default
    /// suits a short value.
    #[inline]
    fn size_hint(&self) -> usize {
        32
    }

    /// Writes this attribute value.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);

    /// Returns attributes to write next to the attribute that holds this
    /// value.
    ///
    /// They are written before the attribute itself, and also when
    /// [`attribute_present`](Self::attribute_present) omits it. `key` is the
    /// key of the attribute that holds this value. The default returns none.
    #[inline]
    fn extra_attributes<K>(&self, key: &K) -> impl AttributeFragment
    where
        K: AttributeKeyFragment + Clone,
    {
        let _ = key;
        None::<Attribute<K, &str>>
    }
}

/// Implements [`AttributeValueFragment`] for a primitive and for a reference
/// to it.
macro_rules! impl_primitive {
    ($ty:ty, $method:ident) => {
        impl AttributeValueFragment for $ty {
            #[inline]
            fn attribute_present(&self) -> bool {
                true
            }

            // A primitive is written the same way in every position.
            #[inline]
            fn size_hint(&self) -> usize {
                <$ty as crate::NodeFragment>::size_hint(self)
            }

            #[inline]
            fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
                f.$method(self);
            }
        }

        impl AttributeValueFragment for &$ty {
            #[inline]
            fn attribute_present(&self) -> bool {
                (*self).attribute_present()
            }

            #[inline]
            fn size_hint(&self) -> usize {
                <$ty as crate::NodeFragment>::size_hint(self)
            }

            #[inline]
            fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
                (*self).fmt(cx, f);
            }
        }
    };
}

impl_primitive!(char, write_char);
impl_primitive!(i8, write_i8);
impl_primitive!(i16, write_i16);
impl_primitive!(i32, write_i32);
impl_primitive!(i64, write_i64);
impl_primitive!(i128, write_i128);
impl_primitive!(isize, write_isize);
impl_primitive!(u8, write_u8);
impl_primitive!(u16, write_u16);
impl_primitive!(u32, write_u32);
impl_primitive!(u64, write_u64);
impl_primitive!(u128, write_u128);
impl_primitive!(usize, write_usize);
impl_primitive!(f32, write_f32);
impl_primitive!(f64, write_f64);

impl AttributeValueFragment for String {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::AttributeValue.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl AttributeValueFragment for Cow<'static, str> {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::AttributeValue.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl AttributeValueFragment for &str {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::AttributeValue.size_hint(self)
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self);
    }
}

impl AttributeValueFragment for Unescaped<String> {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.0);
    }
}

impl AttributeValueFragment for Unescaped<&'static str> {
    #[inline]
    fn attribute_present(&self) -> bool {
        true
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(self.0);
    }
}

impl AttributeValueFragment for &String {
    #[inline]
    fn attribute_present(&self) -> bool {
        self.as_str().attribute_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        HtmlContext::AttributeValue.size_hint(self)
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        AttributeValueFragment::fmt(self.as_str(), cx, f);
    }
}

impl AttributeValueFragment for bool {
    #[inline]
    fn attribute_present(&self) -> bool {
        *self
    }

    #[inline]
    fn size_hint(&self) -> usize {
        0
    }

    #[inline]
    fn fmt(self, _cx: &Cx, _f: &mut Formatter<'_>) {
        // A true value renders the attribute with an empty value
        // (`disabled=""`), matching the boolean HTML attribute convention.
    }
}

impl AttributeValueFragment for &bool {
    #[inline]
    fn attribute_present(&self) -> bool {
        (*self).attribute_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        0
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        (*self).fmt(cx, f);
    }
}

impl<'b, T: ?Sized> AttributeValueFragment for &&'b T
where
    &'b T: AttributeValueFragment,
{
    #[inline]
    fn attribute_present(&self) -> bool {
        (**self).attribute_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        (**self).size_hint()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        (*self).fmt(cx, f);
    }

    #[inline]
    fn extra_attributes<K>(&self, key: &K) -> impl AttributeFragment
    where
        K: AttributeKeyFragment + Clone,
    {
        (**self).extra_attributes(key)
    }
}

impl<T> AttributeValueFragment for Option<T>
where
    T: AttributeValueFragment,
{
    #[inline]
    fn extra_attributes<K>(&self, key: &K) -> impl AttributeFragment
    where
        K: AttributeKeyFragment + Clone,
    {
        self.as_ref().map(|value| value.extra_attributes(key))
    }

    #[inline]
    fn attribute_present(&self) -> bool {
        self.as_ref()
            .is_some_and(AttributeValueFragment::attribute_present)
    }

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

macro_rules! impl_tuple {
    ($($ty:ident),+) => {
        impl<$($ty),+> AttributeValueFragment for ($($ty,)+)
        where
            $($ty: AttributeValueFragment,)+
        {
            #[inline]
            #[allow(non_snake_case)]
            fn attribute_present(&self) -> bool {
                let ($($ty,)+) = self;
                $($ty.attribute_present())||+
            }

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

/// A captured attribute value.
///
/// The value is escaped when it is captured and written as is afterwards.
/// Reusing it as an attribute value or as a class list entry preserves its
/// output. Its [extra attributes](AttributeValueFragment::extra_attributes)
/// are captured with it, for the key it was captured under.
#[derive(Debug, Default, Clone)]
pub struct AttributeValue {
    value: Option<String>,
    extra: String,
}

impl AttributeValue {
    /// Captures the text `value` writes as an attribute value, and the extra
    /// attributes it asks for under `key`.
    ///
    /// The result is absent when `value` reports that its attribute should
    /// be omitted.
    pub(crate) fn capture<K>(cx: &Cx, key: &K, value: impl AttributeValueFragment) -> Self
    where
        K: AttributeKeyFragment + Clone,
    {
        let mut extra = Rendered::default();
        Formatter::new(&mut extra).attributes(cx, value.extra_attributes(key));
        let value = value.attribute_present().then(|| {
            let mut out = Rendered::default();
            Formatter::new(&mut out).attribute_value(cx, value);
            out.html
        });
        Self {
            value,
            extra: extra.html,
        }
    }

    /// Returns the value that marks its attribute as absent.
    ///
    /// An absent value still replaces an earlier value for the same key, but
    /// its attribute is not rendered.
    #[inline]
    #[must_use]
    pub fn absent() -> Self {
        Self::default()
    }

    /// Returns whether the attribute holding this value should be rendered.
    #[inline]
    #[must_use]
    pub fn is_present(&self) -> bool {
        self.value.is_some()
    }

    /// Returns how many bytes the value takes when written.
    #[inline]
    fn len(&self) -> usize {
        self.value.as_ref().map_or(0, String::len)
    }
}

impl AttributeValueFragment for AttributeValue {
    #[inline]
    fn attribute_present(&self) -> bool {
        self.is_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        AttributeValueFragment::fmt(&self, cx, f);
    }

    #[inline]
    fn extra_attributes<K>(&self, _key: &K) -> impl AttributeFragment
    where
        K: AttributeKeyFragment + Clone,
    {
        CapturedAttributes(&self.extra)
    }
}

impl AttributeValueFragment for &AttributeValue {
    #[inline]
    fn attribute_present(&self) -> bool {
        self.is_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        if let Some(value) = &self.value {
            f.write_str_unescaped(value);
        }
    }

    #[inline]
    fn extra_attributes<K>(&self, _key: &K) -> impl AttributeFragment
    where
        K: AttributeKeyFragment + Clone,
    {
        CapturedAttributes(&self.extra)
    }
}

/// Attributes captured as markup and written as is.
struct CapturedAttributes<'a>(&'a str);

impl AttributeFragment for CapturedAttributes<'_> {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(self.0);
    }
}

/// A captured attribute value written as a single class list entry. An
/// absent value is skipped.
impl ClassFragment for AttributeValue {
    #[inline]
    fn is_present(&self) -> bool {
        AttributeValue::is_present(self)
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        AttributeValueFragment::fmt(&self, cx, f);
    }
}

impl ClassFragment for &AttributeValue {
    #[inline]
    fn is_present(&self) -> bool {
        AttributeValue::is_present(self)
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        AttributeValueFragment::fmt(self, cx, f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capture(value: impl AttributeValueFragment) -> AttributeValue {
        AttributeValue::capture(&Cx::new(), &"key", value)
    }

    /// Returns what `value` writes in attribute value position.
    fn written(value: &AttributeValue) -> String {
        let mut out = Rendered::default();
        Formatter::new(&mut out).attribute_value(&Cx::new(), value);
        out.html
    }

    #[test]
    fn a_value_is_escaped_once() {
        let value = capture("a\"b");
        assert_eq!(written(&value), "a&quot;b");
    }

    #[test]
    fn an_unescaped_value_is_kept_verbatim() {
        let value = capture(Unescaped::new_unchecked("a&quot;b"));
        assert_eq!(written(&value), "a&quot;b");
    }

    #[test]
    fn multiple_parts_are_joined() {
        let value = capture(("a\"", 1, Unescaped::new_unchecked("&")));
        assert_eq!(written(&value), "a&quot;1&");
    }

    #[test]
    fn a_true_boolean_is_present_and_empty() {
        let value = capture(true);
        assert!(value.is_present());
        assert_eq!(written(&value), "");
    }

    #[test]
    fn a_false_boolean_and_none_are_absent() {
        assert!(!capture(false).is_present());
        assert!(!capture(Option::<&str>::None).is_present());
    }

    #[test]
    fn a_captured_value_captures_as_itself() {
        let value = capture("a\"b");
        let again = capture(&value);
        assert_eq!(written(&again), "a&quot;b");
    }

    #[test]
    fn capturing_an_absent_value_stays_absent() {
        assert!(!capture(AttributeValue::absent()).is_present());
    }
}
