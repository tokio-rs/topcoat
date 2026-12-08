//! The data that views receive for shared components.

use laravel::prelude::*;
use serde::Serialize;

use crate::catalog::{Color, Product, Store};
use crate::http::handlers::{home, products};

/// A product as the product card and product image components show it.
#[derive(Serialize)]
pub struct ProductCard<'a> {
    pub id: u32,
    pub name: &'a str,
    pub tagline: &'a str,
    pub category: &'a str,
    pub price_cents: u32,
    pub compare_at_cents: Option<u32>,
    pub rating: f64,
    pub rating_tenths: u32,
    pub review_count: u32,
    pub stock: u32,
    pub palette: Palette,
}

impl<'a> ProductCard<'a> {
    pub fn new(store: &'a Store, product: &'a Product) -> Self {
        Self {
            id: product.id,
            name: &product.name,
            tagline: &product.tagline,
            category: &store.category_of(product).name,
            price_cents: product.price_cents,
            compare_at_cents: product.compare_at_cents,
            rating: product.rating,
            rating_tenths: product.rating_tenths(),
            review_count: product.review_count,
            stock: product.stock,
            palette: Palette::of(product.color),
        }
    }
}

/// The label and Tailwind classes of a product color.
#[derive(Serialize)]
pub struct Palette {
    pub label: &'static str,
    /// Background of the product image tile.
    pub tile: &'static str,
    /// Fill of the product shape and the color swatch.
    pub accent: &'static str,
}

impl Palette {
    pub fn of(color: Color) -> Self {
        let (tile, accent) = match color {
            Color::Charcoal => ("bg-stone-200", "bg-stone-700"),
            Color::Sand => ("bg-amber-100", "bg-amber-300"),
            Color::Sage => ("bg-green-100", "bg-green-700/70"),
            Color::Navy => ("bg-blue-100", "bg-blue-900"),
            Color::Terracotta => ("bg-orange-100", "bg-orange-700"),
            Color::Ochre => ("bg-yellow-100", "bg-yellow-600"),
            Color::Plum => ("bg-purple-100", "bg-purple-800"),
            Color::Sky => ("bg-sky-100", "bg-sky-500"),
        };
        Self {
            label: color.label(),
            tile,
            accent,
        }
    }
}

/// One link of a breadcrumb trail.
#[derive(Serialize)]
pub struct Crumb {
    pub label: String,
    pub url: String,
}

impl Crumb {
    pub fn new(label: impl Into<String>, url: String) -> Self {
        Self {
            label: label.into(),
            url,
        }
    }
}

/// The trail every catalog page starts with: `Home` > `Products`.
pub fn catalog_trail() -> laravel::Result<Vec<Crumb>> {
    Ok(vec![
        Crumb::new("Home", route!(home::show)?),
        Crumb::new("Products", route!(products::index)?),
    ])
}
