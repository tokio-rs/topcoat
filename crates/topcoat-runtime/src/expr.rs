use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use memchr::memmem;
use topcoat_core::context::Cx;
use topcoat_core::cursor::{ConstReader, ConstWriter};
use topcoat_view::{
    Attribute, AttributeFragment, AttributeKeyFragment, AttributeValueFragment, Formatter,
    NodeFragment, Unescaped,
};
use xxhash_rust::const_xxh3::xxh3_64_with_seed;

use crate::{ClientTypeId, EncodedClientType, client::xor_prefix};

/// A unique identifier for a runtime expression.
///
/// It is written as URL-safe base64, because a JavaScript number cannot hold
/// every ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExprId(u64);

impl ExprId {
    /// The length of an ID written as base64.
    const BASE64_LEN: usize = 11;

    #[doc(hidden)]
    #[must_use]
    pub const fn new(
        module_path: &str,
        line: u32,
        column: u32,
        source: &str,
        types: &[ClientTypeId],
    ) -> Self {
        let id = xxh3_64_with_seed(module_path.as_bytes(), 0);
        let id = xxh3_64_with_seed(&line.to_le_bytes(), id);
        let id = xxh3_64_with_seed(&column.to_le_bytes(), id);
        // Code can move. Without the source, another expression could end up
        // with the ID that an open page still uses for this one.
        let mut id = xxh3_64_with_seed(source.as_bytes(), id);
        // In generic code, one expression can capture different types.
        let mut i = 0;
        while i < types.len() {
            id = xxh3_64_with_seed(&types[i].as_u64().to_le_bytes(), id);
            i += 1;
        }
        Self(id)
    }

    fn from_encoded(encoded: &[u8]) -> Option<Self> {
        let mut r = ConstReader::new(encoded);
        r.skip(SCRAMBLED_PREFIX.len())?;
        Some(Self(r.read_u64_le()?))
    }

    /// Writes the ID as base64 into `buffer`.
    fn base64(self, buffer: &mut [u8; Self::BASE64_LEN]) -> &str {
        URL_SAFE_NO_PAD
            .encode_slice(self.0.to_le_bytes(), buffer)
            .expect("the buffer fits 8 bytes as base64");
        str::from_utf8(buffer).expect("base64 is ASCII")
    }
}

impl std::fmt::Display for ExprId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.base64(&mut [0; Self::BASE64_LEN]))
    }
}

impl AttributeValueFragment for ExprId {
    fn attribute_present(&self) -> bool {
        true
    }

    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        // Base64 has no characters that need escaping.
        f.write_str_unescaped(self.base64(&mut [0; Self::BASE64_LEN]));
    }

    fn size_hint(&self) -> usize {
        Self::BASE64_LEN
    }
}

/// The encoding of an expression, together with the types it captures.
///
/// The optimizer strips bytes that nothing references. Referencing the types
/// from here keeps their encodings in the binary as well.
#[doc(hidden)]
pub struct EncodedExpr {
    pub bytes: &'static [u8],
    pub types: &'static [fn() -> &'static EncodedClientType],
}

/// The value of an expression written with `expr!`.
pub struct Expr<T> {
    encoded: &'static EncodedExpr,
    /// The captured values as JSON, separated by commas.
    args: String,
    value: T,
}

impl<T> Expr<T> {
    /// Creates the value of an expression from its encoding, its captured
    /// values as JSON and the value it evaluated to.
    #[doc(hidden)]
    #[inline]
    pub fn new((encoded, args): (&'static EncodedExpr, String), value: T) -> Self {
        Self {
            encoded,
            args,
            value,
        }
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
        ExprId::from_encoded(encoded.bytes).expect("expression does not have a valid ID")
    }

    /// Returns the value the expression evaluated to.
    #[inline]
    pub fn into_value(self) -> T {
        self.value
    }
}

/// Writes the value. Next to the attribute that holds it, a
/// `data-topcoat-bind:` attribute with the same name holds the ID of the
/// expression and its captured values, written like a call: `ID(1,"a")`.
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
            (self.id(), "(", self.args.as_str(), ")"),
        )
    }
}

