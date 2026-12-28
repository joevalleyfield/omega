//! The residual of an rST document under a style: the choices the style and
//! Ω's writing rules don't predict (README, "The residual";
//! `tasks/open/261218-residual-rst.md`). Proposed, in memory only.
//!
//! The same design as `omega-md`'s: one walk over a document's meaning
//! ([`Tree::semantic`]) runs in two modes. [`residual`] runs it beside the
//! source: at each choice it reads what the source does and keeps it if it
//! isn't what would be predicted. [`write`] runs it with no source: each
//! choice takes the kept value, or else the prediction. Both make the same
//! decisions in the same order, so whatever [`residual`] accepts, [`write`]
//! gives back byte for byte.
//!
//! Every kept value has a restricted type ([`Value`]), so none can hold a
//! stretch of the document. A document with a construct the walk doesn't
//! write is refused as a whole ([`Uncovered`]); nothing carries part of one as
//! text outside the meaning. Opaque constructs are part of the meaning, as
//! their text.

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::LazyLock;

use omega_core::{Among, Embed, Kind, Tree};
pub use omega_style::residual::{Uncovered, Value};
use omega_style::{Config, Format, Value as Set};
use unicode_width::UnicodeWidthStr;

use crate::Rst;
use crate::block::admonition;
use crate::block::list::enumerator_text;
use crate::carrier;
use crate::embed::Written;
use crate::project::QUOTE_INDENT;
use crate::text::{is_blank_char, is_trailing_blank};

/// One node of a document's meaning, as [`Tree::semantic`] gives it.
pub type Meaning = [(usize, Kind, BTreeMap<String, String>)];

/// What a residual entry is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Choice {
    /// Whether the text starts with a byte order mark.
    ByteOrderMark,
    /// How many blank lines come before a block, or end the document.
    BlankLines,
    /// The same between a list's items, where a tight list has none.
    ListGap,
    /// What a blank line between blocks holds.
    BlankLine,
    /// What comes before a line's own text: indentation.
    LinePrefix,
    /// Spaces at the end of a line.
    TrailingSpace,
    LineEnding,
    Bullet,
    OrderedDelimiter,
    ItemNumber,
    MarkerSpaces,
    /// How far a block quote is indented from its container.
    QuoteIndent,
    /// How far a literal block is indented from its container.
    CodeIndent,
    /// How far a definition is indented from its term.
    DefinitionIndent,
    /// The spaces on either side of the `:` before a classifier.
    ClassifierSpace,
    /// The name of an admonition's directive, or of its option, as written.
    DirectiveName,
    /// The blanks after an admonition's `..`, around the `::` and before the
    /// option's value. After the `::` of one with no title there are some only
    /// where its text begins on that line.
    DirectiveSpace,
    /// The blank lines between an admonition's first lines and what it holds.
    DirectiveGap,
    /// How far what an admonition holds is indented from the directive.
    DirectiveIndent,
    /// How a literal block is introduced: `::` ending the paragraph before
    /// it, ` ::` after the paragraph's text, or a `::` line of its own.
    LiteralMarker,
    /// The blanks before a `::` that follows the paragraph's text.
    LiteralSpace,
    /// A comment of nothing but `..`, which the meaning drops: it separates
    /// two blocks that would otherwise join.
    EmptyComment,
    /// Form feeds, vertical tabs and blanks after such a comment's `..`.
    CommentSpace,
    /// Whether a section title has a line over it.
    Overline,
    /// The punctuation character of a title's adornment.
    SectionMark,
    OverlineLength,
    UnderlineLength,
    Transition,
    /// A character of text written with a backslash.
    Escape,
    /// Backslash-space pairs, which the meaning drops, at a place in the text.
    EscapedSpace,
    /// A backslash before a line ending, which the meaning drops with it.
    EscapedBreak,
    LinkForm,
    /// What stands between a link's text and its address.
    LinkSpace,
    /// Blanks inside a link's address, which docutils drops.
    AddressSpace,
    /// The borders and blanks before a cell's text on a line of a table, or up
    /// to the line's end.
    TableBorder,
    /// Which cell's text comes after that, counted from 1, or 0 at the line's
    /// end.
    TableCell,
    /// A space in a table cell that the source writes as a line break.
    CellBreak,
}

impl Choice {
    /// The name a report gives it: a style config's key where there is one.
    pub fn name(self) -> &'static str {
        match self {
            Self::ByteOrderMark => "byte-order-mark",
            Self::BlankLines => "blank-lines-between-blocks",
            Self::ListGap => "blank-lines-in-lists",
            Self::BlankLine => "blank-line-content",
            Self::LinePrefix => "line-prefix",
            Self::TrailingSpace => "trailing-space",
            Self::LineEnding => "line-ending",
            Self::Bullet => "bullet",
            Self::OrderedDelimiter => "ordered-delimiter",
            Self::ItemNumber => "item-number",
            Self::MarkerSpaces => "spaces-after-list-marker",
            Self::QuoteIndent => "quote-indent",
            Self::CodeIndent => "code-indent",
            Self::DefinitionIndent => "definition-indent",
            Self::ClassifierSpace => "spaces-around-classifier-colon",
            Self::DirectiveName => "directive-name",
            Self::DirectiveSpace => "directive-space",
            Self::DirectiveGap => "blank-lines-in-directive",
            Self::DirectiveIndent => "directive-indent",
            Self::LiteralMarker => "literal-block-marker",
            Self::LiteralSpace => "literal-block-marker-space",
            Self::EmptyComment => "empty-comment",
            Self::CommentSpace => "empty-comment-space",
            Self::Overline => "section-overline",
            Self::SectionMark => "section-adornment-character",
            Self::OverlineLength => "section-overline-length",
            Self::UnderlineLength => "section-underline-length",
            Self::Transition => "transition",
            Self::Escape => "escape",
            Self::EscapedSpace => "escaped-space",
            Self::EscapedBreak => "escaped-line-ending",
            Self::LinkForm => "link-form",
            Self::LinkSpace => "link-space",
            Self::AddressSpace => "space-in-link-address",
            Self::TableBorder => "table-border",
            Self::TableCell => "table-cell-place",
            Self::CellBreak => "table-cell-line-break",
        }
    }
}

/// A node's entries, by choice and by which of the node's places for that
/// choice (its n-th line, or a position in its text).
pub type Entries = BTreeMap<(Choice, usize), Value>;

/// The entries of a document, per node of its [`Meaning`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Residual {
    nodes: Vec<Entries>,
}

/// The version of the writer's own rules: what it predicts where neither the
/// style nor the residual says (README, "The residual", "Pinning the
/// rules"). A residual means what it means under these. Changing a
/// prediction means a new value here, never an edit of this one, and the
/// test `residual_rules` fails until the fingerprint it pins is changed with
/// it.
pub const RULES: &str = "rst-2";

impl Residual {
    pub(crate) fn of(nodes: Vec<Entries>) -> Self {
        Self { nodes }
    }

    /// A residual of `nodes` nodes with no entry: the writer's predictions
    /// and the style's alone.
    pub fn empty(nodes: usize) -> Self {
        Self {
            nodes: vec![BTreeMap::new(); nodes],
        }
    }

    /// Each node's entries, in the meaning's order.
    pub fn nodes(&self) -> &[Entries] {
        &self.nodes
    }

