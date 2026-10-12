//! reStructuredText embedding into and projection from Ω.
//!
//! `omega-rst` is Ω's own lossless rST parser (decision record:
//! `tasks/closed/261011-choose-rst-concrete-syntax-parser.md`). Its CST
//! follows the rule in `tasks/open/261011-omega-rst-parser.md`: it holds what
//! is locally decidable from the text (indentation nesting, section titles,
//! inline markup syntax); anything needing document-wide memory (section
//! levels, reference targets, substitutions, auto-numbering) belongs to Ω's
//! semantic layer.
//!
//! This is the skeleton: every line is a `LINE` node of `WHITESPACE` (the
//! line's leading whitespace, if any), `TEXT` (the rest, if any) and
//! `NEWLINE` (if the line has one). Block structure comes next, test-first
//! against the docutils oracle.

use omega_roundtrip::{Format, RoundTrip};
use rowan::GreenNodeBuilder;

/// Node and token kinds. Every byte of the source belongs to exactly one
/// token; no token is empty.
#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum SyntaxKind {
    // Tokens.
    /// Line content after leading whitespace, up to (not including) the
    /// line ending.
    TEXT,
    /// A line's leading spaces and tabs, exact bytes. One token per line,
    /// whatever its width; see [`indent_width`].
    WHITESPACE,
    /// One line ending: `\n`, `\r\n` or a lone `\r`. CRLF is never split.
    NEWLINE,

    // Nodes.
    LINE,
    DOCUMENT,
}

impl SyntaxKind {
    const ALL: [Self; 5] = [
        Self::TEXT,
        Self::WHITESPACE,
        Self::NEWLINE,
        Self::LINE,
        Self::DOCUMENT,
    ];
}

/// `rowan` language tag for rST trees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RstLanguage {}

impl rowan::Language for RstLanguage {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: rowan::SyntaxKind) -> SyntaxKind {
        SyntaxKind::ALL[usize::from(raw.0)]
    }

    fn kind_to_raw(kind: SyntaxKind) -> rowan::SyntaxKind {
        rowan::SyntaxKind(kind as u16)
    }
}

pub type SyntaxNode = rowan::SyntaxNode<RstLanguage>;
pub type SyntaxToken = rowan::SyntaxToken<RstLanguage>;

/// Parse `source` into a lossless CST: `parse(s).to_string() == s` for every
/// input.
pub fn parse(source: &str) -> SyntaxNode {
    let mut builder = GreenNodeBuilder::new();
    builder.start_node(raw(SyntaxKind::DOCUMENT));
    for line in lines(source) {
        builder.start_node(raw(SyntaxKind::LINE));
        let content_start = line.content.len() - line.content.trim_start_matches([' ', '\t']).len();
        let (indent, text) = line.content.split_at(content_start);
        for (kind, text) in [
            (SyntaxKind::WHITESPACE, indent),
            (SyntaxKind::TEXT, text),
            (SyntaxKind::NEWLINE, line.ending),
        ] {
            if !text.is_empty() {
                builder.token(raw(kind), text);
            }
        }
        builder.finish_node();
    }
    builder.finish_node();
    SyntaxNode::new_root(builder.finish())
}

fn raw(kind: SyntaxKind) -> rowan::SyntaxKind {
    <RstLanguage as rowan::Language>::kind_to_raw(kind)
}

/// One source line: its content and its line ending (empty for a final line
/// without one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line<'a> {
    content: &'a str,
    ending: &'a str,
}

/// Split into lines, treating `\r\n`, `\n` and a lone `\r` as line endings.
/// An empty input has no lines; a trailing line ending doesn't start an
/// empty final line.
fn lines(source: &str) -> impl Iterator<Item = Line<'_>> {
    let mut rest = source;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let (content_len, ending_len) = match rest.find(['\n', '\r']) {
            None => (rest.len(), 0),
            Some(i) if rest[i..].starts_with("\r\n") => (i, 2),
            Some(i) => (i, 1),
        };
        let line = Line {
            content: &rest[..content_len],
            ending: &rest[content_len..content_len + ending_len],
        };
        rest = &rest[content_len + ending_len..];
        Some(line)
    })
}

/// Column width of leading whitespace, with tabs expanded to the next
/// multiple of 8, as the rST spec requires. The token keeps the real bytes;
/// only this computed width decides nesting.
pub fn indent_width(whitespace: &str) -> usize {
    whitespace.chars().fold(0, |col, c| match c {
        '\t' => (col / 8 + 1) * 8,
        _ => col + 1,
    })
}

/// The rST front end as a round-trip harness adapter.
#[derive(Debug, Default, Clone, Copy)]
pub struct Rst;

impl RoundTrip for Rst {
    fn name(&self) -> &str {
        "rst"
    }

    fn handles(&self, format: Format) -> bool {
        format == Format::Rst
    }

    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        Ok(parse(source).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(source: &str) -> Vec<(&str, &str)> {
        lines(source).map(|l| (l.content, l.ending)).collect()
    }

    #[test]
    fn line_endings() {
        assert_eq!(split(""), []);
        assert_eq!(split("a"), [("a", "")]);
        assert_eq!(split("a\n"), [("a", "\n")]);
        assert_eq!(
            split("a\r\nb\rc\n\n"),
            [("a", "\r\n"), ("b", "\r"), ("c", "\n"), ("", "\n")]
        );
        assert_eq!(split("\r\r\n"), [("", "\r"), ("", "\r\n")]);
    }

    #[test]
    fn indent_width_expands_tabs_to_eight_column_stops() {
        assert_eq!(indent_width(""), 0);
        assert_eq!(indent_width("   "), 3);
        assert_eq!(indent_width("\t"), 8);
        assert_eq!(indent_width("  \t"), 8);
        assert_eq!(indent_width("\t  "), 10);
        assert_eq!(indent_width("        \t"), 16);
    }

    #[test]
    fn whitespace_only_line_is_whitespace_then_newline() {
        let tree = parse("  \t\n");
        let tokens: Vec<_> = tree
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .map(|t| t.kind())
            .collect();
        assert_eq!(tokens, [SyntaxKind::WHITESPACE, SyntaxKind::NEWLINE]);
    }

    #[test]
    fn kinds_round_trip_through_rowan() {
        for kind in SyntaxKind::ALL {
            let raw = <RstLanguage as rowan::Language>::kind_to_raw(kind);
            assert_eq!(<RstLanguage as rowan::Language>::kind_from_raw(raw), kind);
        }
    }
}
