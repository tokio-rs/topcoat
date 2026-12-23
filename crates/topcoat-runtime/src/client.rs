use memchr::memmem;
use topcoat_core::cursor::{ConstReader, ConstWriter};
use xxhash_rust::const_xxh3::xxh3_64_with_seed;

/// Whether a piece of client code is an item or an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClientKind {
    Item,
    Expr,
}

impl ClientKind {
    const fn tag(self) -> u8 {
        match self {
            Self::Item => 0,
            Self::Expr => 1,
        }
    }

    const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0 => Some(Self::Item),
            1 => Some(Self::Expr),
            _ => None,
        }
    }
}

/// Compact identifier for a piece of client code.
///
/// The ID depends on the kind of code, the module it was written in and its
/// source text. It stays the same while those stay the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientId(u64);

impl ClientId {
    /// Builds the ID of a piece of client code.
    #[must_use]
    pub const fn new(kind: ClientKind, module_path: &str, source: &str) -> Self {
        let h = xxh3_64_with_seed(&[kind.tag()], 0);
        let h = xxh3_64_with_seed(module_path.as_bytes(), h);
        Self(xxh3_64_with_seed(source.as_bytes(), h))
    }

    /// Reads the ID from the start of an encoded piece of client code.
    ///
    /// Returns `None` if the bytes are too short to hold an ID.
    pub(crate) fn from_encoded(encoded: &[u8]) -> Option<Self> {
        let mut r = ConstReader::new(encoded);
        r.skip(SCRAMBLED_PREFIX.len())?;
        Some(Self(r.read_u64_le()?))
    }

    /// The raw `u64` backing this ID.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// A piece of client code recovered from a compiled binary.
///
/// Contains the code's ID, its kind, the module it was written in and its
/// source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawClient {
    id: ClientId,
    kind: ClientKind,
    module_path: String,
    source: String,
}

impl RawClient {
    /// The number of bytes [`encode`](Self::encode) writes.
    #[doc(hidden)]
    #[must_use]
    pub const fn encoded_len(module_path: &str, source: &str) -> usize {
        SCRAMBLED_PREFIX.len() + 8 + 1 + 2 + module_path.len() + 4 + source.len()
    }

    /// Encodes a piece of client code into `N` bytes, where `N` is its
    /// [`encoded_len`](Self::encoded_len).
    ///
    /// # Panics
    ///
    /// Panics if `N` is too small, or if the module path or the source text
    /// is too long to encode.
    #[doc(hidden)]
    #[must_use]
    pub const fn encode<const N: usize>(
        kind: ClientKind,
        module_path: &str,
        source: &str,
    ) -> [u8; N] {
        let mut out = [0u8; N];
        Self::encode_into(kind, module_path, source, &mut out);
        out
    }

    #[allow(clippy::cast_possible_truncation)]
    const fn encode_into(kind: ClientKind, module_path: &str, source: &str, out: &mut [u8]) {
        assert!(module_path.len() <= u16::MAX as usize);
        assert!(source.len() <= u32::MAX as usize);

        let mut w = ConstWriter::new(out);
        w.write_bytes(&prefix());
        w.write_u64_le(ClientId::new(kind, module_path, source).0);
        w.write_bytes(&[kind.tag()]);
        w.write_str(module_path);
        w.write_u32_le(source.len() as u32);
        w.write_bytes(source.as_bytes());
    }

    /// Decodes the piece of client code at the start of `buffer`.
    ///
    /// Returns `None` if the bytes are not a complete encoding, or if the ID
    /// does not match the rest of the content.
    #[must_use]
    pub fn decode(buffer: &[u8]) -> Option<Self> {
        let mut r = ConstReader::new(buffer);
        r.skip(SCRAMBLED_PREFIX.len())?;
        let id = ClientId(r.read_u64_le()?);
        let kind = ClientKind::from_tag(r.read_bytes(1)?[0])?;
        let module_path = r.read_str()?;
        let source_len = r.read_u32_le()?;
        let source = str::from_utf8(r.read_bytes(source_len as usize)?).ok()?;
        (id == ClientId::new(kind, module_path, source)).then(|| Self {
            id,
            kind,
            module_path: module_path.to_owned(),
            source: source.to_owned(),
        })
    }

