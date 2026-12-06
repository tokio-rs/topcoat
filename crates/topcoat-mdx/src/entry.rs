use crate::MdxFrontmatterFormat;

/// An index entry for a single `.mdx` or `.md` page discovered by `mdx_pages!`.
///
/// Used to build structured indexes (blog listings, sitemaps, tag pages) from
/// MDX frontmatter and file path metadata at compile time.
///
/// The named fields cover the frontmatter every page tends to carry. Pages
/// that declare more reach the consumer through [`frontmatter_raw`], which
/// holds the whole block for deserializing into a type of your own.
///
/// Passing `frontmatter = Type` to `mdx_pages!` goes further: the whole block
/// is deserialized into that type once per page, reachable through [`meta`].
/// `M` is that type, and defaults to `()` when the argument is not given.
///
/// Entries are built by `mdx_pages!`. Constructing one by hand is possible but
/// not the intended use, so a new field is a breaking change for any code that
/// does.
///
/// [`frontmatter_raw`]: Self::frontmatter_raw
/// [`meta`]: Self::meta
pub struct MdxIndexEntry<M: 'static = ()> {
    /// The kebab-cased route slug derived from the file path stem.
    pub slug: &'static str,
    /// The full route path including any prefix and subdirectory structure
    /// (e.g. `"/blog/updates/roadmap"`). Use this for generating links.
    pub path: &'static str,
    /// The `title` field from frontmatter, if present.
    pub title: Option<&'static str>,
    /// The `date` field from frontmatter, if present.
    pub date: Option<&'static str>,
    /// The `excerpt` field from frontmatter, if present.
    pub excerpt: Option<&'static str>,
    /// The `tags` field from frontmatter as a slice of strings, empty if absent.
    pub tags: &'static [&'static str],
    /// The whole frontmatter block, with the `---` or `+++` delimiters already
    /// stripped. Empty when the page carries no frontmatter.
    ///
    /// Deserialize it into your own type to read fields beyond the named ones,
    /// picking the deserializer from [`frontmatter_format`]:
    ///
    /// ```no_run
    /// # use topcoat_mdx::{MdxFrontmatterFormat, MdxIndexEntry};
    /// # #[derive(serde::Deserialize)]
    /// # struct PostMeta { subtitle: String }
    /// # fn parse(entry: &MdxIndexEntry) -> Option<PostMeta> {
    /// match entry.frontmatter_format {
    ///     MdxFrontmatterFormat::Yaml => serde_saphyr::from_str(entry.frontmatter_raw).ok(),
    ///     MdxFrontmatterFormat::Toml => toml::from_str(entry.frontmatter_raw).ok(),
    ///     MdxFrontmatterFormat::None => None,
    /// }
    /// # }
    /// ```
    ///
    /// [`frontmatter_format`]: Self::frontmatter_format
    pub frontmatter_raw: &'static str,
    /// The syntax [`frontmatter_raw`] is written in.
    ///
    /// The delimiters are stripped during parsing, so the syntax cannot be
    /// recovered from the string alone. Read this instead of guessing.
    ///
    /// [`frontmatter_raw`]: Self::frontmatter_raw
    pub frontmatter_format: MdxFrontmatterFormat,
    /// Whitespace-separated words in the page body, counted when the page was
    /// compiled and excluding the frontmatter block.
    ///
    /// Code blocks and component markup count toward the total, matching what
    /// reading-time tooling reports for a markdown file. Turn it into an
    /// estimate with a rate of your choosing:
    ///
    /// ```
    /// # let word_count = 400_usize;
    /// let minutes = word_count.div_ceil(200);
    /// # assert_eq!(minutes, 2);
    /// ```
    pub word_count: usize,
    /// Reads the parsed frontmatter. Set by `mdx_pages!` when it was given a
    /// `frontmatter = Type` argument and the page carries frontmatter.
    ///
    /// Held as a function rather than a reference because the index is a
    /// `const` and the parsed value is not available until first use.
    #[doc(hidden)]
    pub meta_fn: Option<fn() -> &'static M>,
}

