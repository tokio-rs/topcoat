// Without the `serve` feature the docs' links to the serving constructor
// cannot resolve; they degrade to plain text instead of failing the build.
#![cfg_attr(not(feature = "serve"), allow(rustdoc::broken_intra_doc_links))]

#[cfg(feature = "serve")]
use std::path::PathBuf;
use std::{collections::HashMap, fmt};

use topcoat_core::{
    context::{Cx, try_context},
    url_form::{UrlForm, url_form},
};

#[cfg(feature = "serve")]
use crate::AssetBundle;
#[cfg(feature = "serve")]
use crate::serve::ASSET_ROUTE_PREFIX;
use crate::{Asset, AssetCatalog, AssetId, BundledAsset};

/// Where the bundled assets are hosted.
#[derive(Debug, Clone)]
pub(crate) enum Host {
    /// Served by the application itself under the internal asset route
    /// prefix, reading files from this bundle directory.
    #[cfg(feature = "serve")]
    Serve { dir: PathBuf },
    /// Hosted externally; asset URLs are formed against this base URL.
    External { base_url: String },
}

impl Host {
    /// The base URL of the files on this host, without a trailing `/`.
    fn base_url(&self) -> &str {
        match self {
            #[cfg(feature = "serve")]
            Self::Serve { .. } => ASSET_ROUTE_PREFIX,
            Self::External { base_url } => base_url,
        }
    }
}

/// The catalog and host used to resolve asset URLs.
///
/// Register it with the router's `assets` method. Use [`serve`](Self::serve)
/// to serve files from the application or [`hosted_at`](Self::hosted_at) to
/// resolve URLs on an external host. Passing a bundle directly as
/// `.assets(bundle)` serves it from the application.
///
/// [`resolve`](Self::resolve) returns an asset's URL. Views use the same
/// configuration when rendering [`Asset`] values.
#[derive(Debug, Clone)]
pub struct AssetConfig {
    pub(crate) catalog: AssetCatalog,
    pub(crate) host: Host,
    /// The URL of every asset in the catalog on the host, without the
    /// application's base URL.
    urls: HashMap<AssetId, String>,
}

impl AssetConfig {
    /// Creates the configuration for a catalog whose files are on `host`.
    fn new(catalog: AssetCatalog, host: Host) -> Self {
        let base_url = host.base_url();
        let urls = catalog
            .entries()
            .map(|(id, asset)| (id, format!("{base_url}/{}", asset.encoded_name())))
            .collect();
        Self {
            catalog,
            host,
            urls,
        }
    }

    /// Serves the bundle's files from the application.
    ///
    /// Each asset in the bundle is added as an HTTP route under the internal
    /// asset route prefix. This is the conversion used when an [`AssetBundle`]
    /// is registered directly, so `.assets(AssetConfig::serve(bundle))` and
    /// `.assets(bundle)` are equivalent.
    #[cfg(feature = "serve")]
    #[must_use]
    pub fn serve(bundle: AssetBundle) -> Self {
        let AssetBundle { dir, catalog } = bundle;
        Self::new(catalog, Host::Serve { dir })
    }

    /// Hosts the bundled assets externally at `base_url` instead of serving
    /// them from the application.
    ///
    /// Upload the bundled files to `base_url` separately. This configuration
    /// adds no asset routes. URLs are `{base_url}/{bundled-filename}`, with
    /// trailing slashes removed from `base_url`. The filenames contain content
    /// hashes, so the host can use long-lived, immutable caching.
    ///
    /// `assets` must convert into an [`AssetCatalog`]. For example, pass a
    /// loaded bundle or an embedded [`Manifest`](crate::Manifest):
    ///
    /// ```
    /// use topcoat::asset::{AssetConfig, Manifest};
    ///
    /// let manifest = Manifest::parse("version = 1\nassets = []").unwrap();
    /// let config = AssetConfig::hosted_at("https://cdn.example.com/assets", manifest);
    /// ```
    #[must_use]
    pub fn hosted_at(base_url: impl Into<String>, assets: impl Into<AssetCatalog>) -> Self {
        let mut base_url = base_url.into();
        while base_url.ends_with('/') {
            base_url.pop();
        }
        Self::new(assets.into(), Host::External { base_url })
    }

    /// The catalog mapping [`AssetId`](crate::AssetId)s to their bundled
    /// files.
    #[must_use]
    pub fn catalog(&self) -> &AssetCatalog {
        &self.catalog
    }

