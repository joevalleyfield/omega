//! Embedding into Ω's stage 0 semantic tree (README, "The model" and
//! "AsciiDoc (proposed)"), read off the stage 0 CST.
//!
//! The CST's blocks that Ω's common vocabulary names become semantic nodes;
//! everything else is an opaque node over its source, named by its CST kind
//! (`Opaque:adoc:TABLE`), carried exactly and never interpreted (law L8).
//! The rules are conservative on purpose: where AsciiDoc's meaning depends on
//! something this stage doesn't read, the construct is opaque rather than
//! guessed (decision record: `tasks/closed/261220-omega-adoc-sem.md`).
//!
//! - **Sections**: the level is the title's marker count (`==` is 2), or
//!   for a two-line title its underline's character (`=` 1, `-` 2, `~` 3,
//!   `^` 4, `+` 5, as Ω's fork of the parser reads it), and a
//!   document title (`= T` in the header) is a level-1 section that holds
//!   the rest of the document up to the next level-1 section (README,
//!   "Levels"). The header's other lines (author, revision, attribute
//!   entries) are one `HEADER` opaque after the title. Block attribute and
//!   anchor lines above a section title (`[[id]]`, `[appendix]`) are a
//!   `BLOCK_ATTRIBUTES` opaque just before the section, as rST's label
//!   targets are. A block between two sections, such as a directive line, is
//!   in the first one, since only a title ends a section.
//! - **A two-line heading the parser did not read as one** (a safety net
//!   since the fork reads them; none is known): from the top-level block
//!   that holds it to the end of the document, the text is one
//!   `TWO_LINE_HEADING` opaque, so no structure the parser got wrong is
//!   reported (see [`two_line_heading`]).
//! - **Inline content**: text where no inline construct can start in it
//!   (see [`plain`]); otherwise the parser's inline tree read into Ω's inline
//!   kinds, with the constructs Ω doesn't read as inline opaques (see
//!   [`crate::inline`]); and where that reading fails, one `INLINE` opaque.
//! - **Leaf blocks** with block attribute or title lines (`[%hardbreaks]`,
//!   `.Title`), or with a directive line inside, are opaque whole, because
//!   those lines can change what the content means. The exception is a
//!   listing's lone `[source,LANG]` line, which is its `language`.
//! - **Code blocks**: `----` listings, ```` ``` ```` fences with a language,
//!   `....` literal blocks and indented literal paragraphs, when no line has
//!   a tab, trailing whitespace or a callout, and the content neither starts
//!   nor ends with a blank line (what Asciidoctor does there is not
//!   measured, so such blocks stay opaque).
//! - **Lists**: bullet lists (one marker throughout; `[x]`, `[*]` and `[ ]`
//!   checkboxes become `task`) and ordered lists numbered `.` or from `1.`.
//!   Callout and other numbered lists, and lists with attribute lines or a
//!   directive line between items, are opaque. Anchor lines above a list are
//!   an opaque before it. List continuation lines (`+`) are trivia.
//! - **Description lists** with one marker throughout are definition lists; an
//!   entry with nothing after its marker shares the next one's text.
//! - **Block quotes**: `____` delimited, with no attribute line.
//! - **Directive lines** are `DIRECTIVE` opaques where they stand between
//!   blocks.

// Span lists (`vec![start..end]`) are lists of ranges by design.
#![allow(clippy::single_range_in_vec_init)]

use std::fmt::Write as _;
use std::ops::Range;

use omega_core::{Block, Embed, Kind, NodeId, Reading, Tree};
use rowan::NodeOrToken;

use crate::inline::{self, Piece, Seed};
use crate::pass::{self, Line};
use crate::{Adoc, SyntaxKind, SyntaxNode, SyntaxToken};

type Element = NodeOrToken<SyntaxNode, SyntaxToken>;

/// The opaque kind of the region a two-line heading leaves unread.
pub const TWO_LINE_HEADING: &str = "TWO_LINE_HEADING";

impl Embed for Adoc {
    fn format(&self) -> &'static str {
        "adoc"
    }

    fn read(&self, source: &str) -> Reading {
        let cst = crate::parse(source);
        let mut embedder = Embedder {
            source,
            lines: pass::lines(source, 0),
            tree: Tree::new(source.len()),
            inlines: !inline::sets_inline_attribute(source),
        };
        embedder.document(&cst);
        Reading {
            tree: embedder.tree,
            blocks: cst.children_with_tokens().map(|e| block(&e)).collect(),
            definitions: String::new(),
        }
    }
}

/// A top-level CST element as the core compares it: its text, and its kinds
/// and token texts without positions (as in `omega-rst`).
fn block(element: &Element) -> Block {
    let mut block = Block {
        text: String::new(),
        shape: String::new(),
    };
    describe(element, &mut block);
    block
}

fn describe(element: &Element, into: &mut Block) {
    match element {
        NodeOrToken::Node(node) => {
            into.shape.push('(');
            into.shape.push(kind_mark(node.kind() as u16));
            for child in node.children_with_tokens() {
                describe(&child, into);
            }
            into.shape.push(')');
        }
        NodeOrToken::Token(token) => {
            into.text.push_str(token.text());
            into.shape.push(kind_mark(token.kind() as u16));
            let _ = write!(into.shape, "{}:", token.text().len());
            into.shape.push_str(token.text());
        }
    }
}

fn kind_mark(kind: u16) -> char {
    char::from_u32(0xF_0000 + u32::from(kind)).expect("a private-use character")
}

fn range(element: &Element) -> Range<usize> {
    let r = element.text_range();
    usize::from(r.start())..usize::from(r.end())
}

fn node_range(node: &SyntaxNode) -> Range<usize> {
    let r = node.text_range();
    usize::from(r.start())..usize::from(r.end())
}

/// One block-level item of a container: a CST node, or a run of text no
/// node claimed.
#[derive(Debug, Clone)]
enum Item {
    Node(SyntaxNode),
    Text(Range<usize>),
}

impl Item {
    fn range(&self) -> Range<usize> {
        match self {
            Item::Node(node) => node_range(node),
            Item::Text(range) => range.clone(),
        }
    }
}

/// `(marker count, title text)` for a single-line section title: one to six
/// `=` or `#`, whitespace, the text, and optionally the same markers again
/// after whitespace. The text range is relative to `line`.
fn single_line_title(line: &str) -> Option<(usize, Range<usize>)> {
    let marker = line.chars().next().filter(|c| matches!(c, '=' | '#'))?;
    let count = line.bytes().take_while(|&b| b == marker as u8).count();
    if count > 6 {
        return None;
    }
    let rest = &line[count..];
    let gap = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    if gap == 0 {
        return None;
    }
    let start = count + gap;
    let mut text = line[start..].trim_end_matches([' ', '\t']);
    if let Some(stripped) = text.strip_suffix(&line[..count])
        && stripped.ends_with([' ', '\t'])
    {
        text = stripped.trim_end_matches([' ', '\t']);
    }
    (!text.is_empty()).then(|| (count, start..start + text.len()))
}

