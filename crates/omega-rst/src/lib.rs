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
//! Every line is a `LINE` node: leading `WHITESPACE`, a body token (`TEXT`,
//! or `ADORNMENT` on title and transition lines), trailing `WHITESPACE`, and
//! a `NEWLINE`, each present only if non-empty. Lines are grouped into block
//! nodes (see [`block`]); block structure grows construct by construct,
//! test-first against the docutils oracle (`tools/rst_oracle.py`).

mod block;
mod explicit;

use omega_roundtrip::{Format, RoundTrip};
use rowan::GreenNodeBuilder;

use block::{Block, blocks};

/// Node and token kinds. Every byte of the source belongs to exactly one
/// token; no token is empty.
///
/// The discriminant order must match [`SyntaxKind::ALL`].
#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum SyntaxKind {
    // Tokens.
    /// A line's body: its content between leading and trailing whitespace.
    TEXT,
    /// Spaces and tabs, exact bytes: a line's leading whitespace (one token
    /// per line, whatever its width; see [`indent_width`]) or its trailing
    /// whitespace. A whitespace-only line has a single leading token.
    WHITESPACE,
    /// One line ending: `\n`, `\r\n` or a lone `\r`. CRLF is never split.
    NEWLINE,
    /// The body of a section title's overline or underline, or of a
    /// transition: one punctuation character repeated.
    ADORNMENT,
    /// `..`, starting explicit markup.
    EXPLICIT_MARKER,
    /// A directive's name, e.g. `note` in `.. note::`.
    DIRECTIVE_NAME,
    /// The `::` ending a directive's name.
    DOUBLE_COLON,
    /// A hyperlink target's name with its leading `_` and closing `:`
    /// (`_name:`, `__:`, `` _`a b`: ``), or the `__` of the anonymous
    /// shorthand.
    TARGET_NAME,
    /// `|name|` in a substitution definition.
    SUBSTITUTION_NAME,
    /// A footnote or citation label with its brackets: `[1]`, `[#]`,
    /// `[#name]`, `[*]`, `[CIT2002]`.
    LABEL,

    // Nodes.
    LINE,
    PARAGRAPH,
    /// A section title: optional overline, title line, underline. Flat: section
    /// nesting is semantic.
    SECTION_TITLE,
    TRANSITION,
    COMMENT,
    /// Opaque until a directive is specifically supported.
    DIRECTIVE,
    TARGET,
    SUBSTITUTION_DEFINITION,
    FOOTNOTE,
    CITATION,
    /// Lines docutils reports as an error and drops (e.g. a title whose
    /// overline and underline don't match). Kept losslessly, never outlined.
    ERROR,
    DOCUMENT,
}

impl SyntaxKind {
    const ALL: [Self; 22] = [
        Self::TEXT,
        Self::WHITESPACE,
        Self::NEWLINE,
        Self::ADORNMENT,
        Self::EXPLICIT_MARKER,
        Self::DIRECTIVE_NAME,
        Self::DOUBLE_COLON,
        Self::TARGET_NAME,
        Self::SUBSTITUTION_NAME,
        Self::LABEL,
        Self::LINE,
        Self::PARAGRAPH,
        Self::SECTION_TITLE,
        Self::TRANSITION,
        Self::COMMENT,
        Self::DIRECTIVE,
        Self::TARGET,
        Self::SUBSTITUTION_DEFINITION,
        Self::FOOTNOTE,
        Self::CITATION,
        Self::ERROR,
        Self::DOCUMENT,
    ];

