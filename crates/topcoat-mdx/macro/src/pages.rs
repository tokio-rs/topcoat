//! Support for `mdx_pages!`: finding pages, naming their routes and indexing
//! their content.

mod discover;
mod index;
mod page;
mod route;

pub(crate) use discover::*;
pub(crate) use index::*;
pub(crate) use page::*;
pub(crate) use route::*;
