//! Saving a whole edited view (README, "Saving a whole edited view"): the
//! text of a view of the document, edited as a whole, is aligned block by
//! block with the view the document gives, and only the blocks that differ
//! are written, each through [`Session::put`], [`Session::put_insert`] or
//! [`Session::delete`]. Every byte outside those blocks stays as it was.

use std::collections::BTreeSet;
use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};

use super::headings::FindTitle;
use super::{Among, Astray, Embed, Id, PutError, Row, Session, Via};
use super::{Project, WriteError};
use crate::tree::{Kind, NodeId, Tree, link_key};

/// Why a whole edited view was not saved. A refused save changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// The view is in the document's own format, or the projectors given
    /// are not for the view's format and the document's.
    Formats,
    /// This heading, new, changed or removed, can't be written: the
    /// document's format can't hold it in its place, or its words can't
    /// cross.
    Heading {
        title: String,
        /// The document's format.
        format: &'static str,
    },
    /// One block's write was refused, the block's number counted in the
    /// document's blocks (headings not counted) from 1, or 0 for an
    /// insertion before any.
    Block { number: usize, error: PutError },
    /// The view has a link by the words of a heading, and the document has no
    /// one heading with them for it to lead to.
    NoHeading { name: String },
    /// Links that lead to a heading couldn't lead there any more.
    Links(Astray),
    /// A deletion was refused.
    Delete { number: usize, error: WriteError },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Formats => f.write_str("a view must be in the other format"),
            Self::Heading { title, format } => {
                write!(f, "the heading {title:?} can't be written in the document")?;
                if *format == "rst" {
                    f.write_str(
                        "; in rST a heading can't skip a level, and none can be above the \
                         level of the first",
                    )?;
                }
                Ok(())
            }
            Self::Block { number, error } => {
                write!(f, "block {number} of the document was not written: {error}")
            }
            Self::NoHeading { name } => write!(
                f,
                "a link goes by the heading {name:?}, and the document has no one heading, and \
                 nothing else, of that name"
            ),
            Self::Links(astray) => astray.fmt(f),
            Self::Delete { number, error } => {
                write!(f, "block {number} of the document was not deleted: ")?;
                match error {
                    WriteError::Inexpressible(_) => f.write_str(
                        "the rest would read differently without it (a link may go by a name it \
                         defines, or by a heading)",
                    ),
                    error => write!(f, "{error:?}"),
                }
            }
        }
    }
}

impl std::error::Error for SaveError {}

/// A heading whose lines in the view weren't edited, but which is at another
/// level there because of an edit elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shifted {
    pub title: String,
    pub was: usize,
    pub now: usize,
}

/// What a save did, in blocks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Saved {
    pub unchanged: usize,
    pub replaced: usize,
    pub inserted: usize,
    pub deleted: usize,
    /// Headings changed, added or removed; the other counts leave them out.
    pub headings: usize,
    /// Headings that an edit elsewhere in the view moved to another level, in
    /// order. An rST view does this: its levels are numbered in the order
    /// their underlines first appear.
    pub shifted: Vec<Shifted>,
}

/// One place in the flattened document: a heading or a block.
pub(super) struct Item {
    /// For a heading, its title node.
    pub(super) node: NodeId,
    pub(super) level: Option<usize>,
    /// What the item says in the view, without declarations or the final
    /// line ending.
    pub(super) text: String,
    rows: Vec<Row>,
    digest: u64,
    /// Where it stands in the text it was read from.
    span: std::ops::Range<usize>,
}

