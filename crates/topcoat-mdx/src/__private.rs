//! Support code called by generated `mdx_pages!` output. Not a public API.
//!
//! Behind the `frontmatter` feature because this is the only part of the crate
//! that parses frontmatter at runtime. Rendering MDX resolves frontmatter while
//! the macro expands, so a site that does not name a frontmatter type never
//! reaches this module and should not carry its dependencies.
//!
//! Generated code calls these rather than naming `serde_saphyr` or `toml`
//! directly, so that a consumer does not have to depend on either, and so the
//! panic can name the file the frontmatter came from.

use serde::de::DeserializeOwned;

/// Deserializes a page's YAML frontmatter, naming the file when it does not
/// match the requested type.
///
/// # Panics
///
/// When the frontmatter does not deserialize into `T`.
#[must_use]
pub fn parse_yaml<T: DeserializeOwned>(raw: &str, file: &str) -> T {
    serde_saphyr::from_str(raw).unwrap_or_else(|error| {
        panic!("YAML frontmatter of '{file}' does not match its `frontmatter` type: {error}")
    })
}

/// Deserializes a page's TOML frontmatter, naming the file when it does not
/// match the requested type.
///
/// # Panics
///
/// When the frontmatter does not deserialize into `T`.
#[must_use]
pub fn parse_toml<T: DeserializeOwned>(raw: &str, file: &str) -> T {
    toml::from_str(raw).unwrap_or_else(|error| {
        panic!("TOML frontmatter of '{file}' does not match its `frontmatter` type: {error}")
    })
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, PartialEq, Deserialize)]
    struct Meta {
        subtitle: String,
        #[serde(default)]
        draft: bool,
    }

    #[test]
    fn parses_yaml() {
        let meta: Meta = parse_yaml("subtitle: Hello\ndraft: true\n", "a.mdx");
        assert_eq!(
            meta,
            Meta {
                subtitle: "Hello".into(),
                draft: true
            }
        );
    }

    #[test]
    fn parses_toml() {
        let meta: Meta = parse_toml("subtitle = \"Hello\"\n", "a.mdx");
        assert_eq!(
            meta,
            Meta {
                subtitle: "Hello".into(),
                draft: false
            }
        );
    }

    #[test]
    #[should_panic(expected = "YAML frontmatter of 'posts/bad.mdx' does not match")]
    fn yaml_mismatch_names_the_file() {
        let _: Meta = parse_yaml("draft: true\n", "posts/bad.mdx");
    }

    #[test]
    #[should_panic(expected = "TOML frontmatter of 'posts/bad.mdx' does not match")]
    fn toml_mismatch_names_the_file() {
        let _: Meta = parse_toml("draft = true\n", "posts/bad.mdx");
    }
}
