//! The in-memory catalog: products, categories and orders loaded from the shared JSON dataset,
//! with the indexes built at startup. This stands in for the database (SPEC ground rule 4), so it
//! is plain Rust shared with the reference app rather than Laravel models.

mod category;
mod listing;
mod order;
mod product;
mod store;

pub use category::*;
pub use listing::*;
pub use order::*;
pub use product::*;
pub use store::*;