/// Writes the value between two comments. The first one holds the ID of the
/// expression and its captured values, written like a call: `ID(1,"a")`.
///
/// The call is escaped for the comment. The browser does not decode it.
impl<T> NodeFragment for Expr<T>
where
    T: NodeFragment,
{
    fn size_hint(&self) -> usize {
        const MARKERS: usize =
            "<!--::topcoat::expr::start(())-->".len() + "<!--::topcoat::expr::end-->".len();

        MARKERS + ExprId::BASE64_LEN + self.args.len() + self.value.size_hint()
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        f.write_comment(|f| {
            f.write_str_unescaped("::topcoat::expr::start(");
            f.write_str_unescaped(self.id().base64(&mut [0; ExprId::BASE64_LEN]));
            f.write_str_unescaped("(");
            f.write_str(&self.args);
            f.write_str_unescaped("))");
        });
        self.value.fmt(cx, f);
        f.write_comment(|f| f.write_str_unescaped("::topcoat::expr::end"));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawExpr {
    id: ExprId,
    source: String,
    captures: Vec<(String, ClientTypeId)>,
}

impl RawExpr {
    /// The number of bytes [`encode`](Self::encode) writes.
    #[doc(hidden)]
    #[must_use]
    pub const fn encoded_len(source: &str, names: &[&str]) -> usize {
        let mut len = SCRAMBLED_PREFIX.len() + 8 + 4 + source.len() + 2;
        let mut i = 0;
        while i < names.len() {
            len += 4 + names[i].len() + 8;
            i += 1;
        }
        len
    }

    /// Encodes a runtime expression into `N` bytes, where `N` is its
    /// [`encoded_len`](Self::encoded_len).
    ///
    /// # Panics
    ///
    /// Panics if `N` is too small, if there is not one type for each name, or
    /// if there are too many captures to encode.
    #[doc(hidden)]
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub const fn encode<const N: usize>(
        id: ExprId,
        source: &str,
        names: &[&str],
        types: &[ClientTypeId],
    ) -> [u8; N] {
        assert!(names.len() == types.len());
        assert!(names.len() <= u16::MAX as usize);

        let mut out = [0u8; N];
        let mut w = ConstWriter::new(&mut out);
        w.write_bytes(&prefix());
        w.write_u64_le(id.0);
        w.write_str(source);
        w.write_u16_le(names.len() as u16);
        let mut i = 0;
        while i < names.len() {
            w.write_str(names[i]);
            w.write_u64_le(types[i].as_u64());
            i += 1;
        }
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
            captures: (0..r.read_u16_le()?)
                .map(|_| {
                    let name = r.read_str()?.to_owned();
                    Some((name, ClientTypeId::from_u64(r.read_u64_le()?)))
                })
                .collect::<Option<_>>()?,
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

    /// The names of the captured variables and their types.
    #[must_use]
    pub fn captures(&self) -> &[(String, ClientTypeId)] {
        &self.captures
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
    use crate::ClientType;

    const SOURCE: &str = "count + 1";
    const NAMES: &[&str] = &["count"];
    const TYPES: &[ClientTypeId] = &[u32::TYPE];
    const ID: ExprId = ExprId::new("app::counter", 3, 7, SOURCE, TYPES);
    const LEN: usize = RawExpr::encoded_len(SOURCE, NAMES);
    static ENCODED: EncodedExpr = EncodedExpr {
        bytes: &RawExpr::encode::<LEN>(ID, SOURCE, NAMES, TYPES),
        types: &[u32::encoded],
    };

    fn expr<T>(args: &str, value: T) -> Expr<T> {
        Expr::new((&ENCODED, args.to_owned()), value)
    }

    fn render(attribute: impl AttributeFragment) -> String {
        let mut out = Rendered::default();
        attribute.fmt(&Cx::new(), &mut Formatter::new(&mut out));
        out.html
    }

    #[test]
    fn id_is_the_one_in_the_encoding() {
        assert_eq!(expr("1", 2).id(), ID);
    }

    #[test]
    #[should_panic(expected = "valid ID")]
    fn id_panics_without_an_encoding() {
        static EMPTY: EncodedExpr = EncodedExpr {
            bytes: &[],
            types: &[],
        };
        let _ = Expr::new((&EMPTY, String::new()), 2).id();
    }

    #[test]
    fn expression_is_found_between_other_bytes() {
        let mut binary = vec![0xFF; 16];
        binary.extend_from_slice(ENCODED.bytes);
        binary.extend_from_slice(b"unrelated");
        binary.extend_from_slice(&ENCODED.bytes[..LEN - 1]);

        let found = RawExpr::find_in_binary(&binary);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id(), ID);
        assert_eq!(found[0].source(), SOURCE);
        assert_eq!(found[0].captures(), [("count".to_owned(), u32::TYPE)]);
    }

    #[test]
    fn id_depends_on_the_source_and_the_captured_types() {
        let id = |source, types| ExprId::new("app::counter", 3, 7, source, types);
        assert_eq!(id(SOURCE, TYPES), ID);
        assert_ne!(id("count + 2", TYPES), ID);
        assert_ne!(id(SOURCE, &[f64::TYPE]), ID);
    }

    #[test]
    fn an_attribute_comes_with_a_bind_attribute_that_holds_the_call() {
        assert_eq!(
            render(Attribute::new("value", expr("1", 2))),
            format!(" data-topcoat-bind:value=\"{ID}(1)\" value=\"2\""),
        );
    }

    fn render_node(node: impl NodeFragment) -> String {
        let mut out = Rendered::default();
        node.fmt(&Cx::new(), &mut Formatter::new(&mut out));
        out.html
    }

    #[test]
    fn a_node_is_written_between_comments_that_hold_the_call() {
        assert_eq!(
            render_node(expr("1", 2)),
            format!("<!--::topcoat::expr::start({ID}(1))-->2<!--::topcoat::expr::end-->"),
        );
    }

    #[test]
    fn captured_values_cannot_end_the_comment() {
        for closing in ["-->", "--!>"] {
            let html = render_node(expr(&format!("\"{closing}<script>\""), 2));
            let (comment, rest) = html.split_once("-->").unwrap();
            assert!(!comment.contains("--!>"), "{html}");
            assert!(rest.starts_with('2'), "{html}");
        }
    }

    #[test]
    fn captured_values_cannot_end_the_attribute() {
        assert_eq!(
            render(Attribute::new("value", expr("\"a\"", 2))),
            format!(" data-topcoat-bind:value=\"{ID}(&quot;a&quot;)\" value=\"2\""),
        );
    }

    #[test]
    fn the_bind_attribute_is_written_when_the_value_omits_its_attribute() {
        assert_eq!(
            render(Attribute::new("hidden", expr("1", false))),
            format!(" data-topcoat-bind:hidden=\"{ID}(1)\""),
        );
    }
}