    pub fn len(&self) -> usize {
        self.nodes.iter().map(BTreeMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A residual, with the line each entry is on for reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub meaning: Vec<(usize, Kind, BTreeMap<String, String>)>,
    pub residual: Residual,
    /// The entries of `residual` for choices nothing predicts: the style
    /// leaves them free and the writer's rules don't say. They are what a
    /// release keeps, since a write can't choose them (README, "The writer
    /// as a release").
    pub free: Residual,
    /// `(line, choice, value)` for each entry, in text order.
    pub entries: Vec<(usize, Choice, Value)>,
    /// For each of `entries`, whether nothing predicted the choice: the
    /// style leaves it open, rather than the document departing.
    pub open: Vec<bool>,
}

/// Read `source` under `style`: its meaning, and what the style doesn't
/// predict.
///
/// # Errors
///
/// Returns [`Uncovered`] if the style isn't an rST one, or the document has
/// something the walk doesn't write.
pub fn residual(source: &str, style: &Config) -> Result<Reading, Uncovered> {
    check_style(style)?;
    check_source(source)?;
    let tree: Tree = Written.embed(source);
    let meaning = tree.semantic(source);
    let nodes = tree.preorder();
    let names = tree.link_names();
    let spans: Vec<_> = nodes.iter().map(|&n| tree.node(n).spans.clone()).collect();
    let cells: Vec<(usize, CellSource)> = nodes
        .iter()
        .enumerate()
        .filter(|&(_, &id)| tree.node(id).kind == Kind::TableCell)
        .map(|(n, _)| (n, CellSource::read(&spans[n], source, &names)))
        .collect();
    let mut walk = Walk::new(&meaning, style, Some(source), Vec::new());
    walk.entries.resize(meaning.len(), BTreeMap::new());
    walk.free.resize(meaning.len(), BTreeMap::new());
    walk.spans = spans;
    walk.cells = cells.iter().map(|(n, cell)| (*n, cell)).collect();
    walk.document()?;
    if walk.out.len() != source.len() {
        return Err(walk.fail("text is left over after the last construct"));
    }
    let mut at = walk.noted;
    at.sort_by_key(|entry| entry.0);
    let open = at.iter().map(|entry| entry.3).collect();
    let at = at
        .into_iter()
        .map(|(line, choice, value, _)| (line, choice, value))
        .collect();
    Ok(Reading {
        open,
        residual: Residual {
            nodes: walk.entries,
        },
        free: Residual { nodes: walk.free },
        entries: at,
        meaning,
    })
}

/// The text of the document with this meaning, style and residual. The
/// original text isn't an argument.
///
/// # Errors
///
/// Returns [`Uncovered`] if the meaning holds something the walk doesn't
/// write, or the residual isn't one for this meaning.
pub fn write(meaning: &Meaning, style: &Config, residual: &Residual) -> Result<String, Uncovered> {
    check_style(style)?;
    if residual.nodes.len() != meaning.len() {
        return Err(Uncovered {
            line: 1,
            reason: "the residual is for another number of nodes".to_owned(),
        });
    }
    let mut walk = Walk::new(meaning, style, None, residual.nodes.clone());
    walk.document()?;
    Ok(walk.out)
}

fn check_style(style: &Config) -> Result<(), Uncovered> {
    if style.format() == Format::Rst && style.flavor() == "docutils" {
        Ok(())
    } else {
        Err(Uncovered {
            line: 1,
            reason: "only docutils rST styles have an rST residual".to_owned(),
        })
    }
}

/// What the meaning can't hold, found before the walk starts: the meaning
/// holds tabs as the spaces docutils reads them as, and a lone carriage
/// return as a line ending that CRLF and LF don't name.
fn check_source(source: &str) -> Result<(), Uncovered> {
    let refuse = |at: usize, reason: &str| Uncovered {
        line: 1 + source[..at].matches('\n').count(),
        reason: reason.to_owned(),
    };
    if let Some(at) = source.find('\t') {
        return Err(refuse(at, "a tab, which the meaning holds as spaces"));
    }
    let bytes = source.as_bytes();
    for (at, byte) in bytes.iter().enumerate() {
        if *byte == b'\r' && bytes.get(at + 1) != Some(&b'\n') {
            return Err(refuse(at, "a bare carriage return"));
        }
    }
    Ok(())
}

/// A container whose lines carry something in front of them.
#[derive(Debug, Clone)]
enum Frame {
    /// A block quote, indented by this many columns.
    Indent(usize),
    /// A list item; `width` is how far its content is indented, once opened.
    Item {
        open: bool,
        marker: String,
        width: usize,
    },
}

/// What a line must go on to hold.
#[derive(Debug, Clone, Copy)]
enum Next<'t> {
    /// Text whose leading spaces are not part of the meaning.
    Text,
    /// Something that begins with this text, which may start with spaces.
    Starts(&'t str),
}

/// What a list hands its items.
#[derive(Debug, Clone, Copy)]
struct List {
    ordered: bool,
    mark: &'static str,
    enumtype: Option<&'static str>,
    start: u64,
}

/// A table cell as it is written.
struct CellSource {
    /// Its lines, without the borders and blanks around them.
    text: String,
    /// The value of each node under it, in order, with the line breaks as they
    /// are in the text (empty for a node that has none).
    values: Vec<String>,
}

impl CellSource {
    fn read(spans: &[Range<usize>], source: &str, names: &[String]) -> Self {
        let lines: Vec<&str> = spans.iter().map(|span| &source[span.clone()]).collect();
        let text = lines.join("\n");
        let cell = Among {
            embedder: &Written,
            names: names.to_vec(),
        };
        let tree = cell.embed(&text);
        // The document and its one paragraph come first.
        let nodes = tree.preorder().into_iter().skip(2);
        let value = |n| tree.node(n).attrs.get("value").cloned();
        let values = nodes.map(|n| value(n).unwrap_or_default()).collect();
        Self { text, values }
    }
}

struct Walk<'a> {
    meaning: &'a Meaning,
    /// The nodes that are an image's, as the constructs of rST they are.
    images: BTreeMap<usize, &'a Kind>,
    /// Each node's children.
    children: Vec<Vec<usize>>,
    /// Where each node is in the text being read.
    spans: Vec<Vec<Range<usize>>>,
    /// What each table cell of the text being read holds, by node.
    cells: BTreeMap<usize, &'a CellSource>,
    /// The values in a table cell with a line break where the meaning has a
    /// space.
    broken: BTreeMap<usize, String>,
    style: &'a Config,
    /// The text being read, or `None` when writing. In read mode `out` is
    /// always a prefix of it.
    source: Option<&'a str>,
    out: String,
    entries: Vec<Entries>,
    /// The entries kept where nothing predicts the choice, read mode only.
    free: Vec<Entries>,
    noted: Vec<(usize, Choice, Value, bool)>,
    frames: Vec<Frame>,
    /// How many places each node has had so far, per choice.
    places: BTreeMap<(usize, Choice), usize>,
    /// How each literal block is introduced, once the paragraph before it has
    /// decided.
    markers: BTreeMap<usize, &'static str>,
    /// The adornment each section level has in this document, once a title
    /// at it has been written.
    table: BTreeMap<usize, (char, bool)>,
    /// Where in `out` the content of the current line begins, after the
    /// markers and indentation of its containers.
    content_start: usize,
    /// Whether a term's line is being written.
    in_term: bool,
    /// The next line begins where the last left off: after a directive's `::`.
    on_the_line: bool,
}

/// What may stand just before a start-string, besides whitespace.
const OPENERS: &str = "-:/'\"<([{";
/// What may stand just after an end-string, besides whitespace.
const CLOSERS: &str = "-.,:;!?\\/'\")]}>";

/// What is already written when a character of text is about to be.
struct Before<'a> {
    /// The current line's content so far, after its containers' markers and
    /// indentation: empty where the character would begin a block.
    since: &'a str,
    /// Whether the character is the first of its text, so that what is
    /// written before it is not text.
    joins: bool,
    /// Whether something is written after the text on its line.
    more: bool,
}

/// Whether the character `c`, the first of `left` (the rest of the text it
/// is in), has to be written with a backslash for the text to mean what it
/// does. It is a rule of the writer (`rst-2`), and escapes nothing that
/// couldn't be read as markup where it stands.
fn needs_escape(before: &Before, c: char, left: &str) -> bool {
    if c == '\\' {
        return true;
    }
    // A word that is an address or an email address, which is a link where
    // a word starts.
    let word_start = before
        .since
        .chars()
        .next_back()
        .is_none_or(|p| p.is_whitespace() || OPENERS.contains(p));
    if word_start && (c.is_alphanumeric() || c == '/' || c == '<') && address_word(left) {
        return true;
    }
    // An email address is made not one by a backslash before its `@`.
    if c == '@' {
        let head = before
            .since
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default();
        let tail = left.split(char::is_whitespace).next().unwrap_or_default();
        return !head.is_empty() && reads_as_link(&format!("{head}{tail}"));
    }
    if !c.is_ascii_punctuation() {
        return false;
    }
    let rest = &left[c.len_utf8()..];
    let next = rest.chars().next();
    let at_start = before
        .since
        .trim_start_matches(char::is_whitespace)
        .is_empty();
    let eol = rest.is_empty();
    let blank_next = next.is_none_or(char::is_whitespace);
    // A line of one punctuation mark is a transition or an underline.
    if at_start && rule_line(c, left) {
        return true;
    }
    match c {
        '*' | '`' | '|' | '_' => {
            // `_`` begins an internal target.
            if c == '`' && before.since.ends_with('_') {
                return true;
            }
            // The block a line begins.
            if at_start {
                if matches!(c, '*') && (blank_next || eol) {
                    return true;
                }
                if c == '|' && blank_next {
                    return true;
                }
                if c == '_' && left.starts_with("__") && left[2..].starts_with(char::is_whitespace)
                {
                    return true;
                }
                if rule_line(c, left) {
                    return true;
                }
            }
            // The run of this character that this one is in.
            if before.joins && before.since.ends_with(c) {
                return true;
            }
            let first = before.since.trim_end_matches(c);
            let prev = if first.is_empty() && !before.since.is_empty() || at_start {
                None
            } else {
                first.chars().next_back()
            };
            let after_run = rest.trim_start_matches(c);
            if after_run.is_empty() && before.more {
                return true;
            }
            // A character that is written with a backslash in front of it is
            // one that an end-string may be followed by.
            let after = after_run
                .chars()
                .next()
                .map(|a| if "*`|_\\".contains(a) { '\\' } else { a });
            let space_before = prev.is_none_or(char::is_whitespace);
            // A run longer than a start-string is followed by what is left
            // of it.
            let run = usize::from(prev.is_none() || !before.since.ends_with(c)) + rest.len()
                - after_run.len();
            let starts = (space_before || prev.is_some_and(|p| OPENERS.contains(p)))
                && (after.is_none_or(|a| !a.is_whitespace()) || run >= 3);
            let stops = prev.is_some_and(|p| !p.is_whitespace())
                && after.is_none_or(|a| a.is_whitespace() || CLOSERS.contains(a));
            if c == '_' { stops } else { starts || stops }
        }
        ':' if before.since.ends_with('`') && role_suffix(left) => true,
        ':' => {
            // `::` at the end of a paragraph is a literal block's marker, and
            // a field's name begins a line.
            (before.since.ends_with(':') && eol && !before.more)
                || (at_start && (field_name(left) || (eol && before.more)))
                || role_prefix(left, before.more)
        }
        '-' | '+' => {
            at_start
                && (blank_next
                    || eol
                    || (c == '-'
                        && next.is_some_and(|n| n.is_alphanumeric() || n == '-')
                        && left.contains("  "))
                    || (c == '+' && matches!(next, Some('-' | '=')))
                    || rule_line(c, left))
        }
        '=' | '~' | '^' | '"' | '#' | '\'' | '!' | '$' | '%' | '&' | ',' | ';' | '?' | '@'
        | '/' | '<' | '>' | '[' | ']' | '{' | '}' | ')' | '(' | '.' => {
            if !at_start && !matches!(c, '.' | ')') {
                return false;
            }
            if at_start {
                if rule_line(c, left) {
                    return true;
                }
                match c {
                    '.' if rest.starts_with('.') => {
                        let after = &rest[1..];
                        if after.is_empty() || after.starts_with(char::is_whitespace) {
                            return true;
                        }
                    }
                    '>' if left.starts_with(">>>") => {
                        let after = &left[3..];
                        if after.is_empty() || after.starts_with(char::is_whitespace) {
                            return true;
                        }
                    }
                    '(' => {
                        if let Some(close) = left.find(')')
                            && enumerator(&left[1..close])
                            && left[close + 1..]
                                .chars()
                                .next()
                                .is_none_or(char::is_whitespace)
                        {
                            return true;
                        }
                    }
                    _ => {}
                }
            }
            // An enumerator's delimiter.
            matches!(c, '.' | ')') && enumerator(before.since) && (blank_next || eol)
        }
        _ => false,
    }
}

/// Whether `text` is what an enumerator's number can be: digits, one letter,
/// a Roman numeral, or `#`.
fn enumerator(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 9
        && (text == "#"
            || text.bytes().all(|b| b.is_ascii_digit())
            || text.chars().all(|c| "ivxlcdmIVXLCDM".contains(c))
            || (text.len() == 1 && text.bytes().all(|b| b.is_ascii_alphabetic())))
}

/// Whether the word `left` begins with is a standalone hyperlink or an
/// email address: it reads as a link to the parser.
fn address_word(left: &str) -> bool {
    let word = left.split(char::is_whitespace).next().unwrap_or_default();
    word.contains(':') && reads_as_link(word)
}

/// Whether `word` reads as a link: an address or an email address.
fn reads_as_link(word: &str) -> bool {
    let tree = Rst.embed(word);
    tree.semantic(word)
        .iter()
        .any(|(_, kind, _)| *kind == Kind::Link)
}

/// Whether `left` is `:name:` and then what ends a word, which after
/// interpreted text is its role.
fn role_suffix(left: &str) -> bool {
    let Some(body) = left.strip_prefix(':') else {
        return false;
    };
    let Some(end) = body.find(':') else {
        return false;
    };
    let name = &body[..end];
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "-_.+".contains(c))
        && body[end + 1..]
            .chars()
            .next()
            .is_none_or(|a| a.is_whitespace() || CLOSERS.contains(a))
}

