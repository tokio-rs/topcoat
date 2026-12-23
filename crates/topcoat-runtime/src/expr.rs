use memchr::memmem;
use topcoat_core::context::Cx;
use topcoat_core::cursor::{ConstReader, ConstWriter};
use topcoat_view::{
    Attribute, AttributeFragment, AttributeKeyFragment, AttributeValueFragment, Formatter,
    Unescaped,
};
use xxhash_rust::const_xxh3::xxh3_64_with_seed;

use crate::client::xor_prefix;

/// A unique identifier for a runtime expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExprId(u64);

impl ExprId {
    #[doc(hidden)]
    #[must_use]
    pub const fn new(module_path: &str, line: u32, column: u32, source: &str) -> Self {
        let id = xxh3_64_with_seed(module_path.as_bytes(), 0);
        let id = xxh3_64_with_seed(&line.to_le_bytes(), id);
        let id = xxh3_64_with_seed(&column.to_le_bytes(), id);
        // Code can move. Without the source, another expression could end up
        // with the ID that an open page still uses for this one.
        Self(xxh3_64_with_seed(source.as_bytes(), id))
    }

    fn from_encoded(encoded: &[u8]) -> Option<Self> {
        let mut r = ConstReader::new(encoded);
        r.skip(SCRAMBLED_PREFIX.len())?;
        Some(Self(r.read_u64_le()?))
    }
}

impl std::fmt::Display for ExprId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AttributeValueFragment for ExprId {
    fn attribute_present(&self) -> bool {
        true
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        self.0.fmt(cx, f);
    }

    fn size_hint(&self) -> usize {
        self.0.size_hint()
    }
}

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

    /// The [`ExprId`] identifying the code of this expression.
    ///
    /// # Panics
    ///
    /// Panics if the expression does not reference a valid encoding;
    /// expressions returned by `expr!` are always valid.
    #[must_use]
    #[track_caller]
    pub fn id(&self) -> ExprId {
        // The bundler discovers expressions by scanning the binary for these
        // bytes; reading them through black_box stops the optimizer from
        // folding the load and stripping them out.
        let encoded = core::hint::black_box(self.encoded);
        ExprId::from_encoded(encoded).expect("expression does not have a valid ID")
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
            self.id(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawExpr {
    id: ExprId,
    source: String,
}

impl RawExpr {
    /// The number of bytes [`encode`](Self::encode) writes.
    #[doc(hidden)]
    #[must_use]
    pub const fn encoded_len(source: &str) -> usize {
        SCRAMBLED_PREFIX.len() + 8 + 4 + source.len()
    }

    /// Encodes a runtime expression into `N` bytes, where `N` is its
    /// [`encoded_len`](Self::encoded_len).
    ///
    /// # Panics
    ///
    /// Panics if `N` is too small, or if the source text is too long to
    /// encode.
    #[doc(hidden)]
    #[must_use]
    pub const fn encode<const N: usize>(id: ExprId, source: &str) -> [u8; N] {
        let mut out = [0u8; N];
        let mut w = ConstWriter::new(&mut out);
        w.write_bytes(&prefix());
        w.write_u64_le(id.0);
        w.write_str(source);
        out
    }

    /// Decodes the runtime expression at the start of `buffer`.
    ///
    /// Returns `None` if the bytes are not a complete encoding.
    #[must_use]
    pub fn decode(buffer: &[u8]) -> Option<Self> {
        let mut r = ConstReader::new(buffer);
        r.skip(SCRAMBLED_PREFIX.len())?;
        Some(Self {
            id: ExprId(r.read_u64_le()?),
            source: r.read_str()?.to_owned(),
        })
    }

    /// Recovers every runtime expression from a compiled binary.
    #[must_use]
    pub fn find_in_binary(binary: &[u8]) -> Vec<Self> {
        let prefix = prefix();
        let finder = memmem::Finder::new(&prefix);
        finder
            .find_iter(binary)
            .filter_map(|index| Self::decode(&binary[index..]))
            .collect()
    }

    #[must_use]
    pub fn id(&self) -> ExprId {
        self.id
    }

    /// The expression as text.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
}

// Storing the scrambled form means the marker only appears in binaries that
// carry expressions, not in every binary that links this crate.
const SCRAMBLED_PREFIX: [u8; 12] = xor_prefix(*b"TOPCOAT_EXPR");

const fn prefix() -> [u8; 12] {
    xor_prefix(SCRAMBLED_PREFIX)
}

#[cfg(test)]
mod tests {
    use topcoat_view::Rendered;

    use super::*;

    const SOURCE: &str = "count.get() + 1";
    const ID: ExprId = ExprId::new("app::counter", 3, 7, SOURCE);
    const LEN: usize = RawExpr::encoded_len(SOURCE);
    static ENCODED: [u8; LEN] = RawExpr::encode(ID, SOURCE);

    fn render(attribute: impl AttributeFragment) -> String {
        let mut out = Rendered::default();
        attribute.fmt(&Cx::new(), &mut Formatter::new(&mut out));
        out.html
    }

    #[test]
    fn id_is_the_one_in_the_encoding() {
        assert_eq!(Expr::new(&ENCODED, 2).id(), ID);
    }

    #[test]
    #[should_panic(expected = "valid ID")]
    fn id_panics_without_an_encoding() {
        let _ = Expr::new(&[], 2).id();
    }

    #[test]
    fn an_attribute_comes_with_a_bind_attribute_that_holds_the_id() {
        let id = ID.0;
        assert_eq!(
            render(Attribute::new("value", Expr::new(&ENCODED, 2))),
            format!(" data-topcoat-bind:value=\"{id}\" value=\"2\""),
        );
    }

    #[test]
    fn the_bind_attribute_is_written_when_the_value_omits_its_attribute() {
        let id = ID.0;
        assert_eq!(
            render(Attribute::new("hidden", Expr::new(&ENCODED, false))),
            format!(" data-topcoat-bind:hidden=\"{id}\""),
        );
    }
}