impl<M: 'static> MdxIndexEntry<M> {
    /// The page's frontmatter, deserialized into the type passed as
    /// `frontmatter = Type`.
    ///
    /// `None` when `mdx_pages!` was called without that argument, or when the
    /// page carries no frontmatter at all.
    ///
    /// The first call parses the block; later calls return the same value.
    ///
    /// # Panics
    ///
    /// When the page's frontmatter does not match the type. The message names
    /// the file, since the mismatch cannot be caught while the macro expands.
    ///
    /// # Examples
    ///
    /// ```
    /// # use topcoat_mdx::MdxIndexEntry;
    /// # #[derive(serde::Deserialize)]
    /// # struct PostMeta { subtitle: String }
    /// # fn subtitle(entry: &MdxIndexEntry<PostMeta>) -> Option<&'static str> {
    /// entry.meta().map(|meta| meta.subtitle.as_str())
    /// # }
    /// ```
    #[must_use]
    pub fn meta(&self) -> Option<&'static M> {
        self.meta_fn.map(|read| read())
    }
}

// Written by hand so that the type of the parsed frontmatter does not have to
// implement these itself. The field holding it is a function pointer, which is
// `Copy` and `Debug` whatever `M` turns out to be.
impl<M: 'static> Clone for MdxIndexEntry<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: 'static> Copy for MdxIndexEntry<M> {}

impl<M: 'static> core::fmt::Debug for MdxIndexEntry<M> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MdxIndexEntry")
            .field("slug", &self.slug)
            .field("path", &self.path)
            .field("title", &self.title)
            .field("date", &self.date)
            .field("excerpt", &self.excerpt)
            .field("tags", &self.tags)
            .field("frontmatter_raw", &self.frontmatter_raw)
            .field("frontmatter_format", &self.frontmatter_format)
            .field("word_count", &self.word_count)
            .field("has_meta", &self.meta_fn.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: MdxIndexEntry<u32> = MdxIndexEntry {
        slug: "hello",
        path: "/blog/hello",
        title: Some("Hello"),
        date: None,
        excerpt: None,
        tags: &["rust"],
        frontmatter_raw: "title: Hello",
        frontmatter_format: MdxFrontmatterFormat::Yaml,
        word_count: 3,
        meta_fn: None,
    };

    fn seven() -> &'static u32 {
        &7
    }

    #[test]
    fn meta_is_none_without_a_reader() {
        assert_eq!(ENTRY.meta(), None);
    }

    #[test]
    fn meta_calls_the_reader() {
        let entry = MdxIndexEntry {
            meta_fn: Some(seven),
            ..ENTRY
        };
        assert_eq!(entry.meta(), Some(&7));
    }

    #[test]
    fn copy_does_not_require_meta_to_be_copy() {
        struct NotCopy;
        let entry: MdxIndexEntry<NotCopy> = MdxIndexEntry {
            slug: "a",
            path: "/a",
            title: None,
            date: None,
            excerpt: None,
            tags: &[],
            frontmatter_raw: "",
            frontmatter_format: MdxFrontmatterFormat::None,
            word_count: 0,
            meta_fn: None,
        };
        let copy = entry;
        assert_eq!(copy.slug, entry.slug);
    }

    #[test]
    fn debug_reports_whether_meta_is_set() {
        let plain = format!("{ENTRY:?}");
        assert!(plain.contains("has_meta: false"), "{plain}");
        let with_meta = format!(
            "{:?}",
            MdxIndexEntry {
                meta_fn: Some(seven),
                ..ENTRY
            }
        );
        assert!(with_meta.contains("has_meta: true"), "{with_meta}");
        assert!(with_meta.contains("slug: \"hello\""), "{with_meta}");
    }
}
