//! Embedding Markdown into Ω's semantic tree.
//!
//! The Panache CST is walked once. Each CST node is one of four things:
//! - a **vocabulary** construct (paragraph, list, emphasis, …): it becomes an
//!   Ω node with its attributes, and its content is walked;
//! - a **wrapper** with no meaning of its own (a heading's content, a link's
//!   text): its content is walked as if it belonged to its parent;
//! - **syntax** (markers, link destinations, blank lines): skipped; its bytes
//!   stay covered by the parent's span;
//! - anything else: an **opaque** leaf (`Kind::Opaque { format: "md", .. }`),
//!   carried exactly and never looked inside (law L8), unless it is a
//!   CommonMark+Ω carrier, which decodes to the opaque it carries.
//!
//! Inline content becomes `Text` runs, `HardBreak`s and inline nodes, with
//! values per the conventions on `omega_core::Kind` (see `decode.rs`).
//!
//! Sections: Markdown has headings, not sections. A top-level heading of
//! level `n` opens a section that runs until the next top-level heading of
//! level `n` or less (or the end), and sections nest by level, so a level-3
//! heading under a level-1 heading is a level-3 section inside it, whatever
//! its distance. A `<!-- omega:level N -->` annotation before a heading gives
//! it a depth past six. Headings anywhere else (in a block quote or a list
//! item) can't open sections and are opaque.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;

use omega_core::{
    Addresses, Among, Block, Embed, Inventory, Kind, NodeId, Reading, Tree, collapsed, link_key,
};
use omega_core::{Canon, HeadingSpellings};
use panache_parser::syntax::{SyntaxElement, SyntaxKind as Md};

use crate::decode::{self, Piece};
use crate::{Panache, SyntaxNode, parse, parse_among};

/// The names a document defines for links (README, "Named links").
#[derive(Default)]
struct Names {
    /// The keys ([`link_key`]) of the names that links are read by.
    known: HashSet<String>,
    /// Those names, to read a part of the document by.
    given: Vec<String>,
    /// Where each definition that is read as one starts.
    definitions: HashSet<usize>,
    /// The headings that a view's list says links go by, as written, and
    /// where the definitions in the list start.
    headings: Vec<String>,
    listed: HashSet<usize>,
}

/// The definitions of the list that `comment`, an `omega:headings` annotation,
/// begins: those right after it that lead to a place in the document.
fn listed(comment: &SyntaxNode) -> Vec<SyntaxNode> {
    std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
        .filter(|n| n.kind() != Md::BLANK_LINE)
        .take_while(|n| {
            n.kind() == Md::REFERENCE_DEFINITION
                && definition(n)
                    .is_some_and(|(_, target, title)| target.starts_with('#') && title.is_none())
        })
        .collect()
}

impl Names {
    /// The names `cst` defines, the text being part of a document that also
    /// defines `given`. The first definition of a label counts, and a later
    /// one has no effect. Labels that differ in their source and not in what
    /// they say are two to Markdown and one to Ω, so neither is read.
    fn of(cst: &SyntaxNode, given: &[String], marks: bool) -> Self {
        let mut first: HashMap<String, (String, Option<usize>)> = HashMap::new();
        let mut unclear = HashSet::new();
        let mut cst_names = Vec::new();
        let lists = cst.children().filter(|n| marks && is_list_of_headings(n));
        let listed: HashSet<usize> = lists
            .flat_map(|comment| listed(&comment))
            .map(|n| span(&n).start)
            .collect();
        for node in cst.descendants() {
            if node.kind() != Md::REFERENCE_DEFINITION {
                continue;
            }
            let Some(label) = definition_label(&node) else {
                continue;
            };
            let written = panache_parser::normalize_reference_label(&label);
            let key = link_key(&decode::unescape(&label));
            let read = node.ancestors().skip(1).all(|n| {
                matches!(
                    n.kind(),
                    Md::DOCUMENT
                        | Md::BLOCK_QUOTE
                        | Md::LIST
                        | Md::LIST_ITEM
                        | Md::DEFINITION_LIST
                        | Md::DEFINITION_ITEM
                        | Md::DEFINITION
                        | Md::ALERT
                ) || div_admonition(&n).is_some()
            });
            cst_names.push(collapsed(&decode::unescape(&label)));
            let at = (read && definition(&node).is_some()).then(|| span(&node).start);
            let (seen, _) = first
                .entry(key.clone())
                .or_insert_with(|| (written.clone(), at));
            if *seen != written || key.is_empty() {
                unclear.insert(key);
            }
        }
        let mut names = Self::default();
        names.known.extend(given.iter().map(|name| link_key(name)));
        names.given = [given, &cst_names].concat();
        for (key, (_, at)) in first {
            match at.filter(|_| !unclear.contains(&key)) {
                Some(at) if listed.contains(&at) => {
                    names.listed.insert(at);
                    names.known.insert(key);
                }
                Some(at) => {
                    names.definitions.insert(at);
                    names.known.insert(key);
                }
                None => {
                    names.known.remove(&key);
                }
            }
        }
        // In the order of the list.
        let entries = cst
            .children()
            .filter(|n| names.listed.contains(&span(n).start));
        names.headings = entries.filter_map(|n| Some(definition(&n)?.0)).collect();
        names
    }

    /// The name the link `node` goes by, as written, if it is a link by a
    /// name that is defined, or an image by one.
    fn of_link(&self, node: &SyntaxNode) -> Option<String> {
        let text = match node.kind() {
            Md::LINK => Md::LINK_TEXT,
            Md::IMAGE_LINK => Md::IMAGE_ALT,
            _ => return None,
        };
        if decode::link_target(node).is_some() {
            return None;
        }
        let part = |kind| node.children().find(|c| c.kind() == kind);
        let label = part(Md::LINK_REF)
            .map(|label| decode::unprefixed_text(&label))
            .filter(|label| !label.trim().is_empty())
            .or_else(|| part(text).map(|text| decode::unprefixed_text(&text)))?;
        let name = collapsed(&decode::unescape(&label));
        self.known.contains(&link_key(&name)).then_some(name)
    }
}

/// The headings that the lists of `cst` give, and where each line of them is,
/// its line ending left out.
pub(crate) fn listed_headings(cst: &SyntaxNode) -> Vec<(String, Range<usize>)> {
    cst.children()
        .filter(is_list_of_headings)
        .flat_map(|comment| listed(&comment))
        .filter_map(|n| {
            let start = span(&n).start;
            let line = n.text().to_string();
            Some((definition(&n)?.0, start..start + line.trim_end().len()))
        })
        .collect()
}

/// The label of the definition `node`, as written.
fn definition_label(node: &SyntaxNode) -> Option<String> {
    let link = node.children().find(|c| c.kind() == Md::LINK)?;
    let text = link.children().find(|c| c.kind() == Md::LINK_TEXT)?;
    Some(decode::unprefixed_text(&text))
}

/// What the definition `node` says: a name, where it leads, and a title.
/// `None` for one with more to it (Pandoc's attributes).
fn definition(node: &SyntaxNode) -> Option<(String, String, Option<String>)> {
    let known = node.children().all(|c| {
        matches!(c.kind(), Md::LINK | Md::REFERENCE_URL | Md::REFERENCE_TITLE)
            || decode::is_prefix(c.kind())
    });
    let part = |kind| node.children().find(|c| c.kind() == kind);
    let url = part(Md::REFERENCE_URL).filter(|_| known)?;
    let title = part(Md::REFERENCE_TITLE).map(|title| decode::definition_part(&title, true));
    Some((
        collapsed(&decode::unescape(&definition_label(node)?)),
        decode::definition_part(&url, false),
        title,
    ))
}

/// What of a reader's flavor and of Ω's own marks matters below the CST.
#[derive(Clone, Copy)]
struct Reads<'n> {
    names: &'n Names,
    /// `{…}` after a link is text, as to CommonMark and GFM.
    literal: bool,
    /// A paragraph under an `omega:table` comment is a table, and a quote
    /// under an `omega:admonition` one an admonition.
    marked_blocks: bool,
    /// A link by name, a definition and an image get the text they are written
    /// as.
    written_names: bool,
}