impl Item {
    fn same(&self, other: &Self) -> bool {
        // The same text can go by the name of an image defined elsewhere.
        let images = |item: &Self| -> Vec<Row> {
            let shown = |row: &&Row| matches!(row.1, Kind::Image | Kind::Link);
            match item.rows.iter().any(|row| row.1 == Kind::Image) {
                true => item.rows.iter().filter(shown).cloned().collect(),
                false => Vec::new(),
            }
        };
        self.level == other.level
            && (self.level.is_none() && self.text == other.text && images(self) == images(other)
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

/// The headings of the view `old` that stand in `new` with the same lines but
/// at another level.
fn shifted(old: &Tree, old_text: &str, new: &Tree, new_text: &str) -> Vec<Shifted> {
    fn headings<'t>(tree: &Tree, text: &'t str) -> Vec<(&'t str, usize)> {
        let nodes = tree.preorder().into_iter();
        nodes
            .filter_map(|node| match tree.node(node).kind {
                Kind::Section { level } => {
                    let title = tree.node(tree.node(node).children[0]).extent();
                    Some((text[title].trim_end(), level))
                }
                _ => None,
            })
            .collect()
    }
    let (old, new) = (headings(old, old_text), headings(new, new_text));
    let mut out = Vec::new();
    let mut note = |olds: std::ops::Range<usize>, from: usize| {
        for (&(lines, was), &(_, now)) in old[olds].iter().zip(&new[from..]) {
            if was != now {
                let title = lines.lines().find_title();
                out.push(Shifted { title, was, now });
            }
        }
    };
    let (mut i, mut j) = (0, 0);
    for hunk in hunks(&old, &new, |a, b| a.0 == b.0) {
        note(i..hunk.old.0, j);
        (i, j) = (hunk.old.1, hunk.new.1);
    }
    note(i..old.len(), j);
    out
}

/// A matched pair of positions, or a gap between two matches.
pub(super) struct Hunk {
    /// Old items `old.0..old.1` became edited items `new.0..new.1`.
    pub(super) old: (usize, usize),
    pub(super) new: (usize, usize),
}

/// The hunks between the longest common run of items, each side's items
/// compared with `same`.
pub(super) fn hunks<T>(old: &[T], new: &[T], same: impl Fn(&T, &T) -> bool) -> Vec<Hunk> {
    let mut head = 0;
    while head < old.len() && head < new.len() && same(&old[head], &new[head]) {
        head += 1;
    }
    let mut tail = 0;
    while tail < old.len() - head
        && tail < new.len() - head
        && same(&old[old.len() - 1 - tail], &new[new.len() - 1 - tail])
    {
        tail += 1;
    }
    let (o, n) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    // Longest common subsequence of what is left.
    let mut table = vec![vec![0u32; n.len() + 1]; o.len() + 1];
    for i in (0..o.len()).rev() {
        for j in (0..n.len()).rev() {
            table[i][j] = if same(&o[i], &n[j]) {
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
        if same(&o[i], &n[j]) {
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

impl Step {
    fn place(&self) -> Option<Id> {
        match self {
            Self::Put { id, .. } | Self::Delete { id, .. } => Some(*id),
            Self::Insert { after, .. } => after.map(|(id, _)| id),
        }
    }

    /// Whether the two write at the same place, so that their order counts.
    fn beside(&self, other: &Self) -> bool {
        self.place() == other.place()
    }
}

/// What a save is to do, worked out hunk by hunk before any write.
struct Plan<'a> {
    old: &'a [Item],
    new: &'a [Item],
    ids: &'a [Id],
    edited: &'a str,
    steps: Vec<Step>,
    /// For each edited item that is an old heading: that heading, and whether
    /// it changed.
    headings: Vec<Option<(Id, bool)>>,
    saved: Saved,
}

impl<'a> Plan<'a> {
    fn new(old: &'a [Item], new: &'a [Item], ids: &'a [Id], edited: &'a str) -> Self {
        Self {
            old,
            new,
            ids,
            edited,
            steps: Vec::new(),
            headings: vec![None; new.len()],
            saved: Saved {
                unchanged: old.iter().filter(|i| i.level.is_none()).count(),
                ..Saved::default()
            },
        }
    }

    /// The old items `olds` are the edited ones from `from` on.
    fn same(&mut self, olds: std::ops::Range<usize>, from: usize) {
        for (i, j) in olds.zip(from..) {
            if self.old[i].level.is_some() {
                self.headings[j] = Some((self.ids[i], false));
            }
        }
    }

    fn hunk(&mut self, hunk: &Hunk) {
        let part = |items: &[Item], range: (usize, usize)| -> (Vec<usize>, Vec<usize>) {
            (range.0..range.1).partition(|&i| items[i].level.is_some())
        };
        let (old_heads, old_blocks) = part(self.old, hunk.old);
        let (new_heads, new_blocks) = part(self.new, hunk.new);
        let pairs: Vec<(usize, usize)> = if old_heads.len() == new_heads.len() {
            old_heads
                .iter()
                .copied()
                .zip(new_heads.iter().copied())
                .collect()
        } else {
            let sim: Vec<Vec<u32>> = old_heads
                .iter()
                .map(|&i| {
                    let alike = |&j: &usize| similarity(&self.old[i], &self.new[j]);
                    new_heads.iter().map(alike).collect()
                })
                .collect();
            pairing(&sim, new_heads.len())
                .into_iter()
                .flatten()
                .filter_map(|op| match op {
                    Op::Pair(i, j) => Some((old_heads[i], new_heads[j])),
                    _ => None,
                })
                .collect()
        };
        self.saved.headings += old_heads.len() + new_heads.len() - pairs.len();
        // The blocks between two paired headings are a hunk of their own.
        let mut anchor = hunk.old.0.checked_sub(1);
        let (mut i, mut j) = (hunk.old.0, hunk.new.0);
        for &(x, y) in pairs.iter().chain([&(hunk.old.1, hunk.new.1)]) {
            let within = |blocks: &[usize], from: usize, to: usize| -> Vec<usize> {
                let inside = |b: &&usize| (from..to).contains(*b);
                blocks.iter().filter(inside).copied().collect()
            };
            self.blocks(
                &within(&old_blocks, i, x),
                &within(&new_blocks, j, y),
                anchor,
            );
            if x < hunk.old.1 {
                self.headings[y] = Some((self.ids[x], true));
                anchor = Some(x);
            }
            (i, j) = (x + 1, y + 1);
        }
    }

    /// The number of the old item `at` among the blocks, from 1; of a
    /// heading, the number of the block before it.
    fn number(&self, at: usize) -> usize {
        let blocks = self.old[..=at].iter().filter(|i| i.level.is_none());
        blocks.count()
    }

    /// The edited text of a run of blocks that no heading interrupts.
    fn content(&self, news: &[usize]) -> String {
        let (first, last) = (&self.new[news[0]], &self.new[news[news.len() - 1]]);
        let text = &self.edited[first.span.start..last.span.end];
        format!("{}\n", text.trim_end_matches(['\n', '\r']))
    }

    fn put(&mut self, at: usize, news: &[usize]) {
        self.steps.push(Step::Put {
            id: self.ids[at],
            number: self.number(at),
            content: self.content(news),
        });
        self.saved.replaced += 1;
        self.saved.unchanged -= 1;
    }

    fn delete(&mut self, at: usize) {
        self.steps.push(Step::Delete {
            id: self.ids[at],
            number: self.number(at),
        });
        self.saved.deleted += 1;
        self.saved.unchanged -= 1;
    }

    /// Insert `news` after the old item `anchor`, a step for each run that no
    /// heading interrupts.
    fn insert(&mut self, news: &[usize], anchor: Option<usize>) {
        for run in news.chunk_by(|a, b| a + 1 == *b) {
            self.steps.push(Step::Insert {
                after: anchor.map(|i| (self.ids[i], self.old[i].level.is_some())),
                number: anchor.map_or(0, |i| self.number(i)),
                content: self.content(run),
            });
        }
        self.saved.inserted += news.len();
    }

    /// The old blocks `olds` became the edited blocks `news`; `anchor` is the
    /// old item before them.
    fn blocks(&mut self, olds: &[usize], news: &[usize], mut anchor: Option<usize>) {
        let (m, n) = (olds.len(), news.len());
        let whole = news.windows(2).all(|w| w[0] + 1 == w[1]);
        if m == 0 {
            if n > 0 {
                self.insert(news, anchor);
            }
        } else if n == 0 {
            for &i in olds {
                self.delete(i);
            }
        } else if m == n {
            for (k, &i) in olds.iter().enumerate() {
                self.put(i, &news[k..=k]);
            }
        } else if m == 1 && whole {
            self.put(olds[0], news);
        } else {
            let sim: Vec<Vec<u32>> = olds
                .iter()
                .map(|&i| {
                    let alike = |&j: &usize| similarity(&self.old[i], &self.new[j]);
                    news.iter().map(alike).collect()
                })
                .collect();
            match pairing(&sim, n) {
                Some(ops) => {
                    // `anchor` is the old item the next insertion follows.
                    for op in ops {
                        match op {
                            Op::Pair(i, j) => {
                                self.put(olds[i], &news[j..=j]);
                                anchor = Some(olds[i]);
                            }
                            Op::Delete(i) => {
                                self.delete(olds[i]);
                                anchor = Some(olds[i]);
                            }
                            Op::Insert(from, to) => self.insert(&news[from..to], anchor),
                        }
                    }
                }
                // No unique pairing: nothing is guessed. The run is replaced
                // as a region, the first old block put with all the edited
                // text and the others deleted.
                None if whole => {
                    self.put(olds[0], news);
                    for &i in &olds[1..] {
                        self.delete(i);
                    }
                    self.saved.inserted += n - 1;
                }
                // A heading stands among the edited blocks, so no one put
                // holds them all: in order, as far as both go.
                None => {
                    for (k, &i) in olds.iter().enumerate() {
                        if k < n {
                            self.put(i, &news[k..=k]);
                        } else {
                            self.delete(i);
                        }
                    }
                    if n > m {
                        self.insert(&news[m..], Some(olds[m - 1]));
                    }
                }
            }
        }
    }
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
    /// edited text, the others deleted). Headings are written after the
    /// blocks: changed, added or removed. A save is never refused for its
    /// size. One write refused refuses the whole save and changes nothing.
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
        let saved = self.keeping_links(|s| s.save_view_in(edited, via, native), SaveError::Links);
        self.coming_substitutions.clear();
        saved
    }

    fn save_view_in(
        &mut self,
        edited: &str,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Result<Saved, SaveError> {
        self.formats(via, Some(native))
            .map_err(|_| SaveError::Formats)?;
        let body = |text: &str| via.writer.declarations(text).1.to_owned();
        // What the edited view declares its images by goes with them.
        let substitutions = via.reader.embed(edited).substitutions().to_vec();
        if !substitutions.is_empty() {
            self.coming_substitutions = substitutions;
        }
        let edited = body(edited);
        // A renamed heading takes its links along, in the document and in the
        // edited text, before anything is compared.
        if let Some((mut renamed, edited, count)) = self.renamed_headings(&edited, via, native) {
            let mut saved = renamed.save_view_in(&edited, via, native)?;
            saved.headings += count;
            *self = renamed;
            return Ok(saved);
        }
        // The old items, each as the view shows it alone.
        let old = flatten(&self.tree, &self.source, |node| {
            let shown = via.writer.project(&self.tree.forest(&[node]), &self.source);
            body(&shown).trim_end_matches(['\n', '\r']).to_owned()
        });
        let ids: Vec<Id> = old.iter().map(|item| self.id(item.node)).collect();
        let tree = self.reads_view(via, &edited);
        let new = flatten(&tree, &edited, |node| {
            let extent = tree.node(node).extent();
            edited[extent].trim_end_matches(['\n', '\r']).to_owned()
        });

        let hunks = hunks(&old, &new, Item::same);
        let mut plan = Plan::new(&old, &new, &ids, &edited);
        let (mut i, mut j) = (0, 0);
        for hunk in &hunks {
            plan.same(i..hunk.old.0, j);
            plan.hunk(hunk);
            (i, j) = (hunk.old.1, hunk.new.1);
        }
        plan.same(i..old.len(), j);
        let Plan {
            steps,
            headings,
            mut saved,
            ..
        } = plan;
        // Later places first, so the earlier ones keep their positions; the
        // work is done on a copy and kept only if every step is accepted. A
        // link can only be written where its name is defined, and a
        // definition only go when no link needs it, so a step that is refused
        // is tried again after the others, with what it has to come before.
        let mut trial = self.clone();
        trial.coming = tree.defined_names().collect();
        trial.coming_headings = tree.linked_headings();
        let mut left: Vec<Step> = steps.into_iter().rev().collect();
        while !left.is_empty() {
            let steps = std::mem::take(&mut left);
            let tried = steps.len();
            let mut refused = None;
            for step in steps {
                if left.iter().any(|earlier| earlier.beside(&step)) {
                    left.push(step);
                } else if let Err(error) = trial.step(&step, via, native) {
                    refused.get_or_insert(error);
                    left.push(step);
                }
            }
            if let Some(error) = refused.filter(|_| left.len() == tried) {
                return Err(error);
            }
        }
        if saved.headings > 0 {
            let targets = trial.targets(&new, &headings, &edited, via, native)?;
            trial.write_outline(&targets)?;
            let shown = body(&self.view(via.writer));
            saved.shifted = shifted(&via.reader.embed(&shown), &shown, &tree, &edited);
        }
        trial.coming.clear();
        trial.coming_headings.clear();
        // A link written ahead of its heading leads there by now.
        let led = trial.tree.heading_names().iter();
        let led: Vec<String> = led.map(|name| link_key(name)).collect();
        if let Some(name) = trial.awaited.iter().find(|name| !led.contains(name)) {
            return Err(SaveError::NoHeading { name: name.clone() });
        }
        trial.awaited.clear();
        trial.coming_substitutions.clear();
        *self = trial;
        Ok(saved)
    }

    /// The view `edited` as its reader reads it, knowing the headings that the
    /// document's links go by.
    fn reads_view(&self, via: Via<'_>, edited: &str) -> Tree {
        let mut names = self.tree.linked_headings();
        names.extend(self.coming_substitutions.iter().cloned());
        let embedder = via.reader;
        Among { embedder, names }.embed(edited)
    }

    /// The document with each heading that `edited` only renames renamed, if
    /// links go by its words, and `edited` with its links by the old words
    /// going by the new, and how many such headings there are. `None` if there
    /// are none.
    fn renamed_headings(
        &self,
        edited: &str,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Option<(Self, String, usize)> {
        let tree = self.reads_view(via, edited);
        // The words of the headings that the edited view has.
        let nodes = tree.preorder().into_iter();
        let kept: Vec<String> = nodes
            .filter(|&n| tree.node(n).kind == Kind::Title)
            .filter_map(|n| tree.title_words(n))
            .map(|words| link_key(&words))
            .collect();
        let mut names = self.tree.heading_names().iter();
        if names.all(|name| kept.contains(&link_key(name))) {
            return None;
        }
        let shown = |node| {
            let shown = via.writer.project(&self.tree.forest(&[node]), &self.source);
            let shown = via.writer.declarations(&shown).1;
            shown.trim_end_matches(['\n', '\r']).to_owned()
        };
        let old = flatten(&self.tree, &self.source, shown);
        let ids: Vec<Id> = old.iter().map(|item| self.id(item.node)).collect();
        let new = flatten(&tree, edited, |node| {
            let text = &edited[tree.node(node).extent()];
            text.trim_end_matches(['\n', '\r']).to_owned()
        });
        let mut plan = Plan::new(&old, &new, &ids, edited);
        // The blocks the edit left alone, old and edited.
        let mut alone: Vec<(usize, usize)> = Vec::new();
        let (mut i, mut j) = (0, 0);
        for hunk in &hunks(&old, &new, Item::same) {
            alone.extend((i..hunk.old.0).zip(j..));
            plan.hunk(hunk);
            (i, j) = (hunk.old.1, hunk.new.1);
        }
        alone.extend((i..old.len()).zip(j..));
        let titles: Vec<Option<String>> = new
            .iter()
            .map(|item| item.level.and_then(|_| tree.title_words(item.node)))
            .collect();
        let mut trial = self.clone();
        let mut renames: Vec<(String, String)> = Vec::new();
        for ((item, was), words) in new.iter().zip(&plan.headings).zip(&titles) {
            let (Some((id, true)), Some(to), Some(level)) = (was, words, item.level) else {
                continue;
            };
            let Some(from) = trial.node(*id).and_then(|n| trial.tree.title_words(n)) else {
                continue;
            };
            let key = link_key(&from);
            let named = trial.tree.heading_names();
            let still = |title: &Option<String>| title.as_ref().is_some_and(|t| link_key(t) == key);
            if key == link_key(to)
                || trial.level_of_title(*id) != Some(level)
                || named.iter().all(|name| link_key(name) != key)
                || titles.iter().any(still)
                || !trial.heading_shows(*id, via)
            {
                continue;
            }
            let heading = trial.heading_across(&tree, edited, item.node, level, via, native);
            let written = heading.is_some_and(|heading| {
                heading.declarations.is_empty() && trial.replace_block(*id, &heading.words).is_ok()
            });
            if !written {
                continue;
            }
            renames.push((from, to.clone()));
        }
        if renames.is_empty() {
            return None;
        }
        // A block the edit left alone is as the renamed document shows it. That
        // reaches the constructs that are kept whole, too.
        let mut text = edited.to_owned();
        for (i, j) in alone.into_iter().rev() {
            let Some(node) = trial.node(ids[i]).filter(|_| old[i].level.is_none()) else {
                continue;
            };
            let shown = via.writer.project_into(
                &trial.tree.forest(&[node]),
                &trial.source,
                &self.coming_substitutions,
            );
            let shown = via.writer.declarations(&shown).1;
            let shown = shown.trim_end_matches(['\n', '\r']);
            if shown != old[i].text {
                let was = &edited[new[j].span.clone()];
                let end = new[j].span.start + was.trim_end_matches(['\n', '\r']).len();
                text.replace_range(new[j].span.start..end, shown);
            }
        }
        for (from, to) in &renames {
            // The new words are a heading's to the reader now.
            let embedder = via.reader;
            let mut names = trial.tree.linked_headings();
            names.push(from.clone());
            let reading = Among { embedder, names }.embed(&text);
            let mut edits = embedder.rename_links(&reading, &text, from, to);
            edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
            for (range, new) in edits {
                text.replace_range(range, &new);
            }
        }
        Some((trial, text, renames.len()))
    }

    fn step(&mut self, step: &Step, via: Via<'_>, native: &dyn Project) -> Result<(), SaveError> {
        match step {
            Step::Put {
                id,
                number,
                content,
            } => {
                let written = self.put(*id, content, via, native);
                written.map_err(|error| SaveError::Block {
                    number: *number,
                    error,
                })?;
            }
            Step::Insert {
                after,
                number,
                content,
            } => {
                let (parent, index) = self.place_after(*after);
                let written = self.put_insert(parent, index, content, via, native);
                written.map_err(|error| SaveError::Block {
                    number: *number,
                    error,
                })?;
            }
            Step::Delete { id, number } => {
                self.delete(*id).map_err(|error| SaveError::Delete {
                    number: *number,
                    error,
                })?;
            }
        }
        Ok(())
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
