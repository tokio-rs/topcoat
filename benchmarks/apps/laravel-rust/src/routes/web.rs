use laravel::prelude::*;

use crate::http::handlers::{home, orders, products};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.view("/about", "about");
    route.get("/products", products::index);
    route.get("/products/{product}", products::show);
    route.get("/admin/orders", orders::index);

    route.fallback(async || laravel::abort(404));
}
