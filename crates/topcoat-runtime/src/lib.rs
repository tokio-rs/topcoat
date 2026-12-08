#![cfg_attr(docsrs, feature(doc_cfg))]

mod arguments;
mod bind_attribute;
mod client;
mod connection;
mod event_handler;
#[doc(hidden)]
pub mod internal;
mod js;
#[cfg(feature = "router")]
mod layer;
#[path = "link.rs"]
mod link_;
#[cfg(feature = "router")]
mod procedure;
mod setup;
#[cfg(feature = "router")]
mod shard;
#[cfg(feature = "router")]
mod shard_scope;
mod signal;

pub use arguments::*;
pub use bind_attribute::*;
pub use client::*;
pub use connection::*;
pub use event_handler::*;
pub use js::*;
#[cfg(feature = "router")]
pub use layer::*;
pub use link_::*;
#[cfg(feature = "router")]
pub use procedure::*;
pub use setup::*;
#[cfg(feature = "router")]
pub use shard::*;
#[cfg(feature = "router")]
pub use shard_scope::*;
pub use signal::*;
use topcoat_asset::Asset;
use topcoat_asset_macro::asset;

pub const SCRIPT: Asset = asset!("browser/dist/index.js", rename: "topcoat");
