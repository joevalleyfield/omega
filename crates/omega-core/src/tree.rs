//! The semantic tree: nodes with kinds, children, and the source spans they
//! came from.

use std::ops::Range;

/// What a node is: the stage 0 vocabulary.
///
/// The constructs Markdown and rST both express natively, plus sections.
/// Everything else is [`Kind::Opaque`], carried exactly and never interpreted
/// (law L8). Attributes (list numbering, code languages, link targets) arrive
/// with the projections that need them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Kind {
    Document,
    /// A section: a [`Kind::Title`], then its content. `level` starts at 1.
    /// In rST the level comes from the order adornment styles first appear;
    /// in Markdown from the heading's level.
    Section {
        level: usize,
    },
    /// A section's title (inline content).
    Title,
    Paragraph,
    BlockQuote,
    BulletList,
    OrderedList,
    ListItem,
    CodeBlock,
    ThematicBreak,
    Emphasis,
    Strong,
    InlineCode,
    Link,
    /// A construct outside the vocabulary: its front end (`"md"`, `"rst"`) and
    /// the front end's own name for it (e.g. `"DIRECTIVE"`).
    Opaque {
        format: &'static str,
        kind: String,
    },
}

/// A node's index in its [`Tree`]. Valid only for that tree; a [`Session`]
/// hands out [`crate::Id`]s that survive writes.
///
/// [`Session`]: crate::Session
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

/// One node: its kind, where it came from, and its children in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: Kind,
    /// Byte ranges of the source this node covers, in order and not
    /// overlapping. Usually one; several for units that aren't contiguous
    /// (a grid-table cell is one range per line).
    pub spans: Vec<Range<usize>>,
    pub children: Vec<NodeId>,
}

impl Node {
    /// From the start of the first span to the end of the last.
    pub fn extent(&self) -> Range<usize> {
        let start = self.spans.first().map_or(0, |s| s.start);
        let end = self.spans.last().map_or(0, |s| s.end);
        start..end
    }
}

/// A semantic tree, stored as an arena: nodes live in one vector and refer
/// to each other by [`NodeId`]. The root is a [`Kind::Document`] covering the
/// whole source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    /// A tree holding only the document node, covering `0..len`.
    pub fn new(len: usize) -> Self {
        Self {
            nodes: vec![Node {
                kind: Kind::Document,
                spans: vec![0..len],
                children: Vec::new(),
            }],
        }
    }

    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }

    /// Add a node as the last child of `parent`.
    pub fn push(&mut self, parent: NodeId, kind: Kind, spans: Vec<Range<usize>>) -> NodeId {
        let id = NodeId(u32::try_from(self.nodes.len()).expect("fewer than 2^32 nodes"));
        self.nodes.push(Node {
            kind,
            spans,
            children: Vec::new(),
        });
        self.nodes[parent.0 as usize].children.push(id);
        id
    }

    /// Every node, parents before children, children in order.
    pub fn preorder(&self) -> Vec<NodeId> {
        let mut out = Vec::with_capacity(self.nodes.len());
        let mut stack = vec![self.root()];
        while let Some(id) = stack.pop() {
            out.push(id);
            stack.extend(self.node(id).children.iter().rev());
        }
        out
    }

    /// The tree as `(depth, kind, spans)` rows in preorder: a readable dump,
    /// and the structural comparison IDs can't disturb.
    pub fn outline(&self) -> Vec<(usize, Kind, Vec<Range<usize>>)> {
        let mut out = Vec::new();
        let mut stack = vec![(self.root(), 0)];
        while let Some((id, depth)) = stack.pop() {
            let node = self.node(id);
            out.push((depth, node.kind.clone(), node.spans.clone()));
            stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
        }
        out
    }

    /// Check the shape every front end must produce for a source of `len`
    /// bytes:
    /// - the root covers `0..len`;
    /// - each node's spans are non-empty as a list, in order, not overlapping,
    ///   and inside the source;
    /// - each child span lies inside one of its parent's spans;
    /// - siblings are in source order and don't overlap.
    pub fn check(&self, len: usize) -> Result<(), String> {
        let root = self.node(self.root());
        if root.spans != [0..len] {
            return Err(format!("root spans {:?}, source is 0..{len}", root.spans));
        }
        for id in self.preorder() {
            let node = self.node(id);
            if node.spans.is_empty() {
                return Err(format!("{:?} {:?} has no spans", id, node.kind));
            }
            for pair in node.spans.windows(2) {
                if pair[0].end > pair[1].start {
                    return Err(format!("{:?} {:?}: spans out of order", id, node.kind));
                }
            }
            if node.spans.iter().any(|s| s.start > s.end || s.end > len) {
                return Err(format!("{:?} {:?}: span outside the source", id, node.kind));
            }
            for &child in &node.children {
                let inner = self.node(child);
                let contained = inner.spans.iter().all(|c| {
                    node.spans
                        .iter()
                        .any(|p| p.start <= c.start && c.end <= p.end)
                });
                if !contained {
                    return Err(format!(
                        "{:?} {:?} {:?} is not inside its parent {:?} {:?}",
                        child, inner.kind, inner.spans, node.kind, node.spans
                    ));
                }
            }
            for pair in node.children.windows(2) {
                let (a, b) = (self.node(pair[0]), self.node(pair[1]));
                if a.extent().end > b.extent().start {
                    return Err(format!(
                        "siblings {:?} {:?} and {:?} {:?} overlap or are out of order",
                        a.kind,
                        a.extent(),
                        b.kind,
                        b.extent()
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_tree_is_a_document_covering_the_source() {
        let tree = Tree::new(5);
        assert_eq!(tree.outline(), [(0, Kind::Document, vec![0..5])]);
        assert_eq!(tree.check(5), Ok(()));
    }

    #[test]
    fn check_rejects_a_child_outside_its_parent() {
        let mut tree = Tree::new(10);
        let section = tree.push(tree.root(), Kind::Section { level: 1 }, vec![0..5]);
        tree.push(section, Kind::Paragraph, vec![4..7]);
        assert!(
            tree.check(10)
                .unwrap_err()
                .contains("not inside its parent")
        );
    }

    #[test]
    fn check_rejects_overlapping_siblings() {
        let mut tree = Tree::new(10);
        tree.push(tree.root(), Kind::Paragraph, vec![0..5]);
        tree.push(tree.root(), Kind::Paragraph, vec![4..9]);
        assert!(tree.check(10).unwrap_err().contains("overlap"));
    }

    #[test]
    fn multi_span_nodes_nest_inside_any_parent_span() {
        let mut tree = Tree::new(20);
        let cell = tree.push(
            tree.root(),
            Kind::Opaque {
                format: "rst",
                kind: "CELL".into(),
            },
            vec![2..5, 12..15],
        );
        tree.push(cell, Kind::Paragraph, vec![3..5, 12..14]);
        assert_eq!(tree.check(20), Ok(()));
    }
}
