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

use std::fmt::Write as _;
use std::ops::Range;

use omega_core::{Block, Embed, Inventory, Kind, NodeId, Reading, Tree};
use omega_core::{Canon, HeadingSpellings};
use panache_parser::syntax::{SyntaxElement, SyntaxKind as Md};

use crate::decode::{self, Piece};
use crate::{Panache, SyntaxNode, parse};

impl Embed for Panache {
    fn format(&self) -> &'static str {
        "md"
    }

    fn read(&self, source: &str) -> Reading {
        let cst = parse(source, self.flavor);
        let mut tree = Tree::new(source.len());
        let literal = self.flavor != crate::Flavor::Pandoc;
        sections(&cst, &mut tree, source.len(), literal);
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

fn span(node: &SyntaxNode) -> Range<usize> {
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

fn role(node: &SyntaxNode) -> Role {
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
        // Reference-style links need document-wide resolution: opaque in v0.
        Md::LINK if decode::link_target(node).is_some() => Role::Map(Kind::Link),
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
fn walk(node: &SyntaxNode, parent: NodeId, tree: &mut Tree, literal: bool) {
    walk_blocks(node.children(), parent, tree, literal);
}

/// Map `blocks` under `parent`. An enumerator annotation applies to the
/// ordered list right after it.
fn walk_blocks(
    blocks: impl IntoIterator<Item = SyntaxNode>,
    parent: NodeId,
    tree: &mut Tree,
    literal: bool,
) {
    let mut enumtype = None;
    for child in blocks {
        match annotation(&child) {
            Some(decode::Annotation::Enumtype(kind)) => {
                enumtype = Some(kind);
                continue;
            }
            Some(decode::Annotation::Definitions) if marked_list(&child).is_some() => continue,
            _ => {}
        }
        let before = tree.node(parent).children.len();
        place(&child, parent, tree, literal);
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
    literal: bool,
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
                        Md::TERM => terms(&part, item, tree, literal),
                        Md::DEFINITION => {
                            let blocks: Vec<SyntaxNode> = part
                                .children()
                                .filter(|c| c.kind() != Md::BLANK_LINE)
                                .collect();
                            if !matches!(blocks.as_slice(), [only] if is_mark(only, decode::NO_DEFINITION))
                            {
                                let id = tree.push(item, Kind::Definition, vec![span(&part)]);
                                walk_blocks(blocks, id, tree, literal);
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
                    terms(&first, item, tree, literal);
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
                    walk_blocks(held, id, tree, literal);
                }
            }
            _ => {}
        }
    }
}

/// The terms and classifiers in `line`, a Pandoc term or the first paragraph
/// of an item in a marked bullet list, as children of `item`. A hard break, or
/// a comma and the `omega:term` comment, stands between terms.
fn terms(line: &SyntaxNode, item: NodeId, tree: &mut Tree, literal: bool) {
    let at = span(line);
    let mut parts: Vec<(Kind, Vec<Piece>)> = vec![(Kind::Term, Vec::new())];
    for piece in inline_pieces(line, literal) {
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
        inline_nodes(pieces, id, tree, true, literal);
        on_one_line(id, tree);
    }
}

/// Make each line break in the text under `id` a space.
fn on_one_line(id: NodeId, tree: &mut Tree) {
    let mut stack = tree.node(id).children.clone();
    while let Some(at) = stack.pop() {
        let node = tree.node(at);
        stack.extend(&node.children);
        if node.kind == Kind::Text
            && let Some(value) = node.attrs.get("value").filter(|v| v.contains('\n'))
        {
            let value = value.replace('\n', " ");
            tree.set_attr(at, "value", value);
        }
    }
}

/// Map one CST node under `parent`, by its [`Role`].
fn place(node: &SyntaxNode, parent: NodeId, tree: &mut Tree, literal: bool) {
    if matches!(node.kind(), Md::DEFINITION_LIST | Md::LIST) {
        let mark = mark_before(node).filter(|mark| marked_list(mark).is_some());
        if mark.is_some() || node.kind() == Md::DEFINITION_LIST {
            let start = span(mark.as_ref().unwrap_or(node)).start;
            definition_list(node, start, parent, tree, literal);
            return;
        }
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
    match role(node) {
        Role::Map(kind) => {
            let mut at = span(node);
            if let Some(attributes) = decode::link_attributes(node).filter(|_| literal) {
                at.end = usize::from(attributes.text_range().start());
            }
            let id = tree.push(parent, kind.clone(), vec![at]);
            fill(node, id, &kind, tree, literal);
        }
        Role::Wrapper => walk(node, parent, tree, literal),
        Role::Syntax => {}
        Role::Opaque => opaque(node, parent, tree),
    }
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
fn fill(node: &SyntaxNode, id: NodeId, kind: &Kind, tree: &mut Tree, literal: bool) {
    match kind {
        Kind::Paragraph => inline(node, id, tree, true, literal),
        Kind::Emphasis | Kind::Strong => inline(node, id, tree, false, literal),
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
            walk(node, id, tree, literal);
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
            let t = tree.push(id, Kind::Text, vec![inner.start + 1..inner.end - 1]);
            tree.set_attr(t, "value", text);
        }
        Kind::Link => {
            if let Some((target, title)) = decode::link_target(node) {
                tree.set_attr(id, "target", target);
                if let Some(title) = title {
                    tree.set_attr(id, "title", title);
                }
            }
            if let Some(attributes) = decode::link_attributes(node).filter(|_| !literal) {
                tree.set_attr(id, "attributes", attributes.text().to_string());
            }
            if let Some(text) = node.children().find(|c| c.kind() == Md::LINK_TEXT) {
                inline(&text, id, tree, false, literal);
            }
        }
        Kind::ListItem => {
            if let Some(state) = task_state(node) {
                tree.set_attr(id, "task", state);
            }
            walk(node, id, tree, literal);
        }
        Kind::ThematicBreak => {}
        _ => walk(node, id, tree, literal),
    }
}

/// An inline container's content as `Text` runs, hard breaks and inline
/// nodes. `edges`: trim the content's start and end (a paragraph or title).
fn inline(container: &SyntaxNode, parent: NodeId, tree: &mut Tree, edges: bool, literal: bool) {
    let pieces = inline_pieces(container, literal);
    inline_nodes(pieces, parent, tree, edges, literal);
}

fn inline_pieces(container: &SyntaxNode, literal: bool) -> Vec<Piece> {
    let transparent = |kind: Md| matches!(kind, Md::HEADING_CONTENT | Md::LINK_TEXT);
    if literal {
        decode::pieces_with_literal_attributes(container, &transparent)
    } else {
        decode::pieces(container, &transparent)
    }
}

/// [`inline`], for the pieces of a container's content.
fn inline_nodes(pieces: Vec<Piece>, parent: NodeId, tree: &mut Tree, edges: bool, literal: bool) {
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
                if !attribute_comment(&node, parent, tree) {
                    place(&node, parent, tree, literal);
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
fn sections(document: &SyntaxNode, tree: &mut Tree, len: usize, literal: bool) {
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
                inline(&content, title, tree, true, literal);
            }
            open.push((section, end_of(at, level)));
            continue;
        }
        let before = tree.node(parent).children.len();
        place(block, parent, tree, literal);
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
