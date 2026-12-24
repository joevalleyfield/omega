//! Saving a whole edited view (README, "Saving a whole edited view"): the
//! text of a view of the document, edited as a whole, is aligned block by
//! block with the view the document gives, and only the blocks that differ
//! are written, each through [`Session::put`], [`Session::put_insert`] or
//! [`Session::delete`]. Every byte outside those blocks stays as it was.

use std::collections::BTreeSet;
use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};

use super::{Embed, Id, PutError, Row, Session, Via};
use super::{Project, WriteError};
use crate::tree::{Kind, NodeId, Tree};

/// Why a whole edited view was not saved. A refused save changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// The view is in the document's own format, or the projectors given
    /// are not for the view's format and the document's.
    Formats,
    /// A heading was added, removed or changed. Sections can't be written
    /// through a view.
    Heading,
    /// One block's write was refused, the block's number counted in the
    /// document's blocks (headings not counted) from 1, or 0 for an
    /// insertion before any.
    Block { number: usize, error: PutError },
    /// A deletion was refused.
    Delete { number: usize, error: WriteError },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Formats => f.write_str("a view must be in the other format"),
            Self::Heading => f.write_str(
                "a heading was added, removed or changed, and sections can't be written through \
                 a view; edit the headings in the document's own format",
            ),
            Self::Block { number, error } => {
                write!(f, "block {number} of the document was not written: {error}")
            }
            Self::Delete { number, error } => {
                write!(
                    f,
                    "block {number} of the document was not deleted: {error:?}"
                )
            }
        }
    }
}

impl std::error::Error for SaveError {}

/// What a save did, in blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Saved {
    pub unchanged: usize,
    pub replaced: usize,
    pub inserted: usize,
    pub deleted: usize,
}

/// One place in the flattened document: a heading or a block.
struct Item {
    /// For a heading, its title node.
    node: NodeId,
    level: Option<usize>,
    /// What the item says in the view, without declarations or the final
    /// line ending.
    text: String,
    rows: Vec<Row>,
    digest: u64,
    /// Where it stands in the text it was read from.
    span: std::ops::Range<usize>,
}

impl Item {
    fn same(&self, other: &Self) -> bool {
        self.level == other.level
            && (self.level.is_none() && self.text == other.text
                || self.digest == other.digest && self.rows == other.rows)
    }
}

fn normalized(rows: Vec<Row>) -> Vec<Row> {
    rows.into_iter()
        .map(|(depth, kind, attrs)| match kind {
            Kind::Locked { format } => (
                depth,
                Kind::Opaque {
                    format,
                    kind: "LOCKED".to_owned(),
                },
                attrs,
            ),
            kind => (depth, kind, attrs),
        })
        .collect()
}

fn digest(rows: &[Row]) -> u64 {
    let mut hasher = DefaultHasher::new();
    rows.hash(&mut hasher);
    hasher.finish()
}

/// The headings and blocks of `tree` in document order, descending into
/// sections only: a list or quote is one block.
fn flatten(tree: &Tree, source: &str, mut text_of: impl FnMut(NodeId) -> String) -> Vec<Item> {
    fn walk(tree: &Tree, parent: NodeId, from: usize, out: &mut Vec<(NodeId, Option<usize>)>) {
        for &child in &tree.node(parent).children[from..] {
            if let Kind::Section { level } = tree.node(child).kind {
                let title = tree.node(child).children[0];
                out.push((title, Some(level)));
                walk(tree, child, 1, out);
            } else {
                out.push((child, None));
            }
        }
    }
    let mut found = Vec::new();
    walk(tree, tree.root(), 0, &mut found);
    found
        .into_iter()
        .map(|(node, level)| {
            let rows = normalized(tree.semantic_subtree(source, node));
            Item {
                node,
                level,
                text: text_of(node),
                digest: digest(&rows),
                rows,
                span: tree.node(node).extent(),
            }
        })
        .collect()
}

/// A matched pair of positions, or a gap between two matches.
struct Hunk {
    /// Old items `old.0..old.1` became edited items `new.0..new.1`.
    old: (usize, usize),
    new: (usize, usize),
}

