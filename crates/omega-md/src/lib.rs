//! Markdown embedding into and projection from Ω.
//!
//! The concrete-syntax front end is [`panache-parser`](https://docs.rs/panache-parser),
//! whose lossless CST keeps every stylistic choice (markers, delimiters,
//! line endings) as its own token. Decision record:
//! `tasks/closed/261011-evaluate-panache-markdown-front-end.md`.
//!
//! [`Panache`] also implements `omega_core::Embed` (stage 0; see `embed.rs`).
//!
//! Panache is built from a local fork: upstream `80c2e399` (the two-phase block
//! parser) plus one fix, a GFM pipe table over a line without a pipe. Earlier
//! the fork carried up to thirteen fixes (a backslash break before CRLF, HTML
//! blocks in list items, list nesting, lazy continuation, and more); upstream's
//! rewrite made twelve of them unnecessary. See
//! `tasks/open/261013-panache-local-fixes.md`.

// Span lists (`vec![start..end]`) are lists of ranges by design (see
// omega-core); a single range in one is the common case.
#![allow(clippy::single_range_in_vec_init)]

mod addresses;
mod base64;
mod decode;
mod embed;
mod math_layout;
pub mod print;
mod project;
pub mod residual;
mod spelling;

use omega_roundtrip::{Format, RoundTrip};
use panache_parser::ParserOptions;

pub use panache_parser::SyntaxNode;
pub use project::{CommonMark, Gfm, Pandoc};
pub use spelling::spellings;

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

/// [`parse`] for a text of a document that also defines the link labels
/// `labels`, as they are written.
fn parse_among(source: &str, flavor: Flavor, labels: &[String]) -> SyntaxNode {
    let options = ParserOptions::for_flavor(flavor.panache());
    let own = panache_parser::collect_refdef_labels_with_options(source, &options);
    let given = labels
        .iter()
        .map(|label| panache_parser::normalize_reference_label(label));
    let all = own.iter().cloned().chain(given).collect();
    panache_parser::parse_with_refdefs(source, Some(options), std::sync::Arc::new(all))
}

/// The Markdown front end as a round-trip harness adapter.
#[derive(Debug, Clone)]
pub struct Panache {
    flavor: Flavor,
    name: String,
    /// Whether a paragraph under an `omega:table` comment is a table, and a
    /// quote under an `omega:admonition` one an admonition.
    marked_blocks: bool,
    /// Whether links by name and their definitions get the text they are
    /// written as, too.
    written_names: bool,
    #[cfg(feature = "test-failures")]
    failures: Vec<failures::Failure>,
}

impl Panache {
    pub fn new(flavor: Flavor) -> Self {
        Self {
            flavor,
            name: format!("panache:{}", flavor.name()),
            marked_blocks: true,
            written_names: false,
            #[cfg(feature = "test-failures")]
            failures: failures::from_environment(),
        }
    }

    /// This reader, taking a table under an `omega:table` comment for the
    /// comment and the paragraph it is to CommonMark, and an admonition under
    /// an `omega:admonition` one for the comment and the quote.
    pub(crate) fn without_marked_blocks(mut self) -> Self {
        self.marked_blocks = false;
        self
    }

    /// This reader, giving a link by name and the definition of one the text it
    /// is written as, in `raw` (README, "Named links": the residual keeps it).
    pub(crate) fn with_written_names(mut self) -> Self {
        self.written_names = true;
        self
    }
}

/// A way to make the front end fail on request, for tests of what Ω does with
/// a failure (locked blocks), so that those tests don't depend on a parser bug.
/// Compiled only under the `test-failures` cargo feature, which the crates'
/// tests turn on and nothing else does. See `tasks/open/261204-spec-examples-as-oracle.md`.
#[cfg(feature = "test-failures")]
mod failures;
#[cfg(feature = "test-failures")]
pub use failures::{ENVIRONMENT as FAILURES_ENVIRONMENT, encode as encode_failures};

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
