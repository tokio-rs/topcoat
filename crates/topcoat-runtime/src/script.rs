use std::borrow::Cow;

use topcoat_asset::{AssetId, AssetOptions, ConstWriter};

#[doc(hidden)]
pub use topcoat_asset;

/// The ID of the asset returned by [`script!`](crate::script), which is the
/// same in every application.
pub const SCRIPT_ID: AssetId = AssetId::new("topcoat-runtime", "script", &SCRIPT_OPTIONS);

#[doc(hidden)]
pub const SCRIPT_OPTIONS: AssetOptions = AssetOptions {
    rename: Some(Cow::Borrowed("topcoat")),
    ..AssetOptions::NONE
};

/// The directory that holds the generated scripts.
#[doc(hidden)]
pub const SCRIPT_DIR: &str = env!("OUT_DIR");

/// Joins [`SCRIPT_DIR`] and `file`, which starts with a slash.
///
/// `N` is the length of both together.
#[doc(hidden)]
#[must_use]
pub const fn script_path<const N: usize>(file: &str) -> [u8; N] {
    let mut out = [0; N];
    let mut writer = ConstWriter::new(&mut out);
    writer.write_bytes(SCRIPT_DIR.as_bytes());
    writer.write_bytes(file.as_bytes());
    out
}

/// Returns the generated browser script of the calling crate as a Topcoat asset.
///
/// The file does not have to exist when the crate is compiled.
///
/// ```rust
/// use topcoat::{Result, context::Cx, runtime, view::{View, view}};
///
/// async fn head(cx: &Cx) -> Result<impl View> {
///     Ok(view! {
///         <script type="module" src=(runtime::script!())></script>
///     })
/// }
/// ```
#[macro_export]
macro_rules! script {
    () => {{
        // The package name keeps binaries with the same name in different
        // packages apart.
        const FILE: &str = ::core::concat!(
            "/",
            ::core::env!("CARGO_PKG_NAME"),
            ".",
            ::core::env!("CARGO_CRATE_NAME"),
            ".js"
        );
        const PATH_BYTES: [u8; $crate::SCRIPT_DIR.len() + FILE.len()] = $crate::script_path(FILE);
        const PATH: &str = match ::core::str::from_utf8(&PATH_BYTES) {
            ::core::result::Result::Ok(path) => path,
            ::core::result::Result::Err(_) => ::core::panic!("the script path is not valid UTF-8"),
        };
        const LEN: usize =
            $crate::topcoat_asset::RawAsset::encoded_len(PATH, &$crate::SCRIPT_OPTIONS);
        static ENCODED: [u8; LEN] = $crate::topcoat_asset::RawAsset::encode(
            $crate::SCRIPT_ID,
            PATH,
            &$crate::SCRIPT_OPTIONS,
        );
        $crate::topcoat_asset::Asset::new(&ENCODED)
    }};
}
