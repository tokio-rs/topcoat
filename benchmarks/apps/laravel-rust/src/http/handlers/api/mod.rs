pub mod cart;
pub mod products;

use laravel::prelude::*;
use serde_json::json;

/// A JSON error response with an `{"error": "..."}` body.
pub fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}
