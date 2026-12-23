use memchr::memmem;
use topcoat_core::cursor::{ConstReader, ConstWriter};
use xxhash_rust::const_xxh3::xxh3_64_with_seed;

use super::xor_prefix;

/// A unique identifier for a type that client code can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientTypeId(u64);

impl ClientTypeId {
    /// Builds the ID of the type at `path` with the given type arguments.
    #[must_use]
    pub const fn new(path: &str, args: &[ClientTypeId]) -> Self {
        let mut h = xxh3_64_with_seed(path.as_bytes(), 0);
        let mut i = 0;
        while i < args.len() {
            h = xxh3_64_with_seed(&args[i].0.to_le_bytes(), h);
            i += 1;
        }
        Self(h)
    }

    /// Restores an ID that was read from a binary.
    pub(crate) const fn from_u64(id: u64) -> Self {
        Self(id)
    }

    /// The raw `u64` backing this ID.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for ClientTypeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A type that client code can use.
pub trait ClientType {
    /// The ID of this type.
    const TYPE: ClientTypeId;

    /// The encoding of this type, which the bundler finds in the binary.
    #[doc(hidden)]
    fn encoded() -> &'static EncodedClientType;
}

/// The encoding of a [`ClientType`], together with the types it needs.
///
/// The optimizer strips bytes that nothing references. Referencing the type
/// arguments from here keeps their encodings in the binary as well.
#[doc(hidden)]
pub struct EncodedClientType {
    pub bytes: &'static [u8],
    // Functions, so that a type can refer to itself.
    pub args: &'static [fn() -> &'static EncodedClientType],
}

macro_rules! impl_client_type {
    ($path:literal, $ty:ty $(, $arg:ident)*) => {
        impl<$($arg: ClientType),*> ClientType for $ty {
            const TYPE: ClientTypeId = ClientTypeId::new($path, &[$($arg::TYPE),*]);

            fn encoded() -> &'static EncodedClientType {
                const ARGS: &[&str] = &[$(stringify!($arg)),*];
                const LEN: usize = RawClientType::encoded_len($path, ARGS.len());
                const {
                    &EncodedClientType {
                        bytes: &RawClientType::encode::<LEN>($path, &[$($arg::TYPE),*]),
                        args: &[$($arg::encoded),*],
                    }
                }
            }
        }
    };
}

impl_client_type!("bool", bool);
impl_client_type!("i32", i32);
impl_client_type!("u32", u32);
impl_client_type!("f64", f64);
impl_client_type!("alloc::string::String", String);
impl_client_type!("alloc::vec::Vec", Vec<T>, T);

/// A [`ClientType`] recovered from a compiled binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawClientType {
    id: ClientTypeId,
    path: String,
    args: Vec<ClientTypeId>,
}

impl RawClientType {
    /// The number of bytes [`encode`](Self::encode) writes.
    #[doc(hidden)]
    #[must_use]
    pub const fn encoded_len(path: &str, args: usize) -> usize {
        SCRAMBLED_PREFIX.len() + 8 + 4 + path.len() + 2 + 8 * args
    }

    /// Encodes a type into `N` bytes, where `N` is its
    /// [`encoded_len`](Self::encoded_len).
    ///
    /// # Panics
    ///
    /// Panics if `N` is too small, or if the path or the list of type
    /// arguments is too long to encode.
    #[doc(hidden)]
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub const fn encode<const N: usize>(path: &str, args: &[ClientTypeId]) -> [u8; N] {
        assert!(args.len() <= u16::MAX as usize);

        let mut out = [0u8; N];
        let mut w = ConstWriter::new(&mut out);
        w.write_bytes(&prefix());
        w.write_u64_le(ClientTypeId::new(path, args).0);
        w.write_str(path);
        w.write_u16_le(args.len() as u16);
        let mut i = 0;
        while i < args.len() {
            w.write_u64_le(args[i].0);
            i += 1;
        }
        out
    }

    /// Decodes the type at the start of `buffer`.
    ///
    /// Returns `None` if the bytes are not a complete encoding, or if the ID
    /// does not match the rest of the content.
    #[must_use]
    pub fn decode(buffer: &[u8]) -> Option<Self> {
        let mut r = ConstReader::new(buffer);
        r.skip(SCRAMBLED_PREFIX.len())?;
        let id = ClientTypeId(r.read_u64_le()?);
        let path = r.read_str()?;
        let len = r.read_u16_le()?;
        let args = (0..len)
            .map(|_| r.read_u64_le().map(ClientTypeId))
            .collect::<Option<Vec<_>>>()?;
        (id == ClientTypeId::new(path, &args)).then(|| Self {
            id,
            path: path.to_owned(),
            args,
        })
    }

    /// Recovers every type from a compiled binary.
    ///
    /// The same type can appear more than once.
    #[must_use]
    pub fn find_in_binary(binary: &[u8]) -> Vec<Self> {
        let prefix = prefix();
        memmem::Finder::new(&prefix)
            .find_iter(binary)
            .filter_map(|index| Self::decode(&binary[index..]))
            .collect()
    }

    #[must_use]
    pub fn id(&self) -> ClientTypeId {
        self.id
    }

    /// The path of the type, without its type arguments.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The IDs of the type arguments.
    #[must_use]
    pub fn args(&self) -> &[ClientTypeId] {
        &self.args
    }
}

// Storing the scrambled form means the marker only appears in binaries that
// carry client types, not in every binary that links this crate.
const SCRAMBLED_PREFIX: [u8; 12] = xor_prefix(*b"TOPCOAT_TYPE");

const fn prefix() -> [u8; 12] {
    xor_prefix(SCRAMBLED_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_is_found_between_other_bytes() {
        let mut binary = vec![0xFF; 16];
        binary.extend_from_slice(<Vec<u32>>::encoded().bytes);
        binary.extend_from_slice(b"unrelated");

        let found = RawClientType::find_in_binary(&binary);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id(), <Vec<u32>>::TYPE);
        assert_eq!(found[0].args(), [u32::TYPE]);
    }

    #[test]
    fn encoding_references_the_type_arguments() {
        let args = <Vec<String>>::encoded().args;
        assert_eq!(args.len(), 1);
        let arg = RawClientType::decode(args[0]().bytes).unwrap();
        assert_eq!(arg.id(), String::TYPE);
    }

    #[test]
    fn type_arguments_change_the_id() {
        assert_ne!(<Vec<u32>>::TYPE, <Vec<String>>::TYPE);
        assert_ne!(<Vec<u32>>::TYPE, <Vec<Vec<u32>>>::TYPE);
    }

    #[test]
    fn damaged_or_cut_off_types_are_skipped() {
        let encoded = <Vec<u32>>::encoded().bytes;
        let mut damaged = encoded.to_vec();
        *damaged.last_mut().unwrap() ^= 1;
        assert_eq!(RawClientType::decode(&damaged), None);
        assert_eq!(RawClientType::decode(&encoded[..encoded.len() - 1]), None);
    }
}
