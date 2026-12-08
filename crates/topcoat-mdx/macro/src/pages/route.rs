use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use heck::ToKebabCase;
use proc_macro2::{Span, TokenStream};
use quote::ToTokens;

/// The URL path a page answers on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Route(String);

impl Route {
    /// Derives the route of the page at `relative`, a path below the scan
    /// directory.
    ///
    /// Directories and the file stem are kebab-cased and appended to `prefix`
    /// (or to the root when there is none).
    ///
    /// A file named `index` stands for the directory holding it, so
    /// `posts/my-post/index.mdx` is `/my-post` rather than `/my-post/index`.
    /// This lets a post keep its images and partials in one directory without
    /// the route repeating itself.
    pub(crate) fn derive(relative: &Path, prefix: Option<&str>) -> Self {
        let stem = relative
            .file_stem()
            .map_or_default(|stem| stem.to_string_lossy().to_kebab_case());
        let mut segments: Vec<String> = relative
            .parent()
            .into_iter()
            .flat_map(Path::components)
            .map(|dir| dir.as_os_str().to_string_lossy().to_kebab_case())
            .collect();
        if stem != "index" {
            segments.push(stem);
        }
        let relative_route = segments.join("/");

        Self(match prefix {
            // An index file at the scan root leaves nothing to append, so the
            // prefix is the whole route.
            Some(prefix) if relative_route.is_empty() => prefix.trim_end_matches('/').to_owned(),
            Some(prefix) => format!("{}/{relative_route}", prefix.trim_end_matches('/')),
            None => format!("/{relative_route}"),
        })
    }
}

impl std::fmt::Display for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl ToTokens for Route {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.0.to_tokens(tokens);
    }
}

/// The kebab-cased name of a page in the content index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Slug(String);

impl Slug {
    /// Derives the slug of the page at `file`.
    ///
    /// An index file is named after the directory it stands for, matching its
    /// route: every index file would otherwise answer to the slug `index`.
    pub(crate) fn derive(file: &Path) -> Self {
        let stem = file
            .file_stem()
            .map_or_else(|| "page".into(), |stem| stem.to_string_lossy());
        let named_after = if stem.eq_ignore_ascii_case("index") {
            file.parent()
                .and_then(Path::file_name)
                .map_or_else(|| stem.clone(), |dir| dir.to_string_lossy())
        } else {
            stem
        };
        Self(named_after.to_kebab_case())
    }

    #[cfg(test)]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl ToTokens for Slug {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.0.to_tokens(tokens);
    }
}

