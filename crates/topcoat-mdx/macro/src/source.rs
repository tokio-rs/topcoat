//! Locating and reading the files a macro invocation names.

use std::{
    fs,
    path::{Path, PathBuf},
};

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::LitStr;

/// The macro an error message speaks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MacroKind {
    CompileMdx,
    MdxPage,
    MdxPages,
}

impl MacroKind {
    /// The invocation as an author writes it, for diagnostics.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::CompileMdx => "compile_mdx!",
            Self::MdxPage => "mdx_page!",
            Self::MdxPages => "mdx_pages!",
        }
    }
}

/// The canonical `CARGO_MANIFEST_DIR`, which bounds every path a macro may read.
pub(crate) struct ManifestDir {
    /// The directory as `CARGO_MANIFEST_DIR` spelled it.
    raw: PathBuf,
    /// The same directory with symlinks resolved.
    canonical: PathBuf,
}

impl ManifestDir {
    /// Reads `CARGO_MANIFEST_DIR`, falling back to the current directory when
    /// it is unset.
    ///
    /// # Errors
    ///
    /// Returns an error at `span` when the directory cannot be canonicalized.
    pub(crate) fn current(kind: MacroKind, span: Span) -> syn::Result<Self> {
        let raw = std::env::var_os("CARGO_MANIFEST_DIR")
            .map_or_else(|| PathBuf::from("."), PathBuf::from);
        let canonical = raw.canonicalize().map_err(|error| {
            syn::Error::new(
                span,
                format!(
                    "{} cannot canonicalize CARGO_MANIFEST_DIR '{}': {error}",
                    kind.name(),
                    raw.display()
                ),
            )
        })?;
        Ok(Self { raw, canonical })
    }

    /// Whether `path`, once its symlinks are resolved, lies inside the manifest
    /// directory.
    pub(crate) fn contains(&self, path: &Path) -> bool {
        path.canonicalize()
            .is_ok_and(|resolved| resolved.starts_with(&self.canonical))
    }

    /// Resolves `relative` to a file inside the manifest directory.
    ///
    /// # Errors
    ///
    /// Returns an error at `span` when the path does not exist or resolves
    /// outside the manifest directory.
    pub(crate) fn resolve_file(
        &self,
        relative: &str,
        kind: MacroKind,
        span: Span,
    ) -> syn::Result<PathBuf> {
        let resolved = self.raw.join(relative).canonicalize().map_err(|error| {
            syn::Error::new(
                span,
                format!("{} cannot resolve path '{relative}': {error}", kind.name()),
            )
        })?;
        if resolved.starts_with(&self.canonical) {
            Ok(resolved)
        } else {
            Err(syn::Error::new(
                span,
                format!(
                    "{} path '{relative}' escapes CARGO_MANIFEST_DIR",
                    kind.name()
                ),
            ))
        }
    }

    /// Resolves `relative` to a directory inside the manifest directory.
    ///
    /// The check happens before anything is enumerated, so a directory outside
    /// the manifest is rejected without traversing it or leaking the names of
    /// files in it through diagnostics.
    ///
    /// # Errors
    ///
    /// Returns an error at `span` when the path is not a directory or resolves
    /// outside the manifest directory.
    pub(crate) fn resolve_dir(
        &self,
        relative: &str,
        kind: MacroKind,
        span: Span,
    ) -> syn::Result<PathBuf> {
        let joined = self.raw.join(relative);
        if !joined.is_dir() {
            return Err(syn::Error::new(
                span,
                format!(
                    "{} directory '{relative}' does not exist (resolved: {})",
                    kind.name(),
                    joined.display()
                ),
            ));
        }
        let resolved = joined.canonicalize().map_err(|error| {
            syn::Error::new(
                span,
                format!(
                    "{} cannot canonicalize directory '{relative}': {error}",
                    kind.name()
                ),
            )
        })?;
        if resolved.starts_with(&self.canonical) {
            Ok(resolved)
        } else {
            Err(syn::Error::new(
                span,
                format!(
                    "{} scan directory '{relative}' resolves outside CARGO_MANIFEST_DIR",
                    kind.name()
                ),
            ))
        }
    }
}

