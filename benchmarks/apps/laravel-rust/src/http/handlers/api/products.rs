use laravel::prelude::*;
use serde::Serialize;

use super::error;
use crate::catalog::{Listing, ListingError, ProductSummary, Store};
use crate::http::handlers::products::ListingQuery;

#[derive(Serialize)]
struct ProductPage<'a> {
    items: Vec<ProductSummary<'a>>,
    page: usize,
    page_count: usize,
    total: usize,
}

pub async fn index(store: Inject<Store>, Query(query): Query<ListingQuery>) -> Response {
    let listing = match Listing::new(&store, &query.into()) {
        Ok(listing) => listing,
        Err(ListingError::CategoryNotFound) => return error(StatusCode::NOT_FOUND, "category not found"),
        Err(ListingError::PageNotFound) => return error(StatusCode::NOT_FOUND, "page not found"),
        Err(ListingError::InvalidSort) => return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid sort"),
        Err(ListingError::InvalidPage) => return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid page"),
    };

    Json(ProductPage {
        items: listing.products().map(ProductSummary::from).collect(),
        page: listing.page,
        page_count: listing.page_count,
        total: listing.total,
    })
    .into_response()
}

/// The id is taken as text so that a non-numeric id gets the API's JSON error too.
pub async fn show(store: Inject<Store>, Params(id): Params<String>) -> Response {
    match id.parse().ok().and_then(|id| store.product(id)) {
        Some(product) => Json(product).into_response(),
        None => error(StatusCode::NOT_FOUND, "product not found"),
    }
}