/// A two-line title, `title` over `under`, by Asciidoctor's rule as Ω's fork
/// of the parser applies it: the underline is one repeated `=` `-` `~` `^`
/// `+` (levels 1 to 5 here, counted as the one-line marker count), at most
/// one character longer or shorter than the title, which starts with no `.`
/// and holds an alphanumeric character. Returns the level and the title
/// text's range in `title`.
fn two_line_title(title: &str, under: &str) -> Option<(usize, Range<usize>)> {
    let t = title.trim_end_matches([' ', '\t']);
    let u = under.trim_end_matches([' ', '\t']);
    let ch = u.chars().next()?;
    let level = ['=', '-', '~', '^', '+'].iter().position(|&c| c == ch)? + 1;
    if !uniform(u, ch, 1)
        || t.chars().count().abs_diff(u.chars().count()) > 1
        || t.starts_with(['.', ' ', '\t'])
        || t.starts_with("//")
        || attribute_or_title_line(t)
        || !t.chars().any(char::is_alphanumeric)
    {
        return None;
    }
    Some((level, 0..t.len()))
}

/// Whether `text` (a paragraph's or title's, possibly several lines) holds
/// nothing AsciiDoc's inline substitutions could change, so its `Text` value
/// is its characters: letters, digits, spaces, a few punctuation marks
/// that start no inline construct, and any other non-ASCII character; and
/// none of the replacements (`--`, `...`, `(C)`, `(R)`, `(TM)`, `->`, `=>`),
/// autolinks (`://`, `mailto:`), index terms (`((`) or comment lines. The
/// apostrophe is left out because Asciidoctor makes it typographic between
/// letters.
pub(crate) fn plain(text: &str) -> bool {
    const SAFE: &str = ".,;:!?()/-=%$\"|";
    const REPLACED: [&str; 10] = [
        "--", "...", "(C)", "(R)", "(TM)", "->", "=>", "://", "mailto:", "((",
    ];
    text.split('\n').all(|line| {
        let line = line.strip_suffix('\r').unwrap_or(line);
        !line.trim_start_matches([' ', '\t']).starts_with("//")
            && line.chars().all(|c| {
                c.is_alphanumeric()
                    || c == ' '
                    || c == '\t'
                    || SAFE.contains(c)
                    || (!c.is_ascii() && !c.is_control())
            })
    }) && !REPLACED.iter().any(|r| text.contains(r))
}

/// A `Text` value by the shared conventions: soft breaks as `\n`, each line
/// without its indentation and trailing whitespace, the whole trimmed.
fn text_value(text: &str) -> String {
    let lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.trim_matches([' ', '\t', '\r']))
        .collect();
    lines.join("\n").trim().to_owned()
}

/// Whether a line opens a block with attributes, an anchor or a title.
fn attribute_or_title_line(content: &str) -> bool {
    let content = content.trim_end_matches([' ', '\t']);
    (content.starts_with('[') && content.ends_with(']'))
        || (content.starts_with('.')
            && content
                .chars()
                .nth(1)
                .is_some_and(|c| !matches!(c, '.' | ' ' | '\t')))
}

/// A line of one repeated character, at least `min` long.
fn uniform(content: &str, ch: char, min: usize) -> bool {
    content.len() >= min && content.chars().all(|c| c == ch)
}

/// A callout mark in a verbatim line: `<1>`, `<.>`, or `<!--1-->`.
fn has_callout(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.iter().enumerate().any(|(i, &b)| {
        b == b'<' && {
            let rest = &line[i + 1..];
            let rest = rest.strip_prefix("!--").unwrap_or(rest);
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            let after = &rest[digits..];
            (digits > 0 || after.starts_with('.'))
                && (after.starts_with('>')
                    || after.starts_with("-->")
                    || after.starts_with(".>")
                    || after.starts_with(".-->"))
        }
    })
}

/// Kinds whose lines are verbatim: a line inside one is no heading.
const VERBATIM: [SyntaxKind; 6] = [
    SyntaxKind::LISTING_BLOCK,
    SyntaxKind::LITERAL_BLOCK,
    SyntaxKind::PASS_BLOCK,
    SyntaxKind::COMMENT_BLOCK,
    SyntaxKind::STEM_BLOCK,
    SyntaxKind::TABLE,
];

/// The start of the first line that, with the line after it, is a two-line
/// heading by Asciidoctor's test (the underline one repeated character of
/// `=` `-` `~` `^` `+`, at most one character longer or shorter than a
/// title that contains a word character and starts with no `.`), outside
/// the inside of a verbatim block, not a block attribute line or a comment,
/// not over the closing delimiter of a block around it, and not already a
/// section or document title in the CST. The unmodified parser read such a
/// heading as a paragraph and let its underline open a delimited block; Ω's
/// fork reads it as a title, so this finds only a heading the parser and
/// this rule disagree on, and the CST is trusted only up to it
/// (`tasks/closed/261220-omega-adoc-stage-0.md`, `tasks/closed/261220-asciidoc-parser-fork.md`).
pub(crate) fn two_line_heading(cst: &SyntaxNode, source: &str, lines: &[Line]) -> Option<usize> {
    lines.windows(2).find_map(|pair| {
        let (title, under) = (pair[0], pair[1]);
        let t = title.content(source).trim_end_matches([' ', '\t']);
        let u = under.content(source).trim_end_matches([' ', '\t']);
        let ch = u.chars().next()?;
        if !matches!(ch, '=' | '-' | '~' | '^' | '+') || !uniform(u, ch, 1) {
            return None;
        }
        let (t_len, u_len) = (t.chars().count(), u.chars().count());
        if t_len.abs_diff(u_len) > 1
            || t.starts_with('.')
            || t.trim_start().starts_with("//")
            || attribute_or_title_line(t)
            || pass::is_directive(t)
            || !t.chars().any(|c| c.is_alphanumeric() || c == '_')
        {
            return None;
        }
        let inner = innermost(cst, title.start);
        // A title line is a direct child of its section or of the header.
        if matches!(inner.kind(), SyntaxKind::SECTION | SyntaxKind::HEADER) {
            return None;
        }
        let verbatim = inner.ancestors().find(|n| VERBATIM.contains(&n.kind()));
        if let Some(block) = verbatim
            && node_range(&block).start < title.start
        {
            return None;
        }
        // An underline that closes a block around the title is its closing
        // delimiter: Asciidoctor reads a delimited block's lines up to it
        // before it looks for titles among them.
        let closes = inner.ancestors().any(|n| {
            let r = node_range(&n);
            n.kind() != SyntaxKind::DOCUMENT
                && r.start < title.start
                && (r.end == under.content_end || r.end == under.end)
        });
        (!closes).then_some(title.start)
    })
}

/// The innermost node whose range holds `offset`.
fn innermost(cst: &SyntaxNode, offset: usize) -> SyntaxNode {
    let mut node = cst.clone();
    loop {
        let next = node.children().find(|c| {
            let r = node_range(c);
            r.start <= offset && offset < r.end
        });
        match next {
            Some(child) => node = child,
            None => return node,
        }
    }
}

struct Embedder<'s> {
    source: &'s str,
    lines: Vec<Line>,
    tree: Tree,
    /// Whether inline structure is read: not in a document that sets an
    /// attribute changing inline reading ([`inline::INLINE_ATTRIBUTES`]).
    inlines: bool,
}

