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

use std::ops::Range;

use omega_core::{Embed, Kind, NodeId, Tree};
use panache_parser::syntax::SyntaxKind as Md;

use crate::decode::{self, Piece};
use crate::{Panache, SyntaxNode, parse};

impl Embed for Panache {
    fn format(&self) -> &'static str {
        "md"
    }

    fn embed(&self, source: &str) -> Tree {
        let cst = parse(source, self.flavor);
        let mut tree = Tree::new(source.len());
        sections(&cst, &mut tree, source.len());
        tree
    }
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

/// Whether a `LIST`'s first marker is a number (`1.`, `1)`).
fn ordered(list: &SyntaxNode) -> bool {
    first_marker(list).is_some_and(|m| m.starts_with(|c: char| c.is_ascii_digit()))
}

fn first_marker(list: &SyntaxNode) -> Option<String> {
    list.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == Md::LIST_MARKER)
        .map(|t| t.text().to_owned())
}

/// Map `node`'s block children under `parent`.
fn walk(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) {
    for child in node.children() {
        place(&child, parent, tree);
    }
}

/// Map one CST node under `parent`, by its [`Role`].
fn place(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) {
    if let Some(carried) = link_carrier(node) {
        let id = tree.push(
            parent,
            Kind::Opaque {
                format: carried.format,
                kind: carried.kind,
            },
            vec![span(node)],
        );
        tree.set_attr(id, "raw", carried.raw);
        return;
    }
    match role(node) {
        Role::Map(kind) => {
            let id = tree.push(parent, kind.clone(), vec![span(node)]);
            fill(node, id, &kind, tree);
        }
        Role::Wrapper => walk(node, parent, tree),
        Role::Syntax => {}
        Role::Opaque => opaque(node, parent, tree),
    }
}

/// A mapped node's attributes and content.
fn fill(node: &SyntaxNode, id: NodeId, kind: &Kind, tree: &mut Tree) {
    match kind {
        Kind::Paragraph => inline(node, id, tree, true),
        Kind::Emphasis | Kind::Strong => inline(node, id, tree, false),
        Kind::InlineCode => tree.set_attr(id, "value", decode::inline_code_value(node)),
        Kind::CodeBlock => {
            let (value, language) = decode::code_block_value(node);
            tree.set_attr(id, "value", value);
            if let Some(language) = language {
                tree.set_attr(id, "language", language);
            }
        }
        Kind::OrderedList => {
            let digits: String = first_marker(node)
                .unwrap_or_default()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            let start = digits.parse::<u64>().map_or(digits, |n| n.to_string());
            tree.set_attr(id, "start", start);
            walk(node, id, tree);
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
            if let Some(text) = node.children().find(|c| c.kind() == Md::LINK_TEXT) {
                inline(&text, id, tree, false);
            }
        }
        Kind::ThematicBreak => {}
        _ => walk(node, id, tree),
    }
}

/// An inline container's content as `Text` runs, hard breaks and inline
/// nodes. `edges`: trim the content's start and end (a paragraph or title).
fn inline(container: &SyntaxNode, parent: NodeId, tree: &mut Tree, edges: bool) {
    let transparent = |kind: Md| matches!(kind, Md::HEADING_CONTENT | Md::LINK_TEXT);
    let pieces = decode::pieces(container, &transparent);
    let n = pieces.len();
    for (i, piece) in pieces.into_iter().enumerate() {
        match piece {
            Piece::Text(value, span) => {
                let (first, last) = (edges && i == 0, edges && i + 1 == n);
                let mut value = decode::normalize(&value, first, last);
                if first {
                    value = value.trim_start_matches([' ', '\t', '\n']).to_owned();
                }
                if last {
                    value = value.trim_end_matches([' ', '\t', '\n']).to_owned();
                }
                if !value.is_empty() {
                    let t = tree.push(parent, Kind::Text, vec![span]);
                    tree.set_attr(t, "value", value);
                }
            }
            Piece::HardBreak(span) => {
                tree.push(parent, Kind::HardBreak, vec![span]);
            }
            Piece::Node(node) => place(&node, parent, tree),
        }
    }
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
    let value = match text.map(|t| decode::pieces(&t, &|_| false)) {
        None => String::new(),
        Some(pieces) => match pieces.as_slice() {
            [] => String::new(),
            [Piece::Text(value, _)] => value.clone(),
            _ => return None,
        },
    };
    decode::decode_link_carrier(&target, &value)
}

fn opaque(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) {
    let raw = decode::raw_text(node);
    if matches!(node.kind(), Md::HTML_BLOCK | Md::INLINE_HTML) {
        let comment = raw.strip_suffix('\n').unwrap_or(&raw);
        let comment = comment.strip_suffix('\r').unwrap_or(comment);
        if let Some(carried) = decode::decode_carrier(comment) {
            let id = tree.push(
                parent,
                Kind::Opaque {
                    format: carried.format,
                    kind: carried.kind,
                },
                vec![span(node)],
            );
            tree.set_attr(id, "raw", carried.raw);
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
fn sections(document: &SyntaxNode, tree: &mut Tree, len: usize) {
    let blocks: Vec<SyntaxNode> = document.children().collect();
    // Each heading's level, honoring a depth annotation just before it.
    let mut levels = vec![None; blocks.len()];
    let mut annotation = None;
    let mut annotations = vec![false; blocks.len()];
    for (k, block) in blocks.iter().enumerate() {
        if block.kind() == Md::HTML_BLOCK
            && let Some(level) = decode::decode_level(&decode::raw_text(block))
        {
            annotation = Some(level);
            annotations[k] = true;
            continue;
        }
        if block.kind() == Md::HEADING {
            levels[k] = Some(annotation.unwrap_or_else(|| heading_level(block)));
        }
        if block.kind() != Md::BLANK_LINE {
            annotation = None;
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
    for (k, block) in blocks.iter().enumerate() {
        let at = span(block).start;
        while open.last().is_some_and(|&(_, end)| end <= at) {
            open.pop();
        }
        let parent = open.last().map_or(tree.root(), |&(id, _)| id);
        if annotations[k] {
            continue;
        }
        if let Some(level) = levels[k] {
            let section = tree.push(parent, Kind::Section { level }, vec![at..end_of(at, level)]);
            let title = tree.push(section, Kind::Title, vec![span(block)]);
            if let Some(content) = block.children().find(|c| c.kind() == Md::HEADING_CONTENT) {
                inline(&content, title, tree, true);
            }
            open.push((section, end_of(at, level)));
            continue;
        }
        place(block, parent, tree);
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