    /// Recovers every piece of client code from a compiled binary.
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
    pub fn id(&self) -> ClientId {
        self.id
    }

    #[must_use]
    pub fn kind(&self) -> ClientKind {
        self.kind
    }

    /// The path of the module the code was written in.
    #[must_use]
    pub fn module_path(&self) -> &str {
        &self.module_path
    }

    /// The code as text.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
}

const PREFIX_KEY: u8 = 0xA7;

// Storing the scrambled form means the marker only appears in binaries that
// carry client code, not in every binary that links this crate.
const SCRAMBLED_PREFIX: [u8; 14] = xor_prefix(*b"TOPCOAT_CLIENT");

const fn prefix() -> [u8; 14] {
    xor_prefix(SCRAMBLED_PREFIX)
}

const fn xor_prefix(mut bytes: [u8; 14]) -> [u8; 14] {
    let mut i = 0;
    while i < bytes.len() {
        bytes[i] ^= PREFIX_KEY;
        i += 1;
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODULE: &str = "shop::cart";
    const SOURCE: &str = "struct Todo { title: String, done: bool }";
    const LEN: usize = RawClient::encoded_len(MODULE, SOURCE);
    static ENCODED: [u8; LEN] = RawClient::encode(ClientKind::Item, MODULE, SOURCE);

    fn encode_vec(kind: ClientKind, module_path: &str, source: &str) -> Vec<u8> {
        let mut out = vec![0u8; RawClient::encoded_len(module_path, source)];
        RawClient::encode_into(kind, module_path, source, &mut out);
        out
    }

    #[test]
    fn code_encoded_at_compile_time_decodes_to_the_same_code() {
        let decoded = RawClient::decode(&ENCODED).unwrap();
        assert_eq!(decoded.kind(), ClientKind::Item);
        assert_eq!(decoded.module_path(), MODULE);
        assert_eq!(decoded.source(), SOURCE);
    }

    #[test]
    fn source_longer_than_a_u16_length_survives() {
        let source = "x + ".repeat(20_000);
        let encoded = encode_vec(ClientKind::Expr, MODULE, &source);
        let decoded = RawClient::decode(&encoded).unwrap();
        assert_eq!(decoded.kind(), ClientKind::Expr);
        assert_eq!(decoded.source(), source);
    }

    #[test]
    fn id_separates_kind_module_and_source() {
        let id = ClientId::new(ClientKind::Expr, "a", "count + 1");
        assert_eq!(id, ClientId::new(ClientKind::Expr, "a", "count + 1"));
        assert_ne!(id, ClientId::new(ClientKind::Item, "a", "count + 1"));
        assert_ne!(id, ClientId::new(ClientKind::Expr, "b", "count + 1"));
        assert_ne!(id, ClientId::new(ClientKind::Expr, "a", "count + 2"));
    }

    #[test]
    fn scan_finds_code_between_other_bytes_and_skips_damaged_code() {
        let first = encode_vec(ClientKind::Item, "a", "struct A;");
        let second = encode_vec(ClientKind::Expr, "b::c", "|e| open.toggle()");
        let mut damaged = encode_vec(ClientKind::Expr, "d", "count.get()");
        *damaged.last_mut().unwrap() ^= 1;
        let mut cut_off = first.clone();
        cut_off.truncate(first.len() - 1);

        let mut binary = vec![0xFFu8; 64];
        binary.extend_from_slice(&first);
        binary.extend_from_slice(b"unrelated");
        binary.extend_from_slice(&damaged);
        binary.extend_from_slice(&second);
        binary.extend_from_slice(&[0u8; 16]);
        binary.extend_from_slice(&cut_off);

        let found = RawClient::find_in_binary(&binary);
        let sources: Vec<_> = found.iter().map(RawClient::source).collect();
        assert_eq!(sources, ["struct A;", "|e| open.toggle()"]);
    }
}
