//! Embedding Markdown into Ω's stage 0 semantic tree.
//!
//! The Panache CST is walked once. Each CST node is one of four things:
//! - a **vocabulary** construct (paragraph, list, emphasis, …): it becomes an
//!   Ω node, and its children are walked;
//! - a **wrapper** with no meaning of its own (a heading's content, a link's
//!   text): its children are walked as if they belonged to its parent;
//! - **syntax** (markers, link destinations, blank lines): skipped; its bytes
//!   stay covered by the parent's span;
//! - anything else: an **opaque** leaf (`Kind::Opaque { format: "md", .. }`),
//!   carried exactly and never looked inside (law L8).
//!
//! Sections: Markdown has headings, not sections. A top-level heading of
//! level `n` opens a section that runs until the next top-level heading of
//! level `n` or less (or the end), and sections nest by level, so a level-3
//! heading under a level-1 heading is a level-3 section inside it, whatever
//! its distance. Headings anywhere else (in a block quote or a list item)
//! can't open sections and are opaque.

use std::ops::Range;

use omega_core::{Embed, Kind, NodeId, Tree};
use panache_parser::syntax::SyntaxKind as Md;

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
        Md::LINK | Md::AUTO_LINK => Role::Map(Kind::Link),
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
    list.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == Md::LIST_MARKER)
        .is_some_and(|t| t.text().starts_with(|c: char| c.is_ascii_digit()))
}

/// Constructs whose contents are literal: mapped, but not walked.
fn literal(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::CodeBlock | Kind::InlineCode | Kind::ThematicBreak
    )
}

/// Map `node`'s children under `parent`.
fn walk(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) {
    for child in node.children() {
        place(&child, parent, tree);
    }
}

/// Map one CST node under `parent`, by its [`Role`].
fn place(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) {
    match role(node) {
        Role::Map(kind) => {
            let walk_inside = !literal(&kind);
            let id = tree.push(parent, kind, vec![span(node)]);
            if walk_inside {
                walk(node, id, tree);
            }
        }
        Role::Wrapper => walk(node, parent, tree),
        Role::Syntax => {}
        Role::Opaque => opaque(node, parent, tree),
    }
}

fn opaque(node: &SyntaxNode, parent: NodeId, tree: &mut Tree) {
    let kind = Kind::Opaque {
        format: "md",
        kind: format!("{:?}", node.kind()),
    };
    tree.push(parent, kind, vec![span(node)]);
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
    let headings: Vec<(usize, usize)> = blocks
        .iter()
        .filter(|b| b.kind() == Md::HEADING)
        .map(|h| (span(h).start, heading_level(h)))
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
    for block in &blocks {
        let at = span(block).start;
        while open.last().is_some_and(|&(_, end)| end <= at) {
            open.pop();
        }
        let parent = open.last().map_or(tree.root(), |&(id, _)| id);
        if block.kind() == Md::HEADING {
            let level = heading_level(block);
            let section = tree.push(parent, Kind::Section { level }, vec![at..end_of(at, level)]);
            let title = tree.push(section, Kind::Title, vec![span(block)]);
            walk(block, title, tree);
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
