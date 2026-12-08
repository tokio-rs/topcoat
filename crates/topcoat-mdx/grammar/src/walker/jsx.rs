//! MDX JSX elements and HTML element overrides.
//!
//! JSX elements that name a registered component become component nodes
//! ([`component`]). Standard HTML elements can be swapped for a registered
//! component too ([`overrides`]). Both build component props from attribute
//! values through [`prop`].

mod component;
mod overrides;
mod prop;

pub(crate) use component::*;
pub(crate) use overrides::*;
