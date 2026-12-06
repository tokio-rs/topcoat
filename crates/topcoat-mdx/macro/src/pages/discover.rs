use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use proc_macro2::Span;

use crate::{diagnostics::Diagnostics, source::ManifestDir};

/// Whether `path` names an MDX or Markdown file.
fn is_page(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("mdx") || extension.eq_ignore_ascii_case("md")
        })
}

/// Finds the `.mdx` and `.md` files below `scan_dir`, in a stable order.
///
/// Files are visited in file-name order within each directory, so the same
/// tree always yields the same pages in the same order. Files that
/// `.gitignore` rules hide are skipped, as are files whose symlinks lead
/// outside the manifest directory.
///
/// # Errors
///
/// Returns every directory entry that could not be read, each at `span`.
pub(crate) fn discover_pages(
    scan_dir: &Path,
    manifest: &ManifestDir,
    span: Span,
) -> syn::Result<Vec<PathBuf>> {
    let mut diagnostics = Diagnostics::default();
    let mut pages = Vec::new();

    for entry in WalkBuilder::new(scan_dir)
        .sort_by_file_name(Ord::cmp)
        .build()
    {
        match entry {
            Ok(entry) if is_page(entry.path()) && manifest.contains(entry.path()) => {
                pages.push(entry.into_path());
            }
            Ok(_) => {}
            Err(error) => diagnostics.push(syn::Error::new(
                span,
                format!("mdx_pages! cannot read the scan directory: {error}"),
            )),
        }
    }

    diagnostics.finish()?;
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use proc_macro2::Span;

    use super::{discover_pages, is_page};
    use crate::source::{MacroKind, ManifestDir};

    #[test]
    fn only_markdown_extensions_are_pages() {
        assert!(is_page(Path::new("a.mdx")));
        assert!(is_page(Path::new("a.MD")));
        assert!(!is_page(Path::new("a.txt")));
        assert!(!is_page(Path::new("mdx")));
    }

    #[test]
    fn pages_come_back_in_file_name_order() {
        let span = Span::call_site();
        let manifest = ManifestDir::current(MacroKind::MdxPages, span).expect("manifest dir");
        let dir = manifest
            .resolve_dir("tests/fixtures/tagged-pages", MacroKind::MdxPages, span)
            .expect("fixture directory");
        let names: Vec<_> = discover_pages(&dir, &manifest, span)
            .expect("directory is readable")
            .iter()
            .filter_map(|page| page.file_name()?.to_str().map(str::to_owned))
            .collect();
        assert_eq!(names, ["multi-tag.mdx", "single-tag.mdx"]);
    }

    #[test]
    fn an_empty_directory_has_no_pages() {
        let span = Span::call_site();
        let manifest = ManifestDir::current(MacroKind::MdxPages, span).expect("manifest dir");
        let dir = manifest
            .resolve_dir("tests/fixtures/empty_pages", MacroKind::MdxPages, span)
            .expect("fixture directory");
        let pages = discover_pages(&dir, &manifest, span).expect("readable");
        assert_eq!(pages.len(), 0, "{pages:?}");
    }
}
