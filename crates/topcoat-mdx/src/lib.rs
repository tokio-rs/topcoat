#![doc = include_str!("../docs/module.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub use topcoat_mdx_macro::{compile_mdx, mdx_page, mdx_pages};

#[cfg(feature = "frontmatter")]
#[doc(hidden)]
pub mod __private;
mod entry;
mod format;

pub use entry::*;
pub use format::*;

#[doc = include_str!("../macro/docs/mdx_components.md")]
#[macro_export]
macro_rules! mdx_components {
    ($($name:ident => $path:path),* $(,)?) => {
        { $($name => $path),* }
    };
}
