//! HTML element overrides.
//!
//! Standard HTML elements can be swapped for a registered component
//! ([`overrides`]). The component props are built from attribute values
//! through [`prop`].

mod overrides;
mod prop;

pub(crate) use overrides::*;
