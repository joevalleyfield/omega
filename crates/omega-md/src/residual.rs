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
use std::fmt;

use omega_core::{Embed, Kind, Tree};
use omega_style::{Config, Format, Value as Set};

use crate::{Flavor, Panache};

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
        }
    }
}

/// What the source did at a choice. Each variant is checked when it is read;
/// none holds document text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Flag(bool),
    Count(usize),
    /// One of a choice's fixed set of spellings.
    Name(&'static str),
    /// Spaces and tabs, and in [`Choice::LinePrefix`] and
    /// [`Choice::BlankLine`] also `>`.
    Layout(String),
    /// A thematic break: three or more of one of `-`, `*` and `_`.
    Rule(String),
    /// A character reference, such as `&amp;`.
    Reference(String),
    /// A list item's number as written, leading zeros included.
    Number(String),
}

impl Value {
    /// The bytes the value takes in the text: a measure of the residual's
    /// size that leaves out what a stored form would spend naming the place.
    pub fn size(&self) -> usize {
        match self {
            Self::Flag(_) => 1,
            Self::Count(n) => n.to_string().len(),
            Self::Name(s) => s.len(),
            Self::Layout(s) | Self::Rule(s) | Self::Reference(s) | Self::Number(s) => s.len(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Flag(flag) => f.write_str(if *flag { "yes" } else { "no" }),
            Self::Count(n) => write!(f, "{n}"),
            Self::Name(s) => write!(f, "{s:?}"),
            Self::Layout(s) | Self::Rule(s) | Self::Reference(s) | Self::Number(s) => {
                write!(f, "{s:?}")
            }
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

impl Residual {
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

/// Why a document has no residual yet: the walk doesn't write something in
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncovered {
    /// The line it was found on, counted from 1.
    pub line: usize,
    pub reason: String,
}

impl fmt::Display for Uncovered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.reason)
    }
}

/// A residual, with the line each entry is on for reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub meaning: Vec<(usize, Kind, BTreeMap<String, String>)>,
    pub residual: Residual,
    /// `(line, choice, value)` for each entry, in text order.
    pub entries: Vec<(usize, Choice, Value)>,
}

/// Read `source` under `style`: its meaning, and what the style doesn't
/// predict.
///
/// # Errors
///
/// Returns [`Uncovered`] if the style isn't a CommonMark one, or the document
/// has something the walk doesn't write.
pub fn residual(source: &str, style: &Config) -> Result<Reading, Uncovered> {
    check_style(style)?;
    let tree: Tree = Panache::new(Flavor::CommonMark).embed(source);
    let meaning = tree.semantic(source);
    let mut walk = Walk::new(&meaning, style, Some(source), Vec::new());
    walk.entries.resize(meaning.len(), BTreeMap::new());
    walk.document()?;
    if walk.out.len() != source.len() {
        return Err(walk.fail("text is left over after the last construct"));
    }
    let mut at: Vec<(usize, Choice, Value)> = walk.noted;
    at.sort_by_key(|entry| entry.0);
    Ok(Reading {
        residual: Residual {
            nodes: walk.entries,
        },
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
    /// Something that begins with these spaces and tabs.
    Blanks(&'t str),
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
    noted: Vec<(usize, Choice, Value)>,
    frames: Vec<Frame>,
    /// How many places each node has had so far, per choice.
    places: BTreeMap<(usize, Choice), usize>,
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

/// The start of `line` that could be container prefix, with at most `quotes`
/// `>` in it.
fn prefix_of(line: &str, quotes: usize) -> &str {
    let mut seen = 0;
    run(line, |c| {
        seen += usize::from(c == '>');
        blank(c) || (c == '>' && seen <= quotes)
    })
}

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
            noted: Vec::new(),
            frames: Vec::new(),
            places: BTreeMap::new(),
        }
    }

    fn kind(&self, node: usize) -> &'a Kind {
        &self.meaning[node].1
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
                self.entries[node].insert((choice, at), seen.clone());
                self.noted.push((self.line(), choice, seen.clone()));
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
        let value = self.choose(node, choice, Value::Layout(predicted.to_owned()), |rest| {
            Some(Value::Layout(run(rest, blank).to_owned()))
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
                // The whole line ends in the content.
                Next::Line(content) => {
                    let prefix = line.strip_suffix(content)?;
                    (prefix_of(prefix, quotes) == prefix).then_some(prefix)?
                }
                Next::Blanks(blanks) => prefix_of(line, quotes).strip_suffix(blanks)?,
            };
            Some(Value::Layout(prefix.to_owned()))
        })?;
        let Value::Layout(prefix) = value else {
            return Err(self.fail("a kept value of the wrong type"));
        };
        self.emit(&prefix)?;
        for at in 0..self.frames.len() {
            match self.frames[at].clone() {
                Frame::Quote { node, open: false } => {
                    self.emit(">")?;
                    if self.flag(node, Choice::QuoteSpace, true, |r| r.starts_with(' '))? {
                        self.emit(" ")?;
                    }
                    self.frames[at] = Frame::Quote { node, open: true };
                }
                Frame::Item {
                    node,
                    open: false,
                    marker,
                    task,
                    ..
                } => {
                    self.emit(&marker)?;
                    let predicted = self.number_set("spaces-after-list-marker");
                    let spaces = self.styled_count(node, Choice::MarkerSpaces, predicted, |r| {
                        run(r, |c| c == ' ').len()
                    })?;
                    self.emit(&" ".repeat(spaces))?;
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
                        width: marker.len() + spaces.max(1),
                        marker,
                        task,
                    };
                }
                _ => {}
            }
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
            Kind::BlockQuote => {
                if self.children[node].is_empty() {
                    return Err(self.fail("an empty block quote"));
                }
                self.frames.push(Frame::Quote { node, open: false });
                self.blocks(node, false)?;
                self.frames.pop();
                Ok(())
            }
            Kind::CodeBlock => self.code_block(node),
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
            Kind::Opaque { .. } => self.opaque_block(node),
            Kind::Math => Err(self.fail("math")),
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
        let form = self.styled(node, Choice::HeadingForm, &["atx", "setext"], |rest| {
            Some(if rest.starts_with('#') {
                "atx"
            } else {
                "setext"
            })
        })?;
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

    fn code_block(&mut self, node: usize) -> Result<(), Uncovered> {
        let value = self.attr(node, "value").unwrap_or_default();
        let language = self.attr(node, "language");
        self.start_line(node, 0, Next::Text)?;
        let form = self.styled(
            node,
            Choice::CodeBlockForm,
            &["backtick-fence", "tilde-fence", "indented"],
            |rest| {
                Some(if rest.starts_with("```") {
                    "backtick-fence"
                } else if rest.starts_with("~~~") {
                    "tilde-fence"
                } else {
                    "indented"
                })
            },
        )?;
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
                    self.space(node, Choice::CodeIndent, "    ")?;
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
            self.space(node, Choice::FenceSpace, "")?;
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

    fn inline(&mut self, block: usize, node: usize) -> Result<(), Uncovered> {
        match self.kind(node) {
            Kind::Text => {
                let value = self.attr(node, "value").unwrap_or_default();
                self.text(node, value)
            }
            Kind::Emphasis => {
                let mark = self.styled(node, Choice::Emphasis, &["*", "_"], |rest| {
                    ["*", "_"].into_iter().find(|m| rest.starts_with(m))
                })?;
                self.emit(mark)?;
                self.inlines(block, node)?;
                self.emit(mark)
            }
            Kind::Strong => {
                let mark = self.styled(node, Choice::Strong, &["**", "__"], |rest| {
                    ["**", "__"].into_iter().find(|m| rest.starts_with(m))
                })?;
                self.emit(mark)?;
                self.inlines(block, node)?;
                self.emit(mark)
            }
            Kind::HardBreak => {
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
                self.line_ending(node)?;
                self.start_line(node, 0, Next::Text)
            }
            Kind::InlineCode => {
                let value = self.attr(node, "value").unwrap_or_default();
                self.code_span(node, value)
            }
            Kind::Link => self.link(block, node),
            Kind::Opaque { .. } => {
                let Some(raw) = self.attr(node, "raw") else {
                    return Err(self.fail("opaque text with no meaning of its own"));
                };
                for (i, line) in raw.split('\n').enumerate() {
                    let line = line.strip_suffix('\r').unwrap_or(line);
                    if i > 0 {
                        self.line_ending(node)?;
                        self.start_line(node, 0, Next::Text)?;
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
                self.start_line(node, 0, Next::Text)?;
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
        let plain = Value::Flag(false);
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
                rest.starts_with(c).then(|| plain.clone())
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
        let needed = value.starts_with('`') || value.ends_with('`');
        let padded = self.flag(node, Choice::CodePadding, needed, |rest| {
            // Padded content doesn't follow the backticks at once, even
            // where it begins with a space of its own.
            rest.starts_with(' ') && !rest.starts_with(value.split('\n').next().unwrap_or(value))
        })?;
        if padded {
            self.emit(" ")?;
        }
        for (at, c) in value.char_indices() {
            // A line break can reach the value as itself or as a space.
            if c == '\n' {
                self.line_ending(node)?;
                self.code_line(node, &value[at + 1..])?;
                continue;
            }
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
                    self.code_line(node, &value[at + 1..])?;
                    continue;
                }
            }
            self.emit(c.encode_utf8(&mut [0; 4]))?;
        }
        if padded {
            self.emit(" ")?;
        }
        self.emit(&"`".repeat(ticks))
    }

    /// Begin a line inside a code span, whose leading spaces are content.
    fn code_line(&mut self, node: usize, left: &str) -> Result<(), Uncovered> {
        self.start_line(node, 0, Next::Blanks(run(left, blank)))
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
            self.emit(" ")?;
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
        self.emit(")")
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