    /// Look up the bundled file for an [`Asset`] in the catalog.
    #[must_use]
    pub fn get(&self, asset: Asset) -> Option<&BundledAsset> {
        self.catalog.get(asset.id())
    }

    /// The base URL used to resolve asset URLs, without a trailing `/`.
    #[must_use]
    pub fn base_url(&self) -> &str {
        self.host.base_url()
    }

    /// Writes the hosted URL of `asset` into `write` as
    /// `{base_url}/{bundled-filename}`. The filename is percent-encoded as
    /// one path segment.
    ///
    /// Uses the [URL form](url_form) in `cx`. When absolute URLs are requested,
    /// an asset path relative to the site root gets the application's
    /// [base URL](topcoat_core::base_url::base_url) added before it. This
    /// includes assets served by the application.
    ///
    /// Views use this method to render [`Asset`] values.
    /// [`resolve`](Self::resolve) returns the same URL as a `String`.
    ///
    /// # Errors
    ///
    /// Propagates errors from writing to `write`.
    ///
    /// # Panics
    ///
    /// Panics if `asset` is missing from the catalog, or if resolving its URL
    /// requires an application base URL that is missing from `cx`.
    #[track_caller]
    pub fn fmt_url(&self, cx: &Cx, asset: Asset, write: &mut dyn fmt::Write) -> fmt::Result {
        let Some(url) = self.urls.get(&asset.id()) else {
            panic!("failed to resolve asset {asset:?} in the asset catalog");
        };
        let host = self.base_url();
        // `//host/path` is relative to the scheme only, not to the site root.
        if url_form(cx) == UrlForm::Absolute && host.starts_with('/') && !host.starts_with("//") {
            write.write_str(topcoat_core::base_url::base_url(cx).as_str())?;
        }
        write.write_str(url)
    }

    /// Returns the hosted URL of `asset` as `{base_url}/{bundled-filename}`,
    /// using the [URL form](url_form) in `cx`.
    ///
    /// # Panics
    ///
    /// Panics if `asset` is missing from the catalog, or if resolving its URL
    /// requires an application base URL that is missing from `cx`.
    #[must_use]
    #[track_caller]
    pub fn resolve(&self, cx: &Cx, asset: Asset) -> String {
        let mut url = String::new();
        let _ = self.fmt_url(cx, asset, &mut url);
        url
    }
}

/// Converts a bundle into the configuration serving it from the application.
#[cfg(feature = "serve")]
impl From<AssetBundle> for AssetConfig {
    fn from(bundle: AssetBundle) -> Self {
        AssetConfig::serve(bundle)
    }
}

/// Borrows the asset configuration stored in the context.
///
/// # Panics
///
/// Panics if no [`AssetConfig`] was registered. Use [`try_asset_config`] to
/// handle that case.
#[must_use]
#[track_caller]
pub fn asset_config(cx: &Cx) -> &AssetConfig {
    match try_asset_config(cx) {
        Some(config) => config,
        None => panic!(
            "attempted to access the asset config, but none was registered; \
             register one on the router builder with `.assets(...)`"
        ),
    }
}

/// Borrows the asset configuration stored in the context, or returns `None`
/// if none was registered.
#[must_use]
pub fn try_asset_config(cx: &Cx) -> Option<&AssetConfig> {
    try_context(cx)
}

/// Resolves an [`Asset`] to its [`BundledAsset`] in the context's
/// registered [`AssetConfig`].
///
/// # Panics
///
/// Panics if no [`AssetConfig`] was registered, or if its catalog does not
/// contain the given asset. Use [`try_bundled_asset`] to handle those cases.
#[must_use]
#[track_caller]
pub fn bundled_asset(cx: &Cx, asset: Asset) -> &BundledAsset {
    match asset_config(cx).get(asset) {
        Some(asset) => asset,
        None => panic!("failed to resolve asset {asset:?} in the context's asset config"),
    }
}

