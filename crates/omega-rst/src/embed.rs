//! Embedding into Ω's stage 0 semantic tree (README, "The model"): the
//! CST's constructs that Ω's common vocabulary names become semantic nodes;
//! everything else is an opaque leaf covering its CST node, carried exactly
//! (law L8).
//!
//! Sections are the one construct this layer computes rather than reads.
//! The CST keeps section titles flat, because a title's level depends on the
//! titles before it. Levels follow docutils' `check_subsection`: a title's
//! *style* (an overline or not, and the adornment character) gets the next
//! level the first time it appears, and the style keeps that level after.
//! A section runs from its title to the next title of the same or a higher
//! level. A title that skips a level (docutils' "Inconsistent title style")
//! is rejected there and stays an opaque node here, without establishing its
//! style.

// Span lists (`vec![start..end]`) are lists of ranges by design.
#![allow(clippy::single_range_in_vec_init)]

use std::ops::Range;

use omega_core::{Embed, Kind, NodeId, Tree};

use crate::{Rst, SyntaxKind, SyntaxNode};

impl Embed for Rst {
    fn format(&self) -> &'static str {
        "rst"
    }

    fn embed(&self, source: &str) -> Tree {
        let cst = crate::parse(source);
        let mut tree = Tree::new(source.len());
        let root = tree.root();
        let blocks: Vec<SyntaxNode> = cst.children().collect();
        let levels = title_levels(&blocks);
        // Where each accepted title's section ends: at the next accepted
        // title of the same or a higher level, or at the end of the source.
        let ends: Vec<usize> = (0..blocks.len())
            .map(|i| {
                let Some(level) = levels[i] else {
                    return source.len();
                };
                (i + 1..blocks.len())
                    .find(|&j| levels[j].is_some_and(|l| l <= level))
                    .map_or(source.len(), |j| range(&blocks[j]).start)
            })
            .collect();

        // Open sections, innermost last, each with its level.
        let mut open: Vec<(NodeId, usize)> = Vec::new();
        for (i, block) in blocks.iter().enumerate() {
            if let Some(level) = levels[i] {
                while open.last().is_some_and(|&(_, l)| l >= level) {
                    open.pop();
                }
                let parent = open.last().map_or(root, |&(id, _)| id);
                let title = range(block);
                let section =
                    tree.push(parent, Kind::Section { level }, vec![title.start..ends[i]]);
                let node = tree.push(section, Kind::Title, vec![title]);
                convert_children(&mut tree, node, block);
                open.push((section, level));
            } else {
                let parent = open.last().map_or(root, |&(id, _)| id);
                convert(&mut tree, parent, block);
            }
        }
        tree
    }
}

/// The section level of each top-level block that is an accepted section
/// title, `None` for every other block (and for rejected titles).
fn title_levels(blocks: &[SyntaxNode]) -> Vec<Option<usize>> {
    // docutils' `memo.title_styles`: (has overline, adornment character).
    let mut styles: Vec<(bool, char)> = Vec::new();
    // Levels of the sections open at this point.
    let mut depth = 0;
    blocks
        .iter()
        .map(|block| {
            let style = title_style(block)?;
            let known = styles.iter().position(|s| *s == style);
            let level = known.unwrap_or(styles.len()) + 1;
            if level > depth + 1 {
                return None;
            }
            depth = level;
            if known.is_none() {
                styles.push(style);
            }
            Some(level)
        })
        .collect()
}

/// A section title's style, or `None` if `block` isn't one.
fn title_style(block: &SyntaxNode) -> Option<(bool, char)> {
    if block.kind() != SyntaxKind::SECTION_TITLE {
        return None;
    }
    let mut adornments = block
        .children_with_tokens()
        .filter_map(rowan::NodeOrToken::into_token)
        .filter(|t| t.kind() == SyntaxKind::ADORNMENT);
    let first = adornments.next()?;
    let overline = first.text_range().start() == block.text_range().start();
    let ch = first.text().chars().next()?;
    Some((overline, ch))
}

fn range(node: &SyntaxNode) -> Range<usize> {
    usize::from(node.text_range().start())..usize::from(node.text_range().end())
}

/// Add the semantic counterpart of `node` under `parent`; blank lines
/// have none.
fn convert(tree: &mut Tree, parent: NodeId, node: &SyntaxNode) {
    use SyntaxKind::*;
    let (kind, recurse) = match node.kind() {
        BLANK_LINE => return,
        PARAGRAPH => (Kind::Paragraph, true),
        BLOCK_QUOTE => (Kind::BlockQuote, true),
        BULLET_LIST => (Kind::BulletList, true),
        ENUMERATED_LIST => (Kind::OrderedList, true),
        LIST_ITEM => (Kind::ListItem, true),
        LITERAL_BLOCK => (Kind::CodeBlock, false),
        TRANSITION => (Kind::ThematicBreak, false),
        EMPHASIS => (Kind::Emphasis, true),
        STRONG => (Kind::Strong, true),
        INLINE_LITERAL => (Kind::InlineCode, false),
        REFERENCE => (Kind::Link, true),
        other => (
            Kind::Opaque {
                format: "rst",
                kind: format!("{other:?}"),
            },
            false,
        ),
    };
    let id = tree.push(parent, kind, vec![range(node)]);
    if recurse {
        convert_children(tree, id, node);
    }
}

fn convert_children(tree: &mut Tree, parent: NodeId, node: &SyntaxNode) {
    for child in node.children() {
        convert(tree, parent, &child);
    }
}
