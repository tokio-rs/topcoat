use http::StatusCode;
use topcoat_core::{
    context::Cx,
    error::{Error, Result},
};

use crate::response::{IntoResponse, Response};

/// Builds an internal-server-error (HTTP 500) response.
///
/// Use this when a handler needs to turn an unexpected application error
/// into a response without exposing the underlying error to the client.
///
/// # Examples
///
/// ```rust
/// # use topcoat::Error;
/// # struct Dashboard;
/// # async fn fetch_dashboard(_cx: &Cx) -> Result<Dashboard, Error> { Ok(Dashboard) }
/// use topcoat::{Result, context::Cx, router::error::internal_server_error};
///
/// async fn load_dashboard(cx: &Cx) -> Result<Dashboard> {
///     let dashboard = fetch_dashboard(cx).await.map_err(internal_server_error)?;
///
///     Ok(dashboard)
/// }
/// ```
pub fn internal_server_error(error: impl Into<Error>) -> InternalServerError {
    InternalServerError::new(error.into())
}

/// An internal-server-error response carried as the `Err` variant of a handler `Result`.
///
/// Construct one with [`internal_server_error`].
#[derive(Debug, Clone)]
pub struct InternalServerError {
    inner: Error,
}

impl InternalServerError {
    fn new(inner: Error) -> Self {
        Self { inner }
    }
}

impl From<Error> for InternalServerError {
    fn from(value: Error) -> Self {
        Self::new(value)
    }
}

impl std::fmt::Display for InternalServerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("internal server error")
    }
}

impl std::error::Error for InternalServerError {}

/// The client gets a generic body, so the underlying error is written to
/// stderr; otherwise nothing records why the request failed.
impl IntoResponse for InternalServerError {
    fn into_response(self, cx: &Cx) -> Result<Response> {
        match (crate::request::try_method(cx), crate::request::try_uri(cx)) {
            (Some(method), Some(uri)) => {
                eprintln!("internal server error: {method} {uri}: {:?}", self.inner);
            }
            _ => eprintln!("internal server error: {:?}", self.inner),
        }
        (StatusCode::INTERNAL_SERVER_ERROR, "internal server error").into_response(cx)
    }
}
