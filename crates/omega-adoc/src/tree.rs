//! From the crate's block tree to a `rowan` green tree over the original
//! bytes.
//!
//! The crate's blocks become [`Node`]s with original byte ranges (through
//! the [`Pass`]); directive lines become `DIRECTIVE` nodes placed in the
//! innermost node whose range holds them; then [`build`] fills every gap
//! with generic per-line tokens, so each byte lands in exactly one token
//! whatever the crate reported. A child that does not lie inside its parent
//! after the one before it is repaired (clamped to its parent, or dropped
//! with its bytes left to the gap filler) and counted, never trusted.

use std::ops::Range;

use asciidoc_parser::blocks::{Block, FindBlocks, IsBlock};
use asciidoc_parser::{Document, HasSpan, Span};
use rowan::{GreenNode, GreenNodeBuilder};

use crate::SyntaxKind;
use crate::pass::{Line, Pass};

/// A node: its kind, the original bytes it covers, and its children in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) kind: SyntaxKind,
    pub(crate) range: Range<usize>,
    pub(crate) children: Vec<Node>,
}

/// Where the crate's tree could not be taken as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repair {
    /// A block whose span is not a slice of the parsed text at its own
    /// offset (a block over a copy the crate made, e.g. a Markdown-style
    /// quote's children). Left out; its bytes stay in its parent.
    Unanchored { context: String },
    /// The crate panicked: the document has no block structure.
    Panicked,
    /// A child that ran past its parent's end, cut back to it.
    Clamped {
        kind: SyntaxKind,
        range: Range<usize>,
        parent_end: usize,
    },
    /// A child that started before its previous sibling's end, or held no
    /// bytes once clamped. Left out with its children.
    Dropped {
        kind: SyntaxKind,
        range: Range<usize>,
    },
}

/// The kind for a block, by the crate's context name (Asciidoctor's
/// vocabulary).
fn kind_of(context: &str) -> SyntaxKind {
    match context {
        "paragraph" => SyntaxKind::PARAGRAPH,
        "section" => SyntaxKind::SECTION,
        "floating_title" => SyntaxKind::DISCRETE_HEADING,
        "list" => SyntaxKind::LIST,
        "list_item" => SyntaxKind::LIST_ITEM,
        "listing" => SyntaxKind::LISTING_BLOCK,
        "literal" => SyntaxKind::LITERAL_BLOCK,
        "pass" => SyntaxKind::PASS_BLOCK,
        "comment" => SyntaxKind::COMMENT_BLOCK,
        "stem" => SyntaxKind::STEM_BLOCK,
        "example" => SyntaxKind::EXAMPLE_BLOCK,
        "sidebar" => SyntaxKind::SIDEBAR_BLOCK,
        "open" => SyntaxKind::OPEN_BLOCK,
        "quote" => SyntaxKind::QUOTE_BLOCK,
        "verse" => SyntaxKind::VERSE_BLOCK,
        "admonition" => SyntaxKind::ADMONITION,
        "table" => SyntaxKind::TABLE,
        "image" | "video" | "audio" => SyntaxKind::MEDIA_BLOCK,
        "thematic_break" => SyntaxKind::THEMATIC_BREAK,
        "page_break" => SyntaxKind::PAGE_BREAK,
        "toc" => SyntaxKind::TOC,
        "preamble" => SyntaxKind::PREAMBLE,
        "attribute" => SyntaxKind::ATTRIBUTE_ENTRY,
        _ => SyntaxKind::BLOCK,
    }
}

/// The offset of `span` in `text`, if it is a slice of `text` there.
fn anchored(text: &str, span: &Span<'_>) -> Option<Range<usize>> {
    let start = span.byte_offset();
    let end = start.checked_add(span.data().len())?;
    (text.get(start..end) == Some(span.data())).then_some(start..end)
}

/// The document's header and blocks, as nodes over the original bytes.
///
/// Spans are checked against the pass's text, of which the crate's parsed
/// copy is a prefix: an unterminated delimited block at the end of a file
/// reports a span one byte past the copy, over the final newline the crate
/// stripped (13 listing blocks in git's documentation, each opened by a
/// two-line heading's `----` underline).
pub(crate) fn nodes(doc: &Document, pass: &Pass, repairs: &mut Vec<Repair>) -> Vec<Node> {
    let text = pass.text.as_str();
    let mut out = Vec::new();
    let header = doc.header().span();
    if !header.data().is_empty()
        && let Some(range) = anchored(text, &header)
    {
        out.push(Node {
            kind: SyntaxKind::HEADER,
            range: pass.map(range),
            children: Vec::new(),
        });
    }
    for block in doc.child_blocks() {
        out.extend(node(block, text, pass, repairs));
    }
    out
}

