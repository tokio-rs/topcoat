#![cfg_attr(docsrs, feature(doc_cfg))]

mod buffer;
mod child;
mod component;
mod css;
mod element_id;
mod format;
mod hoist;
mod html;
mod props;
mod region;
mod rendered;
mod scope;
pub mod svg;
mod unescaped;
mod view;

pub use buffer::*;
pub use child::*;
pub use component::*;
pub use css::*;
pub use element_id::*;
pub use format::*;
pub use hoist::*;
pub use html::*;
pub use props::*;
pub use region::*;
pub use rendered::*;
pub use scope::*;
pub use unescaped::*;
pub use view::*;

/// Macro helpers to shorten the generated source code.
#[doc(hidden)]
pub mod internal;
