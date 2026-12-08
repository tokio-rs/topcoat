use std::path::Path;

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use serde_value::Value;
use syn::{Ident, Path as SynPath};
use topcoat_core_grammar::common::{QuoteOption, paths::topcoat_mdx};
use topcoat_mdx_grammar::walker::FrontmatterFormat;

use super::Page;
use crate::compile::Frontmatter;

/// The frontmatter fields the content index names.
///
/// A field that is absent, or present with another type, is `None`; other
/// fields stay available through the raw frontmatter.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct IndexFields {
    title: Option<String>,
    date: Option<String>,
    excerpt: Option<String>,
    tags: Vec<String>,
}

impl IndexFields {
    /// Reads the named fields out of `frontmatter`.
    ///
    /// # Errors
    ///
    /// Returns an error at `span` naming `file` when the frontmatter is not
    /// valid in its own syntax.
    pub(crate) fn parse(frontmatter: &Frontmatter, file: &Path, span: Span) -> syn::Result<Self> {
        let (syntax, value) = match frontmatter.format {
            FrontmatterFormat::Yaml => (
                "YAML",
                serde_saphyr::from_str::<Value>(&frontmatter.source).map_err(|e| e.to_string()),
            ),
            FrontmatterFormat::Toml => (
                "TOML",
                toml::from_str::<Value>(&frontmatter.source).map_err(|e| e.to_string()),
            ),
        };
        let value = value.map_err(|message| {
            syn::Error::new(
                span,
                format!(
                    "mdx_pages! cannot deserialize {syntax} frontmatter in '{}': {message}",
                    file.display()
                ),
            )
        })?;

        Ok(Self {
            title: string_field(&value, "title"),
            date: string_field(&value, "date"),
            excerpt: string_field(&value, "excerpt"),
            tags: string_list_field(&value, "tags"),
        })
    }
}

fn field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    let Value::Map(entries) = value else {
        return None;
    };
    entries.get(&Value::String(name.to_owned()))
}

fn string_field(value: &Value, name: &str) -> Option<String> {
    match field(value, name)? {
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

/// The string items of a sequence field; items of other types are dropped.
fn string_list_field(value: &Value, name: &str) -> Vec<String> {
    let Some(Value::Seq(items)) = field(value, name) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            Value::String(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// One `MdxIndexEntry` literal in the generated content index.
pub(crate) struct IndexEntry<'a> {
    pub(crate) page: &'a Page,
    pub(crate) fields: IndexFields,
    /// The function returning the page's parsed frontmatter, when the macro
    /// was given a frontmatter type and the page has frontmatter.
    pub(crate) meta_reader: Option<Ident>,
}

impl ToTokens for IndexEntry<'_> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Page {
            document,
            route,
            slug,
            ..
        } = self.page;
        let IndexFields {
            title,
            date,
            excerpt,
            tags,
        } = &self.fields;
        let title = QuoteOption::new(title.as_ref());
        let date = QuoteOption::new(date.as_ref());
        let excerpt = QuoteOption::new(excerpt.as_ref());
        let meta_fn = QuoteOption::new(self.meta_reader.as_ref());

        // The whole block, tagged with its syntax, so a consumer can read
        // fields the named ones do not cover.
        let (raw, format) = match document.frontmatter() {
            Some(Frontmatter {
                source,
                format: FrontmatterFormat::Yaml,
            }) => (source.as_str(), quote! { Yaml }),
            Some(Frontmatter {
                source,
                format: FrontmatterFormat::Toml,
            }) => (source.as_str(), quote! { Toml }),
            None => ("", quote! { None }),
        };
        let word_count = document.body_word_count();

        quote! {
            #topcoat_mdx::MdxIndexEntry {
                slug: #slug,
                path: #route,
                title: #title,
                date: #date,
                excerpt: #excerpt,
                tags: &[#(#tags),*],
                frontmatter_raw: #raw,
                frontmatter_format: #topcoat_mdx::MdxFrontmatterFormat::#format,
                word_count: #word_count,
                meta_fn: #meta_fn,
            }
        }
        .to_tokens(tokens);
    }
}

/// The lazily deserialized frontmatter of one page, readable through a
/// function so index entries and wrappers share one parsed value.
pub(crate) struct MetaStatic<'a> {
    position: usize,
    ty: &'a SynPath,
    page: &'a Page,
    frontmatter: &'a Frontmatter,
}

