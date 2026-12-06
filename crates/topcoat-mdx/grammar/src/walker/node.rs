//! Walkers for individual mdast node types.
//!
//! Each submodule lowers one family of mdast nodes (links, code blocks,
//! lists, tables, footnotes, ...) into `view!` AST nodes using the builders
//! in `helpers` and the override lookup in `jsx`.

mod code;
mod common;
mod footnote;
mod inline;
mod link;
mod list;
mod table;

#[cfg(test)]
mod dispatch_tests;
#[cfg(test)]
mod test_util;

pub(crate) use code::*;
pub(crate) use footnote::*;
pub(crate) use inline::*;
pub(crate) use link::*;
pub(crate) use list::*;
pub(crate) use table::*;
