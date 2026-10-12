//! Sessions: the interval during which Ω holds authority over a document
//! (README, "Sessions"). A session embeds a source text, hands out IDs that
//! name nodes, applies structured writes, and flushes text.
//!
//! In stage 0 the trivia layer is the source text itself, so flushing an
//! unedited session gives back exactly what was embedded (law L2), and a
//! write is a splice of the source followed by a re-embed.

use std::collections::HashMap;
use std::ops::Range;

use crate::tree::{Kind, NodeId, Tree};

/// A front end: turns source text into a semantic [`Tree`] whose spans
/// index into that text. Implemented by `omega-md` and `omega-rst`.
pub trait Embed {
    /// The format's short name, as used in [`Kind::Opaque`] (`"md"`, `"rst"`).
    fn format(&self) -> &'static str;

    fn embed(&self, source: &str) -> Tree;
}

/// A projector: writes a document in its format, in the format's default
/// spelling (stage 0 has no styles yet).
///
/// `source` is the text `tree`'s spans index into, in whatever format the
/// tree came from. An opaque node of the projector's own format is written as
/// its raw text; an opaque node of another format, and anything else the
/// format can't express, travels in the format's carriers, which its
/// [`Embed`] decodes.
pub trait Project {
    /// The format's short name, as [`Embed::format`].
    fn format(&self) -> &'static str;

    fn project(&self, tree: &Tree, source: &str) -> String;
}

/// A node's name for the length of a session. IDs survive writes that
/// don't touch their node; they never name a different node, and they mean
/// nothing to another session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u64);

/// Why a write was refused. A refused write changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The ID was never handed out by this session, or its node is gone.
    UnknownId(Id),
    /// The node covers several source ranges (a table cell, say), so there
    /// is no single range to replace. Stage 0 only writes contiguous nodes.
    NotContiguous(Id),
}

/// A document under Ω's authority. `E` is the front end that embeds it.
pub struct Session<E: Embed> {
    embedder: E,
    source: String,
    tree: Tree,
    /// Which node each live ID names in the current tree.
    nodes: HashMap<Id, NodeId>,
    /// The reverse, for every node in the current tree.
    ids: HashMap<NodeId, Id>,
    next: u64,
}

impl<E: Embed> Session<E> {
    /// Start a session by embedding `source`. Every node gets an ID.
    pub fn open(embedder: E, source: String) -> Self {
        let tree = embedder.embed(&source);
        let mut session = Self {
            embedder,
            source,
            tree,
            nodes: HashMap::new(),
            ids: HashMap::new(),
            next: 0,
        };
        for node in session.tree.preorder() {
            session.fresh(node);
        }
        session
    }

    fn fresh(&mut self, node: NodeId) -> Id {
        let id = Id(self.next);
        self.next += 1;
        self.nodes.insert(id, node);
        self.ids.insert(node, id);
        id
    }

    /// The current semantic tree.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The ID naming `node` of the current tree.
    pub fn id(&self, node: NodeId) -> Id {
        self.ids[&node]
    }

    /// The node an ID names, if it is still live.
    pub fn node(&self, id: Id) -> Option<NodeId> {
        self.nodes.get(&id).copied()
    }

    /// The source text a contiguous node covers.
    pub fn text(&self, id: Id) -> Result<&str, WriteError> {
        let span = self.single_span(id)?;
        Ok(&self.source[span])
    }

    fn single_span(&self, id: Id) -> Result<Range<usize>, WriteError> {
        let node = self.node(id).ok_or(WriteError::UnknownId(id))?;
        match self.tree.node(node).spans.as_slice() {
            [span] => Ok(span.clone()),
            _ => Err(WriteError::NotContiguous(id)),
        }
    }

    /// The document as text. In stage 0 this is the source with every write
    /// applied, byte for byte.
    pub fn flush(&self) -> &str {
        &self.source
    }

    /// The document viewed in `projector`'s format: the source itself when
    /// that's the document's own format (law L2), else a projection.
    pub fn view(&self, projector: &impl Project) -> String {
        if projector.format() == self.embedder.format() {
            self.source.clone()
        } else {
            projector.project(&self.tree, &self.source)
        }
    }

