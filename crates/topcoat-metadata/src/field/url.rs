use std::borrow::Cow;

#[cfg(feature = "asset")]
use topcoat_asset::{Asset, asset_config};
use topcoat_core::{
    base_url::base_url,
    context::Cx,
    url_form::{UrlForm, url_form},
};
#[cfg(feature = "router")]
use topcoat_router::{Href, HrefTarget, request::uri};
#[cfg(feature = "view")]
use topcoat_view::{AttributeValueFragment, Formatter};

/// A metadata URL that points to a page or an image.
///
/// [`resolve`](Self::resolve) returns the URL for the current request. The
/// context's [URL form](url_form) controls whether it includes the site's
/// base URL.
#[derive(Clone)]
#[non_exhaustive]
pub enum Url {
    /// A fixed URL, either absolute or relative to the site root, such as
    /// `/images/logo.png`.
    Str(Cow<'static, str>),
    /// The current request's URL with the query string left out.
    #[cfg(feature = "router")]
    Current,
    /// A link to a page or route that has no path parameters.
    #[cfg(feature = "router")]
    Route(&'static (dyn HrefTarget + Sync)),
    /// A link to an asset in the bundle.
    #[cfg(feature = "asset")]
    Asset(Asset),
}

impl Url {
    /// Links to a page or route, for example `Url::route(&about)`.
    /// The target must have no path parameters.
    #[cfg(feature = "router")]
    #[must_use]
    pub fn route(target: &'static (dyn HrefTarget + Sync)) -> Self {
        Self::Route(target)
    }

    /// Builds the URL using the request and [URL form](url_form) in `cx`.
    ///
    /// When absolute URLs are requested, a path relative to the site root
    /// gets the [base URL](base_url) from `cx` added before it. URLs that
    /// are already absolute stay unchanged.
    ///
    /// # Panics
    ///
    /// Panics if resolving the URL needs a base URL that is missing from
    /// `cx`. Also panics if the target route has path parameters or the
    /// asset is missing from the asset configuration.
    #[must_use]
    pub fn resolve<'a>(&'a self, cx: &'a Cx) -> Cow<'a, str> {
        match self {
            Self::Str(url) => in_form(cx, Cow::Borrowed(url)),
            #[cfg(feature = "router")]
            Self::Current => in_form(cx, Cow::Borrowed(uri(cx).path())),
            #[cfg(feature = "router")]
            Self::Route(target) => Cow::Owned(Href::new(*target, ()).resolve(cx)),
            #[cfg(feature = "asset")]
            Self::Asset(asset) => Cow::Owned(asset_config(cx).resolve(cx, *asset)),
        }
    }
}

impl From<&'static str> for Url {
    fn from(url: &'static str) -> Self {
        Self::Str(Cow::Borrowed(url))
    }
}

impl From<String> for Url {
    fn from(url: String) -> Self {
        Self::Str(Cow::Owned(url))
    }
}

impl From<Cow<'static, str>> for Url {
    fn from(url: Cow<'static, str>) -> Self {
        Self::Str(url)
    }
}

#[cfg(feature = "asset")]
impl From<Asset> for Url {
    fn from(asset: Asset) -> Self {
        Self::Asset(asset)
    }
}

/// Renders the URL in an HTML attribute using the view's [URL form](url_form).
/// For example, `<link rel="canonical" href=(canonical)>`.
#[cfg(feature = "view")]
impl AttributeValueFragment for &Url {
    fn attribute_present(&self) -> bool {
        true
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        match self {
            Url::Str(url) => {
                write_base(cx, url, f);
                f.write_str(url);
            }
            #[cfg(feature = "router")]
            Url::Current => {
                let path = uri(cx).path();
                write_base(cx, path, f);
                f.write_str(path);
            }
            #[cfg(feature = "router")]
            Url::Route(target) => {
                AttributeValueFragment::fmt(Href::new(*target, ()), cx, f);
            }
            #[cfg(feature = "asset")]
            Url::Asset(asset) => {
                AttributeValueFragment::fmt(*asset, cx, f);
            }
        }
    }
}

/// A [`Url`] that renders in the absolute form in an HTML attribute,
/// whatever [URL form](url_form) the view uses.
#[cfg(feature = "view")]
pub(crate) struct AbsoluteUrl<'a>(pub(crate) &'a Url);

#[cfg(feature = "view")]
impl AttributeValueFragment for AbsoluteUrl<'_> {
    fn attribute_present(&self) -> bool {
        true
    }

    fn fmt(self, cx: &Cx, f: &mut Formatter<'_>) {
        match self.0 {
            Url::Str(url) => {
                if is_site_relative(url) {
                    f.write_str(base_url(cx).as_str());
                }
                f.write_str(url);
            }
            #[cfg(feature = "router")]
            Url::Current => {
                let path = uri(cx).path();
                if is_site_relative(path) {
                    f.write_str(base_url(cx).as_str());
                }
                f.write_str(path);
            }
            #[cfg(feature = "router")]
            Url::Route(target) => {
                AttributeValueFragment::fmt(Href::new(*target, ()).absolute(), cx, f);
            }
            // An asset takes its form from the context.
            #[cfg(feature = "asset")]
            Url::Asset(asset) => {
                AttributeValueFragment::fmt(*asset, &cx.with(UrlForm::Absolute), f);
            }
        }
    }
}

/// Adds the base URL when `cx` requests absolute URLs and `url` is relative
/// to the site root. Otherwise, returns `url` unchanged.
fn in_form<'a>(cx: &Cx, url: Cow<'a, str>) -> Cow<'a, str> {
    if needs_base(cx, &url) {
        Cow::Owned(base_url(cx).join(&url))
    } else {
        url
    }
}

/// Writes the base URL to `f` when `url` needs that prefix.
#[cfg(feature = "view")]
fn write_base(cx: &Cx, url: &str, f: &mut Formatter<'_>) {
    if needs_base(cx, url) {
        f.write_str(base_url(cx).as_str());
    }
}

/// Checks whether `url` needs a base URL to match the form requested by `cx`.
fn needs_base(cx: &Cx, url: &str) -> bool {
    url_form(cx) == UrlForm::Absolute && is_site_relative(url)
}

/// Checks whether `url` is a path relative to the site root.
///
/// Only these paths take a base URL in the absolute form. The base URL has
/// no trailing slash, so it can go directly before the path.
fn is_site_relative(url: &str) -> bool {
    // `//host/path` is relative to the scheme only, not to the site root.
    url.starts_with('/') && !url.starts_with("//")
}
