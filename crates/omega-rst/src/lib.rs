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
//! Tokens sit directly in block nodes, Panache-style: a line is leading
//! `WHITESPACE`, its content (`TEXT`, or marks such as `ADORNMENT` or
//! `LABEL`), trailing `WHITESPACE` and a `NEWLINE`, each present only if
//! non-empty. Leading whitespace belongs to the innermost block that starts
//! on its line; a block ends after its last line's `NEWLINE`; blank lines
//! are `BLANK_LINE` nodes owned by the enclosing block. A nested body can
//! start mid-line (`.. [1] Text` puts a `PARAGRAPH` after the label). Block
//! structure (see [`block`]) grows construct by construct, test-first
//! against the docutils oracle (`tools/rst_oracle.py`).

mod block;
mod carrier;
mod embed;
mod explicit;
mod image;
mod inline;
mod losses;
mod names;
pub mod print;
mod project;
pub mod residual;
mod spelling;
mod text;
mod tree;

/// Tables' cell structure, computed from a `TABLE` node.
pub mod table {
    pub use crate::block::table::{Cell, Table, structure};
}

pub use losses::{Loss, losses};
pub use project::RstProjector;
pub use spelling::spellings;

use omega_roundtrip::{Format, RoundTrip};

use block::Row;
use tree::Node;