    /// Replace the source of the node `id` names with `source`, already
    /// spelled in the document's own format, then re-embed.
    ///
    /// Re-anchoring is by span (a degenerate form of the README's
    /// re-anchoring): a node keeps its ID when the re-embedded tree has a node
    /// of the same kind at the same spans, shifted past the bytes that
    /// actually changed. That covers nodes before and after the change, nodes
    /// that contain it, and the replaced node itself when it still parses as
    /// the same kind, even under a new parent. Nodes the change cuts into lose
    /// their IDs; new nodes get fresh ones.
    /// The whole document is re-embedded because one node's text can change
    /// how its neighbours parse (an rST paragraph ending in `::` makes the
    /// next block literal).
    pub fn replace(&mut self, id: Id, source: &str) -> Result<(), WriteError> {
        let edit = self.single_span(id)?;
        let mut text = String::with_capacity(self.source.len() - edit.len() + source.len());
        text.push_str(&self.source[..edit.start]);
        text.push_str(source);
        text.push_str(&self.source[edit.end..]);
        let tree = self.embedder.embed(&text);
        // Re-anchor against only the bytes that changed: text the old and new
        // spellings share at either end isn't part of the edit. This makes
        // self-assignment an empty edit that touches no node.
        let old = self.source[edit.clone()].as_bytes();
        let new = source.as_bytes();
        let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let suffix = old[prefix..]
            .iter()
            .rev()
            .zip(new[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let changed = edit.start + prefix..edit.end - suffix;
        let changed_len = new.len() - prefix - suffix;

        // Index the new tree by (kind, spans); several nodes can share both
        // (a block quote directly inside a block quote), so keep them in
        // preorder and hand them out in that order.
        let mut by_place: HashMap<(Kind, Vec<Range<usize>>), Vec<NodeId>> = HashMap::new();
        for node in tree.preorder() {
            let n = tree.node(node);
            by_place
                .entry((n.kind.clone(), n.spans.clone()))
                .or_default()
                .push(node);
        }
        for list in by_place.values_mut() {
            list.reverse();
        }

        let mut nodes = HashMap::new();
        let mut ids = HashMap::new();
        for old in self.tree.preorder() {
            let n = self.tree.node(old);
            let Some(spans) = shift(&n.spans, &changed, changed_len) else {
                continue;
            };
            if let Some(new) = by_place
                .get_mut(&(n.kind.clone(), spans))
                .and_then(Vec::pop)
            {
                let id = self.ids[&old];
                nodes.insert(id, new);
                ids.insert(new, id);
            }
        }
        self.source = text;
        self.tree = tree;
        self.nodes = nodes;
        self.ids = ids;
        for node in self.tree.preorder() {
            if !self.ids.contains_key(&node) {
                self.fresh(node);
            }
        }
        Ok(())
    }
}

/// Where `spans` land after `edit` is replaced by `len` bytes, or `None` if
/// any of them overlaps the edit without containing it. A span ending where
/// the edit starts precedes it; a span starting where it ends follows it.
fn shift(spans: &[Range<usize>], edit: &Range<usize>, len: usize) -> Option<Vec<Range<usize>>> {
    let moved = |at: usize| at + len - edit.len();
    spans
        .iter()
        .map(|s| {
            if s.end <= edit.start {
                Some(s.clone())
            } else if s.start >= edit.end {
                Some(moved(s.start)..moved(s.end))
            } else if s.start <= edit.start && s.end >= edit.end {
                Some(s.start..moved(s.end))
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A toy front end: blank-line-separated blocks; a block starting with
    /// `# ` is a level-1 section title, and the section runs to the next one.
    struct Toy;

    impl Embed for Toy {
        fn format(&self) -> &'static str {
            "toy"
        }

        fn embed(&self, source: &str) -> Tree {
            // Blocks as (span, is a title).
            let mut blocks = Vec::new();
            let mut at = 0;
            for block in source.split_inclusive("\n\n") {
                let span = at..at + block.trim_end().len();
                at += block.len();
                if !span.is_empty() {
                    blocks.push((span, block.starts_with("# ")));
                }
            }
            let mut tree = Tree::new(source.len());
            let mut section = None;
            for (k, (span, title)) in blocks.iter().enumerate() {
                if *title {
                    // A section runs to the next title, or to the end.
                    let end = blocks[k + 1..]
                        .iter()
                        .find(|(_, t)| *t)
                        .map_or(source.len(), |(s, _)| s.start);
                    let s = tree.push(
                        tree.root(),
                        Kind::Section { level: 1 },
                        vec![span.start..end],
                    );
                    tree.push(s, Kind::Title, vec![span.clone()]);
                    section = Some(s);
                } else {
                    tree.push(
                        section.unwrap_or(tree.root()),
                        Kind::Paragraph,
                        vec![span.clone()],
                    );
                }
            }
            tree
        }
    }

    fn session(text: &str) -> Session<Toy> {
        Session::open(Toy, text.to_owned())
    }

    /// The ID of the `n`th node (preorder) of the current tree.
    fn nth(s: &Session<Toy>, n: usize) -> Id {
        s.id(s.tree().preorder()[n])
    }

    #[test]
    fn an_unedited_session_flushes_its_source() {
        let s = session("# A\n\npara\n\n# B\n\nmore\n");
        assert_eq!(s.flush(), "# A\n\npara\n\n# B\n\nmore\n");
        assert_eq!(s.tree().check(s.flush().len()), Ok(()));
    }

    #[test]
    fn self_assignment_is_a_no_op() {
        let mut s = session("# A\n\npara\n\n# B\n\nmore\n");
        let before = s.tree().outline();
        let ids: Vec<Id> = s.tree().preorder().into_iter().map(|n| s.id(n)).collect();
        for &id in &ids {
            let text = s.text(id).unwrap().to_owned();
            s.replace(id, &text).unwrap();
        }
        assert_eq!(s.flush(), "# A\n\npara\n\n# B\n\nmore\n");
        assert_eq!(s.tree().outline(), before);
        assert!(ids.iter().all(|&id| s.node(id).is_some()));
    }

    #[test]
    fn a_write_changes_only_its_node_and_untouched_ids_survive() {
        let mut s = session("# A\n\npara\n\n# B\n\nmore\n");
        let (doc, a, title_a, para, b, more) = (
            nth(&s, 0),
            nth(&s, 1),
            nth(&s, 2),
            nth(&s, 3),
            nth(&s, 4),
            nth(&s, 6),
        );
        s.replace(para, "a longer paragraph").unwrap();
        assert_eq!(s.flush(), "# A\n\na longer paragraph\n\n# B\n\nmore\n");
        // The paragraph is the same kind at the shifted span; everything
        // else either precedes, follows or contains the edit.
        for id in [doc, a, title_a, para, b, more] {
            assert!(s.node(id).is_some(), "{id:?} lost");
        }
        assert_eq!(s.text(more).unwrap(), "more");
        assert_eq!(s.text(para).unwrap(), "a longer paragraph");
        // Re-embedding the flushed text gives the same structure.
        assert_eq!(s.tree().outline(), Toy.embed(s.flush()).outline());
    }

    #[test]
    fn a_write_that_changes_a_nodes_kind_retires_its_id_only() {
        let mut s = session("para\n\nmore\n");
        let para = nth(&s, 1);
        let more = nth(&s, 2);
        s.replace(para, "# Now a title").unwrap();
        assert_eq!(s.node(para), None);
        // `more` is now inside the new section, but it is still the same
        // paragraph at the same place, so it keeps its ID.
        assert_eq!(s.text(more).unwrap(), "more");
        assert_eq!(s.tree().check(s.flush().len()), Ok(()));
    }

    #[test]
    fn writes_to_unknown_or_retired_ids_are_refused() {
        let mut s = session("para\n");
        let para = nth(&s, 1);
        s.replace(para, "# Title").unwrap();
        assert_eq!(s.replace(para, "x"), Err(WriteError::UnknownId(para)));
        assert_eq!(s.flush(), "# Title\n");
    }

    #[test]
    fn spans_shift_around_an_edit() {
        let edit = 10..15;
        assert_eq!(shift(&[0..5], &edit, 8), Some(vec![0..5]));
        assert_eq!(shift(&[20..25], &edit, 8), Some(vec![23..28]));
        assert_eq!(shift(&[5..30], &edit, 2), Some(vec![5..27]));
        assert_eq!(shift(&[12..13], &edit, 2), None);
        assert_eq!(shift(&[0..5, 20..25], &edit, 5), Some(vec![0..5, 20..25]));
    }
}
