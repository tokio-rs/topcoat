#![doc = include_str!("../docs/module.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub use topcoat_mdx_macro::compile_mdx;

#[doc = include_str!("../macro/docs/mdx_components.md")]
#[macro_export]
macro_rules! mdx_components {
    ($($name:ident => $path:path),* $(,)?) => {
        { $($name => $path),* }
    };
}
