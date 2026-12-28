//! The residual of a Markdown document under a style: the choices the style
//! and Ω's writing rules don't predict (README, "The residual";
//! `tasks/closed/261217-residual-commonmark.md`). Proposed, in memory only.
//!
//! One walk over a document's meaning ([`Tree::semantic`]) runs in two modes.
//! [`residual`] runs it beside the source: at each choice it reads what the
//! source does and keeps it if it isn't what would be predicted. [`write`]
//! runs it with no source: each choice takes the kept value, or else the
//! prediction. Both make the same decisions in the same order, so whatever
//! [`residual`] accepts, [`write`] gives back byte for byte.
//!
//! Every kept value has a restricted type ([`Value`]), so none can hold a
//! stretch of the document. A document with a construct the walk doesn't
//! write is refused as a whole ([`Uncovered`]): no part of one is carried as
//! text outside the meaning.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use omega_core::{Embed, Kind, Tree};
pub use omega_style::residual::{Uncovered, Value};
use omega_style::{Config, Format, Value as Set};

use crate::{Flavor, Panache, decode};

/// One node of a document's meaning, as [`Tree::semantic`] gives it: its
/// depth, kind and attributes, in preorder.
pub type Meaning = [(usize, Kind, BTreeMap<String, String>)];

/// What a residual entry is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Choice {
    /// Whether the text starts with a byte order mark.
    ByteOrderMark,
    /// How many blank lines come before a block, or end the document.
    BlankLines,
    /// The same between a list's items, and before a list inside an item,
    /// where no style key applies: a tight list has none.
    ListGap,
    /// The columns before the first line of an indented code block.
    CodeIndent,
    /// What a blank line holds.
    BlankLine,
    /// What comes before a line's own text: indentation and quote markers.
    LinePrefix,
    /// Spaces and tabs at the end of a line.
    TrailingSpace,
    LineEnding,
    QuoteSpace,
    Bullet,
    OrderedDelimiter,
    ItemNumber,
    MarkerSpaces,
    /// The blanks after a list marker when a tab is among them.
    MarkerTab,
    /// Blanks between a quote mark and what follows it, beyond the one space.
    QuoteIndent,
    /// Lines of nothing but quote marks before a quote's first block.
    QuoteLead,
    /// The same after its last.
    QuoteTail,
    /// What one of those lines holds.
    QuoteLine,
    TaskBox,
    /// Whether a list marker stands alone on its line.
    MarkerAlone,
    HeadingForm,
    HeadingSpaces,
    ClosingHashes,
    SetextUnderline,
    CodeBlockForm,
    FenceLength,
    FenceSpace,
    ClosingFence,
    ThematicBreak,
    /// A character of text written as an escape or a character reference.
    Spelled,
    HardBreak,
    Emphasis,
    Strong,
    CodeTicks,
    CodePadding,
    /// A space in a code span that the source writes as a line break.
    CodeBreak,
    LinkForm,
    AngleDestination,
    TitleQuote,
    /// The blanks between a link's address and its title.
    TitleSpace,
    /// Blanks before a hard break's backslash that the meaning drops.
    BreakSpace,
}

