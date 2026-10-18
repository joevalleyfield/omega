//! The Ω model: a lossless representation that every supported markup
//! format embeds into and projects back out of. The contract is the
//! repository's `README.md`.
//!
//! This is **stage 0** (README, "The model"): a semantic [`Tree`] whose nodes
//! point at the source spans they came from, with the source text itself as
//! the trivia layer, inside a [`Session`] that hands out node IDs and accepts
//! structured writes. Front ends implement [`Embed`]; this crate never sees
//! a parser.

// Span lists (`vec![start..end]`) are lists of ranges by design; a single
// range in one is the common case, not a typo for a range of numbers.
#![allow(clippy::single_range_in_vec_init)]

pub mod laws;
mod session;
mod spec;
mod tree;

pub use session::{Embed, Enclose, Id, Project, Retype, Session, WriteError};
pub use spec::Spec;
pub use tree::{Kind, Node, NodeId, Tree};