impl Embed for Panache {
    fn format(&self) -> &'static str {
        "md"
    }

    fn read(&self, source: &str) -> Reading {
        self.read_among(source, &[])
    }

    fn read_among(&self, source: &str, names: &[String]) -> Reading {
        // rST's substitutions (`Tree::substitutions`) are no names here.
        let names: Vec<String> = names
            .iter()
            .filter(|n| !n.starts_with(".. "))
            .cloned()
            .collect();
        let names = &names[..];
        let cst = if names.is_empty() {
            parse(source, self.flavor)
        } else {
            // A name as it reads, and as a view writes it.
            let written = names.iter().flat_map(|name| {
                [false, true].map(|tables| crate::project::label(name, self.flavor, tables))
            });
            let labels: Vec<String> = names.iter().cloned().chain(written).collect();
            parse_among(source, self.flavor, &labels)
        };
        let names = Names::of(&cst, names, self.marked_blocks);
        let mut tree = Tree::new(source.len());
        tree.set_heading_names(names.headings.clone());
        let reads = Reads {
            names: &names,
            literal: self.flavor != crate::Flavor::Pandoc,
            marked_blocks: self.marked_blocks,
            written_names: self.written_names,
        };
        sections(&cst, &mut tree, source.len(), reads);
        #[allow(unused_mut)]
        let mut blocks: Vec<Block> = cst.children_with_tokens().map(|e| block(&e)).collect();
        #[cfg(feature = "test-failures")]
        self.fail_marked(&mut blocks);
        Reading {
            tree,
            blocks,
            definitions: cst
                .descendants()
                .filter(|n| matches!(n.kind(), Md::REFERENCE_DEFINITION | Md::FOOTNOTE_DEFINITION))
                .map(|n| definition_text(&n))
                .collect(),
        }
    }

    fn rename_links(
        &self,
        tree: &Tree,
        source: &str,
        old: &str,
        new: &str,
    ) -> Vec<(Range<usize>, String)> {
        crate::project::rename_links(self.flavor, tree, source, old, new)
    }

    fn unread_links(&self, tree: &Tree, source: &str, name: &str) -> usize {
        crate::addresses::unread_links(tree, source, name)
    }

    fn has_addresses(&self, source: &str) -> bool {
        crate::addresses::may_have(source)
    }

    fn addresses(&self, tree: &Tree, source: &str) -> Option<Addresses> {
        Some(crate::addresses::addresses(self, tree, source))
    }

    fn spellings(&self, tree: &Tree, source: &str) -> Inventory {
        crate::spellings(tree, source)
    }

    /// ATX and, for levels 1 and 2, setext. The form the document uses for
    /// the level comes first, and ATX where it uses none consistently. Where
    /// every ATX heading has closing hashes, a closed one is tried before the
    /// open one.
    fn heading_spellings(
        &self,
        tree: &Tree,
        source: &str,
        level: usize,
        title: &str,
        canon: &Canon,
    ) -> HeadingSpellings {
        let document = crate::spellings(tree, source);
        let mut styled = Vec::new();
        // What the style says of this heading: its closing hashes if it is
        // ATX, else setext, which only two levels have.
        let atx_form = canon.heading_form.as_deref() != Some("setext") || level > 2;
        if (canon.heading_form.is_some() || canon.atx_closing_hashes.is_some())
            && (1..=6).contains(&level)
            && atx_form
        {
            let hashes = "#".repeat(level);
            let closed = canon
                .atx_closing_hashes
                .unwrap_or_else(|| document.usual("ATX closing hashes", None) == Some("yes"));
            styled.push(if closed {
                format!("{hashes} {title} {hashes}\n")
            } else {
                format!("{hashes} {title}\n")
            });
        }
        let mut out = Vec::new();
        if (1..=6).contains(&level) {
            let hashes = "#".repeat(level);
            if document.usual("ATX closing hashes", None) == Some("yes") {
                out.push(format!("{hashes} {title} {hashes}\n"));
            }
            out.push(format!("{hashes} {title}\n"));
        }
        // Setext headings, for the two levels that have one.
        let width = title.chars().count().max(3);
        let rule = match level {
            1 => Some("="),
            2 => Some("-"),
            _ => None,
        };
        if let Some(rule) = rule {
            let setext = format!("{title}\n{}\n", rule.repeat(width));
            if canon.heading_form.as_deref() == Some("setext") {
                styled.push(setext.clone());
            }
            if document.usual("heading form", Some(("level", level))) == Some("setext") {
                out.insert(0, setext);
            } else {
                out.push(setext);
            }
        }
        HeadingSpellings::styled(styled, out)
    }
}

/// A top-level CST element as the core compares it: its text, and its kinds
/// and token texts without positions.
fn block(element: &SyntaxElement) -> Block {
    let mut block = Block {
        text: String::new(),
        shape: String::new(),
    };
    describe(element, &mut block);
    block
}

fn describe(element: &SyntaxElement, into: &mut Block) {
    if let Some(node) = element.as_node() {
        into.shape.push('(');
        into.shape.push(kind_mark(node.kind() as u16));
        for child in node.children_with_tokens() {
            describe(&child, into);
        }
        into.shape.push(')');
    } else if let Some(token) = element.as_token() {
        into.text.push_str(token.text());
        into.shape.push(kind_mark(token.kind() as u16));
        // The length keeps a token's text from reading as more structure.
        push_number(&mut into.shape, token.text().len());
        into.shape.push_str(token.text());
    }
}

/// A syntax kind as one character, from a private-use area.
fn kind_mark(kind: u16) -> char {
    char::from_u32(0xF_0000 + u32::from(kind)).expect("a private-use character")
}

fn push_number(into: &mut String, number: usize) {
    let _ = write!(into, "{number}:");
}

/// A definition's text as a line of its own, without the container prefixes
/// it may sit behind.
fn definition_text(node: &SyntaxNode) -> String {
    let mut text: String = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !decode::is_prefix(t.kind()))
        .map(|t| t.text().to_owned())
        .collect();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

pub(crate) fn span(node: &SyntaxNode) -> Range<usize> {
    let range = node.text_range();
    usize::from(range.start())..usize::from(range.end())
}

/// What the walk does with a CST node.
enum Role {
    Map(Kind),
    Wrapper,
    Syntax,
    Opaque,
}

fn role(node: &SyntaxNode, reads: Reads<'_>) -> Role {
    match node.kind() {
        // A paragraph with no content (a list marker alone on its line) is
        // syntax, not meaning.
        Md::PARAGRAPH | Md::PLAIN if node.to_string().trim().is_empty() => Role::Syntax,
        Md::PARAGRAPH | Md::PLAIN => Role::Map(Kind::Paragraph),
        Md::BLOCK_QUOTE => Role::Map(Kind::BlockQuote),
        Md::LIST if ordered(node) => Role::Map(Kind::OrderedList),
        Md::LIST => Role::Map(Kind::BulletList),
        Md::LIST_ITEM => Role::Map(Kind::ListItem),
        Md::CODE_BLOCK => Role::Map(Kind::CodeBlock),
        Md::HORIZONTAL_RULE => Role::Map(Kind::ThematicBreak),
        Md::EMPHASIS => Role::Map(Kind::Emphasis),
        Md::STRONG => Role::Map(Kind::Strong),
        Md::INLINE_CODE => Role::Map(Kind::InlineCode),
        Md::INLINE_MATH | Md::DISPLAY_MATH => Role::Map(Kind::Math),
        Md::LINK if decode::link_target(node).is_some() || reads.names.of_link(node).is_some() => {
            Role::Map(Kind::Link)
        }
        Md::REFERENCE_DEFINITION if reads.names.definitions.contains(&span(node).start) => {
            Role::Map(Kind::LinkDefinition)
        }
        Md::REFERENCE_DEFINITION if reads.names.listed.contains(&span(node).start) => Role::Syntax,
        Md::AUTO_LINK => Role::Map(Kind::Link),
        Md::HEADING_CONTENT | Md::LINK_TEXT => Role::Wrapper,
        Md::BLANK_LINE
        | Md::ATX_HEADING_MARKER
        | Md::SETEXT_HEADING_UNDERLINE
        | Md::LINK_START
        | Md::LINK_DEST
        | Md::LINK_REF
        | Md::AUTO_LINK_MARKER => Role::Syntax,
        _ => Role::Opaque,
    }
}

/// Whether a `LIST`'s first marker numbers it (`1.`, `1)`, and in Pandoc
/// `a.`, `(i)`, `#.`).
fn ordered(list: &SyntaxNode) -> bool {
    first_marker(list).is_some_and(|m| decode::list_numbering(&m).is_some())
}

fn first_marker(list: &SyntaxNode) -> Option<String> {
    list.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == Md::LIST_MARKER)
        .map(|t| t.text().to_owned())
}

/// Map `node`'s block children under `parent`.
fn walk(node: &SyntaxNode, parent: NodeId, tree: &mut Tree, reads: Reads<'_>) {
    walk_blocks(node.children(), parent, tree, reads);
}

/// Map `blocks` under `parent`. An enumerator annotation applies to the
/// ordered list right after it.
fn walk_blocks(
    blocks: impl IntoIterator<Item = SyntaxNode>,
    parent: NodeId,
    tree: &mut Tree,
    reads: Reads<'_>,
) {
    let mut enumtype = None;
    for child in blocks {
        match annotation(&child) {
            Some(decode::Annotation::Enumtype(kind)) => {
                enumtype = Some(kind);
                continue;
            }
            Some(decode::Annotation::Definitions) if marked_list(&child).is_some() => continue,
            Some(decode::Annotation::Table) if marked_table(&child, reads).is_some() => continue,
            Some(decode::Annotation::Admonition(_)) if marks_a_quote(&child, reads) => continue,
            _ => {}
        }
        let before = tree.node(parent).children.len();
        place(&child, parent, tree, reads);
        // The annotation waits for the next block that produced a node.
        if let Some(&id) = tree.node(parent).children.get(before)
            && let Some(kind) = enumtype.take()
            && tree.node(id).kind == Kind::OrderedList
        {
            tree.set_attr(id, "enumtype", kind);
        }
    }
}

