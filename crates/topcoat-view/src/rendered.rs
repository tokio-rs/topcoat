#[cfg(feature = "http")]
use http::{HeaderMap, StatusCode};

/// Rendered HTML with the status code and response headers declared in it.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct Rendered {
    /// The rendered HTML.
    pub html: String,
    /// The first status code declared, if any.
    #[cfg(feature = "http")]
    pub status_code: Option<StatusCode>,
    /// The declared response headers.
    ///
    /// Each name carries the values of the first declaration that mentioned
    /// it.
    #[cfg(feature = "http")]
    pub headers: HeaderMap,
}
