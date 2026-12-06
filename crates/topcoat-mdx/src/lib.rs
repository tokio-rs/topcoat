#![doc = include_str!("../docs/module.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Builds a component registry that maps MDX tag names to Rust component
/// paths.
///
/// The braced block is read as tokens by the MDX macros.
///
/// ```text
/// mdx_components! {
///     Callout => crate::components::callout,
///     Divider => crate::components::divider,
/// }
/// ```
#[macro_export]
macro_rules! mdx_components {
    ($($name:ident => $path:path),* $(,)?) => {
        { $($name => $path),* }
    };
}
