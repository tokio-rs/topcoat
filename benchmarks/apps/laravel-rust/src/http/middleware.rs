use laravel::http::{Next, middleware};
use laravel::prelude::*;

use super::{CART_COOKIE, cart_badge};

/// Shares the cart badge with every view of the request, including error pages.
#[middleware]
pub async fn share_cart_count(request: Request, next: Next) -> Response {
    laravel::view::share("cart_badge", cart_badge(request.cookie(CART_COOKIE).as_deref()));

    next.run(request).await
}
