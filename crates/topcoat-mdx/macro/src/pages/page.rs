use std::path::{Path, PathBuf};

use proc_macro2::Span;

use super::{Route, Slug};
use crate::{
    compile::MdxDocument,
    source::{MacroKind, read_to_string},
};

/// A discovered page: its file, parsed content and the names derived from its
/// location.
pub(crate) struct Page {
    pub(crate) path: PathBuf,
    pub(crate) document: MdxDocument,
    pub(crate) route: Route,
    pub(crate) slug: Slug,
}

impl Page {
    /// Reads and parses the file at `path`, found below `scan_dir`.
    ///
    /// # Errors
    ///
    /// Returns an error at `span` when the file cannot be read or parsed.
    pub(crate) fn load(
        path: PathBuf,
        scan_dir: &Path,
        prefix: Option<&str>,
        span: Span,
    ) -> syn::Result<Self> {
        let content = read_to_string(&path, MacroKind::MdxPages, span)?;
        let document = MdxDocument::parse(content, MacroKind::MdxPages, span)?;
        let relative = path.strip_prefix(scan_dir).unwrap_or(&path);
        Ok(Self {
            route: Route::derive(relative, prefix),
            slug: Slug::derive(&path),
            document,
            path,
        })
    }
}
