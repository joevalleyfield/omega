//! The parser's output, a tree of byte ranges, and its conversion to a
//! `rowan` green tree. The parser marks only the nodes and the tokens with
//! meaning (`ADORNMENT`, `LABEL`, `LITERAL_MARKER`, …); [`build`] fills
//! every gap between them with the generic per-line tokens, so each byte
//! lands in exactly one token.

use std::ops::Range;

use rowan::{GreenNode, GreenNodeBuilder};

use crate::text::is_trailing_blank;
use crate::{BLANKS, SrcLine, SyntaxKind, raw};

/// A node: its kind, the bytes it covers, and its children in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) kind: SyntaxKind,
    pub(crate) range: Range<usize>,
    pub(crate) children: Vec<Child>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Child {
    Node(Node),
    /// A marked token. Bytes not covered by any child are gap-filled.
    Token(SyntaxKind, Range<usize>),
}

impl Child {
    pub(crate) fn range(&self) -> &Range<usize> {
        match self {
            Self::Node(node) => &node.range,
            Self::Token(_, range) => range,
        }
    }
}

/// Build the green tree for `root`, which must cover `source` exactly.
/// Children must be in order, inside their parent, and never split a line
/// ending.
pub(crate) fn build(source: &str, lines: &[SrcLine<'_>], root: &Node) -> GreenNode {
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
    lines: &'l [SrcLine<'s>],
    green: GreenNodeBuilder<'static>,
}

impl Builder<'_, '_> {
    fn node(&mut self, node: &Node) {
        self.green.start_node(raw(node.kind));
        let mut pos = node.range.start;
        for child in &node.children {
            let range = child.range();
            debug_assert!(
                pos <= range.start && range.end <= node.range.end,
                "{:?} child {range:?} out of order in {:?}",
                node.kind,
                node.range
            );
            self.gap(pos, range.start);
            match child {
                Child::Node(inner) => self.node(inner),
                Child::Token(kind, range) => self.token(*kind, range.clone()),
            }
            pos = range.end;
        }
        self.gap(pos, node.range.end);
        self.green.finish_node();
    }

    fn token(&mut self, kind: SyntaxKind, range: Range<usize>) {
        if !range.is_empty() {
            self.green.token(raw(kind), &self.source[range]);
        }
    }

    /// Generic tokens for `from..to`: per line, a `BLANK_LINE` node if the
    /// whole line is blank, else leading `WHITESPACE`, `TEXT`, trailing
    /// `WHITESPACE` and `NEWLINE`, each where non-empty.
    fn gap(&mut self, mut from: usize, to: usize) {
        while from < to {
            let line = self.lines[self.lines.partition_point(|l| l.end() <= from)];
            if from == line.start && to >= line.end() && line.is_blank() {
                self.green.start_node(raw(SyntaxKind::BLANK_LINE));
                self.token(SyntaxKind::WHITESPACE, line.start..line.content_end());
                self.token(SyntaxKind::NEWLINE, line.content_end()..line.end());
                self.green.finish_node();
                from = line.end();
                continue;
            }
            let content_end = line.content_end();
            if from < content_end {
                self.segment(from, to.min(content_end), to >= content_end);
            }
            let line_end = to.min(line.end());
            self.token(SyntaxKind::NEWLINE, from.max(content_end)..line_end);
            from = line_end;
        }
    }

    /// Part of one line's content: leading whitespace, text, trailing
    /// whitespace, which at the line's end is white space of any kind.
    fn segment(&mut self, from: usize, to: usize, ends_line: bool) {
        let text = &self.source[from..to];
        let lead = text.len() - text.trim_start_matches(BLANKS).len();
        let mid = if ends_line {
            text[lead..].trim_end_matches(is_trailing_blank).len()
        } else {
            text[lead..].trim_end_matches(BLANKS).len()
        };
        self.token(SyntaxKind::WHITESPACE, from..from + lead);
        self.token(SyntaxKind::TEXT, from + lead..from + lead + mid);
        self.token(SyntaxKind::WHITESPACE, from + lead + mid..to);
    }
}
