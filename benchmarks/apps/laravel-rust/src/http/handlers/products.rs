use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::catalog::{Category, Listing, ListingError, ListingParams, Review, Sort, Spec, Store};
use crate::http::views::{Crumb, ProductCard, catalog_trail};

/// The query string of the product listing and the product API. Each parameter arrives as text
/// and is validated by [`Listing::new`], because invalid values are errors rather than defaults.
#[laravel::query]
pub struct ListingQuery {
    category: Option<String>,
    sort: Option<String>,
    page: Option<String>,
}

impl From<ListingQuery> for ListingParams {
    fn from(query: ListingQuery) -> Self {
        Self {
            category: query.category,
            sort: query.sort,
            page: query.page,
        }
    }
}

/// The URL of a listing page. Parameters at their default value are left out.
pub fn listing_url(category: Option<&str>, sort: Sort, page: usize) -> laravel::Result<String> {
    let mut query = Vec::with_capacity(3);
    if let Some(category) = category {
        query.push(("category", category.to_owned()));
    }
    if sort != Sort::default() {
        query.push(("sort", sort.param().to_owned()));
    }
    if page != 1 {
        query.push(("page", page.to_string()));
    }
    laravel::url::route(index, query)
}

#[derive(Serialize)]
struct SidebarEntry<'a> {
    name: &'a str,
    count: usize,
    url: String,
    current: bool,
}

#[derive(Serialize)]
struct SortLink {
    label: &'static str,
    url: String,
    current: bool,
}

#[derive(Serialize)]
struct PageLink {
    number: usize,
    url: String,
    current: bool,
}

#[derive(Serialize)]
struct Pagination {
    page: usize,
    page_count: usize,
    previous_url: Option<String>,
    next_url: Option<String>,
    pages: Vec<PageLink>,
}

#[derive(Serialize)]
struct ListingPage<'a> {
    title: &'a str,
    description: &'a str,
    trail: Vec<Crumb>,
    current: &'a str,
    total: usize,
    first_position: usize,
    last_position: usize,
    products: Vec<ProductCard<'a>>,
    sidebar: Vec<SidebarEntry<'a>>,
    sorts: Vec<SortLink>,
    pagination: Option<Pagination>,
}

pub async fn index(store: Inject<Store>, Query(query): Query<ListingQuery>) -> laravel::Result<View> {
    let listing = Listing::new(&store, &query.into()).map_err(|error| match error {
        ListingError::CategoryNotFound | ListingError::PageNotFound => laravel::abort(404),
        ListingError::InvalidSort | ListingError::InvalidPage => laravel::abort(422),
    })?;
    let slug = listing.category_slug();

    let mut trail = catalog_trail()?;
    let (title, description, current) = match listing.category {
        Some(category) => (category.name.as_str(), category.description.as_str(), category.name.as_str()),
        None => {
            trail.pop();
            (
                "All products",
                "Everything in the Harbor Market catalog, from tents to turntables.",
                "Products",
            )
        }
    };

    let mut sidebar = vec![SidebarEntry {
        name: "All products",
        count: store.product_count(),
        url: listing_url(None, listing.sort, 1)?,
        current: slug.is_none(),
    }];
    for category in store.categories() {
        sidebar.push(SidebarEntry {
            name: &category.name,
            count: category.product_count,
            url: listing_url(Some(&category.slug), listing.sort, 1)?,
            current: slug == Some(category.slug.as_str()),
        });
    }

    let sorts = Sort::ALL
        .into_iter()
        .map(|sort| {
            Ok(SortLink {
                label: sort.label(),
                url: listing_url(slug, sort, 1)?,
                current: sort == listing.sort,
            })
        })
        .collect::<laravel::Result<_>>()?;

    let pagination = if listing.page_count > 1 {
        let link = |page| listing_url(slug, listing.sort, page);
        Some(Pagination {
            page: listing.page,
            page_count: listing.page_count,
            previous_url: (listing.page > 1).then(|| link(listing.page - 1)).transpose()?,
            next_url: (listing.page < listing.page_count).then(|| link(listing.page + 1)).transpose()?,
            pages: (1..=listing.page_count)
                .map(|number| {
                    Ok(PageLink {
                        number,
                        url: link(number)?,
                        current: number == listing.page,
                    })
                })
                .collect::<laravel::Result<_>>()?,
        })
    } else {
        None
    };

    Ok(view(
        "products.index",
        ListingPage {
            title,
            description,
            trail,
            current,
            total: listing.total,
            first_position: listing.first_position(),
            last_position: listing.last_position(),
            products: listing.products().map(|product| ProductCard::new(&store, product)).collect(),
            sidebar,
            sorts,
            pagination,
        },
    ))
}

#[derive(Serialize)]
struct ProductDetail<'a> {
    #[serde(flatten)]
    card: ProductCard<'a>,
    savings_cents: Option<u32>,
    savings_percent: Option<u32>,
    max_quantity: u32,
    paragraphs: Vec<&'a str>,
    specs: &'a [Spec],
    reviews: &'a [Review],
}

#[derive(Serialize)]
struct DetailPage<'a> {
    product: ProductDetail<'a>,
    category: &'a Category,
    category_url: String,
    trail: Vec<Crumb>,
    related: Vec<ProductCard<'a>>,
}

pub async fn show(store: Inject<Store>, Params(id): Params<u32>) -> laravel::Result<View> {
    let product = store.product(id).or_abort(404)?;
    let category = store.category_of(product);
    let category_url = listing_url(Some(&category.slug), Sort::default(), 1)?;

    let mut trail = catalog_trail()?;
    trail.push(Crumb::new(&category.name, category_url.clone()));

    let savings_cents = product.compare_at_cents.map(|compare_at| compare_at - product.price_cents);
    let savings_percent = product
        .compare_at_cents
        .zip(savings_cents)
        .map(|(compare_at, savings)| savings * 100 / compare_at);

    Ok(view(
        "products.show",
        DetailPage {
            product: ProductDetail {
                card: ProductCard::new(&store, product),
                savings_cents,
                savings_percent,
                max_quantity: product.max_quantity(),
                paragraphs: product.paragraphs().collect(),
                specs: &product.specs,
                reviews: &product.reviews,
            },
            category,
            category_url,
            trail,
            related: store.related(product).map(|related| ProductCard::new(&store, related)).collect(),
        },
    ))
}

