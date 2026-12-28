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

mod canon;
pub mod laws;
mod lock;
mod session;
mod spacing;
mod spec;
mod spelling;
mod tree;

pub use canon::{Canon, HeadingSpellings};
pub use lock::{Block, Cause, Diagnosis, Reading, starts_common_list_item};
pub use session::{
    AddError, Added, Address, Addresses, Among, Astray, Change, Clash, Compared, Conflict, Embed,
    Enclose, Id, Markers, Meeting, Merged, Pick, Place, Project, PutError, ReplaceError, Retype,
    SaveError, Saved, Session, SettleError, Shifted, TaskError, Unmerged, Via, WriteError, append3,
    compare3, merge3, settle3,
};
pub use spacing::{forced_gap, loose_by_default, markdown_loose, rst_loose, spacing_shows};
pub use spec::Spec;
pub use spelling::{Choice, Inventory, Site, Spelling, inventory, item_marker, ordered_delimiter};
pub use tree::{
    ADMONITIONS, IMAGE_DETAILS, Kind, Node, NodeId, Tree, admonition_name, collapsed, link_key,
    may_say,
};

/// Whether a code block's `info` attribute (its fence's info string) names the
/// block's `language`: its first word, or in braces a class of that name. A
/// block with no language has one in braces. Projectors write `info` only
/// where it does, so that a changed `language` isn't undone by it (README,
/// "Text that has to be in the meaning").
pub fn info_names(info: &str, language: Option<&str>) -> bool {
    let braced = info.starts_with('{');
    let Some(language) = language else {
        return braced;
    };
    info.split([' ', '\t']).next() == Some(language)
        || (braced
            && info
                .trim_start_matches('{')
                .trim_end_matches('}')
                .split([' ', '\t'])
                .any(|word| word.strip_prefix('.') == Some(language)))
}

/// Whether a view in another format shows an opaque block of `format` to its
/// reader, as the text it is, rather than keeping it in a comment (README,
/// "AsciiDoc in a view"). `kind` is the front end's name for the block and
/// `raw` its text. AsciiDoc's are shown where AsciiDoc itself shows something
/// for them, and an `include::` line, since what it stands for is missing.
/// Other formats' blocks travel in comments.
pub fn shown_in_views(format: &str, kind: &str, raw: &str) -> bool {
    format == "adoc"
        && match kind {
            "HEADER" | "BLOCK_ATTRIBUTES" | "ATTRIBUTE_ENTRY" | "COMMENT" | "COMMENT_BLOCK"
            | "PAGE_BREAK" => false,
            "DIRECTIVE" => raw.starts_with("include::"),
            _ => true,
        }
}
