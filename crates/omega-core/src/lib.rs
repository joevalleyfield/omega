//! The Ω model: a lossless representation that every supported markup
//! format embeds into and projects back out of. The contract is the
//! repository's `README.md`.
//!
//! This is **stage 0** (README, "The model"): a semantic [`Tree`] whose nodes
//! point at the source spans they came from, with the source text itself as
//! the trivia layer, inside a [`Session`] that hands out node IDs and accepts
//! structured writes. Front ends implement [`Embed`]; this crate never sees
//! a parser. Where a front end can't read text faithfully, that text becomes
//! a locked block ([`Kind::Locked`]).

// Span lists (`vec![start..end]`) are lists of ranges by design; a single
// range in one is the common case, not a typo for a range of numbers.
#![allow(clippy::single_range_in_vec_init)]

pub mod laws;
mod lock;
mod session;
mod spec;
mod spelling;
mod tree;

pub use lock::{Block, Cause, Diagnosis, Reading, starts_common_list_item};
pub use session::{
    AddError, Change, Embed, Enclose, Id, Project, PutError, ReplaceError, Retype, SaveError,
    Saved, Session, TaskError, Via, WriteError,
};
pub use spec::Spec;
pub use spelling::{Choice, Inventory, Site, Spelling, inventory, item_marker, ordered_delimiter};
pub use tree::{Kind, Node, NodeId, Tree};
