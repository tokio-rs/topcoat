use laravel::prelude::*;

use crate::http::handlers::api::{cart, products};

pub fn routes(route: &mut Router) {
    route.get("/products", products::index);
    route.get("/products/{product}", products::show);
    route.post("/cart", cart::store);
}