impl<'a> MetaStatic<'a> {
    /// A static for `page`, or `None` when the page has no frontmatter.
    ///
    /// Names are positional: two files can share a stem.
    pub(crate) fn new(position: usize, ty: &'a SynPath, page: &'a Page) -> Option<Self> {
        Some(Self {
            position,
            ty,
            page,
            frontmatter: page.document.frontmatter()?,
        })
    }

    /// The name of the function reading the parsed value.
    pub(crate) fn reader(&self) -> Ident {
        format_ident!("__mdx_meta_{}", self.position, span = Span::call_site())
    }
}

impl ToTokens for MetaStatic<'_> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let ty = self.ty;
        let name = format_ident!("__MDX_META_{}", self.position, span = Span::call_site());
        let reader = self.reader();
        let source = &self.frontmatter.source;
        let file = self.page.path.display().to_string();
        let deserialize = self.frontmatter.deserializer();

        quote! {
            static #name: ::std::sync::LazyLock<#ty> =
                ::std::sync::LazyLock::new(|| #deserialize(#source, #file));

            fn #reader() -> &'static #ty {
                &#name
            }
        }
        .to_tokens(tokens);
    }
}

/// Names for the generated index constant and accessor, derived from the
/// scanned directory as written in the macro call.
pub(crate) struct IndexNames {
    pub(crate) constant: Ident,
    pub(crate) accessor: Ident,
}

impl IndexNames {
    /// `posts/2024` gives `MDX_INDEX_POSTS_2024` and `mdx_index_posts_2024`.
    ///
    /// Characters an identifier cannot hold become underscores.
    pub(crate) fn for_directory(directory: &str, span: Span) -> Self {
        let suffix: String = directory
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        Self {
            constant: Ident::new(&format!("MDX_INDEX_{}", suffix.to_ascii_uppercase()), span),
            accessor: Ident::new(&format!("mdx_index_{}", suffix.to_ascii_lowercase()), span),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use proc_macro2::Span;
    use topcoat_mdx_grammar::walker::FrontmatterFormat;

    use super::{IndexFields, IndexNames};
    use crate::compile::Frontmatter;

    fn parse(source: &str, format: FrontmatterFormat) -> syn::Result<IndexFields> {
        IndexFields::parse(
            &Frontmatter {
                source: source.to_owned(),
                format,
            },
            Path::new("/c/post.mdx"),
            Span::call_site(),
        )
    }

    fn fields(source: &str, format: FrontmatterFormat) -> IndexFields {
        parse(source, format).expect("frontmatter is valid")
    }

    #[test]
    fn yaml_fields_are_read() {
        let parsed = fields(
            "title: Hello\ndate: '2024-01-02'\nexcerpt: Short\ntags: [a, b]\nextra: 1",
            FrontmatterFormat::Yaml,
        );
        assert_eq!(
            parsed,
            IndexFields {
                title: Some("Hello".into()),
                date: Some("2024-01-02".into()),
                excerpt: Some("Short".into()),
                tags: vec!["a".into(), "b".into()],
            }
        );
    }

    #[test]
    fn toml_fields_are_read() {
        let parsed = fields("title = \"Hello\"\ntags = [\"x\"]", FrontmatterFormat::Toml);
        assert_eq!(parsed.title.as_deref(), Some("Hello"));
        assert_eq!(parsed.tags, ["x"]);
    }

    #[test]
    fn fields_of_another_type_are_absent() {
        let parsed = fields("title: 5\ntags: [a, 2, b]", FrontmatterFormat::Yaml);
        assert_eq!(parsed.title, None);
        assert_eq!(parsed.tags, ["a", "b"]);
    }

    #[test]
    fn invalid_frontmatter_names_its_syntax() {
        let error = parse("title = [", FrontmatterFormat::Toml).expect_err("not TOML");
        assert!(
            error
                .to_string()
                .starts_with("mdx_pages! cannot deserialize TOML frontmatter in '/c/post.mdx':"),
            "{error}"
        );
    }

    #[test]
    fn index_names_follow_the_directory() {
        let names = IndexNames::for_directory("tests/fixtures/pages", Span::call_site());
        assert_eq!(names.constant.to_string(), "MDX_INDEX_TESTS_FIXTURES_PAGES");
        assert_eq!(names.accessor.to_string(), "mdx_index_tests_fixtures_pages");
    }

    #[test]
    fn index_names_survive_awkward_directories() {
        let names = IndexNames::for_directory("my posts/v1.0-beta", Span::call_site());
        assert_eq!(names.accessor.to_string(), "mdx_index_my_posts_v1_0_beta");
    }
}