/// The hunks between the longest common run of items, each side's items
/// compared with `Item::same`.
fn hunks(old: &[Item], new: &[Item]) -> Vec<Hunk> {
    let mut head = 0;
    while head < old.len() && head < new.len() && old[head].same(&new[head]) {
        head += 1;
    }
    let mut tail = 0;
    while tail < old.len() - head
        && tail < new.len() - head
        && old[old.len() - 1 - tail].same(&new[new.len() - 1 - tail])
    {
        tail += 1;
    }
    let (o, n) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    // Longest common subsequence of what is left.
    let mut table = vec![vec![0u32; n.len() + 1]; o.len() + 1];
    for i in (0..o.len()).rev() {
        for j in (0..n.len()).rev() {
            table[i][j] = if o[i].same(&n[j]) {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut gap_i, mut gap_j) = (0, 0);
    while i < o.len() && j < n.len() {
        if o[i].same(&n[j]) {
            if (gap_i, gap_j) != (i, j) {
                out.push(Hunk {
                    old: (head + gap_i, head + i),
                    new: (head + gap_j, head + j),
                });
            }
            i += 1;
            j += 1;
            (gap_i, gap_j) = (i, j);
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    if (gap_i, gap_j) != (o.len(), n.len()) {
        out.push(Hunk {
            old: (head + gap_i, head + o.len()),
            new: (head + gap_j, head + n.len()),
        });
    }
    out
}

/// One place in a paired hunk, indexes relative to the hunk's runs.
pub(super) enum Op {
    Pair(usize, usize),
    Delete(usize),
    /// Edited items `from..to` are added.
    Insert(usize, usize),
}

/// How similar two blocks are, 0 if they are not of one kind or share
/// fewer than half of their words: the share, in thousandths.
fn similarity(a: &Item, b: &Item) -> u32 {
    if a.rows.first().map(|r| &r.1) != b.rows.first().map(|r| &r.1) {
        return 0;
    }
    let words = |item: &Item| -> BTreeSet<String> {
        item.text.split_whitespace().map(str::to_owned).collect()
    };
    overlap(&words(a), &words(b))
}

/// The share of their words that two blocks have in common, in thousandths,
/// 0 if it is under half.
pub(super) fn overlap(x: &BTreeSet<String>, y: &BTreeSet<String>) -> u32 {
    let shared = x.intersection(y).count();
    let all = x.union(y).count();
    if all == 0 || shared * 2 < all {
        return 0;
    }
    u32::try_from(shared * 1000 / all).unwrap_or(0)
}

/// The in-order pairing of old blocks with `n` new ones that maximizes total
/// similarity (`sim[old][new]`), or `None` when no block is paired or two pairings tie, and
/// the run is then replaced as a region (README, "Saving a whole edited
/// view").
pub(super) fn pairing(sim: &[Vec<u32>], n: usize) -> Option<Vec<Op>> {
    let m = sim.len();
    // best[i][j]: (total, number of pair sets reaching it) for olds[i..] and
    // news[j..]; an old block is unpaired or paired with one later edited.
    let mut best = vec![vec![(0u32, 1u32); n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in 0..=n {
            let mut top = best[i + 1][j];
            for k in j..n {
                if sim[i][k] == 0 {
                    continue;
                }
                let (score, count) = best[i + 1][k + 1];
                let score = score + sim[i][k];
                if score > top.0 {
                    top = (score, count);
                } else if score == top.0 {
                    top.1 = top.1.saturating_add(count);
                }
            }
            best[i][j] = top;
        }
    }
    if best[0][0].0 == 0 || best[0][0].1 != 1 {
        return None;
    }
    let (mut ops, mut j) = (Vec::new(), 0);
    for i in 0..m {
        let target = best[i][j].0;
        let paired = (j..n).find(|&k| sim[i][k] > 0 && sim[i][k] + best[i + 1][k + 1].0 == target);
        match paired {
            Some(k) => {
                if k > j {
                    ops.push(Op::Insert(j, k));
                }
                ops.push(Op::Pair(i, k));
                j = k + 1;
            }
            None => ops.push(Op::Delete(i)),
        }
    }
    if j < n {
        ops.push(Op::Insert(j, n));
    }
    Some(ops)
}

/// What a hunk is to do, with the IDs it needs fixed before any write.
enum Step {
    Put {
        id: Id,
        number: usize,
        content: String,
    },
    Insert {
        /// The ID of the item the new blocks follow, and whether it is a
        /// heading (then they open its section); `None` for the document's
        /// start.
        after: Option<(Id, bool)>,
        number: usize,
        content: String,
    },
    Delete {
        id: Id,
        number: usize,
    },
}

impl<E: Embed + Clone> Session<E> {
    /// Save `edited`, the whole text of this document's view `via` after an
    /// edit, into the document: the blocks that differ from what the view
    /// showed are written, and no byte outside them changes. `native` is the
    /// projector for the document's own format.
    ///
    /// The view as it stands is aligned with `edited` block by block. A block
    /// the two share is left alone, even if `edited` spells it differently
    /// in a way that means the same ([`Session::put`] changes nothing then).
    /// A run of old blocks that became a run of edited blocks of the same
    /// length is put pairwise; one old block that became several, or none
    /// that became some, is put or inserted; a run of several old blocks that
    /// changed in count is paired by similarity (put the pairs, delete the
    /// old blocks left, insert the edited ones left) if that is unique, and
    /// otherwise replaced as a region (the first old block put with all the
    /// edited text, the others deleted). A save is never refused for its
    /// size. A changed heading, or one write refused, refuses the whole save
    /// and changes nothing.
    ///
    /// # Errors
    ///
    /// A [`SaveError`] names why.
    pub fn save_view(
        &mut self,
        edited: &str,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Result<Saved, SaveError> {
        self.formats(via, Some(native))
            .map_err(|_| SaveError::Formats)?;
        let body = |text: &str| via.writer.declarations(text).1.to_owned();
        // The old items, each as the view shows it alone.
        let old = flatten(&self.tree, &self.source, |node| {
            let shown = via.writer.project(&self.tree.forest(&[node]), &self.source);
            body(&shown).trim_end_matches(['\n', '\r']).to_owned()
        });
        let ids: Vec<Id> = old.iter().map(|item| self.id(item.node)).collect();
        let edited = body(edited);
        let tree = via.reader.embed(&edited);
        let new = flatten(&tree, &edited, |node| {
            let extent = tree.node(node).extent();
            edited[extent].trim_end_matches(['\n', '\r']).to_owned()
        });

        let hunks = hunks(&old, &new);
        let blocks_before = |at: usize| old[..at].iter().filter(|i| i.level.is_none()).count();
        let mut saved = Saved {
            unchanged: old.iter().filter(|i| i.level.is_none()).count(),
            ..Saved::default()
        };
        let mut steps = Vec::new();
        for hunk in &hunks {
            let (olds, news) = (&old[hunk.old.0..hunk.old.1], &new[hunk.new.0..hunk.new.1]);
            if olds.iter().chain(news).any(|item| item.level.is_some()) {
                return Err(SaveError::Heading);
            }
            let content = |news: &[Item]| {
                let (first, last) = (&news[0], &news[news.len() - 1]);
                let text = &edited[first.span.start..last.span.end];
                format!("{}\n", text.trim_end_matches(['\n', '\r']))
            };
            let number = blocks_before(hunk.old.0) + 1;
            match (olds.len(), news.len()) {
                (0, 0) => {}
                (0, _) => {
                    let after = hunk
                        .old
                        .0
                        .checked_sub(1)
                        .map(|i| (ids[i], old[i].level.is_some()));
                    steps.push(Step::Insert {
                        after,
                        number: number - 1,
                        content: content(news),
                    });
                    saved.inserted += news.len();
                }
                (_, 0) => {
                    for (k, _) in olds.iter().enumerate() {
                        steps.push(Step::Delete {
                            id: ids[hunk.old.0 + k],
                            number: number + k,
                        });
                    }
                    saved.deleted += olds.len();
                    saved.unchanged -= olds.len();
                }
                (m, n) if m == n => {
                    for k in 0..m {
                        steps.push(Step::Put {
                            id: ids[hunk.old.0 + k],
                            number: number + k,
                            content: content(&news[k..=k]),
                        });
                    }
                    saved.replaced += m;
                    saved.unchanged -= m;
                }
                (1, _) => {
                    steps.push(Step::Put {
                        id: ids[hunk.old.0],
                        number,
                        content: content(news),
                    });
                    saved.replaced += 1;
                    saved.unchanged -= 1;
                }
                (m, _) => {
                    let sim: Vec<Vec<u32>> = olds
                        .iter()
                        .map(|o| news.iter().map(|w| similarity(o, w)).collect())
                        .collect();
                    let Some(ops) = pairing(&sim, news.len()) else {
                        // No unique pairing: nothing is guessed. The run is
                        // replaced as a region, the first old block put with
                        // all the edited text and the others deleted.
                        steps.push(Step::Put {
                            id: ids[hunk.old.0],
                            number,
                            content: content(news),
                        });
                        for k in 1..m {
                            steps.push(Step::Delete {
                                id: ids[hunk.old.0 + k],
                                number: number + k,
                            });
                        }
                        saved.replaced += 1;
                        saved.deleted += m - 1;
                        saved.inserted += news.len() - 1;
                        saved.unchanged -= m;
                        continue;
                    };
                    // `anchor` is the old item the next insertion follows.
                    let mut anchor = hunk.old.0.checked_sub(1);
                    let at = |i: usize| (ids[i], old[i].level.is_some());
                    for op in ops {
                        match op {
                            Op::Pair(i, j) => {
                                let k = hunk.old.0 + i;
                                steps.push(Step::Put {
                                    id: ids[k],
                                    number: number + i,
                                    content: content(&news[j..=j]),
                                });
                                saved.replaced += 1;
                                saved.unchanged -= 1;
                                anchor = Some(k);
                            }
                            Op::Delete(i) => {
                                let k = hunk.old.0 + i;
                                steps.push(Step::Delete {
                                    id: ids[k],
                                    number: number + i,
                                });
                                saved.deleted += 1;
                                saved.unchanged -= 1;
                                anchor = Some(k);
                            }
                            Op::Insert(from, to) => {
                                steps.push(Step::Insert {
                                    after: anchor.map(at),
                                    number: anchor.map_or(0, |k| blocks_before(k + 1)),
                                    content: content(&news[from..to]),
                                });
                                saved.inserted += to - from;
                            }
                        }
                    }
                }
            }
        }
        // Later places first, so the earlier ones keep their positions; the
        // work is done on a copy and kept only if every step is accepted.
        let mut trial = self.clone();
        for step in steps.into_iter().rev() {
            match step {
                Step::Put {
                    id,
                    number,
                    content,
                } => {
                    trial
                        .put(id, &content, via, native)
                        .map_err(|error| SaveError::Block { number, error })?;
                }
                Step::Insert {
                    after,
                    number,
                    content,
                } => {
                    let (parent, index) = trial.place_after(after);
                    trial
                        .put_insert(parent, index, &content, via, native)
                        .map_err(|error| SaveError::Block { number, error })?;
                }
                Step::Delete { id, number } => {
                    trial
                        .delete(id)
                        .map_err(|error| SaveError::Delete { number, error })?;
                }
            }
        }
        *self = trial;
        Ok(saved)
    }

    /// The container and child position just after the item `after` names:
    /// a block's own place, the start of a heading's section, or the start
    /// of the document.
    fn place_after(&self, after: Option<(Id, bool)>) -> (Id, usize) {
        let Some((id, heading)) = after else {
            return (self.id(self.tree.root()), 0);
        };
        let node = self.nodes[&id];
        let parent = self.tree.parent(node).expect("an item has a parent");
        if heading {
            return (self.id(parent), 1);
        }
        let at = self
            .tree
            .node(parent)
            .children
            .iter()
            .position(|&c| c == node)
            .expect("a child of its parent");
        (self.id(parent), at + 1)
    }
}
