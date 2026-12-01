use laravel::prelude::*;
use laravel::view::View;

use crate::catalog::Store;

pub async fn index(store: Inject<Store>) -> View {
    view("orders.index", data! { summary => store.order_summary(), orders => store.orders() })
}