fn node(block: &Block<'_>, text: &str, pass: &Pass, repairs: &mut Vec<Repair>) -> Option<Node> {
    let context = block.raw_context();
    let Some(range) = anchored(text, &block.span()) else {
        repairs.push(Repair::Unanchored {
            context: context.as_ref().to_owned(),
        });
        return None;
    };
    let children = block
        .child_blocks()
        .filter_map(|child| node(child, text, pass, repairs))
        .collect();
    Some(Node {
        kind: kind_of(&context),
        range: pass.map(range),
        children,
    })
}

/// Make `node`'s children lie in order inside it, recursively.
pub(crate) fn repair(node: &mut Node, repairs: &mut Vec<Repair>) {
    let mut pos = node.range.start;
    let children = std::mem::take(&mut node.children);
    for mut child in children {
        if child.range.end > node.range.end {
            repairs.push(Repair::Clamped {
                kind: child.kind,
                range: child.range.clone(),
                parent_end: node.range.end,
            });
            child.range.end = node.range.end;
        }
        if child.range.start < pos || child.range.start >= child.range.end {
            repairs.push(Repair::Dropped {
                kind: child.kind,
                range: child.range,
            });
            continue;
        }
        repair(&mut child, repairs);
        pos = child.range.end;
        node.children.push(child);
    }
}

/// Put a node for the whole of `line` into `node`, at the innermost node
/// that holds it (a node that starts before it and ends at or after its
/// end), after any child that ends before it.
pub(crate) fn place(node: &mut Node, kind: SyntaxKind, line: Range<usize>) {
    let at = node
        .children
        .partition_point(|child| child.range.end <= line.start);
    if let Some(child) = node.children.get_mut(at)
        && child.range.start < line.start
        && line.end <= child.range.end
    {
        place(child, kind, line);
        return;
    }
    node.children.insert(
        at,
        Node {
            kind,
            range: line,
            children: Vec::new(),
        },
    );
}

/// Build the green tree for `root`, which must cover `source` from its
/// first line, with children in order and inside their parents.
pub(crate) fn build(source: &str, lines: &[Line], root: &Node) -> GreenNode {
    let mut builder = Builder {
        source,
        lines,
        green: GreenNodeBuilder::new(),
    };
    builder.node(root);
    builder.green.finish()
}

struct Builder<'s, 'l> {
    source: &'s str,
    lines: &'l [Line],
    green: GreenNodeBuilder<'static>,
}

impl Builder<'_, '_> {
    fn node(&mut self, node: &Node) {
        self.green.start_node(crate::raw(node.kind));
        let mut pos = node.range.start;
        if node.kind == SyntaxKind::DOCUMENT && self.source.starts_with('\u{feff}') {
            let bom = '\u{feff}'.len_utf8();
            self.token(SyntaxKind::BOM, 0..bom);
            pos = bom;
        }
        for child in &node.children {
            debug_assert!(
                pos <= child.range.start && child.range.end <= node.range.end,
                "{:?} child {:?} out of order in {:?}",
                node.kind,
                child.range,
                node.range
            );
            self.gap(pos, child.range.start);
            self.node(child);
            pos = child.range.end;
        }
        self.gap(pos, node.range.end);
        self.green.finish_node();
    }

    fn token(&mut self, kind: SyntaxKind, range: Range<usize>) {
        if !range.is_empty() {
            self.green.token(crate::raw(kind), &self.source[range]);
        }
    }

    /// Generic tokens for `from..to`: per line, a `BLANK_LINE` node if the
    /// whole line is blank, else leading `WHITESPACE`, `TEXT`, trailing
    /// `WHITESPACE` and `NEWLINE`, each where non-empty.
    fn gap(&mut self, mut from: usize, to: usize) {
        while from < to {
            let line = self.lines[self.lines.partition_point(|l| l.end <= from)];
            if from == line.start && to >= line.end && line.is_blank(self.source) {
                self.green.start_node(crate::raw(SyntaxKind::BLANK_LINE));
                self.token(SyntaxKind::WHITESPACE, line.start..line.content_end);
                self.token(SyntaxKind::NEWLINE, line.content_end..line.end);
                self.green.finish_node();
                from = line.end;
                continue;
            }
            if from < line.content_end {
                self.segment(from, to.min(line.content_end));
            }
            let line_end = to.min(line.end);
            self.token(SyntaxKind::NEWLINE, from.max(line.content_end)..line_end);
            from = line_end;
        }
    }

    /// Part of one line's content: leading whitespace, text, trailing
    /// whitespace.
    fn segment(&mut self, from: usize, to: usize) {
        let text = &self.source[from..to];
        let ws = [' ', '\t'];
        let lead = text.len() - text.trim_start_matches(ws).len();
        let mid = text[lead..].trim_end_matches(ws).len();
        self.token(SyntaxKind::WHITESPACE, from..from + lead);
        self.token(SyntaxKind::TEXT, from + lead..from + lead + mid);
        self.token(SyntaxKind::WHITESPACE, from + lead + mid..to);
    }
}
