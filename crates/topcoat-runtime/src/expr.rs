use topcoat_core::context::Cx;
use topcoat_view::{
    Attribute, AttributeFragment, AttributeKeyFragment, AttributeValueFragment, Formatter,
    Unescaped,
};

use crate::ClientId;

/// The value of an expression written with `expr!`.
pub struct Expr<T> {
    encoded: &'static [u8],
    value: T,
}

impl<T> Expr<T> {
    /// Creates the value of an expression from its encoding and the value it
    /// evaluated to.
    #[doc(hidden)]
    #[inline]
    pub fn new(encoded: &'static [u8], value: T) -> Self {
        Self { encoded, value }
    }

    /// The [`ClientId`] identifying the code of this expression.
    ///
    /// # Panics
    ///
    /// Panics if the expression does not reference a valid encoding;
    /// expressions returned by `expr!` are always valid.
    #[must_use]
    #[track_caller]
    pub fn id(&self) -> ClientId {
        // The bundler discovers expressions by scanning the binary for these
        // bytes; reading them through black_box stops the optimizer from
        // folding the load and stripping them out.
        let encoded = core::hint::black_box(self.encoded);
        ClientId::from_encoded(encoded).expect("expression does not have a valid ID")
    }

    /// Returns the value the expression evaluated to.
    #[inline]
    pub fn into_value(self) -> T {
        self.value
    }
}

/// Writes the value. Next to the attribute that holds it, a
/// `data-topcoat-bind:` attribute with the same name holds the ID of the
/// expression.
impl<T> AttributeValueFragment for Expr<T>
where
    T: AttributeValueFragment,
{
    #[inline]
    fn attribute_present(&self) -> bool {
        self.value.attribute_present()
    }

    #[inline]
    fn size_hint(&self) -> usize {
        self.value.size_hint()
    }

    #[inline]
    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.value.fmt(cx, f);
    }

    #[inline]
    fn extra_attributes<K>(&self, key: &K) -> impl AttributeFragment
    where
        K: AttributeKeyFragment + Clone,
    {
        Attribute::new(
            (Unescaped::new_unchecked("data-topcoat-bind:"), key.clone()),
            self.id().as_u64(),
        )
    }
}

#[cfg(test)]
mod tests {
    use topcoat_view::Rendered;

    use super::*;
    use crate::{ClientKind, RawClient};

    const SOURCE: &str = "count.get() + 1";
    const LEN: usize = RawClient::encoded_len("app::counter", SOURCE);
    static ENCODED: [u8; LEN] = RawClient::encode(ClientKind::Expr, "app::counter", SOURCE);

    fn render(attribute: impl AttributeFragment) -> String {
        let mut out = Rendered::default();
        attribute.fmt(&Cx::new(), &mut Formatter::new(&mut out));
        out.html
    }

    #[test]
    fn id_is_the_one_in_the_encoding() {
        let expr = Expr::new(&ENCODED, 2);
        assert_eq!(expr.id(), RawClient::decode(&ENCODED).unwrap().id());
    }

    #[test]
    #[should_panic(expected = "valid ID")]
    fn id_panics_without_an_encoding() {
        let _ = Expr::new(&[], 2).id();
    }

    #[test]
    fn an_attribute_comes_with_a_bind_attribute_that_holds_the_id() {
        let id = RawClient::decode(&ENCODED).unwrap().id().as_u64();
        assert_eq!(
            render(Attribute::new("value", Expr::new(&ENCODED, 2))),
            format!(" data-topcoat-bind:value=\"{id}\" value=\"2\""),
        );
    }

    #[test]
    fn the_bind_attribute_is_written_when_the_value_omits_its_attribute() {
        let id = RawClient::decode(&ENCODED).unwrap().id().as_u64();
        assert_eq!(
            render(Attribute::new("hidden", Expr::new(&ENCODED, false))),
            format!(" data-topcoat-bind:hidden=\"{id}\""),
        );
    }
}
