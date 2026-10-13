//! Markdown embedding into and projection from Ω.
//!
//! The concrete-syntax front end is [`panache-parser`](https://docs.rs/panache-parser),
//! whose lossless CST keeps every stylistic choice (markers, delimiters,
//! line endings) as its own token. Decision record:
//! `tasks/closed/261011-evaluate-panache-markdown-front-end.md`.
//!
//! [`Panache`] also implements `omega_core::Embed` (stage 0; see `embed.rs`).
//!
//! Known upstream deviations (under the user's triage; each pinned by a test):
//! - a backslash hard break before CRLF parses as text (bytes preserved,
//!   meaning not);
//! - in CommonMark and GFM, a setext underline in a list item that starts
//!   with a lazy line reorders bytes (`*\n]\n -\n`);
//! - in CommonMark and GFM, an email autolink with a one-character local part
//!   (`<a@b.co>`) panics;
//! - an HTML block starting on a list marker's line (`- <!-- c -->`) is
//!   read as inline HTML (CommonMark, and markdown-it-py, say block);
//! - an HTML block in a list item nested two levels deep is read as inline
//!   HTML in a paragraph (block at the first level);
//! - a list item starting with a blank line (the marker alone) and then an
//!   HTML block loses the blocks after that HTML block;
//! - three levels deep, a list at an item's content column after the item's
//!   second block becomes the item's sibling.

// Span lists (`vec![start..end]`) are lists of ranges by design (see
// omega-core); a single range in one is the common case.
#![allow(clippy::single_range_in_vec_init)]

mod base64;
mod decode;
mod embed;
mod project;

use omega_roundtrip::{Format, RoundTrip};
use panache_parser::ParserOptions;

pub use panache_parser::SyntaxNode;
pub use project::CommonMark;

/// Markdown dialect to parse as. Meaning differs between them, e.g. mixed
/// bullet characters form one list in Pandoc Markdown but separate lists in
/// CommonMark.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Flavor {
    /// CommonMark 0.31.2: Ω v0's target.
    #[default]
    CommonMark,
    /// GitHub Flavored Markdown.
    Gfm,
    /// Pandoc Markdown.
    Pandoc,
}

impl Flavor {
    /// All flavors, in a stable order.
    pub const ALL: [Self; 3] = [Self::CommonMark, Self::Gfm, Self::Pandoc];

    /// Lowercase name, as used on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::CommonMark => "commonmark",
            Self::Gfm => "gfm",
            Self::Pandoc => "pandoc",
        }
    }

    /// Parse a name produced by [`Flavor::name`].
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }

    fn panache(self) -> panache_parser::Flavor {
        match self {
            Self::CommonMark => panache_parser::Flavor::CommonMark,
            Self::Gfm => panache_parser::Flavor::Gfm,
            Self::Pandoc => panache_parser::Flavor::Pandoc,
        }
    }
}

/// Parse `source` into a lossless CST. `parse(s, f).to_string() == s` for
/// every input.
pub fn parse(source: &str, flavor: Flavor) -> SyntaxNode {
    panache_parser::parse(source, Some(ParserOptions::for_flavor(flavor.panache())))
}

/// The Markdown front end as a round-trip harness adapter.
#[derive(Debug, Clone)]
pub struct Panache {
    flavor: Flavor,
    name: String,
}

impl Panache {
    pub fn new(flavor: Flavor) -> Self {
        Self {
            flavor,
            name: format!("panache:{}", flavor.name()),
        }
    }
}

impl Default for Panache {
    fn default() -> Self {
        Self::new(Flavor::default())
    }
}

impl RoundTrip for Panache {
    fn name(&self) -> &str {
        &self.name
    }

    fn handles(&self, format: Format) -> bool {
        format == Format::Markdown
    }

    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        Ok(parse(source, self.flavor).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flavor_names_round_trip() {
        for flavor in Flavor::ALL {
            assert_eq!(Flavor::from_name(flavor.name()), Some(flavor));
        }
        assert_eq!(Flavor::from_name("markdown"), None);
    }

    #[test]
    fn adapter_names_include_flavor() {
        assert_eq!(Panache::default().name(), "panache:commonmark");
        assert_eq!(Panache::new(Flavor::Pandoc).name(), "panache:pandoc");
    }
}
