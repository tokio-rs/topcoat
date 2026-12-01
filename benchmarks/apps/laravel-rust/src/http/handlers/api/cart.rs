use laravel::prelude::*;
use serde::Serialize;

use super::error;
use crate::catalog::Store;

#[laravel::input]
pub struct CartRequest {
    product_id: i64,
    quantity: i64,
}

#[derive(Serialize)]
struct CartLine<'a> {
    product_id: u32,
    name: &'a str,
    quantity: u32,
    unit_price_cents: u32,
    line_total_cents: u64,
}

/// Validates a cart line and prices it. Nothing is stored.
///
/// The request is taken as a `Result` because Laravel answers a body that isn't JSON with a `400`
/// before the handler runs, and every invalid cart request is a `422` here.
pub async fn store(store: Inject<Store>, request: laravel::Result<Request>) -> Response {
    let invalid = |message: &str| error(StatusCode::UNPROCESSABLE_ENTITY, message);

    let Ok(line) = request.and_then(|request| request.json::<CartRequest>()) else {
        return invalid("invalid request body");
    };
    let Some(product) = u32::try_from(line.product_id).ok().and_then(|id| store.product(id)) else {
        return invalid("product not found");
    };
    if product.is_sold_out() {
        return invalid("product is sold out");
    }
    let max = product.max_quantity();
    let Some(quantity) = u32::try_from(line.quantity).ok().filter(|quantity| (1..=max).contains(quantity)) else {
        return invalid(&format!("quantity must be between 1 and {max}"));
    };

    Json(CartLine {
        product_id: product.id,
        name: &product.name,
        quantity,
        unit_price_cents: product.price_cents,
        line_total_cents: u64::from(product.price_cents) * u64::from(quantity),
    })
    .into_response()
}