/// An HTML block that is an Ω-native annotation.
fn annotation(node: &SyntaxNode) -> Option<decode::Annotation> {
    match node.kind() {
        Md::HTML_BLOCK | Md::HTML_BLOCK_RAW => {
            decode::decode_annotation(&decode::raw_text(node, false))
        }
        _ => None,
    }
}

fn is_list_of_headings(node: &SyntaxNode) -> bool {
    annotation(node) == Some(decode::Annotation::Headings)
}

/// The definition list that `comment`, an `omega:definitions` annotation,
/// belongs to: the next block, if it is Pandoc's own list (which the comment
/// only sets apart from one before it) or a bullet list that can be read as
/// one.
fn marked_list(comment: &SyntaxNode) -> Option<SyntaxNode> {
    std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
        .find(|n| n.kind() != Md::BLANK_LINE)
        .filter(|n| match n.kind() {
            Md::DEFINITION_LIST => true,
            Md::LIST => !ordered(n) && holds_definitions(n),
            _ => false,
        })
}

/// The `omega:definitions` annotation right before `list`, if there is one.
fn mark_before(list: &SyntaxNode) -> Option<SyntaxNode> {
    std::iter::successors(list.prev_sibling(), SyntaxNode::prev_sibling)
        .find(|n| n.kind() != Md::BLANK_LINE)
        .filter(|n| annotation(n) == Some(decode::Annotation::Definitions))
}

/// Whether every item of the bullet list `list` begins with a paragraph that
/// can be terms: not a checkbox's, and with no hard break but between terms.
fn holds_definitions(list: &SyntaxNode) -> bool {
    let is_break = |e: &SyntaxElement| e.kind() == Md::HARD_LINE_BREAK;
    let mut items = list
        .children()
        .filter(|c| c.kind() == Md::LIST_ITEM)
        .peekable();
    items.peek().is_some()
        && items.all(|item| {
            task_state(&item).is_none()
                && first_block(&item).is_some_and(|first| {
                    matches!(first.kind(), Md::PARAGRAPH | Md::PLAIN)
                        && !first.to_string().trim().is_empty()
                        && !first
                            .children()
                            .any(|inner| inner.descendants_with_tokens().any(|e| is_break(&e)))
                })
        })
}

fn first_block(item: &SyntaxNode) -> Option<SyntaxNode> {
    item.children().find(|c| c.kind() != Md::BLANK_LINE)
}

