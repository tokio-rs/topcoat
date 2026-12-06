/// The syntax a page's frontmatter block is written in.
///
/// # Examples
///
/// ```
/// use topcoat_mdx::MdxFrontmatterFormat;
///
/// let format = MdxFrontmatterFormat::Toml;
/// assert_ne!(format, MdxFrontmatterFormat::Yaml);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MdxFrontmatterFormat {
    /// The page carries no frontmatter.
    None,
    /// YAML frontmatter, written between `---` delimiters.
    Yaml,
    /// TOML frontmatter, written between `+++` delimiters.
    Toml,
}