    /// The docutils element name for a block-level node, if this kind is
    /// one. Drives [`outline`]; kinds without a name (lines, tokens, errors,
    /// the document itself) don't appear in outlines.
    pub fn block_name(self) -> Option<&'static str> {
        match self {
            Self::PARAGRAPH => Some("paragraph"),
            Self::SECTION_TITLE => Some("section_title"),
            Self::TRANSITION => Some("transition"),
            Self::COMMENT => Some("comment"),
            Self::DIRECTIVE => Some("directive"),
            Self::TARGET => Some("target"),
            Self::SUBSTITUTION_DEFINITION => Some("substitution_definition"),
            Self::FOOTNOTE => Some("footnote"),
            Self::CITATION => Some("citation"),
            Self::TEXT
            | Self::WHITESPACE
            | Self::NEWLINE
            | Self::ADORNMENT
            | Self::EXPLICIT_MARKER
            | Self::DIRECTIVE_NAME
            | Self::DOUBLE_COLON
            | Self::TARGET_NAME
            | Self::SUBSTITUTION_NAME
            | Self::LABEL
            | Self::LINE
            | Self::ERROR
            | Self::DOCUMENT => None,
        }
    }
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
    let lines: Vec<SrcLine<'_>> = lines(source).map(SrcLine::new).collect();
    let mut builder = GreenNodeBuilder::new();
    builder.start_node(raw(SyntaxKind::DOCUMENT));
    for block in blocks(&lines) {
        let (node, range, body) = match block {
            Block::Line(i) => {
                emit_line(&mut builder, &lines[i], SyntaxKind::TEXT);
                continue;
            }
            Block::Paragraph(r) => (SyntaxKind::PARAGRAPH, r, None),
            Block::SectionTitle(r) => (SyntaxKind::SECTION_TITLE, r, Some(SyntaxKind::ADORNMENT)),
            Block::Transition(i) => (
                SyntaxKind::TRANSITION,
                i..i + 1,
                Some(SyntaxKind::ADORNMENT),
            ),
            Block::Error(r) => (SyntaxKind::ERROR, r, None),
            Block::Explicit(construct) => {
                builder.start_node(raw(construct.kind));
                let first = &lines[construct.lines.start];
                emit_tokens(
                    &mut builder,
                    first,
                    construct
                        .head
                        .iter()
                        .map(|(kind, r)| (*kind, &first.body[r.clone()])),
                );
                for line in &lines[construct.lines.start + 1..construct.lines.end] {
                    emit_line(&mut builder, line, SyntaxKind::TEXT);
                }
                builder.finish_node();
                continue;
            }
        };
        builder.start_node(raw(node));
        for line in &lines[range] {
            let kind = match body {
                Some(adornment) if block::adornment_len(line).is_some() => adornment,
                _ => SyntaxKind::TEXT,
            };
            emit_line(&mut builder, line, kind);
        }
        builder.finish_node();
    }
    builder.finish_node();
    SyntaxNode::new_root(builder.finish())
}

fn emit_line(builder: &mut GreenNodeBuilder<'_>, line: &SrcLine<'_>, body_kind: SyntaxKind) {
    emit_tokens(builder, line, [(body_kind, line.body)]);
}

/// A `LINE` node: leading whitespace, the given body tokens (which must
/// cover the body exactly), trailing whitespace, line ending. Empty tokens
/// are skipped.
fn emit_tokens<'a>(
    builder: &mut GreenNodeBuilder<'_>,
    line: &SrcLine<'a>,
    body: impl IntoIterator<Item = (SyntaxKind, &'a str)>,
) {
    builder.start_node(raw(SyntaxKind::LINE));
    let tokens = std::iter::once((SyntaxKind::WHITESPACE, line.indent))
        .chain(body)
        .chain([
            (SyntaxKind::WHITESPACE, line.trailing),
            (SyntaxKind::NEWLINE, line.ending),
        ]);
    for (kind, text) in tokens {
        if !text.is_empty() {
            builder.token(raw(kind), text);
        }
    }
    builder.finish_node();
}

fn raw(kind: SyntaxKind) -> rowan::SyntaxKind {
    <RstLanguage as rowan::Language>::kind_to_raw(kind)
}

/// A source line split into its parts. Concatenated, the parts are the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SrcLine<'a> {
    /// Leading spaces and tabs (the whole line, if it's whitespace-only).
    pub(crate) indent: &'a str,
    /// Everything between leading and trailing whitespace.
    pub(crate) body: &'a str,
    /// Trailing spaces and tabs.
    pub(crate) trailing: &'a str,
    /// `\n`, `\r\n`, `\r`, or empty on a final line without one.
    pub(crate) ending: &'a str,
}

