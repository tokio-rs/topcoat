use std::path::PathBuf;

use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::http::layer;
use laravel::prelude::*;
use tower_http::compression::CompressionLayer;

use crate::catalog::Store;
use crate::http::middleware::share_cart_count;
use crate::http::{CART_COOKIE, format};
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    // The dataset is loaded before the server starts, so `/health` only answers once it is ready.
    let store = Store::load(&data_dir()).unwrap_or_else(|error| panic!("failed to load the dataset: {error}"));
    let compression = std::env::var("BENCH_COMPRESSION").is_ok_and(|value| value == "on");

    Application::configure()
        .with_services(move |app| {
            app.instance(store);
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(routes::health::routes)
                .health("/up");
        })
        .with_middleware(move |middleware, _| {
            // The client-side script writes the cart cookie, so it stays readable and unencrypted.
            middleware.replace(EncryptCookies::except([CART_COOKIE]));
            middleware.web(|web| {
                web.append(share_cart_count);
            });
            if compression {
                middleware.append(layer(CompressionLayer::new()));
            }
        })
        .with_views(|views, _| {
            views.minijinja(|environment| {
                environment.add_filter("money", format::money);
                environment.add_filter("count", format::count);
                environment.add_filter("rating", format::rating);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}

/// The dataset directory from `BENCH_DATA_DIR`, or the repository's `benchmarks/data`.
fn data_dir() -> PathBuf {
    std::env::var_os("BENCH_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data")))
}