impl Embedder<'_> {
    fn opaque(&mut self, parent: NodeId, kind: &str, range: Range<usize>) -> NodeId {
        let range = self.trimmed(range);
        self.tree.push(
            parent,
            Kind::Opaque {
                format: "adoc",
                kind: kind.to_owned(),
            },
            vec![range],
        )
    }

    fn opaque_node(&mut self, parent: NodeId, node: &SyntaxNode) {
        self.opaque(parent, &format!("{:?}", node.kind()), node_range(node));
    }

    /// `range` without whitespace and line endings at either end (all of it
    /// if that leaves nothing).
    fn trimmed(&self, range: Range<usize>) -> Range<usize> {
        let text = &self.source[range.clone()];
        let ws = [' ', '\t', '\r', '\n'];
        let lead = text.len() - text.trim_start_matches(ws).len();
        let body = text[lead..].trim_end_matches(ws).len();
        if body == 0 {
            return range;
        }
        range.start + lead..range.start + lead + body
    }

    fn line_at(&self, offset: usize) -> Line {
        let i = self.lines.partition_point(|l| l.end <= offset);
        self.lines[i.min(self.lines.len().saturating_sub(1))]
    }

    /// The lines that start inside `range`.
    fn lines_in(&self, range: &Range<usize>) -> Vec<Line> {
        let from = self.lines.partition_point(|l| l.start < range.start);
        let to = self.lines.partition_point(|l| l.start < range.end);
        self.lines[from..to].to_vec()
    }

    /// The block-level items of `node` past `from`: child nodes (blank lines
    /// left out, a preamble's blocks spliced in) and runs of text no child
    /// claims, except the text tokens `skip` accepts.
    fn items(&self, node: &SyntaxNode, from: usize, skip: &dyn Fn(&str) -> bool) -> Vec<Item> {
        let mut out = Vec::new();
        let mut pending: Option<Range<usize>> = None;
        let flush = |pending: &mut Option<Range<usize>>, out: &mut Vec<Item>| {
            if let Some(run) = pending.take() {
                out.push(Item::Text(run));
            }
        };
        for element in node.children_with_tokens() {
            let r = range(&element);
            if r.start < from {
                continue;
            }
            match element {
                NodeOrToken::Node(child) => {
                    flush(&mut pending, &mut out);
                    match child.kind() {
                        SyntaxKind::BLANK_LINE => {}
                        SyntaxKind::PREAMBLE => out.extend(self.items(&child, from, skip)),
                        _ => out.push(Item::Node(child)),
                    }
                }
                NodeOrToken::Token(token) => {
                    // A lone carriage return at a line's end is whitespace to
                    // Asciidoctor, which strips each line's end.
                    let text = token.text();
                    if token.kind() == SyntaxKind::TEXT && !text.trim().is_empty() && !skip(text) {
                        pending = Some(pending.map_or(r.clone(), |p| p.start..r.end));
                    }
                }
            }
        }
        flush(&mut pending, &mut out);
        out
    }

    /// Where a block that isn't a section goes among `parent`'s children: in
    /// the innermost section that is still open there, since no block closes
    /// a section and only the next title does. The parser ends a section with
    /// its last block, so a directive line after that, or the attribute lines
    /// above the next title, come beside it. The sections grow to `end`.
    fn open_section(&mut self, parent: NodeId, end: usize) -> NodeId {
        let mut at = parent;
        while let Some(&last) = self.tree.node(at).children.last()
            && matches!(self.tree.node(last).kind, Kind::Section { .. })
        {
            let end = end.max(self.tree.node(last).extent().end);
            self.tree.set_end(last, end);
            at = last;
        }
        at
    }

    fn emit(&mut self, parent: NodeId, items: &[Item]) {
        for item in items {
            let parent = match item {
                Item::Node(node) if node.kind() == SyntaxKind::SECTION => parent,
                _ => self.open_section(parent, item.range().end),
            };
            match item {
                Item::Node(node) => self.block(parent, node),
                Item::Text(range) => {
                    self.opaque(parent, "TEXT", range.clone());
                }
            }
        }
    }

    fn document(&mut self, cst: &SyntaxNode) {
        let root = self.tree.root();
        let items = self.items(cst, 0, &|_| false);
        let cut = two_line_heading(cst, self.source, &self.lines);
        // The first item the unread region starts at.
        let cut_at = cut.map_or(items.len(), |c| {
            items
                .iter()
                .position(|i| i.range().end > c)
                .unwrap_or(items.len())
        });
        let end_of = |items: &[Item]| items.last().map(|i| i.range().end);

        let mut rest: &[Item] = &items;
        let mut title_section = None;
        if cut_at > 0
            && let Some(Item::Node(header)) = items.first()
            && header.kind() == SyntaxKind::HEADER
        {
            rest = &items[1..];
            // The title section holds what follows up to the first level-1
            // section, or everything if the unread region starts before it.
            let level_one = rest
                .iter()
                .position(|i| self.section_level(i) == Some(1))
                .unwrap_or(rest.len());
            let inside = if cut_at - 1 < level_one {
                rest.len()
            } else {
                level_one
            };
            let end = end_of(&rest[..inside]).unwrap_or(node_range(header).end);
            title_section = self.header(root, header, end).map(|s| (s, inside));
        }
        let cut_in_rest = cut_at.saturating_sub(items.len() - rest.len());
        for (i, item) in rest.iter().enumerate() {
            let parent = match title_section {
                Some((section, inside)) if i < inside => section,
                _ => root,
            };
            if cut.is_some() && i == cut_in_rest {
                let end = end_of(rest).expect("an item");
                let parent = self.open_section(parent, end);
                self.opaque(parent, TWO_LINE_HEADING, item.range().start..end);
                break;
            }
            self.emit(parent, std::slice::from_ref(item));
        }
    }

    /// A section's level by its title's marker count.
    fn section_level(&self, item: &Item) -> Option<usize> {
        let Item::Node(node) = item else { return None };
        if node.kind() != SyntaxKind::SECTION {
            return None;
        }
        self.title_line(node).map(|(_, level, _, _)| level)
    }

    /// The header: a document title becomes a level-1 section over
    /// `title start..end`, with its other lines opaque. Returns the section.
    fn header(&mut self, parent: NodeId, header: &SyntaxNode, end: usize) -> Option<NodeId> {
        let range = node_range(header);
        let lines = self.lines_in(&range);
        // The title, its text, and how many lines it takes.
        let title = lines.iter().enumerate().find_map(|(i, line)| {
            let content = line.content(self.source);
            if let Some((1, text)) = single_line_title(content) {
                return Some((i, text, 1));
            }
            let under = lines.get(i + 1)?.content(self.source);
            match two_line_title(content, under) {
                Some((1, text)) => Some((i, text, 2)),
                _ => None,
            }
        });
        let Some((t, text, taken)) = title else {
            self.opaque(parent, "HEADER", range);
            return None;
        };
        let line = lines[t];
        if t > 0 {
            self.opaque(parent, "HEADER", range.start..line.start);
        }
        let section = self
            .tree
            .push(parent, Kind::Section { level: 1 }, vec![line.start..end]);
        self.title(section, line.start + text.start..line.start + text.end);
        if let Some(next) = lines.get(t + taken)
            && !self.source[next.start..range.end].trim().is_empty()
        {
            self.opaque(section, "HEADER", next.start..range.end);
        }
        Some(section)
    }

    fn title(&mut self, section: NodeId, text: Range<usize>) {
        let title = self.tree.push(section, Kind::Title, vec![text.clone()]);
        self.inline(title, text);
    }

    /// Text where it is [`plain`], else the inline reading
    /// ([`crate::inline`]), else one `INLINE` opaque.
    fn inline(&mut self, parent: NodeId, range: Range<usize>) {
        let range = self.trimmed(range);
        let text = &self.source[range.clone()];
        if text.trim().is_empty() {
            return;
        }
        if plain(text) {
            let id = self.tree.push(parent, Kind::Text, vec![range]);
            self.tree.set_attr(id, "value", text_value(text));
            return;
        }
        let seed = Seed::new(self.source, &self.lines, range.clone());
        match self.inlines.then(|| inline::read(&seed.text)).flatten() {
            Some(pieces) => self.pieces(parent, &pieces, &seed),
            None => {
                self.opaque(parent, "INLINE", range);
            }
        }
    }

    /// The inline reading's pieces as nodes, their spans mapped from the
    /// seed back to the source.
    fn pieces(&mut self, parent: NodeId, pieces: &[Piece], seed: &Seed) {
        for piece in pieces {
            let span = piece.span();
            let span = seed.to_source(span.start)..seed.to_source(span.end);
            let (kind, children) = match piece {
                Piece::Text(value, _) => {
                    let id = self.tree.push(parent, Kind::Text, vec![span]);
                    self.tree.set_attr(id, "value", value.clone());
                    continue;
                }
                Piece::Code(value, _) => {
                    let id = self.tree.push(parent, Kind::InlineCode, vec![span]);
                    self.tree.set_attr(id, "value", value.clone());
                    continue;
                }
                Piece::Break(_) => {
                    self.tree.push(parent, Kind::HardBreak, vec![span]);
                    continue;
                }
                Piece::Opaque("IMAGE", _) if let Some(image) = self.image("image:", &span) => {
                    self.push_image(parent, image, span);
                    continue;
                }
                Piece::Opaque(kind, _) => {
                    self.tree.push(
                        parent,
                        Kind::Opaque {
                            format: "adoc",
                            kind: (*kind).to_owned(),
                        },
                        vec![span],
                    );
                    continue;
                }
                Piece::Strong(children, _) => (Kind::Strong, children),
                Piece::Emphasis(children, _) => (Kind::Emphasis, children),
                Piece::Link(_, children, _) => (Kind::Link, children),
            };
            let id = self.tree.push(parent, kind, vec![span]);
            if let Piece::Link(target, _, _) = piece {
                self.tree.set_attr(id, "target", target.clone());
            }
            self.pieces(id, children, seed);
        }
    }

    /// The address and text of the image macro at `at`, which begins with
    /// `name`, if they are what Asciidoctor shows: one with attributes, with
    /// something Asciidoctor replaces or marks up, or in a document that says
    /// where its images are, isn't read (README, "AsciiDoc (proposed)").
    fn image(&self, name: &str, at: &Range<usize>) -> Option<(String, String)> {
        let text = self.source[at.clone()].trim_end();
        let (target, text) = text.strip_prefix(name)?.split_once('[')?;
        let text = text.strip_suffix(']')?;
        let address = |c: char| c.is_ascii_alphanumeric() || "/:.-_?=%&~#@".contains(c);
        let plain = |c: char| c.is_alphanumeric() || " .:;!?/-_".contains(c);
        let marks = ["--", "..", "__", " _", "_ ", "://"];
        (!target.is_empty()
            && !target.starts_with(':')
            && target.chars().all(address)
            && text.chars().all(plain)
            && !text.starts_with('_')
            && !text.ends_with('_')
            && !marks.iter().any(|mark| text.contains(mark))
            && !self.source.contains("imagesdir"))
        .then(|| (target.to_owned(), omega_core::collapsed(text)))
    }

    fn push_image(&mut self, parent: NodeId, (target, text): (String, String), at: Range<usize>) {
        let id = self.tree.push(parent, Kind::Image, vec![at]);
        self.tree.set_attr(id, "target", target);
        if !text.is_empty() {
            self.tree.set_attr(id, "alt", text);
        }
    }

    fn block(&mut self, parent: NodeId, node: &SyntaxNode) {
        match node.kind() {
            SyntaxKind::MEDIA_BLOCK
                if let Some(image) = self.image("image::", &node_range(node)) =>
            {
                let at = node_range(node);
                let id = self.tree.push(parent, Kind::Paragraph, vec![at.clone()]);
                self.push_image(id, image, at);
            }
            SyntaxKind::PARAGRAPH => self.paragraph(parent, node, false),
            SyntaxKind::SECTION => self.section(parent, node),
            SyntaxKind::LIST => self.list(parent, node),
            SyntaxKind::LISTING_BLOCK | SyntaxKind::LITERAL_BLOCK => self.verbatim(parent, node),
            SyntaxKind::QUOTE_BLOCK => self.quote(parent, node),
            SyntaxKind::ADMONITION => self.admonition(parent, node),
            SyntaxKind::THEMATIC_BREAK => {
                let text = self.source[node_range(node)].trim();
                if matches!(text, "'''" | "---" | "***" | "- - -" | "* * *") {
                    self.tree
                        .push(parent, Kind::ThematicBreak, vec![node_range(node)]);
                } else {
                    self.opaque_node(parent, node);
                }
            }
            _ => self.opaque_node(parent, node),
        }
    }

    fn has_directive(node: &SyntaxNode) -> bool {
        node.descendants()
            .any(|n| n.kind() == SyntaxKind::DIRECTIVE)
    }

    /// A paragraph. `text` says that it is an entry's own text, whose
    /// indentation is layout and doesn't make it literal.
    fn paragraph(&mut self, parent: NodeId, node: &SyntaxNode, text: bool) {
        let range = node_range(node);
        let lines = self.lines_in(&(range.start..range.end));
        let first = self.line_at(range.start);
        let head = &self.source[range.start..first.content_end];
        if lines
            .iter()
            .all(|l| l.content(self.source).trim_start().starts_with("//"))
            && head.trim_start().starts_with("//")
        {
            self.opaque(parent, "COMMENT", range);
            return;
        }
        if Self::has_directive(node) || attribute_or_title_line(head) {
            self.opaque_node(parent, node);
            return;
        }
        if !text && range.start == first.start && head.starts_with([' ', '\t']) {
            self.literal_paragraph(parent, node);
            return;
        }
        let id = self.tree.push(parent, Kind::Paragraph, vec![range.clone()]);
        self.inline(id, range);
    }

    /// An indented paragraph: Asciidoctor's literal paragraph, a code block
    /// of its lines without their common indentation.
    fn literal_paragraph(&mut self, parent: NodeId, node: &SyntaxNode) {
        let range = node_range(node);
        let contents: Vec<&str> = self
            .lines_in(&range)
            .iter()
            .map(|l| l.content(self.source))
            .collect();
        let indent = contents
            .iter()
            .filter(|c| !c.trim().is_empty())
            .map(|c| c.len() - c.trim_start_matches(' ').len())
            .min()
            .unwrap_or(0);
        match code_value(contents.iter().map(|c| c.get(indent..).unwrap_or(""))) {
            Some(value) => {
                let id = self.tree.push(parent, Kind::CodeBlock, vec![range]);
                self.tree.set_attr(id, "value", value);
            }
            None => self.opaque_node(parent, node),
        }
    }

    /// A `----` listing, a ```` ``` ```` fence or a `....` literal block.
    fn verbatim(&mut self, parent: NodeId, node: &SyntaxNode) {
        let range = node_range(node);
        let lines = self.lines_in(&range);
        let contents: Vec<&str> = lines.iter().map(|l| l.content(self.source)).collect();
        let listing = node.kind() == SyntaxKind::LISTING_BLOCK;
        let mut language = None;
        let mut at = 0;
        if listing && let Some(first) = contents.first() {
            let first = first.trim_end_matches([' ', '\t']);
            if let Some(inner) = first
                .strip_prefix("[source,")
                .and_then(|r| r.strip_suffix(']'))
            {
                let lang = inner.trim();
                if !lang.is_empty() && !lang.contains([',', ' ', '"', '=']) {
                    language = Some(lang.to_owned());
                    at = 1;
                }
            }
        }
        let fenced = |open: &str| -> Option<(String, Option<String>)> {
            let open = open.trim_end_matches([' ', '\t']);
            if (listing && uniform(open, '-', 4)) || (!listing && uniform(open, '.', 4)) {
                return Some((open.to_owned(), None));
            }
            let lang = open.strip_prefix("```")?;
            (listing && !lang.is_empty() && !lang.contains([' ', '\t', '`', ',', '[']))
                .then(|| ("```".to_owned(), Some(lang.to_owned())))
        };
        let read = (|| {
            if Self::has_directive(node) || contents.len() < at + 2 {
                return None;
            }
            let (close, fence_language) = fenced(contents[at])?;
            if contents.last()?.trim_end_matches([' ', '\t']) != close {
                return None;
            }
            let language = match (&language, fence_language) {
                (Some(_), Some(_)) => return None,
                (Some(l), None) => Some(l.clone()),
                (None, l) => l,
            };
            let interior = &contents[at + 1..contents.len() - 1];
            Some((code_value(interior.iter().copied())?, language))
        })();
        match read {
            Some((value, language)) => {
                let id = self.tree.push(parent, Kind::CodeBlock, vec![range]);
                self.tree.set_attr(id, "value", value);
                if let Some(language) = language {
                    self.tree.set_attr(id, "language", language);
                }
            }
            None => self.opaque_node(parent, node),
        }
    }

    fn section(&mut self, parent: NodeId, node: &SyntaxNode) {
        let Some((line, level, text, title_end)) = self.title_line(node) else {
            let parent = self.open_section(parent, node_range(node).end);
            self.opaque_node(parent, node);
            return;
        };
        let range = node_range(node);
        if line.start > range.start {
            let before = self.open_section(parent, line.start);
            self.opaque(before, "BLOCK_ATTRIBUTES", range.start..line.start);
        }
        let section = self
            .tree
            .push(parent, Kind::Section { level }, vec![line.start..range.end]);
        self.title(section, text);
        let items = self.items(node, title_end, &|_| false);
        self.emit(section, &items);
    }

    /// A section's title line, its marker count and its text, after any
    /// attribute, anchor or comment lines.
    /// The title line, the level, the title text's range, and where the title's
    /// lines end (after the underline of a two-line title).
    fn title_line(&self, node: &SyntaxNode) -> Option<(Line, usize, Range<usize>, usize)> {
        let range = node_range(node);
        let lines = self.lines_in(&range);
        for (i, &line) in lines.iter().enumerate() {
            let content = line.content(self.source);
            if let Some((level, text)) = single_line_title(content) {
                let text = line.start + text.start..line.start + text.end;
                return Some((line, level, text, line.end));
            }
            if let Some(under) = lines.get(i + 1)
                && let Some((level, text)) = two_line_title(content, under.content(self.source))
            {
                let text = line.start + text.start..line.start + text.end;
                return Some((line, level, text, under.end));
            }
            let lead = content.trim();
            if !(lead.is_empty() || attribute_or_title_line(lead) || lead.starts_with("//")) {
                return None;
            }
        }
        None
    }

    fn list(&mut self, parent: NodeId, node: &SyntaxNode) {
        let mut range = node_range(node);
        // Anchor lines above the list are an opaque before it, as above a
        // section's title. Other attribute lines can change what it is.
        let lead = self
            .lines_in(&range)
            .iter()
            .take_while(|l| anchor_line(l.content(self.source)))
            .last()
            .map(|l| l.end);
        let items: Vec<SyntaxNode> = node
            .children()
            .filter(|c| c.kind() != SyntaxKind::BLANK_LINE)
            .collect();
        let well_formed = !items.is_empty()
            && items.iter().all(|i| i.kind() == SyntaxKind::LIST_ITEM)
            && node_range(&items[0]).start == lead.unwrap_or(range.start)
            && !node.children_with_tokens().any(|e| {
                e.as_token().is_some_and(|t| {
                    t.kind() == SyntaxKind::TEXT
                        && lead.is_none_or(|end| usize::from(t.text_range().start()) >= end)
                })
            });
        let markers: Vec<&str> = items
            .iter()
            .map(|item| {
                let start = node_range(item).start;
                let line = self.line_at(start);
                let content = self.source[start..line.content_end].trim_start();
                content.split([' ', '\t']).next().unwrap_or("")
            })
            .collect();
        let terms = well_formed.then(|| self.terms(&items)).flatten();
        let same = markers.windows(2).all(|w| w[0] == w[1]);
        let kind = if !well_formed {
            None
        } else if same && (uniform(markers[0], '*', 1) || markers[0] == "-") {
            Some(Kind::BulletList)
        } else if (same && uniform(markers[0], '.', 1))
            || markers
                .iter()
                .enumerate()
                .all(|(i, m)| *m == format!("{}.", i + 1))
        {
            Some(Kind::OrderedList)
        } else {
            None
        };
        let kind = match (kind, terms) {
            (Some(kind), _) => kind,
            (None, Some(terms)) => {
                self.anchors(parent, lead, &mut range);
                self.description_list(parent, range, &items, &terms);
                return;
            }
            (None, None) => {
                self.opaque_node(parent, node);
                return;
            }
        };
        self.anchors(parent, lead, &mut range);
        let bullets = kind == Kind::BulletList;
        let ordered = kind == Kind::OrderedList;
        let list = self.tree.push(parent, kind, vec![range]);
        if ordered {
            self.tree.set_attr(list, "start", "1");
        }
        for item in &items {
            self.item(list, item, bullets);
        }
    }

    fn anchors(&mut self, parent: NodeId, lead: Option<usize>, range: &mut Range<usize>) {
        if let Some(end) = lead {
            self.opaque(parent, "BLOCK_ATTRIBUTES", range.start..end);
            range.start = end;
        }
    }

    /// For the entries of a description list: where each one's term is, and
    /// where the text after its marker begins. `None` if some item isn't an
    /// entry, or the entries have more than one marker.
    fn terms(&self, items: &[SyntaxNode]) -> Option<Vec<(Range<usize>, usize)>> {
        let mut marker = None;
        items
            .iter()
            .map(|item| {
                let line = item
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == SyntaxKind::TEXT)?;
                let at = range(&NodeOrToken::Token(line.clone()));
                let text = line.text().trim_end();
                let own = ["::::", ":::", "::", ";;"]
                    .into_iter()
                    .find(|m| text.ends_with(m))?;
                let term = text[..text.len() - own.len()].trim_end();
                (*marker.get_or_insert(own) == own && !term.trim().is_empty())
                    .then(|| (at.start..at.start + term.len(), at.end))
            })
            .collect()
    }

    /// A description list. An entry with nothing after its marker shares what
    /// the next one says, as in Asciidoctor; the last one says nothing.
    fn description_list(
        &mut self,
        parent: NodeId,
        range: Range<usize>,
        entries: &[SyntaxNode],
        terms: &[(Range<usize>, usize)],
    ) {
        let list = self.tree.push(parent, Kind::DefinitionList, vec![range]);
        let mut from = 0;
        for (n, (entry, (_, after))) in entries.iter().zip(terms).enumerate() {
            let held = self.items(entry, *after, &|text| text == "+");
            if held.is_empty() && n + 1 < entries.len() {
                continue;
            }
            let span = node_range(&entries[from]).start..node_range(entry).end;
            let item = self.tree.push(list, Kind::DefinitionItem, vec![span]);
            for (term, _) in &terms[from..=n] {
                let id = self.tree.push(item, Kind::Term, vec![term.clone()]);
                self.inline(id, term.clone());
            }
            if let (Some(first), Some(last)) = (held.first(), held.last()) {
                let span = first.range().start..last.range().end;
                let id = self.tree.push(item, Kind::Definition, vec![span.clone()]);
                // The text of the entry, on the marker's line or under it. After
                // a `+` it is an attached block.
                let own = match first {
                    Item::Node(node) if node.kind() == SyntaxKind::PARAGRAPH => {
                        self.source[*after..span.start].trim().is_empty()
                    }
                    _ => false,
                };
                if let (true, Item::Node(node)) = (own, first) {
                    self.paragraph(id, node, true);
                }
                self.emit(id, &held[usize::from(own)..]);
            }
            from = n + 1;
        }
    }

    fn item(&mut self, list: NodeId, node: &SyntaxNode, bullets: bool) {
        let range = node_range(node);
        let id = self.tree.push(list, Kind::ListItem, vec![range.clone()]);
        // The item's first text token is its marker, and a checklist item's
        // checkbox with it (the parser leaves both out of the paragraph). `+`
        // lines attach the blocks after it and are trivia.
        let marker = node
            .children_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| t.kind() == SyntaxKind::TEXT);
        let marker_end = marker
            .as_ref()
            .map_or(range.start, |t| usize::from(t.text_range().end()));
        if bullets && let Some(marker) = &marker {
            let checkbox = marker
                .text()
                .split_once([' ', '\t'])
                .map(|(_, rest)| rest.trim());
            match checkbox {
                Some("[x]" | "[X]" | "[*]") => self.tree.set_attr(id, "task", "done"),
                Some("[ ]") => self.tree.set_attr(id, "task", "open"),
                _ => {}
            }
        }
        let items = self.items(node, marker_end, &|text| text == "+");
        self.emit(id, &items);
    }

    /// An admonition: a `NOTE:` paragraph, or a paragraph, an example block or
    /// an open block under `[NOTE]`, with or without a title line. With any
    /// other attribute line it is opaque.
    fn admonition(&mut self, parent: NodeId, node: &SyntaxNode) {
        let whole = node_range(node);
        let lines = self.lines_in(&whole);
        let (mut kind, mut title) = (None, None);
        let mut lines = lines.iter().peekable();
        while let Some(line) = lines.peek() {
            let content = line.content(self.source).trim_end();
            let style = content.strip_prefix('[').and_then(|c| c.strip_suffix(']'));
            if let Some(found) = style.and_then(admonition_kind)
                && kind.is_none()
            {
                kind = Some(found);
            } else if content.starts_with('.')
                && !content.starts_with("..")
                && content.len() > 1
                && !content[1..].starts_with([' ', '\t'])
                && title.is_none()
            {
                title = Some(line.start + 1..line.start + content.len());
            } else {
                break;
            }
            lines.next();
        }
        let Some(first) = lines.next() else {
            self.opaque_node(parent, node);
            return;
        };
        let content = first.content(self.source);
        let mut text = first.start;
        if kind.is_none()
            && let Some((label, rest)) = content.split_once(':')
            && rest.starts_with([' ', '\t'])
        {
            kind = admonition_kind(label);
            text = first.start + content.len() - rest.trim_start().len();
        }
        let open = content.trim_end();
        let block = text == first.start && (uniform(open, '=', 4) || open == "--");
        let last = lines
            .last()
            .unwrap_or(first)
            .content(self.source)
            .trim_end();
        let items = if block {
            self.items(node, first.end, &|line| line.trim_end() == open)
        } else {
            Vec::new()
        };
        let whole_block = first.content(self.source).trim_end() == last && !items.is_empty();
        let head = &self.source[text..first.content_end];
        let paragraph = !head.trim().is_empty()
            && !head.starts_with([' ', '\t'])
            && !attribute_or_title_line(head)
            && !head.starts_with("//")
            && !Self::has_directive(node);
        let Some(kind) = kind.filter(|_| if block { whole_block } else { paragraph }) else {
            self.opaque_node(parent, node);
            return;
        };
        let id = self
            .tree
            .push(parent, Kind::Admonition, vec![whole.clone()]);
        self.tree.set_attr(id, "kind", kind);
        if let Some(title) = title
            && self.source[title.clone()] != omega_core::admonition_name(kind)
        {
            let line = self
                .tree
                .push(id, Kind::AdmonitionTitle, vec![title.clone()]);
            self.inline(line, title);
        }
        if block {
            self.emit(id, &items);
        } else {
            let paragraph = self.tree.push(id, Kind::Paragraph, vec![text..whole.end]);
            self.inline(paragraph, text..whole.end);
        }
    }

    /// A `____` quote block: a block quote of its blocks.
    fn quote(&mut self, parent: NodeId, node: &SyntaxNode) {
        let range = node_range(node);
        let lines = self.lines_in(&range);
        let delimiter = |l: &Line| l.content(self.source).trim_end_matches([' ', '\t']);
        let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
            self.opaque_node(parent, node);
            return;
        };
        let open = delimiter(first).to_owned();
        if lines.len() < 2 || !uniform(&open, '_', 4) || delimiter(last) != open {
            self.opaque_node(parent, node);
            return;
        }
        let quote = self.tree.push(parent, Kind::BlockQuote, vec![range]);
        let items = self.items(node, first.end, &|text| text == open);
        self.emit(quote, &items);
    }
}