/// Whether `left` is a role's name, `:name:`, and then what it is a prefix to:
/// the text it is in ends, with more to follow, or a backquote comes.
fn role_prefix(left: &str, more: bool) -> bool {
    let Some(body) = left.strip_prefix(':') else {
        return false;
    };
    let Some(end) = body.find(':') else {
        return false;
    };
    let name = &body[..end];
    let after = &body[end + 1..];
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "-_.+".contains(c))
        && (after.starts_with('`') || (after.is_empty() && more))
}

/// Whether the line from `left` is `:name:` and then a space or the end: a
/// field.
fn field_name(left: &str) -> bool {
    let line = line_of(left);
    let Some(body) = line.strip_prefix(':') else {
        return false;
    };
    body.match_indices(':').any(|(end, _)| {
        end > 0
            && body[end + 1..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace)
    })
}

/// Whether the rest of the line is only the character `c` (and spaces, in a
/// simple table's border), at least twice: a transition, an underline, or a
/// border.
fn rule_line(c: char, left: &str) -> bool {
    let line = line_of(left);
    c.is_ascii_punctuation()
        && line.chars().all(|l| l == c || l == ' ')
        && line.chars().filter(|&l| l == c).count() >= 1
}

/// The rest of the current line, without its ending.
fn line_of(rest: &str) -> &str {
    &rest[..rest.find(['\n', '\r']).unwrap_or(rest.len())]
}

fn run(text: &str, mut of: impl FnMut(char) -> bool) -> &str {
    &text[..text.find(|c| !of(c)).unwrap_or(text.len())]
}

fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Whether docutils reads `line` as blank: it strips white space of any kind.
fn is_blank_line(line: &str) -> bool {
    line.chars().all(is_blank_char)
}

/// What docutils reads as spacing: it takes a form feed and a vertical tab
/// for a space.
fn spacing(c: char) -> bool {
    blank(c) || matches!(c, '\u{b}' | '\u{c}')
}

fn is_spacing_line(line: &str) -> bool {
    line.chars().all(spacing)
}

/// Whether `text` is a run of one punctuation character.
fn punctuation_run(text: &str) -> Option<char> {
    let mark = text.chars().next().filter(char::is_ascii_punctuation)?;
    text.chars().all(|c| c == mark).then_some(mark)
}

/// Where in a node's places the escapes between its children begin.
const GAP: usize = 1 << 40;

const BULLETS: &[&str] = &["*", "-", "+", "•", "‣", "⁃"];
const DELIMITERS: &[&str] = &[".", ")", "()"];

fn construct(name: &str) -> Kind {
    Kind::Opaque {
        format: "rst",
        kind: name.to_owned(),
    }
}

static DIRECTIVE: LazyLock<Kind> = LazyLock::new(|| construct("DIRECTIVE"));
static REFERENCE: LazyLock<Kind> = LazyLock::new(|| construct("SUBSTITUTION_REFERENCE"));

impl<'a> Walk<'a> {
    fn new(
        meaning: &'a Meaning,
        style: &'a Config,
        source: Option<&'a str>,
        entries: Vec<Entries>,
    ) -> Self {
        let mut children = vec![Vec::new(); meaning.len()];
        let mut open: Vec<usize> = Vec::new();
        for (node, (depth, ..)) in meaning.iter().enumerate() {
            open.truncate(*depth);
            if let Some(&parent) = open.last() {
                children[parent].push(node);
            }
            open.push(node);
        }
        // An image is written as the text it is, a directive or a reference,
        // whatever Ω reads in it (README, "Images").
        let mut images = BTreeMap::new();
        for (node, (_, kind, attrs)) in meaning.iter().enumerate() {
            let held = match children[node][..] {
                [only] => &meaning[only].1,
                _ => kind,
            };
            let as_text = match kind {
                Kind::Paragraph => attrs.contains_key("raw").then_some(&DIRECTIVE),
                Kind::Image => Some(&REFERENCE),
                Kind::Link if *held == Kind::Image => Some(&REFERENCE),
                _ => None,
            };
            images.extend(as_text.map(|text| (node, &**text)));
        }
        for node in images.keys() {
            children[*node].clear();
        }
        Self {
            meaning,
            images,
            children,
            spans: Vec::new(),
            cells: BTreeMap::new(),
            broken: BTreeMap::new(),
            style,
            source,
            out: String::new(),
            entries,
            free: Vec::new(),
            noted: Vec::new(),
            frames: Vec::new(),
            places: BTreeMap::new(),
            markers: BTreeMap::new(),
            table: BTreeMap::new(),
            content_start: 0,
            in_term: false,
            on_the_line: false,
        }
    }

    /// The node before `node` among its parent's children.
    fn previous_sibling(&self, node: usize) -> Option<usize> {
        let depth = self.meaning[node].0;
        let parent = (0..node).rev().find(|&at| self.meaning[at].0 < depth)?;
        let siblings = &self.children[parent];
        let at = siblings.iter().position(|&s| s == node)?;
        at.checked_sub(1).map(|i| siblings[i])
    }

    /// The node after `node` among its parent's children.
    fn next_sibling(&self, node: usize) -> Option<usize> {
        let depth = self.meaning[node].0;
        let parent = (0..node).rev().find(|&at| self.meaning[at].0 < depth)?;
        self.children[parent]
            .iter()
            .skip_while(|&&s| s != node)
            .nth(1)
            .copied()
    }

    /// Whether something follows `node`'s text on its line: a later sibling,
    /// or the end-string that closes its parent.
    fn more_follows(&self, node: usize) -> bool {
        let depth = self.meaning[node].0;
        let parent = (0..node).rev().find(|&at| self.meaning[at].0 < depth);
        self.next_sibling(node).is_some()
            || parent
                .is_some_and(|p| matches!(self.kind(p), Kind::Emphasis | Kind::Strong | Kind::Link))
    }