/// Reads a UTF-8 file, reporting a failure at `span`.
///
/// # Errors
///
/// Returns an error naming `path` when the file cannot be read.
pub(crate) fn read_to_string(path: &Path, kind: MacroKind, span: Span) -> syn::Result<String> {
    fs::read_to_string(path).map_err(|error| {
        syn::Error::new(
            span,
            format!("{} cannot read '{}': {error}", kind.name(), path.display()),
        )
    })
}

/// Tokens that make cargo rebuild the crate when the file at `path` changes.
///
/// A proc macro reads files behind cargo's back, so nothing else tells it to
/// expand the macro again after an edit. Embedding the file as a constant
/// that is never used does: cargo tracks every file `include_bytes!` reads,
/// and the unused constant adds nothing to the binary. Returns nothing for a
/// path that is not valid UTF-8, which a string literal cannot spell.
pub(crate) fn track_file(path: &Path) -> TokenStream {
    path.to_str().map_or_else(TokenStream::new, |path| {
        let path = LitStr::new(path, Span::call_site());
        quote! { const _: &[u8] = ::core::include_bytes!(#path); }
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use proc_macro2::Span;

    use super::{MacroKind, ManifestDir, track_file};

    fn manifest() -> ManifestDir {
        ManifestDir::current(MacroKind::CompileMdx, Span::call_site())
            .expect("cargo sets CARGO_MANIFEST_DIR for tests")
    }

    #[test]
    fn resolves_a_file_inside_the_manifest() {
        let path = manifest()
            .resolve_file(
                "tests/fixtures/tracer.mdx",
                MacroKind::CompileMdx,
                Span::call_site(),
            )
            .expect("fixture exists");
        assert!(path.ends_with("tests/fixtures/tracer.mdx"));
    }

    #[test]
    fn rejects_a_file_outside_the_manifest() {
        let error = manifest()
            .resolve_file("../Cargo.toml", MacroKind::MdxPage, Span::call_site())
            .expect_err("parent directory is outside the manifest");
        assert_eq!(
            error.to_string(),
            "mdx_page! path '../Cargo.toml' escapes CARGO_MANIFEST_DIR"
        );
    }

    #[test]
    fn missing_file_names_the_macro_and_path() {
        let error = manifest()
            .resolve_file("nope.mdx", MacroKind::CompileMdx, Span::call_site())
            .expect_err("file does not exist");
        assert!(
            error
                .to_string()
                .starts_with("compile_mdx! cannot resolve path 'nope.mdx'"),
            "{error}"
        );
    }

    #[test]
    fn rejects_a_directory_outside_the_manifest() {
        let error = manifest()
            .resolve_dir("..", MacroKind::MdxPages, Span::call_site())
            .expect_err("parent directory is outside the manifest");
        assert_eq!(
            error.to_string(),
            "mdx_pages! scan directory '..' resolves outside CARGO_MANIFEST_DIR"
        );
    }

    #[test]
    fn missing_directory_is_reported() {
        let error = manifest()
            .resolve_dir("no-such-dir", MacroKind::MdxPages, Span::call_site())
            .expect_err("directory does not exist");
        assert!(
            error
                .to_string()
                .starts_with("mdx_pages! directory 'no-such-dir' does not exist"),
            "{error}"
        );
    }

    #[test]
    fn tracking_embeds_the_file_in_an_unused_constant() {
        let tokens = track_file(Path::new("/site/post.mdx")).to_string();
        assert_eq!(
            tokens,
            r#"const _ : & [u8] = :: core :: include_bytes ! ("/site/post.mdx") ;"#
        );
    }
}