/// The kind of admonition that AsciiDoc's `label` (`NOTE`) is.
fn admonition_kind(label: &str) -> Option<&'static str> {
    [
        ("NOTE", "note"),
        ("TIP", "tip"),
        ("IMPORTANT", "important"),
        ("WARNING", "warning"),
        ("CAUTION", "caution"),
    ]
    .into_iter()
    .find_map(|(name, kind)| (name == label).then_some(kind))
}

/// Whether `line` is a block anchor, `[[id]]` or `[[id,text]]`, alone.
fn anchor_line(line: &str) -> bool {
    line.trim_end()
        .strip_prefix("[[")
        .and_then(|l| l.strip_suffix("]]"))
        .is_some_and(|id| !id.is_empty() && !id.contains(['[', ']']))
}

/// A code block's value from its lines, each ending in `\n`; `None` where
/// Asciidoctor's reading isn't measured: a tab, trailing whitespace, a
/// callout, or a blank first or last line.
fn code_value<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    let lines: Vec<&str> = lines.collect();
    let blank = |l: &&str| l.trim().is_empty();
    if lines.first().is_some_and(blank) || lines.last().is_some_and(blank) {
        return None;
    }
    let mut value = String::new();
    for line in lines {
        if line.contains('\t') || line.contains('\r') || line.ends_with(' ') || has_callout(line) {
            return None;
        }
        value.push_str(line);
        value.push('\n');
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The semantic tree as `depth Kind attrs` lines, below the document.
    fn sem(source: &str) -> String {
        let tree = Adoc.embed(source);
        tree.check(source.len()).unwrap();
        let mut out = String::new();
        for (depth, kind, attrs) in tree.semantic(source).into_iter().skip(1) {
            let kind = match kind {
                Kind::Section { level } => format!("Section:{level}"),
                Kind::Opaque { kind, .. } => format!("Opaque:{kind}"),
                Kind::Locked { .. } => "Locked".to_owned(),
                other => format!("{other:?}"),
            };
            let attrs: Vec<String> = attrs
                .into_iter()
                .filter(|(k, _)| k != "raw")
                .map(|(k, v)| format!(" {k}={v:?}"))
                .collect();
            out.push_str(&format!(
                "{}{kind}{}\n",
                "  ".repeat(depth - 1),
                attrs.concat()
            ));
        }
        out
    }

    #[test]
    fn sections_nest_under_the_document_title_by_marker_count() {
        assert_eq!(
            sem("= Title\nAda <a@b.c>\n\npre\n\n== A\n\n=== B ===\n\ntext\n\n= Part\n"),
            "\
Section:1
  Title
    Text value=\"Title\"
  Opaque:HEADER
  Paragraph
    Text value=\"pre\"
  Section:2
    Title
      Text value=\"A\"
    Section:3
      Title
        Text value=\"B\"
      Paragraph
        Text value=\"text\"
Section:1
  Title
    Text value=\"Part\"
"
        );
    }

    #[test]
    fn a_document_without_a_title_has_sections_by_marker_count() {
        assert_eq!(
            sem("== A\n\n# B\n"),
            "Section:2\n  Title\n    Text value=\"A\"\nSection:1\n  Title\n    Text value=\"B\"\n"
        );
    }

    #[test]
    fn a_block_between_two_sections_is_in_the_innermost_one_before_it() {
        // The parser ends a section with its last block, and leaves directive
        // lines and the lines above the next title beside it.
        let source = "== A\n\n=== B\n\ninclude::x[]\n\n[[c]]\n== C\n\ny\n\nendif::[]\n";
        assert_eq!(
            sem(source),
            "\
Section:2
  Title
    Text value=\"A\"
  Section:3
    Title
      Text value=\"B\"
    Opaque:DIRECTIVE
    Opaque:BLOCK_ATTRIBUTES
Section:2
  Title
    Text value=\"C\"
  Paragraph
    Text value=\"y\"
  Opaque:DIRECTIVE
"
        );
    }

    #[test]
    fn plain_text_is_text_and_the_rest_is_read_by_the_inline_reader() {
        assert_eq!(
            sem(
                "plain words,\n  over two lines.\n\nwith *bold*\n\ndon't\n\na -- b\n\nsee https://x.org\n"
            ),
            "\
Paragraph
  Text value=\"plain words,\\nover two lines.\"
Paragraph
  Text value=\"with \"
  Strong
    Text value=\"bold\"
Paragraph
  Text value=\"don’t\"
Paragraph
  Text value=\"a\\u{2009}—\\u{2009}b\"
Paragraph
  Text value=\"see \"
  Link target=\"https://x.org\"
    Text value=\"https://x.org\"
"
        );
        // A document that sets an attribute changing inline reading keeps
        // each text whole.
        assert_eq!(
            sem(":compat-mode:\n\nwith *bold*\n"),
            "Opaque:HEADER\nParagraph\n  Opaque:INLINE\n"
        );
    }

    #[test]
    fn a_two_line_heading_is_a_section_at_its_underline_level() {
        assert_eq!(
            sem("= T\n\nintro\n\nName\n----\ntext\n\n== Later\n"),
            "\
Section:1
  Title
    Text value=\"T\"
  Paragraph
    Text value=\"intro\"
  Section:2
    Title
      Text value=\"Name\"
    Paragraph
      Text value=\"text\"
  Section:2
    Title
      Text value=\"Later\"
"
        );
        // A man page: the document title, then sections, with no underline
        // left over as text.
        assert_eq!(
            sem("git-x(1)\n========\n\nNAME\n----\ngit-x - y\n\nMore\n~~~~\nz\n"),
            "\
Section:1
  Title
    Text value=\"git-x(1)\"
  Section:2
    Title
      Text value=\"NAME\"
    Paragraph
      Text value=\"git-x - y\"
    Section:3
      Title
        Text value=\"More\"
      Paragraph
        Text value=\"z\"
"
        );
    }

    #[test]
    fn lines_inside_a_verbatim_block_with_attributes_or_read_as_titles_are_no_unread_heading() {
        // `ab` over `--` is a title the parser read, so the safety net is quiet.
        let source = "----\ncode\n----\n\n[NOTE]\n====\nnote\n====\n\nab\n--\nopen\n";
        assert_eq!(
            two_line_heading(&crate::parse(source), source, &pass::lines(source, 0)),
            None,
        );
        let source = "----\ncode\n----\n\n[NOTE]\n====\nnote\n====\n";
        assert_eq!(
            two_line_heading(&crate::parse(source), source, &pass::lines(source, 0)),
            None
        );
    }

    #[test]
    fn attribute_lines_make_a_leaf_opaque_and_stand_before_a_section() {
        assert_eq!(
            sem("[[id]]\n== S\n\n[%hardbreaks]\na\nb\n\n.Title\npara\n"),
            "\
Opaque:BLOCK_ATTRIBUTES
Section:2
  Title
    Text value=\"S\"
  Opaque:PARAGRAPH
  Opaque:PARAGRAPH
"
        );
    }

    #[test]
    fn code_blocks() {
        assert_eq!(
            sem(
                "[source,rust]\n----\nfn x() {}\n  y\n----\n\n....\nlit\n....\n\n  indented\n   more\n\n```py\nz\n```\n"
            ),
            "\
CodeBlock language=\"rust\" value=\"fn x() {}\\n  y\\n\"
CodeBlock value=\"lit\\n\"
CodeBlock value=\"indented\\n more\\n\"
CodeBlock language=\"py\" value=\"z\\n\"
"
        );
        // Callouts, a `[source]` whose language comes from the document, a
        // blank first line, a tab, and an unterminated block stay opaque.
        assert_eq!(
            sem(
                "----\nx <1>\n----\n\n[source]\n----\nx\n----\n\n----\n\nx\n----\n\n----\n\tx\n----\n\n----\nx\n"
            ),
            "\
Opaque:LISTING_BLOCK
Opaque:LISTING_BLOCK
Opaque:LISTING_BLOCK
Opaque:LISTING_BLOCK
Opaque:LISTING_BLOCK
"
        );
    }

    #[test]
    fn a_description_list_is_a_definition_list() {
        // Entries with no text share the next one's, blank line or not. The
        // text under a marker is text however it is indented; a block after a
        // `+` is itself.
        assert_eq!(
            sem(
                "`-f`::\n--force::\n\tForce *it*.\n\nb:: c\n+\n  literal\n\nin::: deep\n\nd::\n\ne::\n* x\n\nlast::\n"
            ),
            "\
DefinitionList
  DefinitionItem
    Term
      InlineCode value=\"-f\"
    Term
      Text value=\"--force\"
    Definition
      Paragraph
        Text value=\"Force \"
        Strong
          Text value=\"it\"
        Text value=\".\"
  DefinitionItem
    Term
      Text value=\"b\"
    Definition
      Paragraph
        Text value=\"c\"
      CodeBlock value=\"literal\\n\"
      DefinitionList
        DefinitionItem
          Term
            Text value=\"in\"
          Definition
            Paragraph
              Text value=\"deep\"
  DefinitionItem
    Term
      Text value=\"d\"
    Term
      Text value=\"e\"
    Definition
      BulletList
        ListItem
          Paragraph
            Text value=\"x\"
  DefinitionItem
    Term
      Text value=\"last\"
"
        );
        // An anchor above the list stands before it.
        assert_eq!(
            sem("[[id]]\na:: b\n\n//\n[[id]]\n* c\n"),
            "\
Opaque:BLOCK_ATTRIBUTES
DefinitionList
  DefinitionItem
    Term
      Text value=\"a\"
    Definition
      Paragraph
        Text value=\"b\"
Opaque:COMMENT
Opaque:BLOCK_ATTRIBUTES
BulletList
  ListItem
    Paragraph
      Text value=\"c\"
"
        );
        // Another layout or a directive between entries keeps it opaque.
        assert_eq!(sem("[horizontal]\na:: b\n"), "Opaque:LIST\n");
        assert_eq!(sem(".T\na:: b\n"), "Opaque:LIST\n");
        assert!(sem("a:: b\nifdef::x[]\nc:: d\nendif::[]\n").starts_with("Opaque:LIST\n"));
    }

    #[test]
    fn lists() {
        assert_eq!(
            sem(
                "* a\n** b\n* c\n+\nmore\n\n//\n. one\n. two\n\n//\n- [x] done\n- [ ] open\n\n//\n<1> callout\n"
            ),
            "\
BulletList
  ListItem
    Paragraph
      Text value=\"a\"
    BulletList
      ListItem
        Paragraph
          Text value=\"b\"
  ListItem
    Paragraph
      Text value=\"c\"
    Paragraph
      Text value=\"more\"
Opaque:COMMENT
OrderedList start=\"1\"
  ListItem
    Paragraph
      Text value=\"one\"
  ListItem
    Paragraph
      Text value=\"two\"
Opaque:COMMENT
BulletList
  ListItem task=\"done\"
    Paragraph
      Text value=\"done\"
  ListItem task=\"open\"
    Paragraph
      Text value=\"open\"
Opaque:COMMENT
Opaque:LIST
"
        );
        assert_eq!(
            sem("[start=3]\n. a\n\n//\n2. b\n"),
            "Opaque:LIST\nOpaque:COMMENT\nOpaque:LIST\n"
        );
    }

    #[test]
    fn directive_lines_between_blocks_are_nodes_and_inside_a_leaf_make_it_opaque() {
        assert_eq!(
            sem(
                "include::a.adoc[]\n\none\nifdef::x[]\ntwo\nendif::[]\n\n* a\nifdef::y[]\n* b\nendif::[]\n"
            ),
            "\
Opaque:DIRECTIVE
Opaque:PARAGRAPH
Opaque:DIRECTIVE
Opaque:LIST
Opaque:DIRECTIVE
"
        );
    }

    #[test]
    fn images() {
        let one = |attrs: &str| format!("Paragraph\n  Image {attrs}\n");
        assert_eq!(
            sem("image::a/b.png[A pic]\n"),
            one("alt=\"A pic\" target=\"a/b.png\"")
        );
        assert_eq!(sem("image::b.png[]\n"), one("target=\"b.png\""));
        assert_eq!(
            sem("see image:i.png[gear] x\n"),
            "Paragraph\n  Text value=\"see \"\n  Image alt=\"gear\" target=\"i.png\"\n  Text value=\" x\"\n"
        );
        for source in [
            "image::a.png[A pic,100,200]\n",
            "image::a.png[link=x]\n",
            "image::a.png[it's]\n",
            "image::{dir}/a.png[A]\n",
            ".Title\nimage::a.png[A]\n",
            "[#id]\nimage::a.png[A]\n",
            ":imagesdir: x\n\nimage::a.png[A]\n",
            "see image:i.png[a *b*]\n",
            "video::a.mp4[A]\n",
        ] {
            assert!(!sem(source).contains("Image "), "{source:?}");
        }
    }

    #[test]
    fn admonitions() {
        let one = |kind: &str| {
            format!("Admonition kind={kind:?}\n  Paragraph\n    Text value=\"a\\nb\"\n")
        };
        for source in [
            "TIP: a\n  b\n",
            "TIP:   a\nb\n",
            "[TIP]\na\nb\n",
            "[TIP]\n====\na\nb\n====\n",
            "[TIP]\n--\na\nb\n--\n",
            ".Tip\nTIP: a\nb\n",
        ] {
            assert_eq!(sem(source), one("tip"), "{source:?}");
        }
        assert_eq!(
            sem("[WARNING]\n.Mind the *gap*\n=====\na\n\n* b\n=====\n\n* c\n+\nNOTE: d\n"),
            "\
Admonition kind=\"warning\"
  AdmonitionTitle
    Text value=\"Mind the \"
    Strong
      Text value=\"gap\"
  Paragraph
    Text value=\"a\"
  BulletList
    ListItem
      Paragraph
        Text value=\"b\"
BulletList
  ListItem
    Paragraph
      Text value=\"c\"
    Admonition kind=\"note\"
      Paragraph
        Text value=\"d\"
"
        );
        // Another attribute line, nothing in it, or a directive in its text.
        for source in [
            "[[id]]\nTIP: a\n",
            "[TIP]\n[.role]\na\n",
            "[TIP]\n====\n====\n",
            "TIP: a\ninclude::b[]\nc\n",
        ] {
            let sem = sem(source);
            assert!(sem.starts_with("Opaque:ADMONITION"), "{source:?}: {sem}");
        }
    }

    #[test]
    fn quotes_comments_and_breaks() {
        assert_eq!(
            sem("____\nquoted\n____\n\n[quote, Ada]\n____\nq\n____\n\n// note\n\n'''\n\nNOTE: x\n"),
            "\
BlockQuote
  Paragraph
    Text value=\"quoted\"
Opaque:QUOTE_BLOCK
Opaque:COMMENT
ThematicBreak
Admonition kind=\"note\"
  Paragraph
    Text value=\"x\"
"
        );
    }

    #[test]
    fn plain_text_rules() {
        assert!(plain("Hello, world: 100% (yes)! é"));
        for markup in [
            "*b*",
            "_e_",
            "`m`",
            "#h#",
            "x^2^",
            "a~b~",
            "a +",
            "{attr}",
            "<<x>>",
            "[[a]]",
            "it's",
            "a -- b",
            "wait...",
            "(C)",
            "a -> b",
            "http://x",
            "mailto:a",
            "((term))",
            "a\n// comment",
            "a&amp;",
            "a@b.c",
        ] {
            assert!(!plain(markup), "{markup:?}");
        }
    }
}