    fn kind(&self, node: usize) -> &'a Kind {
        match self.images.get(&node) {
            Some(text) => text,
            None => &self.meaning[node].1,
        }
    }

    fn attr(&self, node: usize, key: &str) -> Option<&'a str> {
        self.meaning[node].2.get(key).map(String::as_str)
    }

    fn line(&self) -> usize {
        1 + self.out.matches('\n').count()
    }

    fn fail(&self, reason: impl Into<String>) -> Uncovered {
        Uncovered {
            line: self.line(),
            reason: reason.into(),
        }
    }

    fn wrong_type(&self) -> Uncovered {
        self.fail("a kept value of the wrong type")
    }

    fn rest(&self) -> &'a str {
        self.source.map_or("", |s| &s[self.out.len()..])
    }

    /// Text that follows from the meaning and the choices already made.
    fn emit(&mut self, text: &str) -> Result<(), Uncovered> {
        if self.source.is_some() && !self.rest().starts_with(text) {
            let found: String = line_of(self.rest()).chars().take(30).collect();
            return Err(self.fail(format!("expected {text:?}, found {found:?}")));
        }
        self.out.push_str(text);
        Ok(())
    }

    /// The next place `node` has for `choice`.
    fn place(&mut self, node: usize, choice: Choice) -> usize {
        let count = self.places.entry((node, choice)).or_default();
        *count += 1;
        *count - 1
    }

    /// A choice at place `at` of `node`. Reading, `see` says what the source
    /// does, and it is kept unless it is `predicted`; a choice with no
    /// prediction is always kept. Writing, the kept value is taken, or else
    /// the prediction.
    fn choose_at(
        &mut self,
        node: usize,
        choice: Choice,
        at: usize,
        predicted: Option<Value>,
        see: impl FnOnce(&'a str) -> Option<Value>,
    ) -> Result<Value, Uncovered> {
        if self.source.is_some() {
            let seen = see(self.rest())
                .ok_or_else(|| self.fail(format!("can't read the {}", choice.name())))?;
            if predicted.as_ref() != Some(&seen) {
                if predicted.is_none() {
                    self.free[node].insert((choice, at), seen.clone());
                }
                self.entries[node].insert((choice, at), seen.clone());
                self.noted
                    .push((self.line(), choice, seen.clone(), predicted.is_none()));
            }
            Ok(seen)
        } else {
            self.entries[node]
                .get(&(choice, at))
                .cloned()
                .or(predicted)
                .ok_or_else(|| self.fail(format!("no {} is kept", choice.name())))
        }
    }

    fn choose(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: Value,
        see: impl FnOnce(&'a str) -> Option<Value>,
    ) -> Result<Value, Uncovered> {
        let at = self.place(node, choice);
        self.choose_at(node, choice, at, Some(predicted), see)
    }

    /// A number the style may leave free, or Ω predicts.
    fn count(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: Option<usize>,
        see: impl FnOnce(&'a str) -> usize,
    ) -> Result<usize, Uncovered> {
        let at = self.place(node, choice);
        let value = self.choose_at(node, choice, at, predicted.map(Value::Count), |rest| {
            Some(Value::Count(see(rest)))
        })?;
        match value {
            Value::Count(n) => Ok(n),
            _ => Err(self.wrong_type()),
        }
    }

    /// The style's value for `key`, as one of `names`.
    fn set(&self, names: &[&'static str], key: &str) -> Option<&'static str> {
        match self.style.fixed(key)? {
            Set::String(value) => names.iter().copied().find(|n| n == value),
            _ => None,
        }
    }

    /// What a numeric key predicts: nothing where the style leaves it free.
    fn number_set(&self, key: &str) -> Option<usize> {
        match self.style.fixed(key)? {
            Set::Integer(n) => usize::try_from(*n).ok(),
            _ => None,
        }
    }

    /// The adornment the style gives sections at `level`: its character and
    /// whether it has an overline. A level the style doesn't list is free.
    fn adornment(&self, level: usize) -> Option<(char, bool)> {
        let Set::Array(levels) = self.style.fixed("section-adornment")? else {
            return None;
        };
        let Set::Table(table) = levels.get(level.checked_sub(1)?)? else {
            return None;
        };
        let Some(Set::String(mark)) = table.get("char") else {
            return None;
        };
        let overline = matches!(table.get("overline"), Some(Set::Bool(true)));
        Some((mark.chars().next()?, overline))
    }

    /// Spaces and tabs.
    fn line_ending(&mut self, node: usize) -> Result<(), Uncovered> {
        let predicted = self.set(&["lf", "crlf"], "line-ending").map(Value::Name);
        let at = self.place(node, Choice::LineEnding);
        let value = self.choose_at(node, Choice::LineEnding, at, predicted, |rest| {
            if rest.starts_with('\n') {
                Some(Value::Name("lf"))
            } else if rest.starts_with("\r\n") {
                Some(Value::Name("crlf"))
            } else {
                rest.is_empty().then_some(Value::Name("none"))
            }
        })?;
        let Value::Name(name) = value else {
            return Err(self.wrong_type());
        };
        match name {
            "lf" => self.emit("\n"),
            "crlf" => self.emit("\r\n"),
            _ => Ok(()),
        }
    }

    fn end_line(&mut self, node: usize) -> Result<(), Uncovered> {
        let value = self.choose(
            node,
            Choice::TrailingSpace,
            Value::Layout(String::new()),
            |rest| {
                Some(Value::Layout(
                    run(line_of(rest), is_trailing_blank).to_owned(),
                ))
            },
        )?;
        let Value::Layout(text) = value else {
            return Err(self.wrong_type());
        };
        self.emit(&text)?;
        self.line_ending(node)
    }

    /// What the containers already begun put in front of a line.
    fn continuation(&self) -> String {
        let width: usize = self
            .frames
            .iter()
            .map(|frame| match frame {
                Frame::Indent(width)
                | Frame::Item {
                    open: true, width, ..
                } => *width,
                Frame::Item { open: false, .. } => 0,
            })
            .sum();
        " ".repeat(width)
    }

    /// The part of the line ahead that follows its prefix and the markers of
    /// the items not yet opened: where a list marker about to be opened
    /// stands.
    fn ahead(&self, rest: &'a str) -> &'a str {
        let mut left = line_of(rest).trim_start_matches(blank);
        for frame in &self.frames {
            if let Frame::Item {
                open: false,
                marker,
                ..
            } = frame
            {
                left = left.strip_prefix(marker.as_str()).unwrap_or(left);
                left = left.trim_start_matches(blank);
            }
        }
        left
    }

    /// Begin a line: the prefix of the containers already begun, then the
    /// opening of each item that isn't. `indent` is what the block itself
    /// puts before the content.
    fn start_line(&mut self, node: usize, indent: usize, next: Next) -> Result<(), Uncovered> {
        // With a marker still to write, the content doesn't follow the prefix
        // at once.
        let opening = self
            .frames
            .iter()
            .any(|frame| matches!(frame, Frame::Item { open: false, .. }));
        let next = if opening { Next::Text } else { next };
        let mut predicted = self.continuation();
        predicted.extend(std::iter::repeat_n(' ', indent));
        if matches!(next, Next::Starts("")) {
            predicted.clear();
        }
        let go_on = std::mem::take(&mut self.on_the_line);
        let predicted = if go_on { String::new() } else { predicted };
        let value = self.choose(node, Choice::LinePrefix, Value::Layout(predicted), |rest| {
            let line = line_of(rest);
            let leading = run(line, blank).len();
            let prefix = match next {
                Next::Text => leading,
                // An empty line, which may hold white space of any kind.
                Next::Starts("") => run(line, is_blank_char).len(),
                // The text's own leading spaces are not the prefix.
                Next::Starts(content) => leading.checked_sub(run(content, blank).len())?,
            };
            Some(Value::Layout(line[..prefix].to_owned()))
        })?;
        let Value::Layout(prefix) = value else {
            return Err(self.wrong_type());
        };
        self.emit(&prefix)?;
        for at in 0..self.frames.len() {
            let Frame::Item {
                open: false,
                marker,
                ..
            } = self.frames[at].clone()
            else {
                continue;
            };
            self.emit(&marker)?;
            let predicted = self.number_set("spaces-after-list-marker");
            let spaces = self.count(node, Choice::MarkerSpaces, predicted, |r| {
                run(r, |c| c == ' ').len()
            })?;
            self.emit(&" ".repeat(spaces))?;
            self.frames[at] = Frame::Item {
                open: true,
                width: marker.chars().count() + spaces,
                marker,
            };
        }
        self.content_start = self.out.len();
        Ok(())
    }

    /// The blank lines before a block, or at the end of the document.
    fn blank_lines(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: Option<usize>,
    ) -> Result<(), Uncovered> {
        self.lines_of(node, choice, predicted, is_blank_line)?;
        self.check_dropped()
    }

    /// [`Walk::blank_lines`], with `blank_line` saying what counts as one.
    fn lines_of(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: Option<usize>,
        blank_line: fn(&str) -> bool,
    ) -> Result<(), Uncovered> {
        let lines = self.count(node, choice, predicted, |rest| {
            rest.split_inclusive('\n')
                .take_while(|line| blank_line(line_of(line)))
                .count()
        })?;
        for _ in 0..lines {
            let value = self.choose(
                node,
                Choice::BlankLine,
                Value::Layout(String::new()),
                |rest| Some(Value::Layout(line_of(rest).to_owned())),
            )?;
            let Value::Layout(text) = value else {
                return Err(self.wrong_type());
            };
            self.emit(&text)?;
            self.line_ending(node)?;
        }
        Ok(())
    }

    /// The separation before a block: blank lines, and any comment of
    /// nothing but `..` with its own blank lines after it.
    fn gap(&mut self, node: usize, predicted: Option<usize>) -> Result<(), Uncovered> {
        self.blank_lines(node, Choice::BlankLines, predicted)?;
        let after = self.number_set("blank-lines-between-blocks");
        let mut index = 0;
        // Indented more than its container, `..` is text of a block.
        let indent = self.continuation().len();
        // An indented block that follows one that takes indented lines for its
        // own is told apart from it by a comment of nothing but `..`.
        let joins = matches!(self.kind(node), Kind::BlockQuote)
            && self.previous_sibling(node).is_some_and(|before| {
                matches!(
                    self.kind(before),
                    Kind::BlockQuote
                        | Kind::CodeBlock
                        | Kind::DefinitionList
                        | Kind::LinkDefinition
                        | Kind::Opaque { .. }
                )
            })
            // Two definition lists side by side would be one.
            || matches!(self.kind(node), Kind::DefinitionList)
                && self
                    .previous_sibling(node)
                    .is_some_and(|before| matches!(self.kind(before), Kind::DefinitionList));
        loop {
            let present = self.choose_at(
                node,
                Choice::EmptyComment,
                index,
                Some(Value::Flag(joins && index == 0)),
                |rest| {
                    let mut lines = rest.split_inclusive('\n').map(line_of);
                    let line = lines.next().unwrap_or_default();
                    // With an indented line right after it, it has a body.
                    let body = lines
                        .next()
                        .is_some_and(|l| !is_spacing_line(l) && run(l, blank).len() > indent);
                    Some(Value::Flag(
                        line.trim_matches(is_blank_char) == ".."
                            && run(line, blank).len() == indent
                            && !body,
                    ))
                },
            )?;
            if present != Value::Flag(true) {
                return Ok(());
            }
            self.start_line(node, 0, Next::Text)?;
            self.emit("..")?;
            let space = self.choose(
                node,
                Choice::CommentSpace,
                Value::Layout(String::new()),
                |rest| {
                    let space = run(line_of(rest), spacing);
                    let odd = !space.chars().all(blank);
                    Some(Value::Layout(if odd { space } else { "" }.to_owned()))
                },
            )?;
            let Value::Layout(space) = space else {
                return Err(self.wrong_type());
            };
            self.emit(&space)?;
            self.end_line(node)?;
            // A line of such spacing under the comment is blank to docutils.
            self.lines_of(node, Choice::BlankLines, after, is_spacing_line)?;
            self.check_dropped()?;
            index += 1;
        }
    }

    /// Comments that mean nothing to the document, and so have no node: the
    /// text after the blank lines can't be one of them.
    fn check_dropped(&self) -> Result<(), Uncovered> {
        let line = line_of(self.rest()).trim();
        // A table's alignment is in the meaning, or the comment is a comment.
        if carrier::decode_align(line).is_some() {
            return Ok(());
        }
        let reason = if line.starts_with(".. omega") || crate::carrier::is_role_declaration(line) {
            "an annotation comment of Ω's, which the meaning drops"
        } else {
            return Ok(());
        };
        Err(self.fail(reason))
    }

    fn document(&mut self) -> Result<(), Uncovered> {
        let marked = self.choose(0, Choice::ByteOrderMark, Value::Flag(false), |rest| {
            Some(Value::Flag(rest.starts_with('\u{feff}')))
        })?;
        if marked == Value::Flag(true) {
            self.emit("\u{feff}")?;
        }
        self.blocks(0)?;
        self.gap(0, Some(0))
    }

    /// The blocks of `parent`, a section's title and content among them.
    fn blocks(&mut self, parent: usize) -> Result<(), Uncovered> {
        self.blocks_of(&self.children[parent].clone())
    }

    /// `nodes`, which are all the blocks of their parent.
    fn blocks_of(&mut self, nodes: &[usize]) -> Result<(), Uncovered> {
        // A section has no syntax of its own, so its blocks are written in
        // line with their neighbours.
        let mut flat = Vec::new();
        let mut stack: Vec<usize> = nodes.iter().rev().copied().collect();
        while let Some(node) = stack.pop() {
            if matches!(self.kind(node), Kind::Section { .. }) {
                stack.extend(self.children[node].iter().rev().copied());
                flat.push((node, true));
            } else {
                flat.push((node, false));
            }
        }
        let mut level = 0;
        let mut previous: Option<(&Kind, &'static str)> = None;
        let mut first = true;
        for (at, &(node, section)) in flat.iter().enumerate() {
            let kind = self.kind(node);
            if section {
                let Kind::Section { level: of } = kind else {
                    continue;
                };
                level = *of;
                continue;
            }
            // One blank line between blocks (the style's), and none before
            // the first.
            let gap = if first {
                Some(0)
            } else {
                self.number_set("blank-lines-between-blocks")
            };
            self.gap(node, gap)?;
            first = false;
            let mut mark = "";
            match kind {
                Kind::Title => self.title(node, level)?,
                Kind::BulletList | Kind::OrderedList => {
                    mark = self.list(node, previous)?;
                }
                _ => {
                    // The code block a paragraph introduces, if it is the
                    // next block.
                    let code = flat
                        .get(at + 1)
                        .filter(|(next, section)| !section && *self.kind(*next) == Kind::CodeBlock)
                        .map(|&(next, _)| next);
                    self.block(node, code)?;
                }
            }
            previous = Some((kind, mark));
        }
        Ok(())
    }

    fn block(&mut self, node: usize, code: Option<usize>) -> Result<(), Uncovered> {
        match self.kind(node) {
            Kind::Paragraph => self.paragraph(node, code),
            Kind::BlockQuote => self.quote(node),
            Kind::DefinitionList => self.definition_list(node),
            Kind::Admonition => self.admonition(node),
            Kind::CodeBlock => self.code_block(node),
            Kind::ThematicBreak => self.transition(node),
            Kind::Opaque { .. } | Kind::LinkDefinition => self.opaque_block(node),
            Kind::Table => self.table(node),
            Kind::Math => self.math_directive(node),
            Kind::Locked { .. } => Err(self.fail("a locked block")),
            other => Err(self.fail(format!("{other:?} as a block"))),
        }
    }

    fn paragraph(&mut self, node: usize, code: Option<usize>) -> Result<(), Uncovered> {
        self.start_line(node, 0, Next::Text)?;
        self.inlines(node)?;
        if let Some(code) = code {
            // `Text::` keeps one colon of the text; `Text ::` drops the
            // marker and the space before it; a `::` line of its own leaves
            // the paragraph as it is.
            let colon = self.children[node]
                .last()
                .and_then(|&last| self.attr(last, "value"))
                .is_some_and(|text| text.ends_with(':'));
            let predicted = if colon { "partial" } else { "spaced" };
            let at = self.place(code, Choice::LiteralMarker);
            let value = self.choose_at(
                code,
                Choice::LiteralMarker,
                at,
                Some(Value::Name(predicted)),
                |rest| {
                    let line = line_of(rest).trim_end_matches(is_trailing_blank);
                    match line {
                        ":" => Some(Value::Name("partial")),
                        "" => Some(Value::Name("expanded")),
                        _ => (line.starts_with(blank) && line.trim_start_matches(blank) == "::")
                            .then_some(Value::Name("spaced")),
                    }
                },
            )?;
            let Value::Name(how) = value else {
                return Err(self.wrong_type());
            };
            match how {
                "partial" => self.emit(":")?,
                "spaced" => {
                    let value = self.choose(
                        code,
                        Choice::LiteralSpace,
                        Value::Layout(" ".to_owned()),
                        |rest| Some(Value::Layout(run(rest, blank).to_owned())),
                    )?;
                    let Value::Layout(space) = value else {
                        return Err(self.wrong_type());
                    };
                    self.emit(&space)?;
                    self.emit("::")?;
                }
                _ => {}
            }
            self.markers.insert(code, how);
        }
        self.end_line(node)
    }

    fn quote(&mut self, node: usize) -> Result<(), Uncovered> {
        if self.children[node].is_empty() {
            return Err(self.fail("an empty block quote"));
        }
        if self
            .frames
            .iter()
            .any(|frame| matches!(frame, Frame::Item { open: false, .. }))
        {
            return Err(self.fail("a block quote at the start of a list item"));
        }
        let outer = self.continuation().len();
        // Four columns would be inside a list's last item, which it follows.
        let after_list = self.previous_sibling(node).is_some_and(|before| {
            matches!(self.kind(before), Kind::BulletList | Kind::OrderedList)
        });
        let predicted = if after_list { 1 } else { QUOTE_INDENT };
        let width = self.count(node, Choice::QuoteIndent, Some(predicted), |rest| {
            run(line_of(rest), blank).len().saturating_sub(outer)
        })?;
        self.frames.push(Frame::Indent(width));
        self.blocks(node)?;
        self.frames.pop();
        Ok(())
    }

    /// A definition list: each term on its line with its classifiers, and the
    /// definitions indented under the last (README, "Definition lists").
    fn definition_list(&mut self, node: usize) -> Result<(), Uncovered> {
        for (index, item) in self.children[node].clone().into_iter().enumerate() {
            if index > 0 {
                self.blank_lines(item, Choice::ListGap, Some(0))?;
            }
            let (definitions, line): (Vec<usize>, Vec<usize>) = self.children[item]
                .iter()
                .partition(|&&part| *self.kind(part) == Kind::Definition);
            let starts: Vec<usize> = (0..line.len())
                .filter(|&n| *self.kind(line[n]) == Kind::Term)
                .collect();
            for (n, &from) in starts.iter().enumerate() {
                let to = starts.get(n + 1).copied().unwrap_or(line.len());
                if n > 0 {
                    // The item before this one says that it shares.
                    self.blank_lines(line[from], Choice::ListGap, Some(0))?;
                }
                self.term(&line[from..to])?;
                if to < line.len() {
                    self.definition_mark(line[from], carrier::SAME_AS_NEXT)?;
                }
            }
            match definitions.as_slice() {
                [] => self.definition_mark(item, carrier::NO_DEFINITION)?,
                definitions => self.definitions(item, definitions)?,
            }
        }
        Ok(())
    }

    /// An admonition: the directive's line, with the title if there is one and
    /// the option that says its kind, and what it holds indented under them
    /// (README, "Admonitions").
    fn admonition(&mut self, node: usize) -> Result<(), Uncovered> {
        let kind = self.attr(node, "kind");
        let children = self.children[node].clone();
        let title = children
            .first()
            .copied()
            .filter(|&c| *self.kind(c) == Kind::AdmonitionTitle);
        self.start_line(node, 0, Next::Text)?;
        self.emit("..")?;
        self.directive_space(node, " ")?;
        let name = kind.filter(|_| title.is_none());
        self.directive_name(node, name.unwrap_or(admonition::GENERAL))?;
        self.directive_space(node, "")?;
        self.emit("::")?;
        let space = self.directive_space(node, if title.is_some() { " " } else { "" })?;
        let outer = self.continuation().len();
        let width = self.count(node, Choice::DirectiveIndent, Some(3), |rest| {
            rest.split_inclusive('\n')
                .skip(1)
                .map(line_of)
                .filter(|line| !is_blank_line(line))
                .map(|line| run(line, blank).len().saturating_sub(outer))
                .take_while(|&indent| indent > 0)
                .min()
                .unwrap_or(3)
        })?;
        self.frames.push(Frame::Indent(width));
        if let Some(title) = title {
            if space.is_empty() {
                // The title is on the next line.
                self.end_line(node)?;
                self.start_line(node, 0, Next::Text)?;
            }
            self.content_start = self.out.len();
            self.inlines(title)?;
            self.end_line(title)?;
            if let Some(kind) = kind {
                self.start_line(node, 0, Next::Text)?;
                self.emit(":")?;
                self.directive_name(node, "class")?;
                self.emit(":")?;
                self.directive_space(node, " ")?;
                self.emit(kind)?;
                self.end_line(node)?;
            }
        } else if space.is_empty() {
            self.end_line(node)?;
        } else {
            self.on_the_line = true;
        }
        if !self.on_the_line {
            self.blank_lines(node, Choice::DirectiveGap, Some(1))?;
        }
        self.blocks_of(&children[usize::from(title.is_some())..])?;
        self.frames.pop();
        Ok(())
    }

    fn directive_name(&mut self, node: usize, name: &str) -> Result<(), Uncovered> {
        let value = self.choose(
            node,
            Choice::DirectiveName,
            Value::Word(name.to_owned()),
            |rest| {
                let word = rest.get(..name.len())?;
                word.eq_ignore_ascii_case(name)
                    .then(|| Value::Word(word.to_owned()))
            },
        )?;
        let Value::Word(word) = value else {
            return Err(self.wrong_type());
        };
        self.emit(&word)
    }

    /// Blanks in a directive's lines, but not those that end the line.
    fn directive_space(&mut self, node: usize, usual: &str) -> Result<String, Uncovered> {
        let value = self.choose(
            node,
            Choice::DirectiveSpace,
            Value::Layout(usual.to_owned()),
            |rest| {
                let line = line_of(rest).trim_end_matches(is_trailing_blank);
                Some(Value::Layout(run(line, blank).to_owned()))
            },
        )?;
        let Value::Layout(space) = value else {
            return Err(self.wrong_type());
        };
        self.emit(&space)?;
        Ok(space)
    }

    /// The line of a term, the first of `parts`, and its classifiers.
    fn term(&mut self, parts: &[usize]) -> Result<(), Uncovered> {
        self.start_line(parts[0], 0, Next::Text)?;
        for (n, &part) in parts.iter().enumerate() {
            if n > 0 {
                for side in ["before", "after"] {
                    if side == "after" {
                        self.emit(":")?;
                    }
                    let value = self.choose(
                        part,
                        Choice::ClassifierSpace,
                        Value::Layout(" ".to_owned()),
                        |rest| Some(Value::Layout(run(rest, blank).to_owned())),
                    )?;
                    let Value::Layout(space) = value else {
                        return Err(self.wrong_type());
                    };
                    self.emit(&space)?;
                }
            }
            self.in_term = true;
            self.inlines(part)?;
            self.in_term = false;
        }
        // Blanks and a backslash that the term's text ends before.
        let at = self.place(parts[0], Choice::EscapedBreak);
        let escaped = self.choose_at(
            parts[0],
            Choice::EscapedBreak,
            at,
            Some(Value::Flag(false)),
            |rest| {
                let line = line_of(rest).trim_start_matches(blank);
                Some(Value::Flag(line == "\\"))
            },
        )?;
        if escaped == Value::Flag(true) {
            let space = self.choose(
                parts[0],
                Choice::TrailingSpace,
                Value::Layout(String::new()),
                |rest| Some(Value::Layout(run(rest, blank).to_owned())),
            )?;
            let Value::Layout(space) = space else {
                return Err(self.wrong_type());
            };
            self.emit(&space)?;
            self.emit("\\")?;
        }
        self.end_line(parts[0])
    }

    /// How far the body of an item is indented, as a choice of `node`: the
    /// least of its lines.
    fn definition_indent(&mut self, node: usize) -> Result<usize, Uncovered> {
        let outer = self.continuation().len();
        self.count(node, Choice::DefinitionIndent, Some(4), |rest| {
            rest.split_inclusive('\n')
                .map(line_of)
                .filter(|line| !is_blank_line(line))
                .map(|line| run(line, blank).len().saturating_sub(outer))
                .take_while(|&indent| indent > 0)
                .min()
                .unwrap_or(0)
        })
    }

    /// A body that is only the comment `mark`.
    fn definition_mark(&mut self, node: usize, mark: &str) -> Result<(), Uncovered> {
        let width = self.definition_indent(node)?;
        self.frames.push(Frame::Indent(width));
        self.start_line(node, 0, Next::Text)?;
        self.emit(mark)?;
        self.end_line(node)?;
        self.frames.pop();
        Ok(())
    }

    fn definitions(&mut self, item: usize, definitions: &[usize]) -> Result<(), Uncovered> {
        let width = self.definition_indent(item)?;
        self.frames.push(Frame::Indent(width));
        let between = self.number_set("blank-lines-between-blocks");
        for (n, &node) in definitions.iter().enumerate() {
            let empty = self.children[node].is_empty();
            if empty && definitions.len() == 1 {
                self.start_line(node, 0, Next::Text)?;
                self.emit("..")?;
                self.end_line(node)?;
            }
            if n > 0 || (empty && definitions.len() > 1) {
                if n > 0 {
                    self.lines_of(node, Choice::BlankLines, between, is_blank_line)?;
                }
                self.start_line(node, 0, Next::Text)?;
                self.emit(carrier::DEFINITION)?;
                self.end_line(node)?;
                if !empty {
                    self.blank_lines(node, Choice::BlankLines, between)?;
                }
            }
            self.blocks(node)?;
        }
        self.frames.pop();
        Ok(())
    }

    fn transition(&mut self, node: usize) -> Result<(), Uncovered> {
        self.start_line(node, 0, Next::Text)?;
        let predicted = match self.style.fixed("transition") {
            Some(Set::String(s)) => Some(Value::Rule(s.clone())),
            _ => None,
        };
        let at = self.place(node, Choice::Transition);
        let value = self.choose_at(node, Choice::Transition, at, predicted, |rest| {
            let line = line_of(rest).trim_end_matches(is_trailing_blank);
            (line.chars().count() >= 4 && punctuation_run(line).is_some())
                .then(|| Value::Rule(line.to_owned()))
        })?;
        let Value::Rule(rule) = value else {
            return Err(self.wrong_type());
        };
        self.emit(&rule)?;
        self.end_line(node)
    }

    /// A table. What its cells say is written first, each as a text of its own;
    /// then the lines of the table, on which those texts alternate with borders
    /// and blanks. No style names how a table is laid out and the writer has no
    /// rule for it, so all of that is kept (README, "The residual").
    fn table(&mut self, node: usize) -> Result<(), Uncovered> {
        if let Some(align) = self.attr(node, "align") {
            self.start_line(node, 0, Next::Text)?;
            self.emit(&carrier::align_comment(align))?;
            self.end_line(node)?;
            self.blank_lines(node, Choice::BlankLines, Some(1))?;
        }
        let rows = self.children[node].clone();
        let cells: Vec<usize> = rows
            .into_iter()
            .flat_map(|row| self.children[row].clone())
            .collect();
        let mut texts = Vec::new();
        for &cell in &cells {
            let text = self.cell(cell)?;
            let lines = text
                .split('\n')
                .map(|l| l.trim_end_matches('\r').to_owned());
            let lines: VecDeque<String> = lines.filter(|line| !line.is_empty()).collect();
            texts.push(lines);
        }
        // Reading: which cell each stretch of cell text belongs to, in order.
        let placed: Vec<(Range<usize>, usize)> = {
            let of = |(n, &cell): (usize, &usize)| {
                let spans = self.spans.get(cell).cloned().unwrap_or_default();
                spans.into_iter().map(move |span| (span, n + 1))
            };
            let mut all: Vec<_> = cells.iter().enumerate().flat_map(of).collect();
            all.retain(|(span, _)| !span.is_empty());
            all.sort_by_key(|(span, _)| span.start);
            all
        };
        let mut placed = placed.into_iter().peekable();
        let end = self.spans.get(node).and_then(|s| s.last()).map(|s| s.end);
        let mut fresh = true;
        for at in 0.. {
            if fresh
                && match end {
                    Some(end) => self.out.len() >= end,
                    None => !self.entries[node].contains_key(&(Choice::TableBorder, at)),
                }
            {
                break;
            }
            // What stands before the next cell's text on the line, or up to
            // the line's end. At a line's start the container's prefix is not
            // part of it.
            let line = line_of(self.rest());
            let from = self.out.len();
            let next = placed
                .peek()
                .filter(|(span, _)| span.start <= from + line.len())
                .cloned();
            let seen = &line[..next
                .as_ref()
                .map_or(line.len(), |(span, _)| span.start - from)];
            let border = if self.source.is_none() {
                match self.entries[node].get(&(Choice::TableBorder, at)) {
                    Some(Value::Border(border)) => border.clone(),
                    _ => return Err(self.fail("no table border is kept")),
                }
            } else if !fresh {
                seen.to_owned()
            } else if at == 0 {
                self.ahead(self.rest()).to_owned()
            } else {
                let outer = self.continuation().len().min(run(seen, blank).len());
                seen[outer..].to_owned()
            };
            if !border.chars().all(|c| " |+-=".contains(c)) {
                return Err(self.fail("a table whose cells aren't where they were read"));
            }
            let bare = match self.source {
                Some(_) => next.is_none(),
                None => self.entries[node].get(&(Choice::TableCell, at)) == Some(&Value::Count(0)),
            };
            if fresh && border.is_empty() && !bare {
                self.start_line(node, 0, Next::Text)?;
            } else if fresh {
                self.start_line(node, 0, Next::Starts(&border))?;
            }
            self.choose_at(node, Choice::TableBorder, at, None, |_| {
                Some(Value::Border(border.clone()))
            })?;
            self.emit(&border)?;
            // Then a line of one of the cells, counted from 1, or the line's
            // end.
            let owner = next.map_or(0, |(_, owner)| owner);
            let owner = self.choose_at(node, Choice::TableCell, at, None, |_| {
                Some(Value::Count(owner))
            })?;
            let Value::Count(owner) = owner else {
                return Err(self.wrong_type());
            };
            fresh = owner == 0;
            if fresh {
                self.line_ending(node)?;
                continue;
            }
            placed.next();
            let text = texts.get_mut(owner - 1).and_then(|lines| lines.pop_front());
            let Some(text) = text else {
                return Err(self.fail("a table cell with fewer lines than its place"));
            };
            self.emit(&text)?;
        }
        if texts.iter().any(|lines| !lines.is_empty()) {
            return Err(self.fail("a table cell with more lines than its place"));
        }
        Ok(())
    }

    /// The text of the table cell `node`, its lines without what the table
    /// puts around them.
    fn cell(&mut self, node: usize) -> Result<String, Uncovered> {
        let line = self.line();
        let read = self.cells.get(&node).copied();
        // The spaces that are line breaks in the cell.
        for (offset, inner) in self.under(node).into_iter().enumerate() {
            if !matches!(self.kind(inner), Kind::Text | Kind::InlineCode) {
                continue;
            }
            let value = self.attr(inner, "value").unwrap_or_default();
            let mut broken = value.to_owned();
            let written = read.map(|cell| cell.values[offset].as_str());
            for (at, _) in value.match_indices(' ') {
                let is_break = written.is_some_and(|w| w.as_bytes().get(at) == Some(&b'\n'));
                let kept = self.choose_at(
                    inner,
                    Choice::CellBreak,
                    at,
                    Some(Value::Flag(false)),
                    |_| Some(Value::Flag(is_break)),
                )?;
                if kept == Value::Flag(true) {
                    broken.replace_range(at..at + 1, "\n");
                }
            }
            if broken != value {
                self.broken.insert(inner, broken);
            }
        }
        let source = std::mem::replace(&mut self.source, read.map(|cell| cell.text.as_str()));
        let out = std::mem::take(&mut self.out);
        let frames = std::mem::take(&mut self.frames);
        let noted = self.noted.len();
        self.content_start = 0;
        let result = self.cell_text(node);
        let text = std::mem::replace(&mut self.out, out);
        self.frames = frames;
        self.source = source;
        for entry in &mut self.noted[noted..] {
            entry.0 = line;
        }
        result.map_err(|why| Uncovered { line, ..why })?;
        Ok(text)
    }

    fn cell_text(&mut self, node: usize) -> Result<(), Uncovered> {
        self.inlines(node)?;
        // A backslash that says nothing: an empty cell's in a simple table.
        let empty = self.children[node].is_empty();
        let slash = self.choose_at(
            node,
            Choice::EscapedBreak,
            GAP * 2,
            Some(Value::Flag(false)),
            |rest| Some(Value::Flag(empty && rest == "\\")),
        )?;
        if slash == Value::Flag(true) {
            self.emit("\\")?;
        }
        if self.source.is_some() && !self.rest().is_empty() {
            return Err(self.fail("a table cell with more than its text"));
        }
        Ok(())
    }

    /// The nodes under `node`, in order.
    fn under(&self, node: usize) -> Vec<usize> {
        let depth = self.meaning[node].0;
        (node + 1..self.meaning.len())
            .take_while(|&n| self.meaning[n].0 > depth)
            .collect()
    }

    /// The value of a text or a code, with the line breaks of the table cell it
    /// is in.
    fn value(&self, node: usize) -> String {
        let value = || self.attr(node, "value").unwrap_or_default().to_owned();
        self.broken.get(&node).cloned().unwrap_or_else(value)
    }

    fn opaque_block(&mut self, node: usize) -> Result<(), Uncovered> {
        let Some(raw) = self.attr(node, "raw") else {
            return Err(self.fail("opaque text with no meaning of its own"));
        };
        for line in raw.split('\n') {
            self.start_line(node, 0, Next::Starts(line))?;
            self.emit(line)?;
            // The line's ending is layout here, not part of the meaning: its
            // trailing spaces are.
            self.line_ending(node)?;
        }
        Ok(())
    }

    /// A displayed equation: a `.. math::` line, then the source indented
    /// under it.
    fn math_directive(&mut self, node: usize) -> Result<(), Uncovered> {
        let source = self.attr(node, "source").unwrap_or_default();
        self.start_line(node, 0, Next::Text)?;
        self.emit(".. math::")?;
        self.end_line(node)?;
        self.blank_lines(node, Choice::BlankLines, Some(1))?;
        let outer = self.continuation().len();
        let wanted = source.split('\n').count();
        let indent = self.count(node, Choice::CodeIndent, Some(3), |rest| {
            rest.split_inclusive('\n')
                .take(wanted)
                .map(|line| run(line_of(line), blank).len())
                .min()
                .unwrap_or(0)
                .saturating_sub(outer)
        })?;
        for line in source.split('\n') {
            self.start_line(node, indent, Next::Starts(line))?;
            self.emit(line)?;
            self.end_line(node)?;
        }
        Ok(())
    }

    fn code_block(&mut self, node: usize) -> Result<(), Uncovered> {
        let value = self.attr(node, "value").unwrap_or_default();
        if self.attr(node, "language").is_some() {
            return Err(self.fail("a code block with a language"));
        }
        let lines: Vec<&str> = value.split_terminator('\n').collect();
        if lines.is_empty() {
            return Err(self.fail("an empty code block"));
        }
        // How the block was introduced, if the paragraph before it said.
        let how = match self.markers.remove(&node) {
            Some(how) => how,
            None => {
                let at = self.place(node, Choice::LiteralMarker);
                // Its line's prefix is still to be written.
                let line = self.ahead(self.rest());
                let value = self.choose_at(
                    node,
                    Choice::LiteralMarker,
                    at,
                    Some(Value::Name("expanded")),
                    |_| {
                        (line.trim_end_matches(is_trailing_blank) == "::")
                            .then_some(Value::Name("expanded"))
                    },
                )?;
                let Value::Name(how) = value else {
                    return Err(self.wrong_type());
                };
                how
            }
        };
        if how == "expanded" {
            self.start_line(node, 0, Next::Text)?;
            self.emit("::")?;
            self.end_line(node)?;
            let gap = self.number_set("blank-lines-between-blocks");
            self.blank_lines(node, Choice::BlankLines, gap)?;
        }
        let outer = self.continuation().len();
        let wanted = lines.len();
        let indent = self.count(node, Choice::CodeIndent, Some(4), |rest| {
            // The block's own indentation is the least of its lines'.
            rest.split_inclusive('\n')
                .take(wanted)
                .map(line_of)
                .filter(|line| !is_blank_line(line))
                .map(|line| run(line, blank).len())
                .min()
                .unwrap_or(0)
                .saturating_sub(outer)
        })?;
        for line in lines {
            if line.is_empty() {
                self.start_line(node, 0, Next::Starts(""))?;
                self.line_ending(node)?;
            } else {
                self.start_line(node, indent, Next::Starts(line))?;
                self.emit(line)?;
                self.end_line(node)?;
            }
        }
        Ok(())
    }

    /// A section title and its adornment. rST gives a document its own
    /// order of adornments: the first title at a level fixes what the level
    /// looks like, and a later title at that level must look the same. So the
    /// first title at a level keeps its adornment as a choice of the
    /// document (against the style's), and every later one is predicted to
    /// match it.
    fn title(&mut self, node: usize, level: usize) -> Result<(), Uncovered> {
        let known = self.table.get(&level).copied();
        let (owner, spec) = match known {
            Some(spec) => (node, Some(spec)),
            None => (0, self.adornment(level)),
        };
        let text = self.written(node)?;
        if text.contains('\n') {
            return Err(self.fail("a title over more than one line"));
        }
        let width = text.width();
        let at = if known.is_some() {
            self.place(node, Choice::Overline)
        } else {
            level
        };
        let over = self.choose_at(
            owner,
            Choice::Overline,
            at,
            spec.map(|(_, over)| Value::Flag(over)),
            |rest| {
                let line = line_of(rest)
                    .trim_start_matches(blank)
                    .trim_end_matches(is_trailing_blank);
                Some(Value::Flag(punctuation_run(line).is_some()))
            },
        )?;
        let Value::Flag(over) = over else {
            return Err(self.wrong_type());
        };
        // The character is read where it first stands.
        let mut mark = None;
        if over {
            self.start_line(node, 0, Next::Text)?;
            let m = self.section_mark(node, owner, level, spec)?;
            let length = self.count(node, Choice::OverlineLength, Some(width), |rest| {
                run(line_of(rest), |c| c == m).len()
            })?;
            self.emit(&m.to_string().repeat(length))?;
            self.end_line(node)?;
            mark = Some(m);
        }
        self.start_line(node, 0, Next::Text)?;
        let from = self.out.len();
        self.inlines(node)?;
        // The underline is as long as the title is, as written.
        let written = self.out[from..].width();
        self.end_line(node)?;
        self.start_line(node, 0, Next::Text)?;
        let m = match mark {
            Some(m) => m,
            None => self.section_mark(node, owner, level, spec)?,
        };
        self.table.entry(level).or_insert((m, over));
        let length = self.count(node, Choice::UnderlineLength, Some(written), |rest| {
            run(line_of(rest), |c| c == m).len()
        })?;
        self.emit(&m.to_string().repeat(length))?;
        self.end_line(node)
    }

    /// The adornment character of the title `node`, as a choice of `owner`.
    fn section_mark(
        &mut self,
        node: usize,
        owner: usize,
        level: usize,
        spec: Option<(char, bool)>,
    ) -> Result<char, Uncovered> {
        let at = if owner == node {
            self.place(node, Choice::SectionMark)
        } else {
            level
        };
        let value = self.choose_at(
            owner,
            Choice::SectionMark,
            at,
            spec.map(|(mark, _)| Value::Mark(mark)),
            |rest| {
                let line = line_of(rest).trim_end_matches(is_trailing_blank);
                punctuation_run(line).map(Value::Mark)
            },
        )?;
        match value {
            Value::Mark(mark) => Ok(mark),
            _ => Err(self.wrong_type()),
        }
    }

    /// The text of a title, as it is written with nothing kept: what its
    /// adornment's length is predicted from.
    fn written(&self, title: usize) -> Result<String, Uncovered> {
        let mut walk = Walk::new(
            self.meaning,
            self.style,
            None,
            vec![BTreeMap::new(); self.meaning.len()],
        );
        walk.inlines(title).map_err(|why| self.fail(why.reason))?;
        Ok(walk.out)
    }

    fn list(
        &mut self,
        node: usize,
        previous: Option<(&Kind, &'static str)>,
    ) -> Result<&'static str, Uncovered> {
        let ordered = *self.kind(node) == Kind::OrderedList;
        if self.attr(node, "task").is_some() {
            return Err(self.fail("a task list"));
        }
        let (choice, names, key): (_, &[&'static str], _) = if ordered {
            (Choice::OrderedDelimiter, DELIMITERS, None)
        } else {
            (Choice::Bullet, BULLETS, Some("adjacent-bullet"))
        };
        // A list right after a list of its kind that used the style's mark
        // would join it, so the style gives it the other one.
        let usual = self.set(names, choice.name());
        let follows =
            previous.is_some_and(|(kind, mark)| kind == self.kind(node) && usual == Some(mark));
        let predicted = match key {
            Some(key) if follows => self.set(names, key),
            _ => usual,
        };
        let items = self.children[node].clone();
        let at = self.place(node, choice);
        let line = self.ahead(self.rest());
        let value = self.choose_at(node, choice, at, predicted.map(Value::Name), |_| {
            if ordered {
                if line.starts_with('(') {
                    return Some(Value::Name("()"));
                }
                let after =
                    line.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '#');
                return if after.starts_with(')') {
                    Some(Value::Name(")"))
                } else {
                    after.starts_with('.').then_some(Value::Name("."))
                };
            }
            names
                .iter()
                .copied()
                .find(|n| line.starts_with(n))
                .map(Value::Name)
        })?;
        let Value::Name(mark) = value else {
            return Err(self.wrong_type());
        };
        let start: u64 = match self.attr(node, "start") {
            Some(start) => start
                .parse()
                .map_err(|_| self.fail("a list start too large"))?,
            None => 1,
        };
        let enumtype = match self.attr(node, "enumtype") {
            Some("loweralpha") => Some("loweralpha"),
            Some("upperalpha") => Some("upperalpha"),
            Some("lowerroman") => Some("lowerroman"),
            Some("upperroman") => Some("upperroman"),
            _ => None,
        };
        let list = List {
            ordered,
            mark,
            enumtype,
            start,
        };
        for (index, item) in items.into_iter().enumerate() {
            // A list in a tight list has no blank line between its items.
            if index > 0 {
                self.blank_lines(item, Choice::ListGap, Some(0))?;
            }
            self.item(item, list, index as u64)?;
        }
        Ok(mark)
    }

    fn item(&mut self, node: usize, list: List, index: u64) -> Result<(), Uncovered> {
        if self.attr(node, "task").is_some() {
            return Err(self.fail("a task item"));
        }
        let marker = if list.ordered {
            let line = self.ahead(self.rest());
            let predicted = enumerator_text(list.enumtype, list.start + index).map(Value::Number);
            let at = self.place(node, Choice::ItemNumber);
            let value = self.choose_at(node, Choice::ItemNumber, at, predicted, |_| {
                let line = line.strip_prefix('(').unwrap_or(line);
                let number = run(line, |c| c.is_ascii_alphanumeric() || c == '#');
                (!number.is_empty()).then(|| Value::Number(number.to_owned()))
            })?;
            let Value::Number(number) = value else {
                return Err(self.wrong_type());
            };
            match list.mark {
                "()" => format!("({number})"),
                mark => format!("{number}{mark}"),
            }
        } else {
            list.mark.to_owned()
        };
        self.frames.push(Frame::Item {
            open: false,
            marker,
            width: 0,
        });
        if self.children[node].is_empty() {
            self.start_line(node, 0, Next::Text)?;
            self.end_line(node)?;
        } else {
            self.blocks(node)?;
        }
        self.frames.pop();
        Ok(())
    }

    /// The inline content of `parent`. An escape between two inline nodes
    /// belongs to no text, so it is a place of `parent`, after the nodes
    /// before it.
    fn inlines(&mut self, parent: usize) -> Result<(), Uncovered> {
        let children = self.children[parent].clone();
        for (index, node) in children.iter().enumerate() {
            let inside = matches!(self.kind(parent), Kind::Emphasis | Kind::Strong);
            // Inside markup, a start-string is followed by what isn't space.
            let separated = (index > 0 && self.needs_separator(children[index - 1], *node))
                || (inside && index == 0 && self.ends(*node).0.is_some_and(char::is_whitespace));
            // Spaces at the start of a line are indentation.
            let indented = self.ends(*node).0.is_some_and(char::is_whitespace)
                && self.out[self.content_start.min(self.out.len())..].is_empty();
            self.escapes(parent, GAP + index, usize::from(separated || indented))?;
            self.inline(*node)?;
        }
        // And an end-string is preceded by what isn't.
        let inside = matches!(self.kind(parent), Kind::Emphasis | Kind::Strong);
        let spaced = inside
            && children
                .last()
                .is_some_and(|&last| self.ends(last).1.is_some_and(char::is_whitespace));
        self.escapes(parent, GAP + children.len(), usize::from(spaced))
    }

    /// Whether inline markup needs a separator (an escaped space, which the
    /// meaning doesn't hold) between the inline nodes `before` and `after`:
    /// a start-string needs whitespace or an opening punctuation mark
    /// before it, and an end-string whitespace or a closing one after it.
    fn needs_separator(&self, before: usize, after: usize) -> bool {
        let (_, last) = self.ends(before);
        let (first, _) = self.ends(after);
        let (Some(last), Some(first)) = (last, first) else {
            return false;
        };
        let closes =
            self.is_markup(before, false) && !(first.is_whitespace() || CLOSERS.contains(first));
        let opens = (self.is_markup(after, true)
            && !(last.is_whitespace() || OPENERS.contains(last)))
            || (self.starts_a_word(after) && !(last.is_whitespace() || "'\"<([{".contains(last)));
        // Two texts side by side were two because something was between them.
        let split = *self.kind(before) == Kind::Text && *self.kind(after) == Kind::Text;
        let joins = matches!(self.kind(before), Kind::Link)
            && self.verbatim(before).is_none()
            && !self.is_markup(before, false)
            && !first.is_whitespace();
        closes || opens || joins || split
    }

    /// Whether `node` is written as an address, or a simple reference, which
    /// is a word of its own.
    fn starts_a_word(&self, node: usize) -> bool {
        self.link_is_address(node)
            || self
                .verbatim(node)
                .is_some_and(|raw| raw.ends_with('_') && raw.starts_with(char::is_alphanumeric))
    }

    /// The text of `node`, if that is kept as it is written: opaque text, and a
    /// link by name.
    fn verbatim(&self, node: usize) -> Option<&'a str> {
        matches!(self.kind(node), Kind::Opaque { .. } | Kind::Link)
            .then(|| self.attr(node, "raw"))
            .flatten()
    }

    /// Whether `node` is written with a start-string and an end-string.
    fn is_markup(&self, node: usize, start: bool) -> bool {
        match self.kind(node) {
            Kind::Emphasis | Kind::Strong | Kind::InlineCode | Kind::Math => true,
            Kind::Link if self.verbatim(node).is_none() => {
                self.attr(node, "target").is_some() && !self.link_is_address(node)
            }
            // A role, a substitution, or a reference of some kind, as written.
            _ => self.verbatim(node).is_some_and(|raw| {
                if start {
                    // A simple reference has no start-string, but begins a
                    // word all the same.
                    raw.starts_with([':', '`', '|', '[']) || raw.ends_with('_')
                } else {
                    raw.ends_with(['_', '`', '|'])
                }
            }),
        }
    }

    /// Whether `node`, a link, is written as its address alone.
    fn link_is_address(&self, node: usize) -> bool {
        let target = self.attr(node, "target").unwrap_or_default();
        match self.children[node].as_slice() {
            [only] => self.attr(*only, "value").is_some_and(|text| {
                (target == text && has_scheme(text))
                    || (text.contains('@') && target.strip_prefix("mailto:") == Some(text))
            }),
            _ => false,
        }
    }

    /// The first and last characters `node` is written with, as far as they
    /// matter to its neighbours.
    fn ends(&self, node: usize) -> (Option<char>, Option<char>) {
        match self.kind(node) {
            Kind::Text => {
                let value = self.attr(node, "value").unwrap_or_default();
                (value.chars().next(), value.chars().next_back())
            }
            Kind::Emphasis | Kind::Strong => (Some('*'), Some('*')),
            Kind::InlineCode => (Some('`'), Some('`')),
            Kind::Math => (Some(':'), Some('`')),
            Kind::Link if self.link_is_address(node) => {
                let text = self.children[node]
                    .first()
                    .and_then(|&c| self.attr(c, "value"))
                    .unwrap_or_default();
                (text.chars().next(), text.chars().next_back())
            }
            Kind::Link if self.verbatim(node).is_none() => (Some('`'), Some('_')),
            Kind::Link | Kind::Opaque { .. } => {
                let raw = self.attr(node, "raw").unwrap_or_default();
                (raw.chars().next(), raw.chars().next_back())
            }
            _ => (None, None),
        }
    }

    fn inline(&mut self, node: usize) -> Result<(), Uncovered> {
        match self.kind(node) {
            Kind::Text => self.text(node, &self.value(node)),
            Kind::Emphasis => {
                self.emit("*")?;
                self.inlines(node)?;
                self.emit("*")
            }
            Kind::Strong => {
                self.emit("**")?;
                self.inlines(node)?;
                self.emit("**")
            }
            Kind::InlineCode => {
                let value = self.value(node);
                self.emit("``")?;
                for (index, line) in value.split('\n').enumerate() {
                    if index > 0 {
                        self.end_line(node)?;
                        self.start_line(node, 0, Next::Text)?;
                    }
                    self.emit(line)?;
                }
                self.emit("``")
            }
            Kind::Link if self.verbatim(node).is_none() => self.link(node),
            Kind::Link | Kind::Opaque { .. } => {
                let Some(raw) = self.attr(node, "raw") else {
                    return Err(self.fail("opaque text with no meaning of its own"));
                };
                for (index, line) in raw.split('\n').enumerate() {
                    if index > 0 {
                        self.line_ending(node)?;
                        self.start_line(node, 0, Next::Text)?;
                    }
                    self.emit(line)?;
                }
                Ok(())
            }
            Kind::HardBreak => Err(self.fail("a hard break")),
            Kind::Math if self.attr(node, "display").is_some() => Err(self.fail("display math")),
            Kind::Math => {
                let source = self.attr(node, "source").unwrap_or_default();
                self.emit(":math:`")?;
                for (index, line) in source.split('\n').enumerate() {
                    if index > 0 {
                        self.line_ending(node)?;
                        self.start_line(node, 0, Next::Starts(line))?;
                    }
                    self.emit(line)?;
                }
                self.emit("`")
            }
            other => Err(self.fail(format!("{other:?} in a line"))),
        }
    }

    /// Text, as written or with characters escaped, and with its line
    /// breaks. The escapes at its two ends are the places of the nodes
    /// around it.
    fn text(&mut self, node: usize, value: &str) -> Result<(), Uncovered> {
        let mut at = 0;
        while let Some(c) = value[at..].chars().next() {
            if at > 0 {
                let indented = c.is_whitespace() && c != '\n' && value[..at].ends_with('\n');
                self.escapes(node, at, usize::from(indented))?;
            }
            if c == '\n' {
                self.end_line(node)?;
                self.start_line(node, 0, Next::Text)?;
                at += 1;
                continue;
            }
            at += self.character(node, at, &value[at..])?;
        }
        Ok(())
    }

    /// What the meaning drops at place `at` of `node`: backslash-space
    /// pairs, and a backslash before a line ending.
    fn escapes(&mut self, node: usize, at: usize, separator: usize) -> Result<(), Uncovered> {
        let pairs = self.choose_at(
            node,
            Choice::EscapedSpace,
            at,
            Some(Value::Count(separator)),
            |rest| {
                let mut left = rest;
                let mut pairs = 0;
                while let Some(after) = left.strip_prefix("\\ ") {
                    left = after;
                    pairs += 1;
                }
                Some(Value::Count(pairs))
            },
        )?;
        let Value::Count(pairs) = pairs else {
            return Err(self.wrong_type());
        };
        for _ in 0..pairs {
            self.emit("\\ ")?;
        }
        let broken = self.choose_at(
            node,
            Choice::EscapedBreak,
            at,
            Some(Value::Flag(false)),
            |rest| {
                Some(Value::Flag(
                    rest.starts_with("\\\n") || rest.starts_with("\\\r\n"),
                ))
            },
        )?;
        if broken == Value::Flag(true) {
            self.emit("\\")?;
            // A term is one line, so a backslash there ends it.
            if !self.in_term {
                self.line_ending(node)?;
                self.start_line(node, 0, Next::Text)?;
            }
        }
        Ok(())
    }

    /// Write `c`, found at byte `at` of its value, and say how many bytes of
    /// the value were written. It is predicted to be written as itself,
    /// except a backslash.
    fn character(&mut self, node: usize, at: usize, left: &str) -> Result<usize, Uncovered> {
        let Some(c) = left.chars().next() else {
            return Ok(0);
        };
        // Predicted: written as itself, unless that would mean something else
        // (README, "The residual", "The writer as a release").
        let before = Before {
            since: &self.out[self.content_start.min(self.out.len())..],
            joins: at == 0,
            more: self.more_follows(node),
        };
        // A colon between spaces would start a classifier.
        let splits =
            self.in_term && c == ':' && before.since.ends_with(' ') && left[1..].starts_with(' ');
        let escape = splits || needs_escape(&before, c, left);
        self.spell(node, at, c, escape)
    }

    /// Write `c`, found at byte `at` of its value, with a backslash before
    /// it, or as itself where `escape` is the prediction.
    fn spell(&mut self, node: usize, at: usize, c: char, escape: bool) -> Result<usize, Uncovered> {
        let predicted = Value::Flag(escape);
        let value = self.choose_at(node, Choice::Escape, at, Some(predicted), |rest| {
            let escaped = rest.strip_prefix('\\').is_some_and(|r| r.starts_with(c));
            if escaped {
                Some(Value::Flag(true))
            } else {
                (c != '\\' && rest.starts_with(c)).then_some(Value::Flag(false))
            }
        })?;
        let Value::Flag(escaped) = value else {
            return Err(self.wrong_type());
        };
        if escaped {
            self.emit("\\")?;
        }
        self.emit(c.encode_utf8(&mut [0; 4]))?;
        Ok(c.len_utf8())
    }

    /// A link: its address alone, or `` `text <address>`_ ``.
    fn link(&mut self, node: usize) -> Result<(), Uncovered> {
        let target = self.attr(node, "target").unwrap_or_default();
        let own = match self.children[node].as_slice() {
            [only] => self.attr(*only, "value").filter(|&text| {
                (target == text && has_scheme(text))
                    || (text.contains('@') && target.strip_prefix("mailto:") == Some(text))
            }),
            _ => None,
        };
        let predicted = if own.is_some() { "address" } else { "phrase" };
        let at = self.place(node, Choice::LinkForm);
        let form = self.choose_at(
            node,
            Choice::LinkForm,
            at,
            Some(Value::Name(predicted)),
            |rest| {
                if !rest.starts_with('`') {
                    return Some(Value::Name("address"));
                }
                // The end-string may be on a later line than the start.
                let anonymous = rest
                    .find(">`_")
                    .is_some_and(|at| rest[at + 3..].starts_with('_'));
                // `` `<address>`_ ``: the address is the text too.
                if rest.starts_with("`<") {
                    return Some(Value::Name(if anonymous {
                        "bare-anonymous"
                    } else {
                        "bare"
                    }));
                }
                Some(Value::Name(if anonymous { "anonymous" } else { "phrase" }))
            },
        )?;
        let Value::Name(form) = form else {
            return Err(self.wrong_type());
        };
        match form {
            "address" => {
                let Some(text) = own else {
                    return Err(self.fail("an address link that isn't its own address"));
                };
                self.link_text(node, text)
            }
            "bare" | "bare-anonymous" => {
                let single = match self.children[node].as_slice() {
                    [only] => self.attr(*only, "value") == Some(target),
                    _ => false,
                };
                if !single {
                    return Err(self.fail("a bare phrase link whose text isn't its address"));
                }
                self.emit("`<")?;
                self.link_target(node, target)?;
                self.emit(if form == "bare" { ">`_" } else { ">`__" })
            }
            _ => {
                self.emit("`")?;
                self.inlines(node)?;
                let at = self.place(node, Choice::LinkSpace);
                let gap = self.choose_at(
                    node,
                    Choice::LinkSpace,
                    at,
                    Some(Value::Name("space")),
                    |rest| {
                        let spaces = run(rest, |c| c == ' ').len();
                        match spaces {
                            1 if rest.starts_with(" <") => Some(Value::Name("space")),
                            2.. if rest[spaces..].starts_with('<') => Some(Value::Count(spaces)),
                            _ => is_blank_line(line_of(rest)).then_some(Value::Name("break")),
                        }
                    },
                )?;
                match gap {
                    Value::Name("break") => {
                        self.end_line(node)?;
                        self.start_line(node, 0, Next::Text)?;
                    }
                    Value::Count(spaces) => self.emit(&" ".repeat(spaces))?,
                    _ => self.emit(" ")?,
                }
                self.emit("<")?;
                self.link_target(node, target)?;
                self.emit(if form == "anonymous" { ">`__" } else { ">`_" })
            }
        }
    }

    /// An address written as it stands, which rST reads from the text as it
    /// is, escapes and all.
    fn link_text(&mut self, node: usize, text: &str) -> Result<(), Uncovered> {
        self.emit(text)?;
        let _ = node;
        Ok(())
    }

    fn link_target(&mut self, node: usize, target: &str) -> Result<(), Uncovered> {
        // The places follow the link's own text's: it has none of its own.
        let mut at = 0;
        while at < target.len() {
            let Some(c) = target[at..].chars().next() else {
                break;
            };
            if !c.is_whitespace() {
                self.address_space(node, at)?;
            }
            at += self.spell(node, at, c, c == '\\')?;
        }
        self.address_space(node, at)
    }

    fn address_space(&mut self, node: usize, at: usize) -> Result<(), Uncovered> {
        let value = self.choose_at(
            node,
            Choice::AddressSpace,
            at,
            Some(Value::Layout(String::new())),
            |rest| Some(Value::Layout(run(rest, blank).to_owned())),
        )?;
        let Value::Layout(space) = value else {
            return Err(self.wrong_type());
        };
        self.emit(&space)
    }
}

/// Whether `address` begins with a URI scheme.
fn has_scheme(address: &str) -> bool {
    address.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    })
}