/// Resolves an [`Asset`] to its [`BundledAsset`] in the context's
/// registered [`AssetConfig`], or returns `None` if no config was registered
/// or its catalog does not contain the given asset.
#[must_use]
pub fn try_bundled_asset(cx: &Cx, asset: Asset) -> Option<&BundledAsset> {
    try_asset_config(cx)?.get(asset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssetId, AssetOptions, Manifest, RawAsset};

    #[test]
    fn hosted_at_trims_trailing_slashes() {
        let config =
            AssetConfig::hosted_at("https://cdn.example.com/assets///", AssetCatalog::default());

        assert_eq!(config.base_url(), "https://cdn.example.com/assets");
    }

    #[test]
    fn resolves_urls_against_the_base_url() {
        const OPTIONS: AssetOptions = AssetOptions::NONE;
        const ID: AssetId = AssetId::new("app", "logo.png", &OPTIONS);
        static ENCODED: [u8; RawAsset::encoded_len("/app/logo.png", &OPTIONS)] =
            RawAsset::encode(ID, "/app/logo.png", &OPTIONS);
        let asset = Asset::new(&ENCODED);

        let manifest = Manifest::parse(&format!(
            r#"
version = 1

[[assets]]
id = {}
file = "logo-1a2b3c4d5e6f7a8b.png"
hash = "0"
content_type = "image/png"
"#,
            ID.as_u64()
        ))
        .unwrap();

        let config = AssetConfig::hosted_at("https://cdn.example.com/assets", manifest);

        assert_eq!(
            config.resolve(&Cx::new(), asset),
            "https://cdn.example.com/assets/logo-1a2b3c4d5e6f7a8b.png"
        );
    }

    #[test]
    fn percent_encodes_hosted_filenames() {
        use crate::{MANIFEST_VERSION, ManifestEntry};

        const ID: AssetId = AssetId::new("app", "logo.svg", &AssetOptions::NONE);
        static ENCODED: [u8; RawAsset::encoded_len("/app/logo.svg", &AssetOptions::NONE)] =
            RawAsset::encode(ID, "/app/logo.svg", &AssetOptions::NONE);
        let asset = Asset::new(&ENCODED);

        for (filename, encoded) in [
            ("logo#dark?50%25.svg", "logo%23dark%3F50%2525.svg"),
            ("logo dark.svg", "logo%20dark.svg"),
            ("{logo}\\dark.svg", "%7Blogo%7D%5Cdark.svg"),
            ("logo(1).svg", "logo%281%29.svg"),
            ("caf\u{e9}.svg", "caf%C3%A9.svg"),
            ("logo-dark_1.2~.svg", "logo-dark_1.2~.svg"),
        ] {
            let manifest = Manifest {
                version: MANIFEST_VERSION,
                assets: vec![ManifestEntry {
                    id: ID,
                    file: filename.to_owned(),
                    hash: "0".to_owned(),
                    content_type: "image/svg+xml".to_owned(),
                }],
            };
            let config = AssetConfig::hosted_at("https://cdn.example.com/assets", manifest);

            assert_eq!(
                config.resolve(&Cx::new(), asset),
                format!("https://cdn.example.com/assets/{encoded}")
            );
        }
    }

    /// Creates a test asset whose manifest names the bundled file
    /// `logo-1a2b3c4d5e6f7a8b.png`.
    fn logo() -> (Asset, Manifest) {
        const OPTIONS: AssetOptions = AssetOptions::NONE;
        const ID: AssetId = AssetId::new("app", "logo.png", &OPTIONS);
        static ENCODED: [u8; RawAsset::encoded_len("/app/logo.png", &OPTIONS)] =
            RawAsset::encode(ID, "/app/logo.png", &OPTIONS);

        let manifest = Manifest::parse(&format!(
            r#"
version = 1

[[assets]]
id = {}
file = "logo-1a2b3c4d5e6f7a8b.png"
hash = "0"
content_type = "image/png"
"#,
            ID.as_u64()
        ))
        .unwrap();
        (Asset::new(&ENCODED), manifest)
    }

    /// Creates a test context with absolute URLs based at `https://example.com`.
    fn absolute() -> Cx {
        Cx::new()
            .with(UrlForm::Absolute)
            .with(topcoat_core::base_url::BaseUrl::new("https://example.com").unwrap())
    }

    #[cfg(feature = "serve")]
    #[test]
    fn served_assets_get_the_base_url_in_the_absolute_form() {
        let (asset, manifest) = logo();
        let config = AssetConfig::new(
            manifest.into(),
            Host::Serve {
                dir: PathBuf::new(),
            },
        );

        assert_eq!(
            config.resolve(&absolute(), asset),
            format!("https://example.com{ASSET_ROUTE_PREFIX}/logo-1a2b3c4d5e6f7a8b.png")
        );
    }

    #[test]
    fn hosted_assets_keep_their_host_in_the_absolute_form() {
        let (asset, manifest) = logo();
        let config = AssetConfig::hosted_at("https://cdn.example.com/assets", manifest);

        assert_eq!(
            config.resolve(&absolute(), asset),
            "https://cdn.example.com/assets/logo-1a2b3c4d5e6f7a8b.png"
        );
    }
}
