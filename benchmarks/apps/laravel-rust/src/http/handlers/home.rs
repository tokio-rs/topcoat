use laravel::prelude::*;
use laravel::view::View;

use crate::catalog::Store;
use crate::http::views::ProductCard;

pub async fn show(store: Inject<Store>) -> View {
    let featured: Vec<_> = store.featured().map(|product| ProductCard::new(&store, product)).collect();

    view("home", data! { categories => store.categories(), featured })
}