/// Rejects pages that derive the same route.
///
/// Route derivation is not injective: `one.mdx` and `one/index.mdx` both give
/// `/one`, and kebab-casing maps `my_post.mdx` and `my-post.mdx` onto
/// `/my-post`. Without this check the file that wins is whichever the
/// directory walk reached last, which is neither stable nor visible.
///
/// # Errors
///
/// Returns one error per colliding file, naming the route and the first file
/// that claimed it.
pub(crate) fn check_route_collisions<'a>(
    claims: impl IntoIterator<Item = (&'a Route, &'a Path)>,
    span: Span,
) -> syn::Result<()> {
    let mut first_claim: BTreeMap<&Route, PathBuf> = BTreeMap::new();
    let mut diagnostics = crate::diagnostics::Diagnostics::default();

    for (route, file) in claims {
        match first_claim.get(route) {
            Some(previous) => diagnostics.push(syn::Error::new(
                span,
                format!(
                    "mdx_pages! derives the route '{route}' from two files: '{}' and '{}'; \
                     rename one of them",
                    previous.display(),
                    file.display()
                ),
            )),
            None => {
                first_claim.insert(route, file.to_path_buf());
            }
        }
    }

    diagnostics.finish()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use proc_macro2::Span;

    use super::{Route, Slug, check_route_collisions};

    fn route(relative: &str, prefix: Option<&str>) -> String {
        Route::derive(Path::new(relative), prefix).to_string()
    }

    #[test]
    fn flat_file_keeps_its_stem() {
        assert_eq!(route("hello-world.mdx", None), "/hello-world");
        assert_eq!(route("hello-world.mdx", Some("/blog")), "/blog/hello-world");
    }

    #[test]
    fn stem_is_kebab_cased() {
        assert_eq!(route("MyPost.mdx", Some("/blog")), "/blog/my-post");
    }

    #[test]
    fn nested_file_keeps_its_directory() {
        assert_eq!(
            route("archive/older.mdx", Some("/blog")),
            "/blog/archive/older"
        );
    }

    #[test]
    fn directories_are_kebab_cased() {
        assert_eq!(route("Old Posts/a.md", Some("/blog")), "/blog/old-posts/a");
    }

    #[test]
    fn trailing_slash_on_the_prefix_is_ignored() {
        assert_eq!(route("a.mdx", Some("/blog/")), "/blog/a");
    }

    // A file named `index` stands for its directory, so the directory itself
    // is the route rather than gaining a redundant final segment.
    #[test]
    fn index_file_takes_its_directory_route() {
        assert_eq!(route("my-post/index.mdx", Some("/blog")), "/blog/my-post");
        assert_eq!(route("my-post/index.md", Some("/blog")), "/blog/my-post");
    }

    #[test]
    fn index_file_collapses_through_several_directories() {
        assert_eq!(
            route("archive/old-post/index.mdx", Some("/blog")),
            "/blog/archive/old-post"
        );
    }

    // A sibling of an index file is unaffected.
    #[test]
    fn sibling_of_index_keeps_its_own_segment() {
        assert_eq!(
            route("my-post/appendix.mdx", Some("/blog")),
            "/blog/my-post/appendix"
        );
    }

    #[test]
    fn index_at_the_scan_root_is_the_prefix() {
        assert_eq!(route("index.mdx", Some("/blog")), "/blog");
        assert_eq!(route("index.mdx", None), "/");
    }

    #[test]
    fn slug_is_the_kebab_cased_stem() {
        assert_eq!(Slug::derive(Path::new("/c/MyPost.mdx")).as_str(), "my-post");
    }

    #[test]
    fn slug_of_an_index_file_is_its_directory() {
        assert_eq!(
            Slug::derive(Path::new("/c/My Post/index.mdx")).as_str(),
            "my-post"
        );
    }

    #[test]
    fn distinct_routes_do_not_collide() {
        let (a, b) = (
            Route::derive(Path::new("one.mdx"), None),
            Route::derive(Path::new("two.mdx"), None),
        );
        let claims = [
            (&a, Path::new("/content/one.mdx")),
            (&b, Path::new("/content/two.mdx")),
        ];
        assert!(check_route_collisions(claims, Span::call_site()).is_ok());
    }

    // `one.mdx` and `one/index.mdx` both claim `/one`. Left unchecked the
    // winner would depend on the order the directory happened to be walked.
    #[test]
    fn index_file_colliding_with_a_flat_sibling_is_an_error() {
        let flat = Route::derive(Path::new("one.mdx"), None);
        let index = Route::derive(Path::new("one/index.mdx"), None);
        let claims = [
            (&flat, Path::new("/content/one.mdx")),
            (&index, Path::new("/content/one/index.mdx")),
        ];
        let message = check_route_collisions(claims, Span::call_site())
            .expect_err("the two files claim one route")
            .to_string();
        assert_eq!(
            message,
            "mdx_pages! derives the route '/one' from two files: '/content/one.mdx' and \
             '/content/one/index.mdx'; rename one of them"
        );
    }

    // Kebab-casing can map two distinct filenames onto one route.
    #[test]
    fn kebab_cased_names_colliding_is_an_error() {
        let dashed = Route::derive(Path::new("my-post.mdx"), Some("/blog"));
        let underscored = Route::derive(Path::new("my_post.mdx"), Some("/blog"));
        let claims = [
            (&dashed, Path::new("/content/my-post.mdx")),
            (&underscored, Path::new("/content/my_post.mdx")),
        ];
        assert!(check_route_collisions(claims, Span::call_site()).is_err());
    }

    #[test]
    fn every_collision_is_reported() {
        let a = Route::derive(Path::new("a.mdx"), None);
        let claims = [
            (&a, Path::new("/c/a.mdx")),
            (&a, Path::new("/c/A.mdx")),
            (&a, Path::new("/c/a_.mdx")),
        ];
        let errors = check_route_collisions(claims, Span::call_site())
            .expect_err("three files claim one route");
        assert_eq!(errors.into_iter().count(), 2);
    }
}