impl Choice {
    /// The name a report gives it: a style config's key where there is one.
    pub fn name(self) -> &'static str {
        match self {
            Self::ByteOrderMark => "byte-order-mark",
            Self::BlankLines => "blank-lines-between-blocks",
            Self::ListGap => "blank-lines-in-lists",
            Self::CodeIndent => "code-indent",
            Self::BlankLine => "blank-line-content",
            Self::LinePrefix => "line-prefix",
            Self::TrailingSpace => "trailing-space",
            Self::LineEnding => "line-ending",
            Self::QuoteSpace => "quote-space",
            Self::Bullet => "bullet",
            Self::OrderedDelimiter => "ordered-delimiter",
            Self::ItemNumber => "item-number",
            Self::MarkerSpaces => "spaces-after-list-marker",
            Self::MarkerTab => "tab-after-list-marker",
            Self::QuoteIndent => "indent-after-quote-mark",
            Self::QuoteLead => "blank-lines-opening-quote",
            Self::QuoteTail => "blank-lines-closing-quote",
            Self::QuoteLine => "quote-mark-line-content",
            Self::TaskBox => "task-box",
            Self::MarkerAlone => "marker-alone",
            Self::HeadingForm => "heading-form",
            Self::HeadingSpaces => "heading-spaces",
            Self::ClosingHashes => "atx-closing-hashes",
            Self::SetextUnderline => "setext-underline",
            Self::CodeBlockForm => "code-block-form",
            Self::FenceLength => "fence-length",
            Self::FenceSpace => "fence-space",
            Self::ClosingFence => "closing-fence",
            Self::ThematicBreak => "thematic-break",
            Self::Spelled => "escape",
            Self::HardBreak => "hard-break",
            Self::Emphasis => "emphasis-marker",
            Self::Strong => "strong-marker",
            Self::CodeTicks => "code-span-ticks",
            Self::CodePadding => "code-span-padding",
            Self::CodeBreak => "code-span-line-break",
            Self::LinkForm => "link-form",
            Self::AngleDestination => "link-angle-brackets",
            Self::TitleQuote => "link-title-quote",
            Self::TitleSpace => "link-title-space",
            Self::BreakSpace => "space-before-hard-break",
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
pub const RULES: &str = "commonmark-2";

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
/// predict. A table under an `omega:table` comment is the comment and the
/// paragraph that CommonMark takes them for (README, "Tables").
///
/// # Errors
///
/// Returns [`Uncovered`] if the style isn't a CommonMark one, or the document
/// has something the walk doesn't write.
pub fn residual(source: &str, style: &Config) -> Result<Reading, Uncovered> {
    check_style(style)?;
    let tree: Tree = Panache::new(Flavor::CommonMark)
        .without_marked_blocks()
        .with_written_names()
        .embed(source);
    let meaning = tree.semantic(source);
    let mut walk = Walk::new(&meaning, style, Some(source), Vec::new());
    walk.entries.resize(meaning.len(), BTreeMap::new());
    walk.free.resize(meaning.len(), BTreeMap::new());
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
    if style.format() == Format::Markdown && style.flavor() == "commonmark" {
        Ok(())
    } else {
        Err(Uncovered {
            line: 1,
            reason: "only CommonMark styles have a residual so far".to_owned(),
        })
    }
}

/// A container whose lines carry something in front of them.
#[derive(Debug, Clone)]
enum Frame {
    /// A block quote; `open` once its first line has its `>`.
    Quote { node: usize, open: bool },
    /// A list item; `width` is how far its content is indented.
    Item {
        node: usize,
        open: bool,
        marker: String,
        task: Option<&'static str>,
        width: usize,
    },
}

/// What a line must go on to hold, where that may start with spaces or tabs,
/// which would otherwise be taken for its prefix.
#[derive(Debug, Clone, Copy)]
enum Next<'t> {
    /// Text whose leading spaces are not part of the meaning.
    Text,
    /// The whole of the rest of the line.
    Line(&'t str),
    /// A code block's opening: a fence, or else the block's first line of
    /// code, given here, whose own leading blanks are not prefix.
    Code(&'t str),
}

/// What a list hands its items.
#[derive(Debug, Clone, Copy)]
struct List {
    ordered: bool,
    mark: &'static str,
}

struct Walk<'a> {
    meaning: &'a Meaning,
    /// Each node's children.
    children: Vec<Vec<usize>>,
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
    /// Where in `out` the content of the current line begins, after the
    /// markers and indentation of its containers.
    content_start: usize,
    /// The character each emphasis or strong node is delimited with.
    marks: BTreeMap<usize, char>,
}

/// The rest of the current line, without its ending.
fn line_of(rest: &str) -> &str {
    &rest[..rest.find(['\n', '\r']).unwrap_or(rest.len())]
}

fn run(text: &str, mut of: impl FnMut(char) -> bool) -> &str {
    &text[..text.find(|c| !of(c)).unwrap_or(text.len())]
}

/// How many spaces a code span's content begins with as the reader takes
/// them: each space one, and each line ending one with the next line's prefix
/// and leading spaces and tabs, which the reader leaves out.
fn space_units(rest: &str, quotes: usize) -> usize {
    let mut units = 0;
    let mut rest = rest;
    loop {
        if let Some(after) = rest.strip_prefix(' ') {
            rest = after;
        } else if let Some(after) = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix(['\n', '\r']))
        {
            rest = &after[prefix_of(line_of(after), quotes).len()..];
        } else {
            return units;
        }
        units += 1;
    }
}

fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// The start of `line` that could be container prefix, with at most `quotes`
/// `>` in it.
fn prefix_of(line: &str, quotes: usize) -> &str {
    let mut seen = 0;
    run(line, |c| {
        seen += usize::from(c == '>');
        blank(c) || (c == '>' && seen <= quotes)
    })
}

static IMAGE: LazyLock<Kind> = LazyLock::new(|| Kind::Opaque {
    format: "md",
    kind: "IMAGE_LINK".to_owned(),
});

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
        Self {
            meaning,
            children,
            style,
            source,
            out: String::new(),
            entries,
            free: Vec::new(),
            noted: Vec::new(),
            frames: Vec::new(),
            places: BTreeMap::new(),
            content_start: 0,
            marks: BTreeMap::new(),
        }
    }

    fn kind(&self, node: usize) -> &'a Kind {
        // An image is written as the text it is (README, "Images").
        match &self.meaning[node].1 {
            Kind::Image => &IMAGE,
            kind => kind,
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

    fn flag(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: bool,
        see: impl FnOnce(&'a str) -> bool,
    ) -> Result<bool, Uncovered> {
        let value = self.choose(node, choice, Value::Flag(predicted), |rest| {
            Some(Value::Flag(see(rest)))
        })?;
        match value {
            Value::Flag(flag) => Ok(flag),
            _ => Err(self.fail("a kept value of the wrong type")),
        }
    }

    fn count(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: usize,
        see: impl FnOnce(&'a str) -> usize,
    ) -> Result<usize, Uncovered> {
        let value = self.choose(node, choice, Value::Count(predicted), |rest| {
            Some(Value::Count(see(rest)))
        })?;
        match value {
            Value::Count(n) => Ok(n),
            _ => Err(self.fail("a kept value of the wrong type")),
        }
    }

    /// A choice the style may fix. `names` are its spellings, `plain` the one
    /// Ω predicts where the config can't say; where the config can name the
    /// choice and leaves it free, nothing predicts it.
    fn styled(
        &mut self,
        node: usize,
        choice: Choice,
        names: &[&'static str],
        see: impl FnOnce(&'a str) -> Option<&'static str>,
    ) -> Result<&'static str, Uncovered> {
        let predicted = self.set(names, choice.name()).map(Value::Name);
        let at = self.place(node, choice);
        let value = self.choose_at(node, choice, at, predicted, |rest| {
            see(rest).map(Value::Name)
        })?;
        match value {
            Value::Name(name) => Ok(name),
            _ => Err(self.fail("a kept value of the wrong type")),
        }
    }

    /// The delimiter of an emphasis or strong node: the style's, unless the
    /// node is directly inside one that uses the same character, or right
    /// after one, whose delimiters would run together with its own (README, "The writer as a
    /// release").
    fn delimiter(
        &mut self,
        node: usize,
        choice: Choice,
        names: [&'static str; 2],
    ) -> Result<&'static str, Uncovered> {
        let depth = self.meaning[node].0;
        let parent = (0..node).rev().find(|&at| self.meaning[at].0 < depth);
        // `***a***` is fine: a strong inside an emphasis, or the other way
        // round. The same kind inside itself isn't.
        let around = parent
            .filter(|&p| self.kind(p) == self.kind(node))
            .and_then(|p| self.marks.get(&p).copied());
        // The sibling just before it, if it is another of these.
        let before = parent
            .and_then(|p| {
                let siblings = &self.children[p];
                let at = siblings.iter().position(|&s| s == node)?;
                at.checked_sub(1).map(|i| siblings[i])
            })
            .and_then(|sibling| self.marks.get(&sibling).copied());
        let predicted = self.set(&names, choice.name()).map(|usual| {
            let same = [around, before]
                .into_iter()
                .flatten()
                .any(|c| usual.starts_with(c));
            match (same, usual == names[0]) {
                (false, _) => usual,
                (true, true) => names[1],
                (true, false) => names[0],
            }
        });
        let at = self.place(node, choice);
        let value = self.choose_at(node, choice, at, predicted.map(Value::Name), |rest| {
            names
                .into_iter()
                .find(|m| rest.starts_with(m))
                .map(Value::Name)
        })?;
        let Value::Name(name) = value else {
            return Err(self.fail("a kept value of the wrong type"));
        };
        if let Some(c) = name.chars().next() {
            self.marks.insert(node, c);
        }
        Ok(name)
    }

    /// The style's value for `key`, as one of `names`.
    fn set(&self, names: &[&'static str], key: &str) -> Option<&'static str> {
        match self.style.fixed(key)? {
            Set::String(value) => names.iter().copied().find(|n| n == value),
            Set::Bool(value) => names
                .iter()
                .copied()
                .find(|&n| n == if *value { "yes" } else { "no" }),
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

    /// [`Walk::count`] for a number the style may leave free.
    fn styled_count(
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
            _ => Err(self.fail("a kept value of the wrong type")),
        }
    }

    /// Spaces and tabs.
    fn space(&mut self, node: usize, choice: Choice, predicted: &str) -> Result<(), Uncovered> {
        self.space_read(node, choice, predicted, |rest| run(rest, blank))
    }

    /// Spaces and tabs, as far as `see` takes them from the source.
    fn space_read(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: &str,
        see: impl FnOnce(&'a str) -> &'a str,
    ) -> Result<(), Uncovered> {
        let value = self.choose(node, choice, Value::Layout(predicted.to_owned()), |rest| {
            Some(Value::Layout(see(rest).to_owned()))
        })?;
        let Value::Layout(text) = value else {
            return Err(self.fail("a kept value of the wrong type"));
        };
        self.emit(&text)
    }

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
            return Err(self.fail("a kept value of the wrong type"));
        };
        match name {
            "lf" => self.emit("\n"),
            "crlf" => self.emit("\r\n"),
            _ => Ok(()),
        }
    }

    fn styled_as(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: &'static str,
        see: impl FnOnce(&'a str) -> Option<&'static str>,
    ) -> Result<&'static str, Uncovered> {
        let value = self.choose(node, choice, Value::Name(predicted), |rest| {
            see(rest).map(Value::Name)
        })?;
        match value {
            Value::Name(name) => Ok(name),
            _ => Err(self.fail("a kept value of the wrong type")),
        }
    }

    fn end_line(&mut self, node: usize) -> Result<(), Uncovered> {
        self.space(node, Choice::TrailingSpace, "")?;
        self.line_ending(node)
    }

    /// What the containers already begun put in front of a line, and how many
    /// quotes are among them.
    fn continuation(&self) -> (String, usize) {
        let mut text = String::new();
        let mut quotes = 0;
        for frame in &self.frames {
            match frame {
                Frame::Quote { open: true, .. } => {
                    text.push_str("> ");
                    quotes += 1;
                }
                Frame::Item {
                    open: true, width, ..
                } => text.extend(std::iter::repeat_n(' ', *width)),
                _ => {}
            }
        }
        (text, quotes)
    }

    /// The part of the line ahead that follows its prefix and the openings
    /// of the containers not yet begun: where a list marker about to be
    /// opened stands.
    fn ahead(&self, rest: &'a str) -> &'a str {
        let quotes = self.continuation().1;
        let line = line_of(rest);
        let mut left = &line[prefix_of(line, quotes).len()..];
        for frame in &self.frames {
            match frame {
                Frame::Quote { open: false, .. } => {
                    left = left.strip_prefix('>').unwrap_or(left);
                }
                Frame::Item {
                    open: false,
                    marker,
                    ..
                } => left = left.strip_prefix(marker.as_str()).unwrap_or(left),
                _ => continue,
            }
            left = left.trim_start_matches(blank);
        }
        left
    }

    /// Begin a line: the prefix of the containers already begun, then the
    /// opening of each that isn't. `indent` is what the block itself puts
    /// before the content.
    fn start_line(&mut self, node: usize, indent: usize, next: Next) -> Result<(), Uncovered> {
        // With an opening still to write, the content doesn't follow the
        // prefix at once.
        let opening = self.frames.iter().any(|frame| {
            matches!(
                frame,
                Frame::Quote { open: false, .. } | Frame::Item { open: false, .. }
            )
        });
        let content = next;
        let next = if opening { Next::Text } else { next };
        let (mut predicted, quotes) = self.continuation();
        predicted.extend(std::iter::repeat_n(' ', indent));
        if matches!(next, Next::Line("")) {
            predicted.truncate(predicted.trim_end().len());
        }
        let value = self.choose(node, Choice::LinePrefix, Value::Layout(predicted), |rest| {
            let line = line_of(rest);
            let prefix = match next {
                Next::Text => prefix_of(line, quotes),
                Next::Code(content) => match line.strip_suffix(content) {
                    Some(prefix) if prefix_of(prefix, quotes) == prefix => prefix,
                    _ => prefix_of(line, quotes),
                },
                // The whole line ends in the content.
                Next::Line(content) => {
                    let prefix = line.strip_suffix(content)?;
                    (prefix_of(prefix, quotes) == prefix).then_some(prefix)?
                }
            };
            Some(Value::Layout(prefix.to_owned()))
        })?;
        let Value::Layout(prefix) = value else {
            return Err(self.fail("a kept value of the wrong type"));
        };
        self.emit(&prefix)?;
        // The quote whose mark is the last thing opened on this line.
        let mut quoted = None;
        for at in 0..self.frames.len() {
            match self.frames[at].clone() {
                Frame::Quote { node, open: false } => {
                    self.emit(">")?;
                    if self.flag(node, Choice::QuoteSpace, true, |r| r.starts_with(' '))? {
                        self.emit(" ")?;
                    }
                    self.frames[at] = Frame::Quote { node, open: true };
                    quoted = Some(node);
                }
                Frame::Item {
                    node,
                    open: false,
                    marker,
                    task,
                    ..
                } => {
                    quoted = None;
                    let from = self.out.len() - (self.out.rfind('\n').map_or(0, |at| at + 1));
                    self.emit(&marker)?;
                    let width = self.after_marker(node, from, marker.len())?;
                    if let Some(state) = task {
                        let predicted = if state == "open" { "[ ]" } else { "[x]" };
                        let spelled = self.styled_as(node, Choice::TaskBox, predicted, |r| {
                            ["[ ]", "[x]", "[X]"].into_iter().find(|b| r.starts_with(b))
                        })?;
                        self.emit(spelled)?;
                        self.emit(" ")?;
                    }
                    self.frames[at] = Frame::Item {
                        node,
                        open: true,
                        width,
                        marker,
                        task,
                    };
                }
                _ => {}
            }
        }
        // Up to three more blanks after a quote mark are indentation; four
        // make an indented code block, whose own entry holds them.
        if let Some(quote) = quoted {
            self.space_read(quote, Choice::QuoteIndent, "", |rest| {
                let lead = run(line_of(rest), blank);
                let keep = match content {
                    Next::Line(content) => lead.len().saturating_sub(run(content, blank).len()),
                    Next::Text | Next::Code(_) if lead.len() <= 3 => lead.len(),
                    Next::Text | Next::Code(_) => 0,
                };
                &lead[..keep]
            })?;
        }
        self.content_start = self.out.len();
        Ok(())
    }

    /// What follows the list marker of `length` bytes written at column
    /// `from`: the item's content column, counted from the marker. With
    /// spaces, five or more before content leave the item's column one past
    /// the marker and the rest to an indented code block (CommonMark).
    fn after_marker(
        &mut self,
        node: usize,
        from: usize,
        length: usize,
    ) -> Result<usize, Uncovered> {
        let value = self.choose(
            node,
            Choice::MarkerTab,
            Value::Layout(String::new()),
            |rest| {
                let blanks = run(rest, blank);
                let tabbed = if blanks.contains('\t') { blanks } else { "" };
                Some(Value::Layout(tabbed.to_owned()))
            },
        )?;
        let Value::Layout(tabbed) = value else {
            return Err(self.fail("a kept value of the wrong type"));
        };
        if !tabbed.is_empty() {
            self.emit(&tabbed)?;
            // A tab goes on to the next column that is a multiple of four.
            let end = tabbed.chars().fold(from + length, |column, c| {
                if c == '\t' {
                    column + 4 - column % 4
                } else {
                    column + 1
                }
            });
            return Ok(end - from);
        }
        let predicted = self.number_set("spaces-after-list-marker");
        let spaces = self.styled_count(node, Choice::MarkerSpaces, predicted, |rest| {
            let spaces = run(rest, |c| c == ' ').len();
            if spaces > 4 && !line_of(&rest[spaces..]).is_empty() {
                1
            } else {
                spaces
            }
        })?;
        self.emit(&" ".repeat(spaces))?;
        Ok(length + spaces.max(1))
    }

    /// A block quote, with the lines of nothing but its marks that open or
    /// close it.
    fn quote(&mut self, node: usize) -> Result<(), Uncovered> {
        let empty = self.children[node].is_empty();
        let opening = self.frames.iter().any(|frame| {
            matches!(
                frame,
                Frame::Quote { open: false, .. } | Frame::Item { open: false, .. }
            )
        });
        if opening && empty {
            return Err(self.fail("an empty block quote"));
        }
        if !opening {
            let (mut mark, quotes) = self.continuation();
            mark.push('>');
            self.quote_lines(
                node,
                Choice::QuoteLead,
                usize::from(empty),
                quotes + 1,
                &mark,
            )?;
        }
        if empty {
            return Ok(());
        }
        self.frames.push(Frame::Quote { node, open: false });
        self.blocks(node, false)?;
        let (mark, quotes) = self.continuation();
        self.quote_lines(node, Choice::QuoteTail, 0, quotes, mark.trim_end())?;
        self.frames.pop();
        Ok(())
    }

    /// Lines of nothing but `quotes` quote marks and blanks, each predicted
    /// to be `usual`.
    fn quote_lines(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: usize,
        quotes: usize,
        usual: &str,
    ) -> Result<(), Uncovered> {
        // A line short of the containers' indentation isn't inside them.
        let indent = run(usual, blank).len();
        let lines = self.count(node, choice, predicted, |rest| {
            rest.split_inclusive('\n')
                .take_while(|line| {
                    let line = line_of(line);
                    line.matches('>').count() == quotes
                        && prefix_of(line, quotes) == line
                        && run(line, blank).len() >= indent
                })
                .count()
        })?;
        for _ in 0..lines {
            let value = self.choose(
                node,
                Choice::QuoteLine,
                Value::Layout(usual.to_owned()),
                |rest| Some(Value::Layout(prefix_of(line_of(rest), quotes).to_owned())),
            )?;
            let Value::Layout(text) = value else {
                return Err(self.fail("a kept value of the wrong type"));
            };
            self.emit(&text)?;
            self.line_ending(node)?;
        }
        Ok(())
    }

    /// The blank lines before a block, or at the end of the document.
    fn blank_lines(
        &mut self,
        node: usize,
        choice: Choice,
        predicted: Option<usize>,
    ) -> Result<(), Uncovered> {
        let (prefix, quotes) = self.continuation();
        let prefix = prefix.trim_end().to_owned();
        let lines = self.styled_count(node, choice, predicted, |rest| {
            rest.split_inclusive('\n')
                .take_while(|line| {
                    let line = line_of(line);
                    prefix_of(line, quotes) == line
                })
                .count()
        })?;
        for _ in 0..lines {
            let value = self.choose(
                node,
                Choice::BlankLine,
                Value::Layout(prefix.clone()),
                |rest| Some(Value::Layout(prefix_of(line_of(rest), quotes).to_owned())),
            )?;
            let Value::Layout(text) = value else {
                return Err(self.fail("a kept value of the wrong type"));
            };
            self.emit(&text)?;
            self.line_ending(node)?;
        }
        Ok(())
    }

    fn document(&mut self) -> Result<(), Uncovered> {
        if self.flag(0, Choice::ByteOrderMark, false, |r| {
            r.starts_with('\u{feff}')
        })? {
            self.emit("\u{feff}")?;
        }
        self.blocks(0, false)?;
        self.blank_lines(0, Choice::BlankLines, Some(0))
    }

    /// The blocks of `parent`, a section's title and content among them.
    fn blocks(&mut self, parent: usize, in_item: bool) -> Result<(), Uncovered> {
        // A section has no syntax of its own, so its blocks are written in
        // line with their neighbours.
        let mut flat = Vec::new();
        let mut stack: Vec<usize> = self.children[parent].iter().rev().copied().collect();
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
        for (node, section) in flat {
            let kind = self.kind(node);
            if section {
                let Kind::Section { level: of } = kind else {
                    continue;
                };
                level = *of;
                continue;
            }
            // One blank line between blocks, none before the first, and none
            // before a list in a list item.
            let nested = in_item && matches!(kind, Kind::BulletList | Kind::OrderedList);
            let (choice, gap) = if first {
                (Choice::BlankLines, Some(0))
            } else if nested {
                (Choice::ListGap, Some(0))
            } else {
                (
                    Choice::BlankLines,
                    self.number_set("blank-lines-between-blocks"),
                )
            };
            self.blank_lines(node, choice, gap)?;
            first = false;
            let mut mark = "";
            match kind {
                Kind::Title => self.heading(node, level)?,
                Kind::BulletList | Kind::OrderedList => {
                    mark = self.list(node, previous)?;
                }
                Kind::DefinitionList => {
                    // A bullet list after it would join it.
                    let mark = self.definition_list(node)?;
                    previous = Some((&Kind::BulletList, mark));
                    continue;
                }
                _ => self.block(node)?,
            }
            previous = Some((kind, mark));
        }
        Ok(())
    }

    fn block(&mut self, node: usize) -> Result<(), Uncovered> {
        match self.kind(node) {
            Kind::Paragraph => {
                self.start_line(node, 0, Next::Text)?;
                self.inlines(node, node)?;
                self.end_line(node)
            }
            Kind::BlockQuote => self.quote(node),
            Kind::CodeBlock => {
                let value = self.attr(node, "value").unwrap_or_default();
                self.code_block(node, value, self.attr(node, "language"))
            }
            // CommonMark reads math from a fence labelled `math` and nothing
            // else; its source is the lines between the fences.
            Kind::Math => {
                let mut value = self.attr(node, "source").unwrap_or_default().to_owned();
                if !value.is_empty() {
                    value.push('\n');
                }
                self.code_block(node, &value, Some("math"))
            }
            Kind::ThematicBreak => {
                self.start_line(node, 0, Next::Text)?;
                let predicted = match self.style.fixed("thematic-break") {
                    Some(Set::String(s)) => Some(Value::Rule(s.clone())),
                    _ => None,
                };
                let at = self.place(node, Choice::ThematicBreak);
                let value = self.choose_at(node, Choice::ThematicBreak, at, predicted, |rest| {
                    let line = line_of(rest).trim_end_matches(blank);
                    let mark = line.chars().next().filter(|c| "-*_".contains(*c))?;
                    let only = line.chars().all(|c| c == mark || blank(c));
                    (only && line.matches(mark).count() >= 3).then(|| Value::Rule(line.to_owned()))
                })?;
                let Value::Rule(rule) = value else {
                    return Err(self.fail("a kept value of the wrong type"));
                };
                self.emit(&rule)?;
                self.end_line(node)
            }
            Kind::Opaque { .. } | Kind::LinkDefinition => self.opaque_block(node),
            Kind::Locked { .. } => Err(self.fail("a locked block")),
            other => Err(self.fail(format!("{other:?} as a block"))),
        }
    }

    fn opaque_block(&mut self, node: usize) -> Result<(), Uncovered> {
        let Some(raw) = self.attr(node, "raw") else {
            return Err(self.fail("opaque text with no meaning of its own"));
        };
        let lines: Vec<&str> = raw.split_inclusive('\n').collect();
        for line in lines {
            let text = line.trim_end_matches(['\n', '\r']);
            self.start_line(node, 0, Next::Line(text))?;
            self.emit(text)?;
            // The line's ending is layout here, not part of the meaning: its
            // trailing spaces are.
            self.line_ending(node)?;
        }
        Ok(())
    }

    fn heading(&mut self, node: usize, level: usize) -> Result<(), Uncovered> {
        self.start_line(node, 0, Next::Text)?;
        let hashes = "#".repeat(level);
        let seen = |rest: &str| {
            Some(if rest.starts_with('#') {
                "atx"
            } else {
                "setext"
            })
        };
        // A title over several lines can only be a setext heading, whatever
        // the style says (README, "The writer as a release").
        let form = if self.spans_lines(node) {
            self.styled_as(node, Choice::HeadingForm, "setext", seen)?
        } else {
            self.styled(node, Choice::HeadingForm, &["atx", "setext"], seen)?
        };
        if form == "setext" {
            let mark = match level {
                1 => "=",
                2 => "-",
                _ => return Err(self.fail("a setext heading below level 2")),
            };
            let from = self.out.len();
            self.inlines(node, node)?;
            let title = self.out[from..].lines().last().unwrap_or_default();
            let width = title.chars().count().max(3);
            self.end_line(node)?;
            self.start_line(node, 0, Next::Text)?;
            let length = self.count(node, Choice::SetextUnderline, width, |rest| {
                run(rest, |c| mark.starts_with(c)).len()
            })?;
            self.emit(&mark.repeat(length))?;
            return self.end_line(node);
        }
        self.emit(&hashes)?;
        let empty = self.children[node].is_empty();
        let spaces = self.count(node, Choice::HeadingSpaces, usize::from(!empty), |rest| {
            run(rest, |c| c == ' ').len()
        })?;
        self.emit(&" ".repeat(spaces))?;
        self.inlines(node, node)?;
        // Closing hashes: the spaces before them, then how many there are.
        let closed = self.styled(node, Choice::ClosingHashes, &["no", "yes"], |rest| {
            let line = line_of(rest).trim_end_matches(blank);
            let closes =
                !line.is_empty() && line.trim_start_matches(blank).chars().all(|c| c == '#');
            Some(if closes { "yes" } else { "no" })
        })?;
        if closed == "yes" {
            self.space(node, Choice::HeadingSpaces, " ")?;
            let length = self.count(node, Choice::ClosingHashes, level, |rest| {
                run(rest, |c| c == '#').len()
            })?;
            self.emit(&"#".repeat(length))?;
        }
        self.end_line(node)
    }

    /// How many bullet markers the first line of the list `node` is made of,
    /// when it is nothing but markers: the list's own, then those of the
    /// lists its first items open, down to an empty item.
    fn bare_markers(&self, node: usize) -> Option<usize> {
        if *self.kind(node) != Kind::BulletList {
            return None;
        }
        let first = *self.children[node].first()?;
        match self.children[first].first() {
            None => Some(1),
            Some(&child) => self.bare_markers(child).map(|n| n + 1),
        }
    }

    /// Whether the text under `node` has a line break in it.
    fn spans_lines(&self, node: usize) -> bool {
        let mut stack = self.children[node].clone();
        while let Some(at) = stack.pop() {
            let broken = match self.kind(at) {
                Kind::HardBreak => true,
                Kind::Text | Kind::InlineCode => {
                    self.attr(at, "value").is_some_and(|v| v.contains('\n'))
                }
                // A link by name is kept as it is written.
                Kind::Opaque { .. } | Kind::Link => {
                    self.attr(at, "raw").is_some_and(|r| r.contains('\n'))
                }
                _ => false,
            };
            if broken {
                return true;
            }
            stack.extend(self.children[at].iter().copied());
        }
        false
    }

    fn list(
        &mut self,
        node: usize,
        previous: Option<(&Kind, &'static str)>,
    ) -> Result<&'static str, Uncovered> {
        let ordered = *self.kind(node) == Kind::OrderedList;
        if self.attr(node, "enumtype").is_some() {
            return Err(self.fail("a list numbered with letters"));
        }
        let (choice, names, key): (_, &[&'static str], _) = if ordered {
            (
                Choice::OrderedDelimiter,
                &[".", ")"],
                "adjacent-ordered-delimiter",
            )
        } else {
            (Choice::Bullet, &["-", "+", "*"], "adjacent-bullet")
        };
        // A list right after a list of its kind that used the style's mark
        // would join it, so the style gives it the other one.
        let usual = self.set(names, choice.name());
        let follows =
            previous.is_some_and(|(kind, mark)| kind == self.kind(node) && usual == Some(mark));
        let predicted = if follows { self.set(names, key) } else { usual };
        let items = self.children[node].clone();
        // An item that opens with a thematic break would be one with a
        // bullet that is itself a break's character.
        let opens_with_break = items.iter().any(|&item| {
            self.children[item]
                .first()
                .is_some_and(|&first| *self.kind(first) == Kind::ThematicBreak)
        });
        // Three bullets on a line with nothing else are one too.
        let bare = self.bare_markers(node).is_some_and(|n| n >= 3);
        let predicted = match predicted {
            Some("-" | "*") if (opens_with_break || bare) && !ordered => Some("+"),
            other => other,
        };
        let at = self.place(node, choice);
        let marker = self.ahead(self.rest());
        let value = self.choose_at(node, choice, at, predicted.map(Value::Name), |_| {
            let line = marker;
            let line = if ordered {
                line.trim_start_matches(|c: char| c.is_ascii_digit())
            } else {
                line
            };
            names
                .iter()
                .copied()
                .find(|&n| line.starts_with(n))
                .map(Value::Name)
        })?;
        let Value::Name(mark) = value else {
            return Err(self.fail("a kept value of the wrong type"));
        };
        let start: u64 = match self.attr(node, "start") {
            Some(start) => start
                .parse()
                .map_err(|_| self.fail("a list start too large"))?,
            None => 1,
        };
        for (index, item) in items.into_iter().enumerate() {
            // A list in a tight list has no blank line between its items.
            if index > 0 {
                self.blank_lines(item, Choice::ListGap, Some(0))?;
            }
            self.item(
                item,
                List { ordered, mark },
                start + index as u64,
                index == 0,
            )?;
        }
        Ok(mark)
    }

    /// A definition list: the comment that marks it, then a bullet list of the
    /// terms and definitions (README, "Definition lists").
    fn definition_list(&mut self, node: usize) -> Result<&'static str, Uncovered> {
        self.start_line(node, 0, Next::Text)?;
        self.emit(decode::DEFINITIONS)?;
        self.end_line(node)?;
        self.blank_lines(node, Choice::BlankLines, Some(1))?;
        let names = &["-", "+", "*"];
        let predicted = self.set(names, Choice::Bullet.name()).map(Value::Name);
        let at = self.place(node, Choice::Bullet);
        let line = self.ahead(self.rest());
        let value = self.choose_at(node, Choice::Bullet, at, predicted, |_| {
            names
                .iter()
                .copied()
                .find(|&n| line.starts_with(n))
                .map(Value::Name)
        })?;
        let Value::Name(mark) = value else {
            return Err(self.fail("a kept value of the wrong type"));
        };
        for (index, item) in self.children[node].clone().into_iter().enumerate() {
            if index > 0 {
                self.blank_lines(item, Choice::ListGap, Some(1))?;
            }
            self.frames.push(Frame::Item {
                node: item,
                open: false,
                marker: mark.to_owned(),
                task: None,
                width: 0,
            });
            self.definition_item(item)?;
            self.frames.pop();
        }
        Ok(mark)
    }

    fn definition_item(&mut self, item: usize) -> Result<(), Uncovered> {
        let parts = self.children[item].clone();
        let mut line = None;
        let mut definitions = 0;
        for &part in &parts {
            match self.kind(part) {
                Kind::Term => {
                    if line.is_some() {
                        self.hard_break(part)?;
                    }
                    self.start_line(part, 0, Next::Text)?;
                    self.inlines(part, part)?;
                    line = Some(part);
                }
                Kind::Classifier => {
                    self.emit(decode::CLASSIFIER.0)?;
                    self.emit(decode::CLASSIFIER.1)?;
                    self.inlines(part, part)?;
                }
                _ => {
                    if let Some(term) = line.take() {
                        self.end_line(term)?;
                    }
                    let empty = self.children[part].is_empty();
                    self.blank_lines(part, Choice::BlankLines, Some(1))?;
                    if definitions > 0 || empty {
                        self.start_line(part, 0, Next::Text)?;
                        self.emit(decode::DEFINITION)?;
                        self.end_line(part)?;
                        if !empty {
                            self.blank_lines(part, Choice::BlankLines, Some(1))?;
                        }
                    }
                    definitions += 1;
                    self.blocks(part, false)?;
                }
            }
        }
        match line {
            Some(term) => self.end_line(term),
            None => Ok(()),
        }
    }

    fn item(&mut self, node: usize, list: List, number: u64, first: bool) -> Result<(), Uncovered> {
        let marker = if list.ordered {
            // The first item's number is the list's start; the style leaves
            // the others free, and counting up is predicted.
            let line = self.ahead(self.rest());
            let value = self.choose(
                node,
                Choice::ItemNumber,
                Value::Number(number.to_string()),
                |_| {
                    let digits = run(line, |c| c.is_ascii_digit());
                    (!digits.is_empty()).then(|| Value::Number(digits.to_owned()))
                },
            )?;
            let Value::Number(digits) = value else {
                return Err(self.fail("a kept value of the wrong type"));
            };
            if first && digits.parse() != Ok(number) {
                return Err(self.fail("a first item number that isn't the list's start"));
            }
            format!("{digits}{}", list.mark)
        } else {
            list.mark.to_owned()
        };
        let task = match self.attr(node, "task") {
            Some("open") => Some("open"),
            Some(_) => Some("done"),
            None => None,
        };
        let empty = self.children[node].is_empty();
        self.frames.push(Frame::Item {
            node,
            open: false,
            marker,
            task,
            width: 0,
        });
        if empty {
            self.start_line(node, 0, Next::Text)?;
            self.end_line(node)?;
        } else {
            let after = self.ahead(self.rest());
            let alone = self.flag(node, Choice::MarkerAlone, false, |_| after.is_empty())?;
            if alone {
                self.start_line(node, 0, Next::Text)?;
                self.end_line(node)?;
            }
            self.blocks(node, true)?;
        }
        self.frames.pop();
        Ok(())
    }

    fn code_block(
        &mut self,
        node: usize,
        value: &str,
        language: Option<&str>,
    ) -> Result<(), Uncovered> {
        // The info string, where it says more than the language.
        let language = self
            .attr(node, "info")
            .filter(|info| omega_core::info_names(info, language))
            .or(language);
        let opening = match value.split_terminator('\n').next() {
            Some(first) if first.starts_with(blank) => Next::Code(first),
            _ => Next::Text,
        };
        self.start_line(node, 0, opening)?;
        let names = ["backtick-fence", "tilde-fence", "indented"];
        // Four columns past its containers, a line is indented code, whatever
        // it holds; a fence stands at most three past them.
        let line = &self.out[self.out.rfind('\n').map_or(0, |at| at + 1)..];
        let deep = line.len() >= self.continuation().0.len() + 4 && line.ends_with("    ");
        let seen = move |rest: &str| {
            Some(if deep {
                "indented"
            } else if rest.starts_with("```") {
                "backtick-fence"
            } else if rest.starts_with("~~~") {
                "tilde-fence"
            } else {
                "indented"
            })
        };
        // A language needs a fence, and a backtick can't be in the info
        // string of a backtick fence, whatever the style says (README, "The
        // writer as a release").
        let forced = match language {
            Some(language) if language.contains('`') => Some("tilde-fence"),
            Some(_) if self.set(&names, "code-block-form") == Some("indented") => {
                Some("backtick-fence")
            }
            _ => None,
        };
        let form = match forced {
            Some(form) => self.styled_as(node, Choice::CodeBlockForm, form, seen)?,
            None => self.styled(node, Choice::CodeBlockForm, &names, seen)?,
        };
        let lines: Vec<&str> = value.split_terminator('\n').collect();
        if form == "indented" {
            if language.is_some() {
                return Err(self.fail("an indented code block with a language"));
            }
            for (i, line) in lines.iter().enumerate() {
                if i > 0 {
                    self.start_line(node, if line.is_empty() { 0 } else { 4 }, Next::Line(line))?;
                } else {
                    // The first line's prefix is read; its four columns are
                    // the block's.
                    self.space_read(node, Choice::CodeIndent, "    ", |rest| {
                        let text = line_of(rest);
                        match text.strip_suffix(line) {
                            Some(indent) if indent.chars().all(blank) => indent,
                            _ => run(text, blank),
                        }
                    })?;
                }
                self.emit(line)?;
                self.line_ending(node)?;
            }
            return Ok(());
        }
        let mark = if form == "tilde-fence" { "~" } else { "`" };
        // Longer than any fence line of the same character inside.
        let inside = lines
            .iter()
            .map(|l| run(l.trim_start_matches(blank), |c| mark.starts_with(c)).len())
            .max()
            .unwrap_or(0);
        let length = self.count(node, Choice::FenceLength, (inside + 1).max(3), |rest| {
            run(rest, |c| mark.starts_with(c)).len()
        })?;
        self.emit(&mark.repeat(length))?;
        if let Some(language) = language {
            // The language can't run on from the fence's own character.
            let joins = language.starts_with(mark);
            self.space(node, Choice::FenceSpace, if joins { " " } else { "" })?;
            self.emit(language)?;
        }
        if self.source.is_some() && !line_of(self.rest()).trim_end_matches(blank).is_empty() {
            return Err(self.fail("more in a fence's info string than a language"));
        }
        self.end_line(node)?;
        for line in &lines {
            self.start_line(node, 0, Next::Line(line))?;
            self.emit(line)?;
            self.line_ending(node)?;
        }
        // The closing fence, which a block at the end of its container may
        // lack.
        let closed = self.flag(node, Choice::ClosingFence, true, |rest| {
            line_of(rest)
                .trim_start_matches(|c| blank(c) || c == '>')
                .starts_with(&mark.repeat(length))
        })?;
        if !closed {
            return Ok(());
        }
        self.start_line(node, 0, Next::Text)?;
        let closing = self.count(node, Choice::ClosingFence, length, |rest| {
            run(rest, |c| mark.starts_with(c)).len()
        })?;
        self.emit(&mark.repeat(closing))?;
        self.end_line(node)
    }

    /// The inline content of `parent`, whose lines belong to the block
    /// `block`.
    fn inlines(&mut self, block: usize, parent: usize) -> Result<(), Uncovered> {
        for node in self.children[parent].clone() {
            self.inline(block, node)?;
        }
        Ok(())
    }

    /// A hard break, with the line ending it takes, as a choice of `node`.
    fn hard_break(&mut self, node: usize) -> Result<(), Uncovered> {
        self.space_read(node, Choice::BreakSpace, "", |rest| {
            let blanks = run(rest, blank);
            let slash = rest[blanks.len()..].starts_with('\\');
            if slash { blanks } else { "" }
        })?;
        let predicted = self
            .set(&["backslash", "spaces"], "hard-break")
            .map(Value::Name);
        let at = self.place(node, Choice::HardBreak);
        let value = self.choose_at(node, Choice::HardBreak, at, predicted, |rest| {
            if rest.starts_with('\\') {
                return Some(Value::Name("backslash"));
            }
            let spaces = run(rest, |c| c == ' ').len();
            match spaces {
                0 | 1 => None,
                // Two is the plain `spaces` spelling.
                2 => Some(Value::Name("spaces")),
                n => Some(Value::Count(n)),
            }
        })?;
        match value {
            Value::Name("backslash") => self.emit("\\")?,
            Value::Name(_) => self.emit("  ")?,
            Value::Count(n) => self.emit(&" ".repeat(n))?,
            _ => return Err(self.fail("a kept value of the wrong type")),
        }
        self.line_ending(node)
    }

    fn inline(&mut self, block: usize, node: usize) -> Result<(), Uncovered> {
        match self.kind(node) {
            Kind::Text => {
                let value = self.attr(node, "value").unwrap_or_default();
                self.text(node, value)
            }
            Kind::Emphasis => {
                let mark = self.delimiter(node, Choice::Emphasis, ["*", "_"])?;
                self.emit(mark)?;
                self.inlines(block, node)?;
                self.emit(mark)
            }
            Kind::Strong => {
                let mark = self.delimiter(node, Choice::Strong, ["**", "__"])?;
                self.emit(mark)?;
                self.inlines(block, node)?;
                self.emit(mark)
            }
            Kind::HardBreak => {
                self.hard_break(node)?;
                let indent = if self.html_block_start_follows(node) {
                    4
                } else {
                    0
                };
                self.start_line(node, indent, Next::Text)
            }
            Kind::InlineCode => {
                let value = self.attr(node, "value").unwrap_or_default();
                // A code span reads a line ending as a space, so such a
                // value (from another format) has no spelling here.
                if value.contains(['\n', '\r']) {
                    return Err(self.fail("a line ending in a code span's value"));
                }
                self.code_span(node, value)
            }
            Kind::Link if self.attr(node, "raw").is_none() => self.link(block, node),
            Kind::Link | Kind::Opaque { .. } => {
                let Some(raw) = self.attr(node, "raw") else {
                    return Err(self.fail("opaque text with no meaning of its own"));
                };
                for (i, line) in raw.split('\n').enumerate() {
                    let line = line.strip_suffix('\r').unwrap_or(line);
                    if i > 0 {
                        self.line_ending(node)?;
                        // Inline HTML across lines keeps no indentation of its
                        // own, which would keep a line from beginning a block.
                        let inline = matches!(self.kind(node), Kind::Opaque { kind, .. } if *kind == "INLINE_HTML");
                        let indent = if inline && self.would_begin_block(line) {
                            4
                        } else {
                            0
                        };
                        self.start_line(node, indent, Next::Text)?;
                    }
                    self.emit(line)?;
                }
                Ok(())
            }
            Kind::Math => Err(self.fail("math")),
            other => Err(self.fail(format!("{other:?} in a line"))),
        }
    }

    /// Text, as written or with characters escaped or given by reference,
    /// and with its line breaks.
    fn text(&mut self, node: usize, value: &str) -> Result<(), Uncovered> {
        let mut at = 0;
        while let Some(c) = value.get(at..).and_then(|left| left.chars().next()) {
            if c == '\n' {
                self.end_line(node)?;
                // A line that begins with a tag that begins an HTML block
                // would end the paragraph, unless indented four columns.
                let indent = if at + 1 == value.len() && self.html_block_start_follows(node) {
                    4
                } else {
                    0
                };
                self.start_line(node, indent, Next::Text)?;
                at += 1;
                continue;
            }
            at += self.character(node, at, &value[at..])?;
        }
        Ok(())
    }

    /// Write the first character of `left`, at byte `at` of its value, and
    /// say how many bytes of the value were written. It is predicted to be
    /// written as itself.
    fn character(&mut self, node: usize, at: usize, left: &str) -> Result<usize, Uncovered> {
        let Some(c) = left.chars().next() else {
            return Ok(0);
        };
        // Predicted: written as itself, unless that would mean something else
        // (README, "The residual", "The writer as a release").
        let escape = {
            let before = Before {
                since: &self.out[self.content_start.min(self.out.len())..],
                line: &self.out[self.out.rfind('\n').map_or(0, |at| at + 1)..],
                joins: at == 0,
                bracket_next: self.bracket_follows(node),
                more: self.more_follows(node),
                after_link: self.link_precedes(node),
                in_link: self.inside(node, |k| matches!(k, Kind::Link)),
                in_heading: self.inside(node, |k| matches!(k, Kind::Title)),
            };
            needs_escape(&before, c, left)
        };
        let plain = Value::Flag(escape);
        let value = self.choose_at(node, Choice::Spelled, at, Some(plain.clone()), |rest| {
            if let Some(reference) = reference(rest)
                && left.starts_with(&crate::decode::decode_entities(reference))
            {
                return Some(Value::Reference(reference.to_owned()));
            }
            let escaped = rest
                .strip_prefix('\\')
                .is_some_and(|r| r.starts_with(c) && c.is_ascii_punctuation());
            if escaped {
                Some(Value::Flag(true))
            } else {
                rest.starts_with(c).then_some(Value::Flag(false))
            }
        })?;
        match value {
            Value::Reference(reference) => {
                self.emit(&reference)?;
                Ok(crate::decode::decode_entities(&reference).len())
            }
            Value::Flag(escaped) => {
                if escaped {
                    self.emit("\\")?;
                }
                self.emit(c.encode_utf8(&mut [0; 4]))?;
                Ok(c.len_utf8())
            }
            _ => Err(self.fail("a kept value of the wrong type")),
        }
    }

    /// Whether something follows `node`'s text on its line: a later sibling,
    /// or a delimiter that closes its parent.
    fn more_follows(&self, node: usize) -> bool {
        let depth = self.meaning[node].0;
        let parent = (0..node).rev().find(|&at| self.meaning[at].0 < depth);
        self.next_sibling(node).is_some()
            || parent
                .is_some_and(|p| matches!(self.kind(p), Kind::Emphasis | Kind::Strong | Kind::Link))
    }

    /// Whether the node before `node` among its parent's children is a link
    /// or opaque text.
    fn link_precedes(&self, node: usize) -> bool {
        let depth = self.meaning[node].0;
        let Some(parent) = (0..node).rev().find(|&at| self.meaning[at].0 < depth) else {
            return false;
        };
        let siblings = &self.children[parent];
        siblings
            .iter()
            .position(|&s| s == node)
            .and_then(|at| at.checked_sub(1))
            .is_some_and(|before| {
                matches!(
                    self.kind(siblings[before]),
                    Kind::Link | Kind::Opaque { .. }
                )
            })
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

    /// Whether the node after `node` is inline HTML that, at the start of a
    /// line, could begin an HTML block.
    fn html_block_start_follows(&self, node: usize) -> bool {
        let Some(next) = self.next_sibling(node) else {
            return false;
        };
        let Kind::Opaque { kind, .. } = self.kind(next) else {
            return false;
        };
        let Some(raw) = self.attr(next, "raw").filter(|_| *kind == "INLINE_HTML") else {
            return false;
        };
        let Some(tag) = raw.strip_prefix('<') else {
            return false;
        };
        if tag.starts_with(['!', '?']) {
            return true;
        }
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        HTML_BLOCKS.contains(&name.as_str())
    }

    /// Whether the node after `node` among its siblings is written starting
    /// with `[`: a link, or opaque text that does.
    fn bracket_follows(&self, node: usize) -> bool {
        let Some(next) = self.next_sibling(node) else {
            return false;
        };
        match self.kind(next) {
            Kind::Link => true,
            Kind::Opaque { .. } => self.attr(next, "raw").is_some_and(|r| r.starts_with('[')),
            _ => false,
        }
    }

    /// Whether an ancestor of `node` is a kind `is` takes.
    fn inside(&self, node: usize, is: impl Fn(&Kind) -> bool) -> bool {
        let mut depth = self.meaning[node].0;
        for at in (0..node).rev() {
            if self.meaning[at].0 < depth {
                depth = self.meaning[at].0;
                if is(&self.meaning[at].1) {
                    return true;
                }
            }
        }
        false
    }

    fn code_span(&mut self, node: usize, value: &str) -> Result<(), Uncovered> {
        // The shortest run of backticks the content doesn't hold.
        let mut runs = Vec::new();
        let mut length = 0;
        for c in value.chars().chain([' ']) {
            if c == '`' {
                length += 1;
            } else if length > 0 {
                runs.push(length);
                length = 0;
            }
        }
        let shortest = (1..).find(|n| !runs.contains(n)).unwrap_or(1);
        let ticks = self.count(node, Choice::CodeTicks, shortest, |rest| {
            run(rest, |c| c == '`').len()
        })?;
        self.emit(&"`".repeat(ticks))?;
        // A space at both ends is one padding the reader takes off, unless
        // the span is only spaces.
        let spaced = value.starts_with(' ') && value.ends_with(' ') && !value.trim().is_empty();
        let needed = value.starts_with('`') || value.ends_with('`') || spaced;
        let quotes = self.continuation().1;
        let leading = value.len() - value.trim_start_matches(' ').len();
        let padded = self.flag(node, Choice::CodePadding, needed, |rest| {
            // Padded content begins with one space more than the value does,
            // where a line break and the next line's prefix count as one.
            space_units(rest, quotes) > leading
        })?;
        let content = if padded {
            format!(" {value} ")
        } else {
            value.to_owned()
        };
        for (at, c) in content.char_indices() {
            // The reader takes a line break in a span for a space, so a space,
            // the padding's included, may be written as one (an entry of the
            // residual at its place in what the backticks hold).
            if c == ' ' {
                let broken = self.choose_at(
                    node,
                    Choice::CodeBreak,
                    at,
                    Some(Value::Flag(false)),
                    |rest| Some(Value::Flag(rest.starts_with(['\n', '\r']))),
                )?;
                if broken == Value::Flag(true) {
                    self.line_ending(node)?;
                    self.code_line(node)?;
                    continue;
                }
            }
            self.emit(c.encode_utf8(&mut [0; 4]))?;
        }
        self.emit(&"`".repeat(ticks))
    }

    /// Begin a line inside a code span. Its leading spaces and tabs are not
    /// content (a paragraph's lines are read without them), so they are
    /// layout, like a continuation line of text.
    fn code_line(&mut self, node: usize) -> Result<(), Uncovered> {
        self.start_line(node, 0, Next::Text)
    }

    /// Whether `line`, begun a line of a paragraph as it is (inside what is
    /// not text, so with no backslash to put in front), would begin a block
    /// that interrupts the paragraph. Indented four columns it would not.
    fn would_begin_block(&self, line: &str) -> bool {
        let line = line.trim_start_matches(blank);
        let Some(c) = line.chars().next() else {
            return false;
        };
        let rest = &line[c.len_utf8()..];
        let blank_next = rest.chars().next().is_none_or(char::is_whitespace);
        match c {
            '#' => {
                let hashes = line.chars().take_while(|&h| h == '#').count();
                hashes <= 6
                    && line[hashes..]
                        .chars()
                        .next()
                        .is_none_or(char::is_whitespace)
            }
            '>' => true,
            '-' | '+' | '*' | '_' | '=' => {
                (blank_next && c != '=' && c != '_')
                    || thematic(c, "", line)
                    || (c != '*' && c != '+' && c != '_' && only(c, line))
            }
            '`' | '~' => line.starts_with(&c.to_string().repeat(3)),
            '<' => html_block_start(rest),
            c if c.is_ascii_digit() => {
                let digits = line.bytes().take_while(u8::is_ascii_digit).count();
                digits <= 9
                    && line[digits..].starts_with(['.', ')'])
                    && line[digits + 1..]
                        .chars()
                        .next()
                        .is_none_or(char::is_whitespace)
            }
            _ => false,
        }
    }

    fn link(&mut self, block: usize, node: usize) -> Result<(), Uncovered> {
        let target = self.attr(node, "target").unwrap_or_default();
        let title = self.attr(node, "title");
        // An address alone, as its own text, is predicted in angle brackets,
        // which can hold only one with a scheme, or an email address.
        let address = match self.children[node].as_slice() {
            [only] if title.is_none() => self.attr(*only, "value").filter(|&text| {
                (target == text && has_scheme(text))
                    || (text.contains('@') && target.strip_prefix("mailto:") == Some(text))
            }),
            _ => None,
        };
        let auto = address.map(|_| "auto").unwrap_or("inline");
        let form = self.styled_as(node, Choice::LinkForm, auto, |rest| {
            Some(if rest.starts_with('<') {
                "auto"
            } else {
                "inline"
            })
        })?;
        if form == "auto" {
            let Some(address) = address else {
                return Err(self.fail("an autolink that isn't its own address"));
            };
            self.emit("<")?;
            self.emit(address)?;
            return self.emit(">");
        }
        self.emit("[")?;
        self.inlines(block, node)?;
        self.emit("](")?;
        let angled = target.contains(' ') || target.is_empty() && title.is_some();
        let angled = self.flag(node, Choice::AngleDestination, angled, |rest| {
            rest.starts_with('<')
        })?;
        if angled {
            self.emit("<")?;
        }
        self.spelled_out(node, target)?;
        if angled {
            self.emit(">")?;
        }
        if let Some(title) = title {
            self.space(node, Choice::TitleSpace, " ")?;
            let open = self.styled_as(node, Choice::TitleQuote, "\"", |rest| {
                ["\"", "'", "("].into_iter().find(|q| rest.starts_with(q))
            })?;
            let close = if open == "(" { ")" } else { open };
            self.emit(open)?;
            // The title's places follow the target's.
            let after = target.len() + 1;
            let mut at = 0;
            while at < title.len() {
                at += self.character(node, after + at, &title[at..])?;
            }
            self.emit(close)?;
        }
        self.emit(")")?;
        // Attributes CommonMark reads only from the comment that holds them.
        if let Some(attributes) = self.attr(node, "attributes") {
            self.emit(&crate::decode::encode_attribute_comment(attributes))?;
        }
        Ok(())
    }

    fn spelled_out(&mut self, node: usize, value: &str) -> Result<(), Uncovered> {
        let mut at = 0;
        while at < value.len() {
            at += self.character(node, at, &value[at..])?;
        }
        Ok(())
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

/// The tag names that begin an HTML block that may interrupt a paragraph
/// (CommonMark 0.31.2, start condition 6), and the four of condition 1.
const HTML_BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "pre",
    "script",
    "search",
    "section",
    "style",
    "summary",
    "table",
    "tbody",
    "td",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];

/// Whether `after` (the text after a `<`) begins an HTML block at the start
/// of a line, with no closing `>` needed: a comment, declaration, instruction,
/// or one of the block tags.
fn html_block_start(after: &str) -> bool {
    if after.starts_with(['!', '?']) {
        return true;
    }
    let tag = after.strip_prefix('/').unwrap_or(after);
    let name: String = tag
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    HTML_BLOCKS.contains(&name.as_str())
        && matches!(
            tag[name.len()..].chars().next(),
            None | Some(' ' | '\t' | '>' | '/' | '\n')
        )
}

/// What is already written when a character of text is about to be.
struct Before<'a> {
    /// The current line's content so far, after its containers' markers and
    /// indentation: empty where the character would begin a block.
    since: &'a str,
    /// The whole of the current line so far.
    line: &'a str,
    /// Whether the character is the first of its text, so that what is
    /// written before it is not text.
    joins: bool,
    /// Whether the text's next sibling begins with `[`.
    bracket_next: bool,
    /// Whether the text comes right after a link or some opaque text, where
    /// a `{` would open attributes for it.
    after_link: bool,
    /// Whether something is written after the text on its line, besides what
    /// is in it: a node after it, or the closing delimiter of what it is in.
    more: bool,
    /// Whether the character is in a link's text.
    in_link: bool,
    /// Whether the character is in a heading's text.
    in_heading: bool,
}

fn is_space(c: Option<char>) -> bool {
    c.is_none_or(char::is_whitespace)
}

fn word(c: Option<char>) -> bool {
    c.is_some_and(char::is_alphanumeric)
}

/// Whether the character `c`, the first of `left` (the rest of the text it is
/// in), has to be written with a backslash for the text to mean what it does:
/// whether, written as itself, it could be read as markup. It is a rule of
/// the writer (`commonmark-2`). It is conservative where what follows `left`
/// (an inline node, the end of the block) decides, and escapes nothing that
/// couldn't be read as markup where it stands.
fn needs_escape(before: &Before, c: char, left: &str) -> bool {
    if !c.is_ascii_punctuation() {
        return false;
    }
    let rest = &left[c.len_utf8()..];
    let next = rest.chars().next();
    // A parser may take a space of Unicode's for indentation.
    let at_start = before
        .since
        .trim_start_matches(char::is_whitespace)
        .is_empty();
    // The end of the text isn't the end of the line: an inline node or the
    // line's end follows, and which is not known here.
    let eol = rest.is_empty();
    let ends = eol && before.more;
    let blank_next = next.is_some_and(char::is_whitespace);
    match c {
        '\\' => match next {
            Some(n) => n.is_ascii_punctuation() || n == '\n' || n == '\r',
            None => before.more,
        },
        '`' => true,
        '*' | '_' => {
            if at_start && ((c == '*' && (blank_next || eol)) || thematic(c, before.line, left)) {
                return true;
            }
            // Next to a delimiter that isn't text, it is one run with it.
            if before.joins && before.since.ends_with(c) {
                return true;
            }
            // The run of this character that this one is in.
            let first = before.since.trim_end_matches(c);
            let before_run = if first.is_empty() && !before.since.is_empty() || at_start {
                None
            } else {
                first.chars().next_back()
            };
            let after_run = rest.trim_start_matches(c);
            if after_run.is_empty() && before.more {
                return true;
            }
            let after = after_run.chars().next();
            let neutral = (is_space(before_run) && is_space(after))
                || (c == '_' && word(before_run) && word(after));
            !neutral
        }
        '[' => true,
        ']' => before.in_link,
        // What could be a tag or an autolink: a `<` that touches what comes
        // after it, and whose `>` is there or may come with the next node.
        '<' if at_start && html_block_start(rest) => true,
        '<' => {
            !rest.is_empty()
                && !blank_next
                && (rest.contains('>') || (before.more && !rest.contains(char::is_whitespace)))
                || ends
        }
        '>' => at_start,
        '&' => reference(left).is_some(),
        '{' => before.joins && before.after_link,
        '!' => ends && before.bracket_next,
        // A run of them ending an ATX heading is its closing sequence.
        '#' if before.in_heading
            && before.since.ends_with([' ', '\t'])
            && rest.chars().all(|h| h == '#') =>
        {
            true
        }
        '#' => {
            at_start && {
                let hashes = left.chars().take_while(|&h| h == '#').count();
                hashes <= 6 && is_space(left[hashes..].chars().next())
            }
        }
        '-' | '+' => at_start && (blank_next || eol || (c == '-' && only(c, left))),
        '=' => at_start && only(c, left),
        '~' => at_start && left.starts_with("~~~"),
        '.' | ')' => {
            let digits = before.since;
            !digits.is_empty()
                && digits.len() <= 9
                && digits.bytes().all(|b| b.is_ascii_digit())
                && (blank_next || eol)
        }
        _ => false,
    }
}

/// Whether the rest of the line from `left` is only `c` and spaces, as a
/// setext underline is.
fn only(c: char, left: &str) -> bool {
    line_of(left).chars().all(|l| l == c || l.is_whitespace())
}

/// Whether the rest of the line is a thematic break of `c`.
fn thematic(c: char, line: &str, left: &str) -> bool {
    // What the line has before the text counts: a list marker is one of the
    // characters of a break.
    let line = line.trim_start_matches(['>', ' ', '\t']);
    let whole = format!("{line}{}", line_of(left));
    let breaks = |text: &str| {
        text.chars().all(|l| l == c || l.is_whitespace())
            && text.chars().filter(|&l| l == c).count() >= 3
    };
    breaks(&whole) || breaks(line_of(left))
}

/// The character reference `text` begins with, if it begins with one.
fn reference(text: &str) -> Option<&str> {
    let body = text.strip_prefix('&')?;
    let end = body.find(';').filter(|&end| (1..=32).contains(&end))?;
    let name = &body[..end];
    let name = name.strip_prefix('#').unwrap_or(name);
    let reference = &text[..end + 2];
    (name.chars().all(|c| c.is_ascii_alphanumeric())
        && crate::decode::decode_entities(reference) != reference)
        .then_some(reference)
}