macro_rules! syntax_kinds {
    ($($(#[$meta:meta])* $kind:ident,)*) => {
        /// Node and token kinds. Every byte of the source belongs to exactly
        /// one token; no token is empty.
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u16)]
        pub enum SyntaxKind {
            $($(#[$meta])* $kind,)*
        }

        impl SyntaxKind {
            /// Every kind, in discriminant order.
            const ALL: &'static [Self] = &[$(Self::$kind,)*];
        }
    };
}

syntax_kinds! {
// Tokens.
/// Text with no more specific token: a line's content between its
/// leading and trailing whitespace, or the part of it between marks.
TEXT,
/// Spaces and tabs, exact bytes: a line's leading whitespace (one token
/// per line, whatever its width; see [`indent_width`]), its trailing
/// whitespace, or the whitespace between marks.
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
/// The `::` that makes the next block a literal block, in any of its
/// three forms: `Text::`, `Text ::`, or `::` alone (expanded). An
/// expanded marker has no paragraph around it, as in docutils.
LITERAL_MARKER,
/// `--`, `---` or `—` starting a block quote's attribution.
ATTRIBUTION_MARKER,
/// The `:` between a definition-list term and a classifier.
CLASSIFIER_DELIMITER,
/// A bullet list item's bullet: `-`, `+`, `*`, `•`, `‣` or `⁃`.
BULLET,
/// An enumerated list item's enumerator with its punctuation: `1.`,
/// `(a)`, `iv)`, `#.`.
ENUMERATOR,
/// The opening or closing `:` of a field name.
FIELD_MARKER,
/// The `,` between synonymous options (`-a, --all`).
OPTION_SEPARATOR,
/// The `=` between a long option and its argument (`--file=FILE`).
OPTION_ARGUMENT_DELIMITER,
/// The `|` starting a line of a line block.
LINE_BLOCK_MARKER,
/// A run of table border characters: a grid table's `+`, `-`, `=` and
/// `|` lines and edges, or a simple table's `=` borders and `-` span
/// underlines.
TABLE_BORDER,
/// An inline start- or end-string: `*`, `**`, ` `` `, `` ` ``, `` _` ``,
/// `|`, `_`, `__`, `[`, `]_`, or an embedded target's `<` and `>`.
INLINE_MARKER,
/// An interpreted-text role with its colons, `:name:`, before or after the
/// backquotes.
ROLE,

// Nodes.
/// A whitespace-only or empty line, outside any block or between the
/// blocks of a container.
BLANK_LINE,
PARAGRAPH,
/// A section title: optional overline, title line, underline. Flat: section
/// nesting is semantic.
SECTION_TITLE,
TRANSITION,
COMMENT,
/// Opaque, except that an admonition Ω reads holds its title, its option and
/// its blocks (see `block::admonition`).
DIRECTIVE,
/// The title of an admonition: the directive's argument.
DIRECTIVE_ARGUMENT,
/// The line of an option of a directive whose content is read.
DIRECTIVE_OPTION,
TARGET,
SUBSTITUTION_DEFINITION,
FOOTNOTE,
CITATION,
BLOCK_QUOTE,
ATTRIBUTION,
LITERAL_BLOCK,
DEFINITION_LIST,
DEFINITION_LIST_ITEM,
TERM,
CLASSIFIER,
DEFINITION,
BULLET_LIST,
ENUMERATED_LIST,
/// An item of a bullet or enumerated list: its marker token, then its
/// body's blocks.
LIST_ITEM,
FIELD_LIST,
FIELD,
/// `:name:`, colons included.
FIELD_NAME,
FIELD_BODY,
OPTION_LIST,
OPTION_LIST_ITEM,
OPTION_GROUP,
OPTION,
OPTION_STRING,
OPTION_ARGUMENT,
DESCRIPTION,
/// A line block, or a nested run of its lines indented further (by the
/// spaces after their bars), as docutils nests them.
LINE_BLOCK,
/// One line of a line block: its bar, its text, and any indented
/// continuation lines (docutils' `line`).
LINE,
/// From a `>>>` line to the next blank line; content is opaque.
DOCTEST_BLOCK,
/// A grid or simple table, flat: border tokens and cell text. Cells span
/// non-contiguous bytes, so they're computed by [`table::structure`]
/// rather than being nodes.
TABLE,
EMPHASIS,
STRONG,
/// ` ``text`` ` (docutils' `literal`).
INLINE_LITERAL,
/// `` `text` ``, with an optional `ROLE` before or after. Which node a
/// role makes is semantic.
INTERPRETED_TEXT,
/// A hyperlink reference: `` `text`_ ``, `name_`, `name__`, `|sub|_`, or a
/// standalone URI or email address.
REFERENCE,
/// The `<uri>` or `<alias_>` at the end of a phrase reference.
EMBEDDED_TARGET,
/// `` _`name` ``.
INLINE_TARGET,
SUBSTITUTION_REFERENCE,
FOOTNOTE_REFERENCE,
CITATION_REFERENCE,
/// A start-string docutils found no end-string for (or a role clash),
/// kept as its own node, as docutils' `problematic`.
PROBLEMATIC,
/// Lines docutils reports as an error and drops (e.g. a title whose
/// overline and underline don't match). Kept losslessly, never outlined.
ERROR,
DOCUMENT,}

impl SyntaxKind {
    /// The docutils element name for a block-level node, if this kind is
    /// one. Drives [`outline`]; kinds without a name (tokens, blank lines,
    /// errors, the document itself) don't appear in outlines.
    pub fn block_name(self) -> Option<&'static str> {
        match self {
            Self::PARAGRAPH => Some("paragraph"),
            Self::SECTION_TITLE => Some("section_title"),
            Self::TRANSITION => Some("transition"),
            Self::COMMENT => Some("comment"),
            Self::DIRECTIVE => Some("directive"),
            Self::DIRECTIVE_ARGUMENT => Some("title"),
            Self::TARGET => Some("target"),
            Self::SUBSTITUTION_DEFINITION => Some("substitution_definition"),
            Self::FOOTNOTE => Some("footnote"),
            Self::CITATION => Some("citation"),
            Self::BLOCK_QUOTE => Some("block_quote"),
            Self::ATTRIBUTION => Some("attribution"),
            Self::LITERAL_BLOCK => Some("literal_block"),
            Self::DEFINITION_LIST => Some("definition_list"),
            Self::DEFINITION_LIST_ITEM => Some("definition_list_item"),
            Self::TERM => Some("term"),
            Self::CLASSIFIER => Some("classifier"),
            Self::DEFINITION => Some("definition"),
            Self::BULLET_LIST => Some("bullet_list"),
            Self::ENUMERATED_LIST => Some("enumerated_list"),
            Self::LIST_ITEM => Some("list_item"),
            Self::FIELD_LIST => Some("field_list"),
            Self::FIELD => Some("field"),
            Self::FIELD_NAME => Some("field_name"),
            Self::FIELD_BODY => Some("field_body"),
            Self::OPTION_LIST => Some("option_list"),
            Self::OPTION_LIST_ITEM => Some("option_list_item"),
            Self::OPTION_GROUP => Some("option_group"),
            Self::OPTION => Some("option"),
            Self::OPTION_STRING => Some("option_string"),
            Self::OPTION_ARGUMENT => Some("option_argument"),
            Self::DESCRIPTION => Some("description"),
            Self::LINE_BLOCK => Some("line_block"),
            Self::LINE => Some("line"),
            Self::DOCTEST_BLOCK => Some("doctest_block"),
            Self::TABLE => Some("table"),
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
            | Self::LITERAL_MARKER
            | Self::ATTRIBUTION_MARKER
            | Self::CLASSIFIER_DELIMITER
            | Self::BULLET
            | Self::ENUMERATOR
            | Self::FIELD_MARKER
            | Self::OPTION_SEPARATOR
            | Self::OPTION_ARGUMENT_DELIMITER
            | Self::LINE_BLOCK_MARKER
            | Self::TABLE_BORDER
            | Self::INLINE_MARKER
            | Self::ROLE
            | Self::EMPHASIS
            | Self::STRONG
            | Self::INLINE_LITERAL
            | Self::INTERPRETED_TEXT
            | Self::REFERENCE
            | Self::EMBEDDED_TARGET
            | Self::INLINE_TARGET
            | Self::SUBSTITUTION_REFERENCE
            | Self::FOOTNOTE_REFERENCE
            | Self::CITATION_REFERENCE
            | Self::PROBLEMATIC
            | Self::BLANK_LINE
            | Self::DIRECTIVE_OPTION
            | Self::ERROR
            | Self::DOCUMENT => None,
        }
    }

    /// The docutils element name for an inline node, if this kind is one.
    /// `INTERPRETED_TEXT` is `interpreted`: which element a role makes is
    /// semantic, so the oracle makes every role opaque. `EMBEDDED_TARGET`
    /// has no name of its own (see [`inline_outline`]).
    pub fn inline_name(self) -> Option<&'static str> {
        match self {
            Self::EMPHASIS => Some("emphasis"),
            Self::STRONG => Some("strong"),
            Self::INLINE_LITERAL => Some("literal"),
            Self::INTERPRETED_TEXT => Some("interpreted"),
            Self::REFERENCE => Some("reference"),
            Self::INLINE_TARGET => Some("target"),
            Self::SUBSTITUTION_REFERENCE => Some("substitution_reference"),
            Self::FOOTNOTE_REFERENCE => Some("footnote_reference"),
            Self::CITATION_REFERENCE => Some("citation_reference"),
            Self::PROBLEMATIC => Some("problematic"),
            _ => None,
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
    let lines = src_lines(source);
    let rows: Vec<Row<'_>> = lines.iter().map(Row::new).collect();
    let root = Node {
        kind: SyntaxKind::DOCUMENT,
        range: 0..source.len(),
        children: block::parse_rows(&rows, true),
    };
    SyntaxNode::new_root(tree::build(source, &lines, &root))
}

pub(crate) fn raw(kind: SyntaxKind) -> rowan::SyntaxKind {
    <RstLanguage as rowan::Language>::kind_to_raw(kind)
}

/// A source line split into its parts. Concatenated, the parts are the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SrcLine<'a> {
    /// Byte offset of the line in the source.
    pub(crate) start: usize,
    /// Leading spaces and tabs, or the whole line, if it holds only white
    /// space of any kind.
    pub(crate) indent: &'a str,
    /// Everything between leading and trailing whitespace.
    pub(crate) body: &'a str,
    /// White space of any kind at the end.
    pub(crate) trailing: &'a str,
    /// `\n`, `\r\n`, `\r`, or empty on a final line without one.
    pub(crate) ending: &'a str,
}

impl<'a> SrcLine<'a> {
    fn new(start: usize, line: Line<'a>) -> Self {
        // docutils strips every line of all that Python calls white space at
        // its end before it parses, so a line of nothing else is blank. Only
        // spaces and tabs indent.
        let rest = if line.content.chars().all(text::is_blank_char) {
            ""
        } else {
            line.content.trim_start_matches(BLANKS)
        };
        let indent = &line.content[..line.content.len() - rest.len()];
        let body = rest.trim_end_matches(text::is_trailing_blank);
        Self {
            start,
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

    /// Byte offset of the body (just past the leading whitespace).
    pub(crate) fn body_at(&self) -> usize {
        self.start + self.indent.len()
    }

    /// Byte offset of the line ending (just past the trailing whitespace).
    pub(crate) fn content_end(&self) -> usize {
        self.start + self.indent.len() + self.body.len() + self.trailing.len()
    }

    /// Byte offset just past the line ending.
    pub(crate) fn end(&self) -> usize {
        self.content_end() + self.ending.len()
    }
}

/// Every line of `source`, with its byte offset.
pub(crate) fn src_lines(source: &str) -> Vec<SrcLine<'_>> {
    let mut start = 0;
    lines(source)
        .map(|line| {
            let src = SrcLine::new(start, line);
            start = src.end();
            src
        })
        .collect()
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

/// Whitespace that separates a marker from its text: spaces and tabs.
pub(crate) const BLANKS: [char; 2] = [' ', '\t'];

/// The column reached after `text`, starting at column `col`, with tabs
/// expanded to the next multiple of 8.
pub(crate) fn advance(col: usize, text: &str) -> usize {
    text.chars().fold(col, |col, c| match c {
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
        if has_label_entry(&node) {
            out.push(OutlineEntry {
                depth: depth + 1,
                kind: "label",
                line,
            });
        }
    }
    out
}

/// One inline construct in a document's inline outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineEntry {
    /// Index into [`outline`] of the text element it belongs to.
    pub block: usize,
    /// Number of enclosing inline constructs.
    pub depth: usize,
    /// docutils element name, e.g. `emphasis` or `reference`.
    pub kind: &'static str,
    /// The construct's source text, as docutils' `rawsource` holds it.
    pub raw: String,
}

/// The inline outline of a parsed document: every inline construct, keyed
/// by the [`outline`] entry of its text element, in docutils' shape (the
/// shape `tools/rst_oracle.py` extracts from docutils):
///
/// - a phrase reference with an embedded target that isn't anonymous is
///   followed by a `target` entry for the embedded part, at the same depth;
/// - a substitution reference used as a reference (`|x|_`) carries the
///   reference's source text, as docutils' does.
pub fn inline_outline(tree: &SyntaxNode) -> Vec<InlineEntry> {
    let mut out = Vec::new();
    let mut index = 0;
    for node in tree.descendants() {
        if node.kind().block_name().is_none() {
            continue;
        }
        let block = index;
        index += 1 + usize::from(has_label_entry(&node));
        for inline in node.descendants().skip(1) {
            let owner = inline
                .ancestors()
                .skip(1)
                .find(|a| a.kind().block_name().is_some());
            if owner.as_ref() != Some(&node) {
                continue;
            }
            let depth = inline
                .ancestors()
                .skip(1)
                .take_while(|a| a != &node)
                .filter(|a| a.kind().inline_name().is_some())
                .count();
            if inline.kind() == SyntaxKind::EMBEDDED_TARGET {
                let anonymous = inline
                    .parent()
                    .is_some_and(|r| r.to_string().ends_with("__"));
                if !anonymous {
                    out.push(InlineEntry {
                        block,
                        depth: depth - 1,
                        kind: "target",
                        raw: inline.to_string(),
                    });
                }
                continue;
            }
            let Some(kind) = inline.kind().inline_name() else {
                continue;
            };
            let raw = match inline.parent() {
                Some(parent)
                    if inline.kind() == SyntaxKind::SUBSTITUTION_REFERENCE
                        && parent.kind() == SyntaxKind::REFERENCE =>
                {
                    parent.to_string()
                }
                _ => inline.to_string(),
            };
            out.push(InlineEntry {
                block,
                depth,
                kind,
                raw,
            });
        }
    }
    out
}

/// Whether [`outline`] gives `node` a `label` child entry.
fn has_label_entry(node: &SyntaxNode) -> bool {
    if !matches!(node.kind(), SyntaxKind::FOOTNOTE | SyntaxKind::CITATION) {
        return false;
    }
    let label = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == SyntaxKind::LABEL);
    label.is_some_and(|t| {
        node.kind() == SyntaxKind::CITATION
            || t.text()
                .trim_matches(['[', ']'])
                .bytes()
                .all(|b| b.is_ascii_digit())
    })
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
        assert_eq!(
            got,
            [
                (0, "section_title", 1),
                (0, "paragraph", 4),
                (0, "block_quote", 7),
                (1, "paragraph", 7)
            ]
        );
    }

    #[test]
    fn kinds_round_trip_through_rowan() {
        for &kind in SyntaxKind::ALL {
            let raw = <RstLanguage as rowan::Language>::kind_to_raw(kind);
            assert_eq!(<RstLanguage as rowan::Language>::kind_from_raw(raw), kind);
        }
    }
}
