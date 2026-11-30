use std::borrow::Borrow;

use topcoat_core::context::Cx;

use crate::{Formatter, Rendered, Unescaped};

/// A value that can be written as an attribute key.
///
/// Implement this trait to use a type as a dynamic attribute name in
/// [`view!`](https://docs.rs/topcoat/latest/topcoat/view/macro.view.html):
///
/// ```rust
/// # use topcoat::{context::Cx, view::{View, component, view}};
/// # #[component]
/// # async fn example(cx: &Cx) -> topcoat::Result<impl View> {
/// # let my_key = "data-state";
/// Ok(view! {
///     <div (my_key)="value"></div>
/// })
/// # }
/// ```
pub trait AttributeKeyFragment {
    /// Returns roughly how many bytes this key takes when written.
    ///
    /// The room for the content is reserved from this number before the key
    /// is written, so it is better too high than too low. The default suits
    /// a short key.
    #[inline]
    fn size_hint(&self) -> usize {
        32
    }

    /// Writes this attribute key.
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>);
}

impl AttributeKeyFragment for String {
    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(&self);
    }
}

impl AttributeKeyFragment for &str {
    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self);
    }
}

impl AttributeKeyFragment for Unescaped<String> {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.0);
    }
}

impl AttributeKeyFragment for Unescaped<&'static str> {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(self.0);
    }
}

impl AttributeKeyFragment for &String {
    #[inline]
    fn size_hint(&self) -> usize {
        self.len()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.as_str().fmt(cx, f);
    }
}

impl<'b, T: ?Sized> AttributeKeyFragment for &&'b T
where
    &'b T: AttributeKeyFragment,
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
        impl<$($ty),+> AttributeKeyFragment for ($($ty,)+)
        where
            $($ty: AttributeKeyFragment,)+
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

/// A captured attribute key.
///
/// The key is checked when it is captured and written as is afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeKey(String);

impl AttributeKey {
    /// Captures the text `key` writes as an attribute key.
    ///
    /// # Panics
    ///
    /// Panics when `key` writes a character that is not allowed in a name.
    #[track_caller]
    pub(crate) fn capture(cx: &Cx, key: impl AttributeKeyFragment) -> Self {
        let mut out = Rendered::default();
        Formatter::new(&mut out).attribute_key(cx, key);
        Self(out.html)
    }

    /// Returns the key's text.
    #[inline]
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for AttributeKey {
    #[inline]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl AttributeKeyFragment for AttributeKey {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        (&self).fmt(cx, f);
    }
}

impl AttributeKeyFragment for &AttributeKey {
    #[inline]
    fn size_hint(&self) -> usize {
        self.0.len()
    }

    #[inline]
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str_unescaped(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn capture(key: impl AttributeKeyFragment) -> AttributeKey {
        AttributeKey::capture(&Cx::new(), key)
    }

    /// Returns what `key` writes in attribute key position.
    fn written(key: &AttributeKey) -> String {
        let mut out = Rendered::default();
        Formatter::new(&mut out).attribute_key(&Cx::new(), key);
        out.html
    }

    #[test]
    fn a_key_keeps_its_text() {
        let key = capture("data-x");
        assert_eq!(key.as_str(), "data-x");
        assert_eq!(written(&key), "data-x");
    }

    #[test]
    fn multiple_parts_are_joined() {
        let key = capture(("data-", String::from("x")));
        assert_eq!(key.as_str(), "data-x");
    }

    #[test]
    #[should_panic(expected = "invalid attribute key")]
    fn an_invalid_key_panics_when_captured() {
        capture("on click");
    }

    #[test]
    fn a_captured_key_is_not_checked_again() {
        let key = capture(Unescaped::new_unchecked("on click"));
        assert_eq!(written(&key), "on click");
    }

    #[test]
    fn keys_are_looked_up_by_text() {
        let keys: HashSet<AttributeKey> = [capture("class"), capture(("cl", "ass"))]
            .into_iter()
            .collect();
        assert_eq!(keys.len(), 1);
        assert!(keys.contains("class"));
    }
}