impl<'a> SrcLine<'a> {
    fn new(line: Line<'a>) -> Self {
        let ws = [' ', '\t'];
        let rest = line.content.trim_start_matches(ws);
        let indent = &line.content[..line.content.len() - rest.len()];
        let body = rest.trim_end_matches(ws);
        Self {
            indent,
            body,
            trailing: &rest[body.len()..],
            ending: line.ending,
        }
    }

    /// Blank lines are empty or whitespace-only, as in docutils.
    pub(crate) fn is_blank(&self) -> bool {
        self.body.is_empty()
    }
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

/// One block in a document's block outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutlineEntry {
    /// Number of enclosing blocks.
    pub depth: usize,
    /// docutils element name, e.g. `bullet_list` or `section_title`.
    pub kind: &'static str,
    /// 1-based line where the block starts.
    pub line: usize,
}

/// The block outline of a parsed document, in document order: the same
/// shape `tools/rst_oracle.py` extracts from docutils, so the two can be
/// compared block by block.
pub fn outline(tree: &SyntaxNode) -> Vec<OutlineEntry> {
    let source = tree.to_string();
    let mut out = Vec::new();
    for node in tree.descendants() {
        let Some(kind) = node.kind().block_name() else {
            continue;
        };
        let depth = node
            .ancestors()
            .skip(1)
            .filter(|a| a.kind().block_name().is_some())
            .count();
        let start = usize::from(node.text_range().start());
        let line = line_number(&source, start);
        out.push(OutlineEntry { depth, kind, line });
        // docutils' parser gives citations and manually numbered footnotes
        // a `label` child; auto-numbered (`[#]`, `[#name]`) and auto-symbol
        // (`[*]`) footnotes get theirs later, from a transform (semantics).
        if matches!(node.kind(), SyntaxKind::FOOTNOTE | SyntaxKind::CITATION) {
            let label = node
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == SyntaxKind::LABEL);
            let manual = label.is_some_and(|t| {
                node.kind() == SyntaxKind::CITATION
                    || t.text()
                        .trim_matches(['[', ']'])
                        .bytes()
                        .all(|b| b.is_ascii_digit())
            });
            if manual {
                out.push(OutlineEntry {
                    depth: depth + 1,
                    kind: "label",
                    line,
                });
            }
        }
    }
    out
}

/// 1-based line number of byte `offset`, counting `\n`, `\r\n` and a lone
/// `\r` as one line ending each (the same rule as the lexer).
pub fn line_number(source: &str, offset: usize) -> usize {
    let (before, after) = source.split_at(offset);
    let endings = lines(before).filter(|l| !l.ending.is_empty()).count();
    // `before` ending in the `\r` of a CRLF counts it as a line ending too
    // early: the line only ends once its `\n` is included.
    let split_crlf = before.ends_with('\r') && after.starts_with('\n');
    endings - usize::from(split_crlf) + 1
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
    fn line_numbers_count_every_ending_style() {
        let s = "a\nb\r\nc\rd";
        assert_eq!(line_number(s, 0), 1);
        assert_eq!(line_number(s, 2), 2);
        assert_eq!(line_number(s, 5), 3);
        assert_eq!(line_number(s, 7), 4);
        // Between \r and \n of a CRLF: still the same line.
        assert_eq!(line_number(s, 4), 2);
    }

    #[test]
    fn outline_gives_kind_depth_and_start_line() {
        let entries = outline(&parse("Title\n=====\n\nText\nmore\n\n  indented\n"));
        let got: Vec<_> = entries.iter().map(|e| (e.depth, e.kind, e.line)).collect();
        // The indented line isn't a recognized block yet, so it's not listed.
        assert_eq!(got, [(0, "section_title", 1), (0, "paragraph", 4)]);
    }

    #[test]
    fn kinds_round_trip_through_rowan() {
        for kind in SyntaxKind::ALL {
            let raw = <RstLanguage as rowan::Language>::kind_to_raw(kind);
            assert_eq!(<RstLanguage as rowan::Language>::kind_from_raw(raw), kind);
        }
    }
}
