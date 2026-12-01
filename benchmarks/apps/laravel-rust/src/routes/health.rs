use laravel::prelude::*;

/// The benchmark's readiness probe and plaintext scenario, outside the `web` and `api` groups.
/// Laravel's own health check (`/up`) answers with an HTML page, and the SPEC asks for `ok`.
pub fn routes(route: &mut Router) {
    route.get("/health", async || "ok");
}
