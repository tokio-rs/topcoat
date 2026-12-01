# Harbor Market: Laravel Rust

The Harbor Market storefront from [`SPEC.md`](../../SPEC.md), written as a [Laravel Rust](https://laravel.com/rust) application with server-rendered views. Laravel Rust is in beta (0.1.x), so expect its defaults and performance to change between releases.

## Stack

| Piece | Version |
|-------|---------|
| [Laravel Rust](https://laravel.com/rust/docs) (`laravel-rust` crate), on its Axum and Tokio server | 0.1.3 |
| MiniJinja views (Jinja syntax), Laravel's view layer | bundled with Laravel |
| Vite with `laravel-vite-plugin` and `@tailwindcss/vite` | Vite 8, Tailwind CSS 4.3.3 |
| tower-http `CompressionLayer` (gzip), as Laravel's middleware docs show | 0.7.1 |
| `time` for typed dates in the dataset | 0.3.55 |
| Client-side behavior | `resources/js/app.js`, plain JS, the reference's script |

The crate is built without its default `inertia` feature, since the store renders views rather than Inertia pages.

## Running

```sh
npm ci && npm run build
cargo build --release
APP_ENV=production APP_DEBUG=false APP_KEY=base64:aGFyYm9yLW1hcmtldC1iZW5jaG1hcmstZHVtbXkhISE= APP_URL=http://127.0.0.1 LOG_LEVEL=warning PORT=8000 ./run.sh target/release/harbor-laravel-rust
```

`BENCH_DATA_DIR` defaults to `../../data`. The binary reads `resources/views` and `public/build` at runtime, so start it from this directory, as Laravel's deployment guide says.

## Layout

The layout follows the Laravel Rust skeleton:

- `src/app.rs`: the application builder: services, routing, middleware and view filters.
- `src/routes/`: `web.rs` (pages), `api.rs` (the JSON API under `/api`) and `health.rs` (the plaintext probe).
- `src/http/handlers/`: one module per resource, `api/` for the JSON handlers.
- `src/http/middleware.rs`: shares the cart badge with every view of a request.
- `src/http/views.rs`: the data the shared components receive (product cards, palette, breadcrumbs).
- `src/catalog/`: the dataset and its startup indexes, the same code as the reference app's `src/data/`.
- `resources/views/`: `layouts/app.html`, `partials/` (header and footer), `components.html` (macros for the product card, product image, stars, breadcrumbs, pagination and status badge), the pages, `errors/404.html` and `errors/422.html`, and `icons/` (inline SVGs pulled in with `include`).

## Server, threads and compression

- **Server.** The binary serves with `Application::run`, Laravel's own server on a default multi-threaded Tokio runtime. `run.sh` maps `PORT` onto `SERVER_PORT` and binds `127.0.0.1`.
- **Threads.** Laravel has no thread setting and builds its runtime with `tokio::runtime::Runtime::new()`, so `run.sh` maps `BENCH_THREADS=N` onto `TOKIO_WORKER_THREADS=N`.
- **Compression.** `BENCH_COMPRESSION=on` appends `layer(CompressionLayer::new())` to the global middleware, the way the middleware guide adds Tower layers.
- **Logging.** `LOG_LEVEL=warning` silences the per-request log line. Errors still log.
- **Production mode.** `APP_ENV=production` and `APP_DEBUG=false`, so views are compiled once and cached, and `TrustHosts` is on. `APP_URL` is `http://127.0.0.1`, the host the runner sends.

## Middleware

Every default middleware stays:

- Global: `SecurityHeaders`, `TrustHosts`, `HandleCors`, `SpoofMethods`, `TrimStrings`, `ConvertEmptyStringsToNull`.
- `web` group: `EncryptCookies`, `StartSession` and `PreventRequestForgery`. The default session driver is the encrypted cookie driver, which needs no database, so the session stays.
- `api` group: empty by default.

Changes from the defaults:

| Change | Why |
|--------|-----|
| `EncryptCookies::except(["cart_count"])` | The client-side script writes the cart cookie, so it must stay unencrypted. This is the documented way to exclude a cookie. |
| `share_cart_count` appended to the `web` group | Shares the cart badge with every view, including error pages, as the views guide suggests for per-request data. |
| No Inertia middleware | The store has no Inertia pages. |

Because `StartSession` always writes the session cookie, every HTML response sets `laravel_session` and `XSRF-TOKEN` cookies. `bench verify` warns about this. It is Laravel's default behavior, and the cost of encrypting both cookies on every page is part of the measurement.

## Judgment calls

- **Views, not Inertia.** New Laravel Rust apps default to Inertia and React. The views guide recommends server-rendered views for HTML pages, which matches the SPEC's `ssr` storefront and keeps the client payload to the two interactive pieces.
- **View data.** Handlers pass `Serialize` structs to `view(...)`, which Laravel turns into JSON values before MiniJinja renders them. That conversion happens on every request and is part of the measurement.
- **Components.** Shared components are MiniJinja macros in `components.html`, imported with `{% from "components" import ... %}`, as the templates guide shows. The palette's class strings live in `src/http/views.rs` and the status badge's in the macro, both as literals that Tailwind scans.
- **URLs.** Templates link with `route("handlers::products::index", category=...)` and handlers with `route!` and `url::route`, so links are absolute (`http://127.0.0.1:<port>/products`), which is what Laravel generates. The about page is a `route.view` route with no handler, so it is linked with `url("/about")`, as the routing guide says.
- **Formatting.** Dates use Laravel's `date` template filter with strftime formats (`"%b %-d, %Y"`, `"%b %-d, %Y %H:%M"`, and ISO forms for `datetime` attributes). Money, counts and the one-decimal rating are small custom filters registered with `views.minijinja(...)`, since neither Rust nor Laravel has a locale-aware number formatter.
- **Health.** Laravel's own health check answers with an HTML page, and the SPEC wants `ok` as `text/plain`. `/health` is a plain route registered with `routing.routes(...)`, outside the `web` and `api` groups, and Laravel's check stays at `/up`.
- **Errors.** HTML errors use `laravel::abort(404)` and `abort(422)`, which render `errors/404.html` and `errors/422.html` in the full layout. Unknown paths, including under `/api`, reach the `web` fallback. API errors are explicit `{"error": "..."}` JSON responses with the SPEC's messages.
- **Cart body.** Laravel answers a body that isn't valid JSON with a `400` before the handler runs. The cart handler takes `laravel::Result<Request>` so that case gets the SPEC's `422` too. The body is decoded with `request.json()` into a `#[laravel::input]` struct, so Laravel's input rules apply: a numeric string such as `"1"` is accepted as an integer, and a JSON body without a `Content-Type` is accepted. Neither case is part of the parity check.
- **Static files.** Vite writes content-hashed files to `public/build`, and Laravel serves `public/` with tower-http's `ServeDir`, which sends no long-lived `Cache-Control` header.
- **Data.** The `Store` is loaded in `configure()` and registered with `app.instance(...)`, so it is ready before the server answers `/health`. Handlers take `Inject<Store>`.