/// A definition list: Pandoc's own, or a marked bullet list (README,
/// "Definition lists"). `start` is where it begins with its annotation.
fn definition_list(
    node: &SyntaxNode,
    start: usize,
    parent: NodeId,
    tree: &mut Tree,
    reads: Reads<'_>,
) {
    let list = tree.push(parent, Kind::DefinitionList, vec![start..span(node).end]);
    let is_mark = |n: &SyntaxNode, mark: &str| {
        matches!(n.kind(), Md::HTML_BLOCK | Md::HTML_BLOCK_RAW)
            && decode::raw_text(n, false).trim() == mark
    };
    for entry in node.children() {
        match entry.kind() {
            Md::DEFINITION_ITEM => {
                let item = tree.push(list, Kind::DefinitionItem, vec![span(&entry)]);
                for part in entry.children() {
                    match part.kind() {
                        Md::TERM => terms(&part, item, tree, reads),
                        Md::DEFINITION => {
                            let blocks: Vec<SyntaxNode> = part
                                .children()
                                .filter(|c| c.kind() != Md::BLANK_LINE)
                                .collect();
                            if !matches!(blocks.as_slice(), [only] if is_mark(only, decode::NO_DEFINITION))
                            {
                                let id = tree.push(item, Kind::Definition, vec![span(&part)]);
                                walk_blocks(blocks, id, tree, reads);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Md::LIST_ITEM => {
                let item = tree.push(list, Kind::DefinitionItem, vec![span(&entry)]);
                let mut blocks = entry.children().filter(|c| c.kind() != Md::BLANK_LINE);
                if let Some(first) = blocks.next() {
                    terms(&first, item, tree, reads);
                }
                let mut definitions: Vec<(usize, Vec<SyntaxNode>)> = Vec::new();
                for block in blocks {
                    if is_mark(&block, decode::DEFINITION) {
                        // The mark is part of the definition it starts.
                        definitions.push((span(&block).start, vec![block]));
                        continue;
                    }
                    match definitions.last_mut() {
                        Some((_, held)) => held.push(block),
                        None => definitions.push((span(&block).start, vec![block])),
                    }
                }
                for (from, held) in definitions {
                    let end = held.last().map_or(from, |last| span(last).end);
                    let id = tree.push(item, Kind::Definition, vec![from..end]);
                    let held = held
                        .into_iter()
                        .filter(|block| !is_mark(block, decode::DEFINITION));
                    walk_blocks(held, id, tree, reads);
                }
            }
            _ => {}
        }
    }
}

/// The terms and classifiers in `line`, a Pandoc term or the first paragraph
/// of an item in a marked bullet list, as children of `item`. A hard break, or
/// a comma and the `omega:term` comment, stands between terms.
fn terms(line: &SyntaxNode, item: NodeId, tree: &mut Tree, reads: Reads<'_>) {
    let at = span(line);
    let mut parts: Vec<(Kind, Vec<Piece>)> = vec![(Kind::Term, Vec::new())];
    for piece in inline_pieces(line, reads) {
        let held = &mut parts.last_mut().expect("one part").1;
        match piece {
            Piece::HardBreak(_) if !held.is_empty() => parts.push((Kind::Term, Vec::new())),
            Piece::Node(node) if node.kind() == Md::INLINE_HTML => {
                let text = node.text().to_string();
                let next = [
                    (decode::TERM, Kind::Term),
                    (decode::CLASSIFIER, Kind::Classifier),
                ]
                .into_iter()
                .find(|((before, comment), _)| {
                    text == *comment
                        && matches!(held.last(), Some(Piece::Text(value, ..)) if value.ends_with(before))
                });
                match (next, held.last_mut()) {
                    (Some(((before, _), kind)), Some(Piece::Text(value, span, _))) => {
                        value.truncate(value.len() - before.len());
                        span.end = span.end.saturating_sub(before.len()).max(span.start);
                        if value.is_empty() {
                            held.pop();
                        }
                        parts.push((kind, Vec::new()));
                    }
                    _ => held.push(Piece::Node(node)),
                }
            }
            piece => held.push(piece),
        }
    }
    let of = |piece: &Piece| match piece {
        Piece::Text(_, span, _) | Piece::HardBreak(span) => span.clone(),
        Piece::Node(node) => span(node),
    };
    let last = parts.len() - 1;
    let mut from = at.start;
    for (n, (kind, pieces)) in parts.into_iter().enumerate() {
        let start = match pieces.first() {
            Some(first) if n > 0 => of(first).start,
            _ => from,
        };
        let end = match pieces.last() {
            _ if n == last => at.end,
            Some(piece) => of(piece).end,
            None => start,
        };
        from = end;
        let id = tree.push(item, kind, vec![start..end]);
        inline_nodes(pieces, id, tree, true, reads);
        tree.on_one_line(id);
    }
}

fn previous_block(node: &SyntaxNode) -> Option<SyntaxNode> {
    std::iter::successors(node.prev_sibling(), SyntaxNode::prev_sibling)
        .find(|n| n.kind() != Md::BLANK_LINE)
}

/// The table that `comment`, an `omega:table` annotation, belongs to: the next
/// block, if it is one Ω reads or a paragraph that GFM reads as one.
fn marked_table(comment: &SyntaxNode, reads: Reads<'_>) -> Option<SyntaxNode> {
    std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
        .find(|n| n.kind() != Md::BLANK_LINE)
        .filter(|n| match n.kind() {
            Md::PIPE_TABLE => alignment(n, reads).is_some(),
            Md::PARAGRAPH | Md::PLAIN => reads.marked_blocks && paragraph_table(n, reads).is_some(),
            _ => false,
        })
}

/// The alignment of each column of the pipe table `node`, if the table is in
/// the model (README, "Tables"): a header, at least one row, no row with more
/// cells than the header, no caption, and rows that the parser divides as GFM
/// and `pandoc` do.
fn alignment(node: &SyntaxNode, reads: Reads<'_>) -> Option<Vec<&'static str>> {
    if node.kind() != Md::PIPE_TABLE {
        return None;
    }
    let parts: Vec<SyntaxNode> = node.children().collect();
    let [header, rule, rows @ ..] = parts.as_slice() else {
        return None;
    };
    let shape = header.kind() == Md::TABLE_HEADER
        && rule.kind() == Md::TABLE_SEPARATOR
        && !rows.is_empty()
        && rows.iter().all(|row| row.kind() == Md::TABLE_ROW);
    if !shape {
        return None;
    }
    let rule = decode::unprefixed_text(rule);
    let rule = rule.trim();
    let rule = rule.strip_prefix('|').unwrap_or(rule);
    let align: Vec<&str> = rule
        .strip_suffix('|')
        .unwrap_or(rule)
        .split('|')
        .map(
            |cell| match (cell.trim().starts_with(':'), cell.trim().ends_with(':')) {
                (true, true) => "center",
                (true, false) => "left",
                (false, true) => "right",
                (false, false) => "none",
            },
        )
        .collect();
    let count = |row: &SyntaxNode| {
        row.children()
            .filter(|c| c.kind() == Md::TABLE_CELL)
            .count()
    };
    let fits = |row: &SyntaxNode| {
        (1..=align.len()).contains(&count(row))
            && !splits_otherwise(&decode::unprefixed_text(row))
            && !row.descendants_with_tokens().any(|e| {
                e.kind() == Md::HARD_LINE_BREAK
                    || (reads.literal && e.kind() == Md::AUTO_LINK && e.to_string().contains("\\|"))
            })
    };
    (count(header) == align.len() && std::iter::once(header).chain(rows).all(fits)).then_some(align)
}

/// Whether `row` has a pipe after an even number of backslashes, which the
/// parser takes for the end of a cell and cmark-gfm doesn't.
fn splits_otherwise(row: &str) -> bool {
    row.match_indices('|').any(|(at, _)| {
        let before = &row[..at];
        let slashes = before.len() - before.trim_end_matches('\\').len();
        slashes > 0 && slashes.is_multiple_of(2)
    })
}

/// The pipe table `node`, whose columns are aligned as `align` says. `start` is
/// where it begins with its annotation.
fn table(
    node: &SyntaxNode,
    align: &[&str],
    start: usize,
    parent: NodeId,
    tree: &mut Tree,
    reads: Reads<'_>,
) {
    let id = tree.push(parent, Kind::Table, vec![start..span(node).end]);
    if align.iter().any(|&column| column != "none") {
        tree.set_attr(id, "align", align.join(" "));
    }
    let rows = node
        .children()
        .filter(|row| row.kind() != Md::TABLE_SEPARATOR);
    for (n, part) in rows.enumerate() {
        let at = span(&part);
        let row = tree.push(id, Kind::TableRow, vec![at.clone()]);
        if n == 0 {
            tree.set_attr(row, "header", "true");
        }
        let cells = part.children().filter(|c| c.kind() == Md::TABLE_CELL);
        let mut missing = align.len();
        for cell in cells {
            missing -= 1;
            let id = tree.push(row, Kind::TableCell, vec![span(&cell)]);
            inline(&cell, id, tree, true, reads);
            if reads.literal {
                unescape_pipes(&cell, id, tree);
            }
        }
        // The cells a short row leaves out are empty ones at its end.
        let text = part.text().to_string();
        let end = at.start + text.trim_end_matches(['\r', '\n']).len();
        for _ in 0..missing {
            tree.push(row, Kind::TableCell, vec![end..end]);
        }
    }
}

/// GFM takes the backslash off `\|` before it reads a cell, so it is gone in
/// code and math too. (A carrier's text is decoded as any text is.)
fn unescape_pipes(cell: &SyntaxNode, id: NodeId, tree: &mut Tree) {
    let literal: Vec<Range<usize>> = cell
        .descendants()
        .filter(|n| {
            matches!(
                n.kind(),
                Md::INLINE_CODE | Md::INLINE_MATH | Md::DISPLAY_MATH
            )
        })
        .map(|n| span(&n))
        .collect();
    let mut stack = vec![id];
    while let Some(at) = stack.pop() {
        let node = tree.node(at);
        stack.extend(&node.children);
        let written = literal.contains(&node.extent());
        let key = match node.kind {
            Kind::InlineCode if written => "value",
            Kind::Math if written => "source",
            _ => continue,
        };
        if let Some(value) = node.attrs.get(key).filter(|v| v.contains("\\|")) {
            let value = value.replace("\\|", "|");
            tree.set_attr(at, key, value);
        }
    }
}

/// Pieces of a text, each with where it is in the source.
type Pieces = Vec<(Range<usize>, usize)>;

/// `paragraph` read as GFM, if that is a table and nothing else, with where
/// each piece of the text read is in the source.
fn paragraph_table(paragraph: &SyntaxNode, reads: Reads<'_>) -> Option<(Tree, NodeId, Pieces)> {
    let mut text = String::new();
    let mut pieces = Vec::new();
    let tokens = paragraph
        .descendants_with_tokens()
        .filter_map(|e| e.into_token());
    for token in tokens.filter(|t| !decode::is_prefix(t.kind())) {
        let at = decode::token_span(&token).start;
        let mut offset = 0;
        for line in token.text().split_inclusive('\n') {
            // The indentation is a container's, or says nothing.
            let bare = if text.is_empty() || text.ends_with('\n') {
                line.trim_start_matches([' ', '\t'])
            } else {
                line
            };
            let from = at + offset + line.len() - bare.len();
            pieces.push((text.len()..text.len() + bare.len(), from));
            text.push_str(bare);
            offset += line.len();
        }
    }
    if !text.contains('|') {
        return None;
    }
    let gfm = Among {
        embedder: &Panache::new(crate::Flavor::Gfm),
        names: reads.names.given.clone(),
    };
    let tree = gfm.embed(&text);
    let only = match tree.node(tree.root()).children[..] {
        [only] if tree.node(only).kind == Kind::Table => only,
        _ => return None,
    };
    Some((tree, only, pieces))
}

/// The paragraph after an `omega:table` annotation, which starts at `start`,
/// as the table it is, if it is one.
fn marked_paragraph(
    node: &SyntaxNode,
    start: usize,
    parent: NodeId,
    tree: &mut Tree,
    reads: Reads<'_>,
) -> bool {
    let Some((read, table, pieces)) = paragraph_table(node, reads) else {
        return false;
    };
    // Every node but the table is on one line, whose bytes are all in the
    // source side by side.
    let begins = |at: usize| {
        let piece = pieces.iter().rfind(|(text, _)| text.start <= at);
        piece.map_or(start, |(text, from)| from + at - text.start)
    };
    let ends = |at: usize| {
        let piece = pieces.iter().find(|(text, _)| at <= text.end);
        piece.map_or(start, |(text, from)| from + at - text.start)
    };
    let mut stack = vec![(table, parent)];
    while let Some((from, parent)) = stack.pop() {
        let node_read = read.node(from);
        let spans = if from == table {
            vec![start..span(node).end]
        } else {
            let place = |s: &Range<usize>| {
                let end = ends(s.end);
                begins(s.start).min(end)..end
            };
            node_read.spans.iter().map(place).collect()
        };
        let id = tree.push(parent, node_read.kind.clone(), spans);
        for (key, value) in &node_read.attrs {
            tree.set_attr(id, key, value.clone());
        }
        stack.extend(node_read.children.iter().rev().map(|&c| (c, id)));
    }
    true
}

/// An admonition as a quote or a div holds it (README, "Admonitions").
struct Admonition {
    kind: Option<&'static str>,
    /// The paragraph or bold text that is its title or its kind's name.
    title: Option<SyntaxNode>,
    blocks: Vec<SyntaxNode>,
}

/// The marker of the alert `node`: `[!NOTE]`.
fn alert_marker(node: &SyntaxNode) -> Option<String> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == Md::ALERT_MARKER)
        .map(|t| t.text().to_owned())
}

/// The admonition that the quote `node` is: one under a comment that says so,
/// or an alert with something in it.
fn quote_admonition(node: &SyntaxNode, reads: Reads<'_>) -> Option<Admonition> {
    marked_admonition(node, reads).or_else(|| {
        let (marker, blocks) = quoted_blocks(node);
        let kind = decode::alert_kind(&marker?);
        (kind.is_some() && !blocks.is_empty()).then_some(Admonition {
            kind,
            title: None,
            blocks,
        })
    })
}

/// The blocks of a quote, those of the alert it is included, with the alert's
/// marker.
fn quoted_blocks(quote: &SyntaxNode) -> (Option<String>, Vec<SyntaxNode>) {
    let mut marker = None;
    let mut blocks = Vec::new();
    for child in quote.children() {
        if child.kind() == Md::ALERT {
            marker = alert_marker(&child);
            blocks.extend(child.children());
        } else {
            blocks.push(child);
        }
    }
    blocks.retain(|n| n.kind() != Md::BLANK_LINE);
    (marker, blocks)
}

/// [`quote_admonition`] for a quote under an `omega:admonition` comment: the
/// title or the kind's name in bold, and then at least one block. An alert is
/// the one that the kind is written with.
fn marked_admonition(node: &SyntaxNode, reads: Reads<'_>) -> Option<Admonition> {
    if !reads.marked_blocks {
        return None;
    }
    let Some(decode::Annotation::Admonition(kind)) = annotation(&previous_block(node)?) else {
        return None;
    };
    let (marker, mut blocks) = quoted_blocks(node);
    if marker.is_some_and(|marker| marker != decode::alert(kind)) || blocks.len() < 2 {
        return None;
    }
    let line = blocks.remove(0);
    if !matches!(line.kind(), Md::PARAGRAPH | Md::PLAIN) {
        return None;
    }
    let strong = line.children().next()?;
    let whole = decode::unprefixed_text(&line).trim() == decode::unprefixed_text(&strong);
    (strong.kind() == Md::STRONG && whole && one_line(&strong)).then_some(Admonition {
        kind,
        title: Some(strong),
        blocks,
    })
}

/// Whether `comment`, an `omega:admonition` annotation, belongs to the quote
/// after it.
fn marks_a_quote(comment: &SyntaxNode, reads: Reads<'_>) -> bool {
    std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
        .find(|n| n.kind() != Md::BLANK_LINE)
        .is_some_and(|n| n.kind() == Md::BLOCK_QUOTE && marked_admonition(&n, reads).is_some())
}

/// The class of the closed div `node`, if that is all its opening line says.
fn div_class(node: &SyntaxNode) -> Option<String> {
    let part = |kind| node.children().find(|c| c.kind() == kind);
    part(Md::DIV_FENCE_CLOSE)?;
    let open = part(Md::DIV_FENCE_OPEN)?;
    let info = open.children().find(|c| c.kind() == Md::DIV_INFO)?;
    let info = info.text().to_string();
    let braced = info.strip_prefix('{').and_then(|i| i.strip_suffix('}'));
    let class = match braced {
        Some(inner) => inner.trim().strip_prefix('.')?,
        None => info.trim(),
    };
    let plain = |c: char| c.is_ascii_alphanumeric();
    class.chars().all(plain).then(|| class.to_owned())
}

/// The admonition that Pandoc's div `node` is: one with a kind, or
/// `admonition`, as its class, whose title is in a div with the class `title`.
fn div_admonition(node: &SyntaxNode) -> Option<Admonition> {
    if node.kind() != Md::FENCED_DIV {
        return None;
    }
    let class = div_class(node)?;
    let kind = omega_core::ADMONITIONS.into_iter().find(|&k| k == class);
    if kind.is_none() && class != "admonition" {
        return None;
    }
    let held = |node: &SyntaxNode| -> Vec<SyntaxNode> {
        let fence = |k| matches!(k, Md::DIV_FENCE_OPEN | Md::DIV_FENCE_CLOSE | Md::BLANK_LINE);
        node.children().filter(|c| !fence(c.kind())).collect()
    };
    let mut blocks = held(node);
    let titled = |n: &SyntaxNode| {
        n.kind() == Md::FENCED_DIV && div_class(n).is_some_and(|class| class == "title")
    };
    let title = if blocks.first().is_some_and(titled) {
        let inner = held(&blocks.remove(0));
        let [line] = inner.as_slice() else {
            return None;
        };
        let text = matches!(line.kind(), Md::PARAGRAPH | Md::PLAIN);
        if !text || !one_line(line) || link_carrier(line).is_some() {
            return None;
        }
        Some(line.clone())
    } else {
        None
    };
    ((kind.is_some() || title.is_some()) && !blocks.is_empty()).then_some(Admonition {
        kind,
        title,
        blocks,
    })
}

/// Whether nothing in `text` breaks its line on purpose.
fn one_line(text: &SyntaxNode) -> bool {
    !text
        .descendants_with_tokens()
        .any(|e| e.kind() == Md::HARD_LINE_BREAK)
}

/// Whether the title `text` is only what every reader calls the kind.
fn is_name(text: &SyntaxNode, kind: Option<&str>) -> bool {
    let words = decode::unprefixed_text(text);
    let words = match text.kind() {
        Md::STRONG => words.get(2..words.len().saturating_sub(2)),
        _ => Some(words.trim()),
    };
    kind.is_some_and(|kind| words == Some(omega_core::admonition_name(kind).as_str()))
}

fn admonition(
    node: &SyntaxNode,
    found: Admonition,
    parent: NodeId,
    tree: &mut Tree,
    reads: Reads<'_>,
) {
    // Its comment is part of it.
    let marked = node.kind() == Md::BLOCK_QUOTE && found.title.is_some();
    let start = match previous_block(node).filter(|_| marked) {
        Some(comment) => span(&comment).start,
        None => span(node).start,
    };
    let id = tree.push(parent, Kind::Admonition, vec![start..span(node).end]);
    if let Some(kind) = found.kind {
        tree.set_attr(id, "kind", kind);
    }
    if let Some(title) = found.title.filter(|title| !is_name(title, found.kind)) {
        let text = title.text().to_string();
        let at = span(&title);
        let at = if title.kind() == Md::STRONG {
            at.start + 2..at.end - 2
        } else {
            at.start + text.len() - text.trim_start().len()..at.end
        };
        let line = tree.push(id, Kind::AdmonitionTitle, vec![at]);
        inline(&title, line, tree, true, reads);
        tree.on_one_line(line);
    }
    walk_blocks(found.blocks, id, tree, reads);
}

/// Map one CST node under `parent`, by its [`Role`].
fn place(node: &SyntaxNode, parent: NodeId, tree: &mut Tree, reads: Reads<'_>) {
    if matches!(node.kind(), Md::DEFINITION_LIST | Md::LIST) {
        let mark = mark_before(node).filter(|mark| marked_list(mark).is_some());
        if mark.is_some() || node.kind() == Md::DEFINITION_LIST {
            let start = span(mark.as_ref().unwrap_or(node)).start;
            definition_list(node, start, parent, tree, reads);
            return;
        }
    }
    if matches!(node.kind(), Md::PIPE_TABLE | Md::PARAGRAPH | Md::PLAIN) {
        let mark = previous_block(node)
            .filter(|n| annotation(n) == Some(decode::Annotation::Table))
            .filter(|_| node.kind() != Md::PIPE_TABLE || alignment(node, reads).is_some());
        let start = span(mark.as_ref().unwrap_or(node)).start;
        if let Some(align) = alignment(node, reads) {
            table(node, &align, start, parent, tree, reads);
            return;
        }
        if reads.marked_blocks
            && mark.is_some()
            && marked_paragraph(node, start, parent, tree, reads)
        {
            return;
        }
    }
    let found = match node.kind() {
        Md::BLOCK_QUOTE => quote_admonition(node, reads),
        Md::FENCED_DIV => div_admonition(node),
        _ => None,
    };
    if let Some(found) = found {
        admonition(node, found, parent, tree, reads);
        return;
    }
    if node.kind() == Md::ALERT {
        // With nothing in it, it is the text of an ordinary quote.
        let marker = alert_marker(node).unwrap_or_default();
        let id = tree.push(parent, Kind::Paragraph, vec![span(node)]);
        let start = span(node).start + node.text().to_string().find('[').unwrap_or(0);
        let text = tree.push(id, Kind::Text, vec![start..start + marker.len()]);
        tree.set_attr(text, "value", marker);
        return;
    }
    if image(node, parent, tree, reads) {
        return;
    }
    if let Some(carried) = link_carrier(node) {
        push_carried(tree, parent, carried, span(node));
        return;
    }
    // A paragraph that is only a displayed equation is the equation, as a
    // block (rST's `.. math::` is one too).
    // A fenced block labeled `math` carries a displayed equation.
    if let Some(source) = decode::math_fence(node) {
        let id = tree.push(parent, Kind::Math, vec![span(node)]);
        tree.set_attr(id, "source", source);
        tree.set_attr(id, "display", "true");
        return;
    }
    if let Some(carried) = decode::decode_shown(node) {
        push_carried(tree, parent, carried, span(node));
        return;
    }
    if let Some(math) = sole_display_math(node) {
        let id = tree.push(parent, Kind::Math, vec![span(node)]);
        set_math(tree, id, &math);
        return;
    }
    match role(node, reads) {
        Role::Map(kind) => {
            let mut at = span(node);
            if let Some(attributes) = decode::link_attributes(node).filter(|_| reads.literal) {
                at.end = usize::from(attributes.text_range().start());
            }
            let id = tree.push(parent, kind.clone(), vec![at]);
            fill(node, id, &kind, tree, reads);
        }
        Role::Wrapper => walk(node, parent, tree, reads),
        Role::Syntax => {}
        Role::Opaque => opaque(node, parent, tree),
    }
}

/// Read `node` as an image, if it is one that Ω reads: an `IMAGE_LINK`, or
/// Pandoc's `FIGURE`, a paragraph that is only an image, whose text is shown
/// under it (README, "Images").
fn image(node: &SyntaxNode, parent: NodeId, tree: &mut Tree, reads: Reads<'_>) -> bool {
    let figure = node.kind() == Md::FIGURE;
    let link = if figure {
        let mut parts = node.children().filter(|c| !decode::is_prefix(c.kind()));
        match (parts.next(), parts.next()) {
            (Some(only), None) => only,
            _ => return false,
        }
    } else {
        node.clone()
    };
    if link.kind() != Md::IMAGE_LINK {
        return false;
    }
    let Some(mut attrs) = image_attrs(&link, reads) else {
        return false;
    };
    let mut at = span(&link);
    if let Some(attributes) = decode::image_attributes(&link) {
        if reads.literal {
            at.end = span(&attributes).start;
        } else {
            attrs.push(("attributes", attributes.text().to_string()));
        }
    }
    let mut parent = parent;
    if figure {
        // An image after a checkbox isn't one to Pandoc.
        let boxed = node.prev_sibling().is_none()
            && node
                .parent()
                .is_some_and(|item| task_state(&item).is_some());
        let shown = |key| attrs.iter().any(|(k, _)| *k == key);
        // Markup in the text shows in the caption, which Ω has no place for.
        if shown("description") && !boxed {
            return false;
        }
        if shown("alt") && !boxed {
            attrs.push(("caption", "alt".to_owned()));
        }
        parent = tree.push(parent, Kind::Paragraph, vec![span(node)]);
    }
    let id = tree.push(parent, Kind::Image, vec![at]);
    write_name(&link, id, tree, reads);
    for (key, value) in attrs {
        tree.set_attr(id, key, value);
    }
    true
}

/// Where the image `node` is, its text and its title. `None` where the text
/// holds what Ω can't say as text, or no definition says where it is.
fn image_attrs(node: &SyntaxNode, reads: Reads<'_>) -> Option<Vec<(&'static str, String)>> {
    let mut out = Vec::new();
    if let Some((target, title)) = decode::link_target(node) {
        out.push(("target", target));
        out.extend(title.filter(|t| !t.is_empty()).map(|t| ("title", t)));
    } else {
        out.push(("reference", reads.names.of_link(node)?));
    }
    let Some(text) = node.children().find(|c| c.kind() == Md::IMAGE_ALT) else {
        return Some(out);
    };
    // Its text, read as any, with the markup then left out.
    let mut read = Tree::new(span(node).end);
    let root = read.root();
    inline(&text, root, &mut read, true, reads);
    let mut alt = String::new();
    let mut marked = false;
    for id in read.preorder().into_iter().skip(1) {
        let said = &read.node(id).attrs;
        match read.node(id).kind {
            Kind::Text => alt.push_str(&said["value"]),
            Kind::InlineCode => alt.push_str(&said["value"]),
            Kind::Image => alt.push_str(said.get("alt").map_or("", String::as_str)),
            Kind::HardBreak => alt.push(' '),
            Kind::Emphasis | Kind::Strong | Kind::Link => {}
            _ => return None,
        }
        marked |= read.node(id).kind != Kind::Text;
    }
    let alt = collapsed(&alt);
    if marked {
        out.push(("description", collapsed(&decode::raw_text(&text, true))));
    }
    if !alt.is_empty() {
        out.push(("alt", alt));
    }
    Some(out)
}

/// The image of the paragraph `node`, if a space that doesn't break follows it
/// and nothing else: Pandoc's way to say that an image alone isn't a figure.
fn spaced_image(node: &SyntaxNode, reads: Reads<'_>) -> Option<SyntaxNode> {
    if reads.written_names || reads.literal {
        return None;
    }
    let image = node.children().find(|c| c.kind() == Md::IMAGE_LINK)?;
    let mut spaces = 0;
    for element in node.children_with_tokens() {
        match element.kind() {
            Md::IMAGE_LINK if element.as_node() == Some(&image) => {}
            Md::NONBREAKING_SPACE if spaces == 0 => spaces += 1,
            Md::NEWLINE | Md::WHITESPACE => {}
            kind if decode::is_prefix(kind) => {}
            // A list item's indentation.
            Md::TEXT if element.to_string().trim_matches([' ', '\t']).is_empty() => {}
            _ => return None,
        }
    }
    (spaces == 1).then_some(image)
}

/// Whether `node` is the comment that says more of the image just before it,
/// which it is then given to.
fn image_comment(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) -> bool {
    let said = (node.kind() == Md::INLINE_HTML)
        .then(|| decode::decode_image_comment(&node.text().to_string()))
        .flatten();
    let (Some(said), Some(&last)) = (said, tree.node(parent).children.last()) else {
        return false;
    };
    let image = tree.node(last);
    let adjoins = image.kind == Kind::Image
        && image.extent().end == span(node).start
        && said.iter().all(|(key, _)| !image.attrs.contains_key(key));
    if !adjoins {
        return false;
    }
    let alt = image.attrs.get("alt").cloned().unwrap_or_default();
    for (key, value) in said {
        // The text may have been changed since the comment was written.
        if key != "description" || omega_core::may_say(&value, &alt) {
            tree.set_attr(last, &key, value);
        }
    }
    tree.set_end(last, span(node).end);
    true
}

/// The state of a list item's checkbox, if it begins with one. The parser
/// takes `[ ]`, `[x]` or `[X]` followed by a space and text for one.
fn task_state(item: &SyntaxNode) -> Option<&'static str> {
    item.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == Md::TASK_CHECKBOX)
        .map(|t| if t.text() == "[ ]" { "open" } else { "done" })
}

/// A mapped node's attributes and content.
fn fill(node: &SyntaxNode, id: NodeId, kind: &Kind, tree: &mut Tree, reads: Reads<'_>) {
    match kind {
        Kind::Paragraph => match spaced_image(node, reads) {
            Some(only) => place(&only, id, tree, reads),
            None => inline(node, id, tree, true, reads),
        },
        Kind::Emphasis | Kind::Strong => inline(node, id, tree, false, reads),
        Kind::InlineCode => tree.set_attr(id, "value", decode::inline_code_value(node)),
        Kind::Math => set_math(tree, id, node),
        Kind::CodeBlock => {
            let (value, language) = decode::code_block_value(node);
            tree.set_attr(id, "value", value);
            if let Some(language) = language {
                tree.set_attr(id, "language", language);
            }
            if let Some(info) = decode::extra_info(node) {
                tree.set_attr(id, "info", info);
            }
        }
        Kind::OrderedList => {
            let marker = first_marker(node).unwrap_or_default();
            let (enumtype, start) = decode::list_numbering(&marker).unwrap_or((None, 1));
            // A decimal start too long for a number keeps its digits.
            let start = if enumtype.is_none() && marker.bytes().any(|b| b.is_ascii_digit()) {
                let digits: String = marker.chars().filter(char::is_ascii_digit).collect();
                digits.parse::<u64>().map_or(digits, |n| n.to_string())
            } else {
                start.to_string()
            };
            tree.set_attr(id, "start", start);
            if let Some(kind) = enumtype {
                tree.set_attr(id, "enumtype", kind);
            }
            walk(node, id, tree, reads);
        }
        Kind::Link if node.kind() == Md::AUTO_LINK => {
            let text: String = node
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .filter(|t| t.kind() != Md::AUTO_LINK_MARKER)
                .map(|t| t.text().to_owned())
                .collect();
            let target = if text.contains(':') {
                text.clone()
            } else {
                format!("mailto:{text}")
            };
            tree.set_attr(id, "target", target);
            let inner = span(node);
            // GFM links a bare address too.
            let marked = usize::from(node.text().char_at(0.into()) == Some('<'));
            let inside = inner.start + marked..inner.end - marked;
            let t = tree.push(id, Kind::Text, vec![inside]);
            tree.set_attr(t, "value", text);
        }
        Kind::Link => {
            if let Some(name) = reads.names.of_link(node) {
                write_name(node, id, tree, reads);
                tree.set_attr(id, "reference", name);
            } else if let Some((target, title)) = decode::link_target(node) {
                tree.set_attr(id, "target", target);
                if let Some(title) = title {
                    tree.set_attr(id, "title", title);
                }
            }
            if let Some(attributes) = decode::link_attributes(node).filter(|_| !reads.literal) {
                tree.set_attr(id, "attributes", attributes.text().to_string());
            }
            if let Some(text) = node.children().find(|c| c.kind() == Md::LINK_TEXT) {
                inline(&text, id, tree, false, reads);
            }
        }
        Kind::ListItem => {
            if let Some(state) = task_state(node) {
                tree.set_attr(id, "task", state);
            }
            walk(node, id, tree, reads);
        }
        Kind::LinkDefinition => {
            write_name(node, id, tree, reads);
            if let Some((name, target, title)) = definition(node) {
                tree.set_attr(id, "name", name);
                tree.set_attr(id, "target", target);
                if let Some(title) = title {
                    tree.set_attr(id, "title", title);
                }
            }
        }
        Kind::ThematicBreak => {}
        _ => walk(node, id, tree, reads),
    }
}

/// Give `id`, a link by name, a definition or an image, the text of `node`, if the
/// reader is asked for it.
fn write_name(node: &SyntaxNode, id: NodeId, tree: &mut Tree, reads: Reads<'_>) {
    if !reads.written_names {
        return;
    }
    let raw = decode::raw_text(node, matches!(node.kind(), Md::LINK | Md::IMAGE_LINK));
    // Attributes are text of their own to CommonMark.
    let after = decode::link_attributes(node)
        .or(decode::image_attributes(node))
        .filter(|_| reads.literal);
    let after = after.map(|attributes| attributes.text().to_string());
    let raw = raw
        .strip_suffix(after.as_deref().unwrap_or(""))
        .unwrap_or(&raw);
    tree.set_attr(id, "raw", raw);
}

/// An inline container's content as `Text` runs, hard breaks and inline
/// nodes. `edges`: trim the content's start and end (a paragraph or title).
fn inline(container: &SyntaxNode, parent: NodeId, tree: &mut Tree, edges: bool, reads: Reads<'_>) {
    let pieces = inline_pieces(container, reads);
    inline_nodes(pieces, parent, tree, edges, reads);
}

fn inline_pieces(container: &SyntaxNode, reads: Reads<'_>) -> Vec<Piece> {
    let transparent = |kind: Md| matches!(kind, Md::HEADING_CONTENT | Md::LINK_TEXT);
    if reads.literal {
        decode::pieces_with_literal_attributes(container, &transparent)
    } else {
        decode::pieces(container, &transparent)
    }
}

/// [`inline`], for the pieces of a container's content.
fn inline_nodes(
    pieces: Vec<Piece>,
    parent: NodeId,
    tree: &mut Tree,
    edges: bool,
    reads: Reads<'_>,
) {
    let n = pieces.len();
    let mut after_break = false;
    for (i, piece) in pieces.into_iter().enumerate() {
        let broke = std::mem::take(&mut after_break);
        match piece {
            Piece::Text(value, span, kept) => {
                let (first, last) = (edges && i == 0, edges && i + 1 == n);
                // The spaces that begin the line after a hard break are not
                // part of the text either (CommonMark spec 636 and 637).
                let value = decode::normalize(&value, first || broke, last, &kept);
                // A line end at the paragraph's edge is layout.
                let mut value = value.as_str();
                if first {
                    value = value.trim_start_matches('\n');
                }
                if last {
                    value = value.trim_end_matches('\n');
                }
                if !value.is_empty() {
                    let t = tree.push(parent, Kind::Text, vec![span]);
                    tree.set_attr(t, "value", value);
                }
            }
            Piece::HardBreak(span) => {
                after_break = true;
                tree.push(parent, Kind::HardBreak, vec![span]);
            }
            Piece::Node(node) => {
                if !attribute_comment(&node, parent, tree)
                    && (reads.written_names || !image_comment(&node, parent, tree))
                {
                    place(&node, parent, tree, reads);
                }
            }
        }
    }
}

/// Whether `node` is the comment that holds the attributes of the link just
/// before it, which it is then given to (README, "Text that has to be in the
/// meaning"). CommonMark and GFM have no attribute syntax.
fn attribute_comment(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) -> bool {
    if node.kind() != Md::INLINE_HTML {
        return false;
    }
    let Some(attributes) = decode::decode_attribute_comment(&node.text().to_string()) else {
        return false;
    };
    let Some(&last) = tree.node(parent).children.last() else {
        return false;
    };
    let link = tree.node(last);
    let adjoins = link.kind == Kind::Link
        && !link.attrs.contains_key("attributes")
        // The parser reads no attributes after a link by name.
        && !link.attrs.contains_key("reference")
        && link.extent().end == span(node).start;
    if !adjoins {
        return false;
    }
    tree.set_attr(last, "attributes", attributes);
    tree.set_end(last, span(node).end);
    true
}

/// An inline carrier: a link to `omega:FORMAT:KIND` (or `omega64:`) whose
/// text is plain text.
fn link_carrier(node: &SyntaxNode) -> Option<decode::Carried> {
    if node.kind() != Md::LINK {
        return None;
    }
    let (target, _) = decode::link_target(node)?;
    if !target.starts_with("omega:") && !target.starts_with("omega64:") {
        return None;
    }
    let text = node.children().find(|c| c.kind() == Md::LINK_TEXT);
    // GFM reads `:name:` in the text as an emoji shortcode; in a carrier it
    // is part of the raw text (every rST role has one).
    let value = match text.map(|t| decode::pieces(&t, &|kind| kind == Md::EMOJI)) {
        None => String::new(),
        Some(pieces) => match pieces.as_slice() {
            [] => String::new(),
            [Piece::Text(value, ..)] => value.clone(),
            _ => return None,
        },
    };
    decode::decode_link_carrier(&target, &value)
}

/// A decoded carrier: the opaque construct of another format, or math or a
/// code value that the flavor's own spellings could not hold.
fn push_carried(tree: &mut Tree, parent: NodeId, carried: decode::Carried, at: Range<usize>) {
    if carried.format == "code" && carried.kind == "INLINE" {
        let id = tree.push(parent, Kind::InlineCode, vec![at]);
        tree.set_attr(id, "value", carried.raw);
        return;
    }
    if carried.format == "math" {
        let id = tree.push(parent, Kind::Math, vec![at]);
        tree.set_attr(id, "source", carried.raw);
        if carried.kind == "DISPLAY" {
            tree.set_attr(id, "display", "true");
        }
        return;
    }
    let id = tree.push(
        parent,
        Kind::Opaque {
            format: carried.format,
            kind: carried.kind,
        },
        vec![at],
    );
    tree.set_attr(id, "raw", carried.raw);
}

/// The attributes of a `Math` node read from an `INLINE_MATH` or
/// `DISPLAY_MATH` node: the text between the delimiters, with continuation
/// lines unindented. Whitespace around a displayed equation is layout and is
/// trimmed.
fn set_math(tree: &mut Tree, id: NodeId, math: &SyntaxNode) {
    let display = math.kind() == Md::DISPLAY_MATH;
    // GFM reads a fenced block labeled `math` as displayed math too; its
    // source is the lines between the fences, exactly (no unindenting).
    if display && let Some(fenced) = fenced_source(&decode::unprefixed_text(math)) {
        tree.set_attr(id, "source", fenced);
        tree.set_attr(id, "display", "true");
        return;
    }
    let text = decode::raw_text(math, true);
    let marker = if display { "$$" } else { "$" };
    let inner = text
        .strip_prefix(marker)
        .and_then(|t| t.strip_suffix(marker))
        .unwrap_or(&text);
    let inner = if display { inner.trim() } else { inner };
    // A layout comment on the last line of a displayed equation puts back the
    // line breaks that were joined to keep the equation in one piece.
    let restored = if display {
        crate::math_layout::restore(inner)
    } else {
        None
    };
    tree.set_attr(id, "source", restored.as_deref().unwrap_or(inner));
    if display {
        tree.set_attr(id, "display", "true");
    }
}

/// The lines between the fences of a ```` ```math ```` block as the text of
/// a `DISPLAY_MATH`, or `None` when the text is not such a block.
fn fenced_source(text: &str) -> Option<String> {
    let (open, rest) = text.split_once('\n')?;
    let fence = open.strip_suffix("math")?;
    if fence.len() < 3 || !fence.chars().all(|c| c == '`') {
        return None;
    }
    let body = rest.strip_suffix('\n').unwrap_or(rest);
    let body = body.strip_suffix(fence)?;
    Some(body.strip_suffix('\n').unwrap_or(body).to_owned())
}

/// The `DISPLAY_MATH` of a paragraph that holds nothing else.
fn sole_display_math(paragraph: &SyntaxNode) -> Option<SyntaxNode> {
    if !matches!(paragraph.kind(), Md::PARAGRAPH | Md::PLAIN) {
        return None;
    }
    let mut nodes = paragraph.children();
    let math = nodes.next().filter(|n| n.kind() == Md::DISPLAY_MATH)?;
    let only_math = nodes.next().is_none();
    let rest_is_layout = paragraph
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .all(|t| matches!(t.kind(), Md::NEWLINE | Md::WHITESPACE) || decode::is_prefix(t.kind()));
    (only_math && rest_is_layout).then_some(math)
}

fn opaque(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) {
    let inline = node.parent().is_some_and(|p| {
        matches!(
            p.kind(),
            Md::PARAGRAPH
                | Md::PLAIN
                | Md::EMPHASIS
                | Md::STRONG
                | Md::LINK_TEXT
                | Md::HEADING_CONTENT
                | Md::TERM
                | Md::TABLE_CELL
        )
    });
    let raw = decode::raw_text(node, inline);
    // The Pandoc flavor calls an HTML comment block `HTML_BLOCK_RAW`.
    if matches!(node.kind(), Md::HTML_BLOCK | Md::HTML_BLOCK_RAW) {
        let unprefixed = decode::unprefixed_text(node);
        if let Some(carried) = decode::decode_carrier(&unprefixed, &decode::line_starts(node)) {
            push_carried(tree, parent, carried, span(node));
            return;
        }
    }
    let kind = Kind::Opaque {
        format: "md",
        kind: format!("{:?}", node.kind()),
    };
    let id = tree.push(parent, kind, vec![span(node)]);
    if raw != node.to_string() {
        tree.set_attr(id, "raw", raw);
    }
}

/// A top-level heading's level: the number of `#`, or 1 for a `=` setext
/// underline and 2 for `-`.
fn heading_level(heading: &SyntaxNode) -> usize {
    let tokens = heading
        .descendants_with_tokens()
        .filter_map(|e| e.into_token());
    for token in tokens {
        match token.kind() {
            Md::ATX_HEADING_MARKER => return token.text().len(),
            Md::SETEXT_HEADING_UNDERLINE => {
                return if token.text().starts_with('=') { 1 } else { 2 };
            }
            _ => {}
        }
    }
    1
}

/// The document's top level, with sections built from its headings.
fn sections(document: &SyntaxNode, tree: &mut Tree, len: usize, reads: Reads<'_>) {
    let blocks: Vec<SyntaxNode> = document.children().collect();
    // Each heading's level, honoring a depth annotation just before it.
    let mut levels = vec![None; blocks.len()];
    let mut level_annotation = None;
    let mut annotations = vec![false; blocks.len()];
    for (k, block) in blocks.iter().enumerate() {
        match annotation(block) {
            Some(decode::Annotation::Level(level)) => {
                level_annotation = Some(level);
                annotations[k] = true;
                continue;
            }
            Some(decode::Annotation::Enumtype(_)) => {
                annotations[k] = true;
                continue;
            }
            Some(decode::Annotation::Definitions) => {
                annotations[k] = marked_list(block).is_some();
            }
            Some(decode::Annotation::Table) => {
                annotations[k] = marked_table(block, reads).is_some();
            }
            Some(decode::Annotation::Admonition(_)) => {
                annotations[k] = marks_a_quote(block, reads);
            }
            Some(decode::Annotation::Headings) => {
                let first = listed(block).first().map(|n| span(n).start);
                annotations[k] = first.is_some_and(|at| reads.names.listed.contains(&at));
            }
            None => {}
        }
        if block.kind() == Md::HEADING {
            levels[k] = Some(level_annotation.unwrap_or_else(|| heading_level(block)));
        }
        if block.kind() != Md::BLANK_LINE {
            level_annotation = None;
        }
    }
    let headings: Vec<(usize, usize)> = blocks
        .iter()
        .zip(&levels)
        .filter_map(|(b, l)| l.map(|l| (span(b).start, l)))
        .collect();
    // Each section ends where the next heading of the same or a higher
    // level (a smaller number) starts.
    let end_of = |start: usize, level: usize| {
        headings
            .iter()
            .find(|&&(s, l)| s > start && l <= level)
            .map_or(len, |&(s, _)| s)
    };
    // Open sections, innermost last: (node, end).
    let mut open: Vec<(NodeId, usize)> = Vec::new();
    let mut pending_enumtype = None;
    for (k, block) in blocks.iter().enumerate() {
        let at = span(block).start;
        while open.last().is_some_and(|&(_, end)| end <= at) {
            open.pop();
        }
        let parent = open.last().map_or(tree.root(), |&(id, _)| id);
        if annotations[k] {
            if let Some(decode::Annotation::Enumtype(kind)) = annotation(block) {
                pending_enumtype = Some(kind);
            }
            continue;
        }
        if let Some(level) = levels[k] {
            let section = tree.push(parent, Kind::Section { level }, vec![at..end_of(at, level)]);
            let title = tree.push(section, Kind::Title, vec![span(block)]);
            if let Some(content) = block.children().find(|c| c.kind() == Md::HEADING_CONTENT) {
                inline(&content, title, tree, true, reads);
            }
            open.push((section, end_of(at, level)));
            continue;
        }
        let before = tree.node(parent).children.len();
        place(block, parent, tree, reads);
        if let Some(&id) = tree.node(parent).children.get(before)
            && let Some(kind) = pending_enumtype.take()
            && tree.node(id).kind == Kind::OrderedList
        {
            tree.set_attr(id, "enumtype", kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Flavor;

    /// The tree as indented `kind text` lines, for readable assertions.
    fn shape(source: &str) -> Vec<String> {
        let tree = Panache::new(Flavor::CommonMark).embed(source);
        assert_eq!(tree.check(source.len()), Ok(()));
        tree.outline()
            .into_iter()
            .skip(1)
            .filter(|(_, kind, _)| *kind != Kind::Text)
            .map(|(depth, kind, spans)| {
                let name = match kind {
                    Kind::Section { level } => format!("Section{level}"),
                    Kind::Opaque { kind, .. } => format!("Opaque({kind})"),
                    other => format!("{other:?}"),
                };
                format!(
                    "{}{name} {:?}",
                    "  ".repeat(depth - 1),
                    &source[spans[0].clone()]
                )
            })
            .collect()
    }

    #[test]
    fn sections_nest_by_heading_level() {
        assert_eq!(
            shape("# A\n\ntext\n\n### C\n\nmore\n\n## B\n\n# D\n"),
            [
                "Section1 \"# A\\n\\ntext\\n\\n### C\\n\\nmore\\n\\n## B\\n\\n\"",
                "  Title \"# A\\n\"",
                "  Paragraph \"text\\n\"",
                "  Section3 \"### C\\n\\nmore\\n\\n\"",
                "    Title \"### C\\n\"",
                "    Paragraph \"more\\n\"",
                "  Section2 \"## B\\n\\n\"",
                "    Title \"## B\\n\"",
                "Section1 \"# D\\n\"",
                "  Title \"# D\\n\"",
            ]
        );
    }

    #[test]
    fn setext_headings_are_levels_one_and_two() {
        assert_eq!(
            shape("A\n=\n\nB\n-\n"),
            [
                "Section1 \"A\\n=\\n\\nB\\n-\\n\"",
                "  Title \"A\\n=\\n\"",
                "  Section2 \"B\\n-\\n\"",
                "    Title \"B\\n-\\n\"",
            ]
        );
    }

    #[test]
    fn text_before_the_first_heading_belongs_to_the_document() {
        assert_eq!(
            shape("intro\n\n# A\n"),
            [
                "Paragraph \"intro\\n\"",
                "Section1 \"# A\\n\"",
                "  Title \"# A\\n\""
            ]
        );
    }

    #[test]
    fn a_heading_inside_a_block_quote_is_opaque() {
        assert_eq!(
            shape("> # A\n"),
            ["BlockQuote \"> # A\\n\"", "  Opaque(HEADING) \"# A\\n\""]
        );
    }

    #[test]
    fn inline_constructs_and_link_text() {
        assert_eq!(
            shape("a *b* **c** `d` [*e*](f) <http://g.org>\n"),
            [
                "Paragraph \"a *b* **c** `d` [*e*](f) <http://g.org>\\n\"",
                "  Emphasis \"*b*\"",
                "  Strong \"**c**\"",
                "  InlineCode \"`d`\"",
                "  Link \"[*e*](f)\"",
                "    Emphasis \"*e*\"",
                "  Link \"<http://g.org>\"",
            ]
        );
    }

    #[test]
    fn lists_by_marker() {
        assert_eq!(
            shape("- a\n\n1. b\n"),
            [
                "BulletList \"- a\\n\"",
                "  ListItem \"- a\\n\"",
                "    Paragraph \"a\\n\"",
                "OrderedList \"1. b\\n\"",
                "  ListItem \"1. b\\n\"",
                "    Paragraph \"b\\n\"",
            ]
        );
    }

    #[test]
    fn code_is_literal_and_unknown_constructs_are_opaque() {
        assert_eq!(
            shape("```\n*not emphasis*\n```\n\n<div>\n</div>\n\n---\n"),
            [
                "CodeBlock \"```\\n*not emphasis*\\n```\\n\"",
                "Opaque(HTML_BLOCK) \"<div>\\n</div>\\n\"",
                "ThematicBreak \"---\\n\"",
            ]
        );
    }
}
