//! Merging two edits of one document (README, "Merging two edits of one
//! document"): three texts in one format, the base and two edits of it, are
//! cut into pieces at line starts, aligned piece by piece, and put together
//! again. The result is read back, and refused unless it says what the pieces
//! said where they came from.

use std::collections::BTreeSet;
use std::fmt;

use super::save::{Op, overlap, pairing};
use super::{Embed, Row, lock};
use crate::tree::{Kind, NodeId, Tree};

/// Tables of more cells than this are not built: what they would align is
/// taken as changed whole.
const MOST_CELLS: usize = 40_000_000;

/// Why a place didn't merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Clash {
    BothChanged,
    ChangedAndDeleted,
    BothAdded,
    AddedAfterDeleted,
    ReadsDifferently,
}

impl Clash {
    /// The stable code (README, "Merging two edits of one document").
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::BothChanged => "merge/both-changed",
            Self::ChangedAndDeleted => "merge/changed-and-deleted",
            Self::BothAdded => "merge/both-added",
            Self::AddedAfterDeleted => "merge/added-after-deleted",
            Self::ReadsDifferently => "merge/reads-differently",
        }
    }
}

/// One place that didn't merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub clash: Clash,
    /// The line in OURS, or in the merged text for
    /// [`Clash::ReadsDifferently`], from 1.
    pub line: usize,
    /// The start of the text it concerns.
    pub excerpt: String,
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.clash {
            Clash::BothChanged => "both sides changed this, differently",
            Clash::ChangedAndDeleted => "one side changed this and the other deleted it",
            Clash::BothAdded => "both sides added something here, and which goes first is unknown",
            Clash::AddedAfterDeleted => "one side added this after something the other deleted",
            Clash::ReadsDifferently => {
                "the merged text would read differently here than the edits it is made of"
            }
        };
        write!(f, "{}: {what}: {:?}", self.clash.code(), self.excerpt)
    }
}

/// A merge that went through.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Merged {
    pub text: String,
    /// Pieces changed, added or deleted by OURS alone, by THEIRS alone, and
    /// the same way by both.
    pub ours: usize,
    pub theirs: usize,
    pub both: usize,
    /// Lines of the base whose respelling by one side gave way to the other
    /// side's change (`merge/respelling-dropped`).
    pub dropped: Vec<usize>,
    /// Lines of OURS where one piece holds changes of both sides, on
    /// different lines of it (`merge/same-block`).
    pub woven: Vec<usize>,
}

/// A merge that didn't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmerged {
    /// Never empty, in document order.
    pub conflicts: Vec<Conflict>,
    parts: Vec<Part>,
}

/// What to call the texts in conflict markers, and how long the markers are.
#[derive(Debug, Clone, Copy)]
pub struct Markers<'a> {
    pub size: usize,
    pub base: &'a str,
    pub ours: &'a str,
    pub theirs: &'a str,
}

impl Unmerged {
    /// The text with conflict markers, as git writes them (its `diff3`
    /// style), around each place that conflicts and the rest merged; `None`
    /// when the conflict has no place ([`Clash::ReadsDifferently`]).
    #[must_use]
    pub fn with_markers(&self, markers: Markers<'_>) -> Option<String> {
        if self
            .conflicts
            .iter()
            .any(|c| c.clash == Clash::ReadsDifferently)
        {
            return None;
        }
        let eol = self
            .parts
            .iter()
            .find_map(|part| match part {
                Part::Text(text) => line_ending(text),
                Part::Clash { base, .. } => line_ending(base),
            })
            .unwrap_or("\n");
        let mut out = String::new();
        let full_line = |out: &mut String| {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push_str(eol);
            }
        };
        for part in &self.parts {
            match part {
                Part::Text(text) => {
                    full_line(&mut out);
                    out.push_str(text);
                }
                Part::Clash { base, ours, theirs } => {
                    for (mark, name, text) in [
                        ('<', markers.ours, ours.as_str()),
                        ('|', markers.base, base.as_str()),
                        ('=', "", theirs.as_str()),
                        ('>', markers.theirs, ""),
                    ] {
                        full_line(&mut out);
                        out.extend(std::iter::repeat_n(mark, markers.size));
                        if !name.is_empty() {
                            out.push(' ');
                            out.push_str(name);
                        }
                        out.push_str(eol);
                        out.push_str(text);
                    }
                }
            }
        }
        Some(out)
    }
}

/// Part of a merge with conflicts, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Clash {
        base: String,
        ours: String,
        theirs: String,
    },
}

/// A heading, or a block that holds no block, with the whole lines it is on.
struct Piece {
    /// From its first line's start, list markers and quote prefixes
    /// included, to the end of its last line, without the line ending.
    body: String,
    /// From there to the next piece: line endings and blank lines.
    gap: String,
    /// The lists, items and quotes it is in.
    path: Vec<Kind>,
    /// The containers, sections excepted, that it is the first piece of.
    opens: Vec<Row>,
    /// What it says: its own meaning, after that of the list items and the
    /// section it opens (a checkbox, a level).
    says: Vec<Row>,
    /// From 1.
    line: usize,
}

impl Piece {
    fn means(&self, other: &Self) -> bool {
        self.path == other.path && self.says == other.says
    }

    /// Whether the two are the same kind of block in the same kind of place.
    fn is_like(&self, other: &Self) -> bool {
        let kind = |p: &Self| {
            let row = p.says.iter().find(|row| row.1 != Kind::ListItem);
            row.map(|row| row.1.clone())
        };
        self.path == other.path && kind(self) == kind(other)
    }

    fn same(&self, other: &Self) -> bool {
        self.path == other.path && (self.body == other.body || self.says == other.says)
    }

    /// Whether the two open a list each that differs in more than its items
    /// (its first number).
    fn opens_otherwise(&self, other: &Self) -> bool {
        self.opens.len() == other.opens.len() && self.opens != other.opens
    }

    /// Whether the two open the same kinds of container.
    fn opens_like(&self, other: &Self) -> bool {
        self.opens.len() == other.opens.len()
            && self.opens.iter().zip(&other.opens).all(|(a, b)| a.1 == b.1)
    }

    fn whole(&self) -> String {
        format!("{}{}", self.body, self.gap)
    }

    fn excerpt(&self) -> String {
        let line = self.body.lines().next().unwrap_or_default().trim();
        let mut out: String = line.chars().take(50).collect();
        if out.len() < line.len() {
            out.push('…');
        }
        out
    }
}

fn is_container(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Section { .. }
            | Kind::BlockQuote
            | Kind::BulletList
            | Kind::OrderedList
            | Kind::ListItem
    )
}

fn line_ending(text: &str) -> Option<&'static str> {
    let at = text.find('\n')?;
    Some(if text[..at].ends_with('\r') {
        "\r\n"
    } else {
        "\n"
    })
}

fn blank(line: &str, quoted: bool) -> bool {
    line.chars()
        .all(|c| matches!(c, ' ' | '\t' | '\r' | '\n') || quoted && c == '>')
}

/// A leaf as the tree has it, before the text is cut.
struct Leaf {
    /// Where the outermost container it opens starts, or it does itself.
    start: usize,
    node: NodeId,
    path: Vec<Kind>,
    opens: Vec<Row>,
}

fn leaves(tree: &Tree) -> Vec<Leaf> {
    enum Visit {
        Enter(NodeId),
        Leave,
    }
    let mut out = Vec::new();
    let mut stack: Vec<Visit> = Vec::new();
    let enter = |stack: &mut Vec<Visit>, node: NodeId| {
        stack.extend(
            tree.node(node)
                .children
                .iter()
                .rev()
                .map(|&c| Visit::Enter(c)),
        );
    };
    enter(&mut stack, tree.root());
    let (mut path, mut opens, mut start) = (Vec::new(), Vec::new(), None);
    while let Some(visit) = stack.pop() {
        let Visit::Enter(id) = visit else {
            path.pop();
            continue;
        };
        let node = tree.node(id);
        let from = *start.get_or_insert(node.extent().start);
        if is_container(&node.kind) && !node.children.is_empty() {
            opens.push((0, node.kind.clone(), node.attrs.clone()));
            path.push(node.kind.clone());
            stack.push(Visit::Leave);
            enter(&mut stack, id);
        } else {
            start = None;
            out.push(Leaf {
                start: from,
                node: id,
                path: path.clone(),
                opens: std::mem::take(&mut opens),
            });
        }
    }
    out
}

/// `text` cut into what stands before its first piece, and its pieces. Put
/// together again they are the text.
fn cut<E: Embed + ?Sized>(reader: &E, text: &str) -> (String, Vec<Piece>) {
    let tree = reader.embed(text);
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |n| n + 1);
    // Leaves that share a line, or bytes, are one piece.
    let mut groups: Vec<(usize, Vec<Leaf>)> = Vec::new();
    let mut covered = 0;
    for leaf in leaves(&tree) {
        let at = line_start(leaf.start);
        let end = tree.node(leaf.node).extent().end;
        match groups.last_mut() {
            Some((from, group)) if at <= *from || at < covered => group.push(leaf),
            _ => groups.push((at, vec![leaf])),
        }
        covered = covered.max(end);
    }
    let head = groups.first().map_or(text.len(), |g| g.0);
    let starts: Vec<usize> = groups.iter().map(|g| g.0).collect();
    let (mut line, mut counted) = (1, 0);
    let pieces = groups
        .into_iter()
        .enumerate()
        .map(|(i, (from, group))| {
            let to = starts.get(i + 1).copied().unwrap_or(text.len());
            let chunk = &text[from..to];
            line += text[counted..from].matches('\n').count();
            counted = from;
            let last = &group[group.len() - 1];
            let node = tree.node(last.node);
            let quoted = reader.format() == "md" && last.path.contains(&Kind::BlockQuote);
            // Up to the end of the last line that isn't blank; blank lines
            // that belong to code or to text held verbatim are the piece's.
            let mut end = 0;
            let mut at = 0;
            for row in chunk.split_inclusive('\n') {
                if !blank(row, quoted) {
                    end = at + row.trim_end_matches(['\n', '\r']).len();
                }
                at += row.len();
            }
            let extent = node.extent().end.clamp(from, to) - from;
            if !matches!(node.kind, Kind::Paragraph | Kind::Title) {
                let held = &chunk[..extent];
                let held = held.strip_suffix('\n').unwrap_or(held);
                end = end.max(held.strip_suffix('\r').unwrap_or(held).len());
            }
            let mut says = Vec::new();
            for leaf in &group {
                says.extend(
                    leaf.opens
                        .iter()
                        .filter(|(_, kind, _)| {
                            matches!(kind, Kind::Section { .. } | Kind::ListItem)
                        })
                        .cloned(),
                );
                says.extend(tree.semantic_subtree(text, leaf.node));
            }
            // Text no node claims is held as it is, so that a change to it
            // is never taken for a respelling.
            let rest = chunk.get(extent..end).unwrap_or_default();
            if !blank(rest, quoted) {
                let raw = [("raw".to_owned(), rest.trim().to_owned())];
                says.push((0, Kind::Text, raw.into_iter().collect()));
            }
            let mut group = group.into_iter();
            let first = group.next().expect("a group has a leaf");
            let not_section = |kind: &Kind| !matches!(kind, Kind::Section { .. });
            Piece {
                body: chunk[..end].to_owned(),
                gap: chunk[end..].to_owned(),
                path: first.path.into_iter().filter(|k| not_section(k)).collect(),
                opens: first
                    .opens
                    .into_iter()
                    .filter(|(_, k, _)| not_section(k))
                    .collect(),
                says,
                line,
            }
        })
        .collect();
    (text[..head].to_owned(), pieces)
}

/// A longest run of pairs, in order on both sides, that `same` accepts.
fn common(a: usize, b: usize, same: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize)> {
    let mut head = 0;
    while head < a.min(b) && same(head, head) {
        head += 1;
    }
    let mut tail = 0;
    while tail < a.min(b) - head && same(a - 1 - tail, b - 1 - tail) {
        tail += 1;
    }
    let (m, n) = (a - head - tail, b - head - tail);
    let mut out: Vec<_> = (0..head).map(|i| (i, i)).collect();
    if m.saturating_mul(n) <= MOST_CELLS {
        let mut table = vec![vec![0u32; n + 1]; m + 1];
        for i in (0..m).rev() {
            for j in (0..n).rev() {
                table[i][j] = if same(head + i, head + j) {
                    table[i + 1][j + 1] + 1
                } else {
                    table[i + 1][j].max(table[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < m && j < n {
            if same(head + i, head + j) {
                out.push((head + i, head + j));
                i += 1;
                j += 1;
            } else if table[i + 1][j] >= table[i][j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    out.extend((0..tail).rev().map(|t| (a - 1 - t, b - 1 - t)));
    out
}

/// The runs between the pairs of [`common`]: `(a from, a to, b from, b to)`.
fn runs(pairs: &[(usize, usize)], a: usize, b: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    for &(x, y) in pairs.iter().chain([&(a, b)]) {
        if (i, j) != (x, y) {
            out.push((i, x, j, y));
        }
        (i, j) = (x + 1, y + 1);
    }
    out
}

/// What a side did to one piece of the base, with the side's own pieces.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Did {
    Nothing(usize),
    Respelled(usize),
    Changed(Vec<usize>),
    Deleted,
}

struct Edits {
    did: Vec<Did>,
    /// The pieces added before each base piece, and after the last.
    added: Vec<Vec<usize>>,
}

fn edits(base: &[Piece], side: &[Piece]) -> Edits {
    let mut did = vec![Did::Deleted; base.len()];
    let mut added = vec![Vec::new(); base.len() + 1];
    let pairs = common(base.len(), side.len(), |i, j| base[i].same(&side[j]));
    for &(i, j) in &pairs {
        did[i] = if base[i].body == side[j].body {
            Did::Nothing(j)
        } else if base[i].opens_otherwise(&side[j]) {
            Did::Changed(vec![j])
        } else {
            Did::Respelled(j)
        };
    }
    let words = |pieces: &[Piece]| -> Vec<BTreeSet<String>> {
        pieces
            .iter()
            .map(|p| p.body.split_whitespace().map(str::to_owned).collect())
            .collect()
    };
    for (from, to, first, end) in runs(&pairs, base.len(), side.len()) {
        let (m, n) = (to - from, end - first);
        if m == 0 {
            added[from].extend(first..end);
        } else if n == 0 {
            // Deleted, as they stand.
        } else if m == n {
            for k in 0..m {
                did[from + k] = Did::Changed(vec![first + k]);
            }
        } else {
            let (olds, news) = (words(&base[from..to]), words(&side[first..end]));
            let paired = (m.saturating_mul(n).saturating_mul(n) <= MOST_CELLS)
                .then(|| {
                    let kind = |p: &Piece| p.says.last().map(|row| (p.path.clone(), row.1.clone()));
                    let alike: Vec<Vec<u32>> = (0..m)
                        .map(|i| {
                            (0..n)
                                .map(|j| {
                                    if kind(&base[from + i]) == kind(&side[first + j]) {
                                        overlap(&olds[i], &news[j])
                                    } else {
                                        0
                                    }
                                })
                                .collect()
                        })
                        .collect();
                    pairing(&alike, n)
                })
                .flatten();
            match paired {
                None => did[from] = Did::Changed((first..end).collect()),
                Some(ops) => {
                    let mut slot = from;
                    for op in ops {
                        match op {
                            Op::Pair(i, j) => {
                                did[from + i] = Did::Changed(vec![first + j]);
                                slot = from + i + 1;
                            }
                            Op::Delete(i) => slot = from + i + 1,
                            Op::Insert(a, b) => added[slot].extend(first + a..first + b),
                        }
                    }
                }
            }
        }
    }
    Edits { did, added }
}

fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    let mut in_word = false;
    for (at, c) in text.char_indices() {
        let word = c.is_alphanumeric();
        if at > from && !(word && in_word) {
            out.push(&text[from..at]);
            from = at;
        }
        in_word = word;
    }
    if from < text.len() {
        out.push(&text[from..]);
    }
    out
}

/// Both edits of one piece's text, if they touch different words.
fn merge_words(base: &str, ours: &str, theirs: &str) -> Option<String> {
    weave(&tokens(base), &tokens(ours), &tokens(theirs))
}

/// Both edits of one piece's text, if they touch different lines, with an
/// unchanged line between them.
fn merge_lines(base: &str, ours: &str, theirs: &str) -> Option<String> {
    // Every line gets an ending, so that the last is like the others.
    let texts = [base, ours, theirs].map(|text| format!("{text}\n"));
    let [b, o, t] = [0, 1, 2].map(|i| texts[i].split_inclusive('\n').collect::<Vec<_>>());
    let mut out = weave(&b, &o, &t)?;
    out.pop();
    Some(out)
}

/// Both edits of a text in parts, if no two of them touch.
fn weave(b: &[&str], o: &[&str], t: &[&str]) -> Option<String> {
    let changes = |side: &[&str]| {
        let pairs = common(b.len(), side.len(), |i, j| b[i] == side[j]);
        runs(&pairs, b.len(), side.len())
    };
    let (left, right) = (changes(o), changes(t));
    let mut all: Vec<(usize, usize, String)> = Vec::new();
    for (runs, side) in [(&left, o), (&right, t)] {
        all.extend(runs.iter().map(|&(a, z, j, k)| (a, z, side[j..k].concat())));
    }
    all.sort();
    all.dedup();
    let mut out = String::new();
    let mut at = 0;
    let mut last = None;
    for (from, to, new) in all {
        if last.is_some_and(|end| from <= end) {
            return None;
        }
        out.push_str(&b[at..from].concat());
        out.push_str(&new);
        at = to;
        last = Some(to);
    }
    out.push_str(&b[at..].concat());
    Some(out)
}

/// What one of the two sides did to a value they share.
fn either<'v, T: PartialEq + ?Sized>(base: &'v T, ours: &'v T, theirs: &'v T) -> &'v T {
    if ours == base { theirs } else { ours }
}

/// A piece of the merged text.
struct Placed {
    body: String,
    gap: String,
    /// Which piece of OURS and of THEIRS this is.
    of: [Option<usize>; 2],
    /// The pieces, by side, whose meaning it may have.
    like: Vec<(usize, usize)>,
    /// Whether it holds edits of both sides, so that its meaning is neither's.
    woven: bool,
}

enum Out {
    Piece(Placed),
    Clash {
        clash: Clash,
        line: usize,
        excerpt: String,
        texts: [String; 3],
    },
}

struct Merger<'a> {
    base: &'a [Piece],
    sides: [&'a [Piece]; 2],
    edits: [Edits; 2],
    /// Whether to merge a respelling with a change word by word.
    by_words: bool,
    out: Vec<Out>,
    /// The line in OURS reached so far.
    line: usize,
    merged: Merged,
}

impl Merger<'_> {
    fn take(&mut self, side: usize, at: usize, gap: Option<String>) {
        let piece = &self.sides[side][at];
        let mut of = [None; 2];
        of[side] = Some(at);
        self.out.push(Out::Piece(Placed {
            body: piece.body.clone(),
            gap: gap.unwrap_or_else(|| piece.gap.clone()),
            of,
            like: vec![(side, at)],
            woven: false,
        }));
    }

    /// The last piece placed is also `at` of `side`.
    fn also(&mut self, side: usize, at: usize) {
        if let Some(Out::Piece(placed)) = self.out.last_mut() {
            placed.of[side] = Some(at);
            placed.like.push((side, at));
        }
    }

    fn clash(&mut self, clash: Clash, base: &[usize], ours: &[usize], theirs: &[usize]) {
        let text = |pieces: &[Piece], at: &[usize]| -> String {
            at.iter().map(|&i| pieces[i].whole()).collect()
        };
        let shown = ours
            .first()
            .map(|&i| &self.sides[0][i])
            .or_else(|| theirs.first().map(|&i| &self.sides[1][i]))
            .or_else(|| base.first().map(|&i| &self.base[i]));
        let excerpt = shown.map(Piece::excerpt).unwrap_or_default();
        let line = ours.first().map_or(self.line, |&i| self.sides[0][i].line);
        self.out.push(Out::Clash {
            clash,
            line,
            excerpt,
            texts: [
                text(self.base, base),
                text(self.sides[0], ours),
                text(self.sides[1], theirs),
            ],
        });
    }

    fn count(&mut self, side: usize, by: usize) {
        if side == 0 {
            self.merged.ours += by;
        } else {
            self.merged.theirs += by;
        }
    }

    /// What was added before base piece `at` (or at the end).
    fn additions(&mut self, at: usize) {
        let [ours, theirs] = [0, 1].map(|s| self.edits[s].added[at].clone());
        let (a, b) = (self.sides[0], self.sides[1]);
        let head = ours
            .iter()
            .zip(&theirs)
            .take_while(|&(&i, &j)| a[i].means(&b[j]))
            .count();
        let tail = ours[head..]
            .iter()
            .rev()
            .zip(theirs[head..].iter().rev())
            .take_while(|&(&i, &j)| a[i].means(&b[j]))
            .count();
        let middle = [
            &ours[head..ours.len() - tail],
            &theirs[head..theirs.len() - tail],
        ];
        for k in 0..head {
            self.take(0, ours[k], None);
            self.also(1, theirs[k]);
        }
        let gone =
            |side: usize| head == 0 && at > 0 && self.edits[side].did[at - 1] == Did::Deleted;
        match (middle[0].is_empty(), middle[1].is_empty()) {
            (true, true) => {}
            (false, false) => self.clash(Clash::BothAdded, &[], middle[0], middle[1]),
            (_, none_theirs) => {
                let side = usize::from(!none_theirs);
                if gone(1 - side) {
                    self.clash(Clash::AddedAfterDeleted, &[], middle[0], middle[1]);
                } else {
                    for &i in middle[side] {
                        self.take(side, i, None);
                    }
                    self.count(side, middle[side].len());
                }
            }
        }
        for k in (0..tail).rev() {
            self.take(0, ours[ours.len() - 1 - k], None);
            self.also(1, theirs[theirs.len() - 1 - k]);
        }
        self.merged.both += head + tail;
    }

    /// The gap after base piece `at`, where OURS and THEIRS have these
    /// pieces for it.
    fn gap(&self, at: usize, ours: usize, theirs: usize) -> String {
        either(
            self.base[at].gap.as_str(),
            &self.sides[0][ours].gap,
            &self.sides[1][theirs].gap,
        )
        .to_owned()
    }

    /// Pieces `new` of `side` in place of base piece `at`, which the other
    /// side has as its piece `kept`.
    fn change(&mut self, side: usize, at: usize, new: &[usize], kept: usize) {
        let last = new[new.len() - 1];
        let gap = if side == 0 {
            self.gap(at, last, kept)
        } else {
            self.gap(at, kept, last)
        };
        for &i in new {
            self.take(side, i, (i == last).then(|| gap.clone()));
        }
        if new.len() == 1
            && let Some(Out::Piece(placed)) = self.out.last_mut()
        {
            placed.of[1 - side] = Some(kept);
        }
    }

    /// One side respelled base piece `at` as `spelled`; the other, `side`,
    /// has `new` for it.
    fn change_respelled(&mut self, side: usize, at: usize, new: &[usize], spelled: usize) {
        self.change(side, at, new, spelled);
        let both = match new {
            &[i] if self.by_words => merge_words(
                &self.base[at].body,
                &self.sides[side][i].body,
                &self.sides[1 - side][spelled].body,
            ),
            _ => None,
        };
        match (both, self.out.last_mut()) {
            (Some(text), Some(Out::Piece(placed))) => placed.body = text,
            _ => self.merged.dropped.push(self.base[at].line),
        }
    }

    fn piece(&mut self, at: usize) {
        let [ours, theirs] = [0, 1].map(|s| self.edits[s].did[at].clone());
        if let Did::Nothing(i) | Did::Respelled(i) = ours {
            self.line = self.sides[0][i].line;
        }
        match (ours, theirs) {
            (Did::Nothing(i), Did::Nothing(j)) => {
                let gap = self.gap(at, i, j);
                self.take(0, i, Some(gap));
                self.also(1, j);
            }
            (Did::Respelled(i), Did::Nothing(j)) => {
                self.change(0, at, &[i], j);
                self.count(0, 1);
            }
            (Did::Nothing(i), Did::Respelled(j)) => {
                self.change(1, at, &[j], i);
                self.count(1, 1);
            }
            (Did::Respelled(i), Did::Respelled(j)) => {
                if self.sides[0][i].body == self.sides[1][j].body {
                    self.change(0, at, &[i], j);
                } else {
                    self.change_respelled(0, at, &[i], j);
                }
                self.merged.both += 1;
            }
            (Did::Changed(new), Did::Nothing(j)) => {
                self.change(0, at, &new, j);
                self.count(0, 1);
            }
            (Did::Nothing(i), Did::Changed(new)) => {
                self.change(1, at, &new, i);
                self.count(1, 1);
            }
            (Did::Changed(new), Did::Respelled(j)) => {
                self.change_respelled(0, at, &new, j);
                self.count(0, 1);
            }
            (Did::Respelled(i), Did::Changed(new)) => {
                self.change_respelled(1, at, &new, i);
                self.count(1, 1);
            }
            (Did::Changed(a), Did::Changed(b)) => {
                let (x, y) = (self.sides[0], self.sides[1]);
                let alike = a.len() == b.len()
                    && a.iter()
                        .zip(&b)
                        .all(|(&i, &j)| x[i].means(&y[j]) && !x[i].opens_otherwise(&y[j]));
                if !alike {
                    if let (&[i], &[j]) = (a.as_slice(), b.as_slice())
                        && let Some(text) = merge_lines(&self.base[at].body, &x[i].body, &y[j].body)
                    {
                        let gap = self.gap(at, i, j);
                        self.take(0, i, Some(gap));
                        self.also(1, j);
                        if let Some(Out::Piece(placed)) = self.out.last_mut() {
                            placed.body = text;
                            placed.woven = true;
                        }
                        self.merged.woven.push(x[i].line);
                        return;
                    }
                    self.clash(Clash::BothChanged, &[at], &a, &b);
                    return;
                }
                for (&i, &j) in a.iter().zip(&b) {
                    self.take(0, i, None);
                    self.also(1, j);
                }
                self.merged.both += 1;
            }
            (Did::Deleted, Did::Deleted) => self.merged.both += 1,
            (Did::Deleted, Did::Changed(new)) => {
                self.clash(Clash::ChangedAndDeleted, &[at], &[], &new);
            }
            (Did::Changed(new), Did::Deleted) => {
                self.clash(Clash::ChangedAndDeleted, &[at], &new, &[]);
            }
            (Did::Deleted, _) => self.count(0, 1),
            (_, Did::Deleted) => self.count(1, 1),
        }
    }

    /// Whether two placed pieces were neighbours, in order, in a side, with
    /// the second one's place there.
    fn neighbours<'s>(
        &'s self,
        before: Option<&'s Placed>,
        after: &'s Placed,
    ) -> impl Iterator<Item = &'s Piece> {
        [0, 1].into_iter().filter_map(move |side| {
            let at = after.of[side]?;
            let next = match before {
                Some(before) => before.of[side]? + 1,
                None => 0,
            };
            (next == at).then(|| &self.sides[side][at])
        })
    }

    /// Put the pieces together, and collect what conflicts.
    fn assemble(&self, head: &str, eol: &str) -> (Vec<Part>, Vec<Conflict>) {
        let mut parts = vec![Part::Text(head.to_owned())];
        let mut conflicts = Vec::new();
        let mut before: Option<&Placed> = None;
        for out in &self.out {
            match out {
                Out::Piece(placed) => {
                    if !matches!(parts.last(), Some(Part::Text(_))) {
                        parts.push(Part::Text(String::new()));
                    }
                    let Some(Part::Text(text)) = parts.last_mut() else {
                        unreachable!("a text part was just made sure of");
                    };
                    if let Some(last) = before {
                        if !text.is_empty() && !text.ends_with('\n') {
                            text.push_str(eol);
                        }
                        // Pieces that no side had together may need the
                        // blank line that separated each from others.
                        let (side, at) = placed.like[0];
                        let an_item = matches!(
                            self.sides[side][at].opens.as_slice(),
                            [(_, Kind::ListItem, _)]
                        );
                        if self.neighbours(before, placed).next().is_none()
                            && last.gap.matches('\n').count() < 2
                            && !an_item
                        {
                            text.push_str(eol);
                        }
                    }
                    text.push_str(&placed.body);
                    text.push_str(&placed.gap);
                    before = Some(placed);
                }
                Out::Clash {
                    clash,
                    line,
                    excerpt,
                    texts: [base, ours, theirs],
                } => {
                    conflicts.push(Conflict {
                        clash: *clash,
                        line: *line,
                        excerpt: excerpt.clone(),
                    });
                    if let Some(Part::Clash {
                        base: b,
                        ours: o,
                        theirs: t,
                    }) = parts.last_mut()
                    {
                        b.push_str(base);
                        o.push_str(ours);
                        t.push_str(theirs);
                    } else {
                        parts.push(Part::Clash {
                            base: base.clone(),
                            ours: ours.clone(),
                            theirs: theirs.clone(),
                        });
                    }
                    before = None;
                }
            }
        }
        (parts, conflicts)
    }

    /// Whether `text`, read again, says what its pieces said; else where it
    /// first doesn't.
    fn check<E: Embed + ?Sized>(&self, reader: &E, text: &str) -> Result<(), Conflict> {
        let (_, read) = cut(reader, text);
        let placed: Vec<&Placed> = self
            .out
            .iter()
            .filter_map(|out| match out {
                Out::Piece(placed) => Some(placed),
                Out::Clash { .. } => None,
            })
            .collect();
        let wrong = |piece: Option<&Piece>| Conflict {
            clash: Clash::ReadsDifferently,
            line: piece.map_or(1, |p| p.line),
            excerpt: piece.map(Piece::excerpt).unwrap_or_default(),
        };
        let mut before = None;
        for (k, &want) in placed.iter().enumerate() {
            let Some(got) = read.get(k) else {
                return Err(wrong(read.last()));
            };
            let said = want.like.iter().any(|&(side, at)| {
                let piece = &self.sides[side][at];
                (piece.means(got) || want.woven && piece.is_like(got))
                    && (!piece.opens_like(got) || piece.opens == got.opens)
            });
            let mut together = self.neighbours(before, want).peekable();
            let joined = together.peek().is_none() || together.any(|p| p.opens_like(got));
            if !said || !joined {
                return Err(wrong(Some(got)));
            }
            before = Some(want);
        }
        match read.get(placed.len()) {
            Some(extra) => Err(wrong(Some(extra))),
            None => Ok(()),
        }
    }
}

/// Merge `ours` and `theirs`, two edits of `base`, all in `reader`'s format.
///
/// # Errors
///
/// [`Unmerged`] names every place that conflicts, or the first place where
/// the merged text would read differently from the edits.
pub fn merge3<E: Embed + ?Sized>(
    reader: &E,
    base: &str,
    ours: &str,
    theirs: &str,
) -> Result<Merged, Unmerged> {
    let texts = [base, ours, theirs];
    let marks = texts.map(|t| t.starts_with(lock::BYTE_ORDER_MARK));
    let texts = texts.map(|t| t.strip_prefix(lock::BYTE_ORDER_MARK).unwrap_or(t));
    let [(base_head, base), (our_head, ours), (their_head, theirs)] =
        texts.map(|text| cut(reader, text));
    let eol = texts
        .iter()
        .rev()
        .find_map(|t| line_ending(t))
        .unwrap_or("\n");
    let mark = if *either(&marks[0], &marks[1], &marks[2]) {
        lock::BYTE_ORDER_MARK
    } else {
        ""
    };
    // Text that no piece holds and two sides changed would be lost.
    let head = either(&base_head, &our_head, &their_head);
    let head_clash = our_head != their_head
        && our_head != base_head
        && their_head != base_head
        && [&our_head, &their_head].iter().any(|h| !blank(h, false));
    let run = |by_words: bool| {
        let mut merger = Merger {
            base: &base,
            sides: [&ours, &theirs],
            edits: [edits(&base, &ours), edits(&base, &theirs)],
            by_words,
            out: Vec::new(),
            line: 1,
            merged: Merged::default(),
        };
        if head_clash {
            merger.out.push(Out::Clash {
                clash: Clash::BothChanged,
                line: 1,
                excerpt: our_head.trim().chars().take(50).collect(),
                texts: [base_head.clone(), our_head.clone(), their_head.clone()],
            });
        }
        for at in 0..base.len() {
            merger.additions(at);
            merger.piece(at);
        }
        merger.additions(base.len());
        let start = if head_clash {
            mark.to_owned()
        } else {
            format!("{mark}{head}")
        };
        let (parts, conflicts) = merger.assemble(&start, eol);
        if !conflicts.is_empty() {
            return Err(Unmerged { conflicts, parts });
        }
        let text: String = parts
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.as_str(),
                Part::Clash { .. } => "",
            })
            .collect();
        let bare = text.strip_prefix(lock::BYTE_ORDER_MARK).unwrap_or(&text);
        match merger.check(reader, bare) {
            Ok(()) => Ok(Merged {
                text,
                ..merger.merged
            }),
            Err(conflict) => Err(Unmerged {
                conflicts: vec![conflict],
                parts,
            }),
        }
    };
    // A respelling and a change joined word by word may not read as either;
    // the change alone then stands.
    run(true).or_else(|refused| match refused.conflicts[0].clash {
        Clash::ReadsDifferently => run(false),
        _ => Err(refused),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_merge_unless_they_touch() {
        assert_eq!(
            merge_words("2. ship it", "3. ship it", "2. ship them").as_deref(),
            Some("3. ship them")
        );
        assert_eq!(merge_words("a b", "a c", "a d"), None);
        assert_eq!(merge_words("a b", "a c", "a c").as_deref(), Some("a c"));
        assert_eq!(merge_words("a", "a b", "a c"), None);
    }

    #[test]
    fn lines_merge_unless_they_touch() {
        let merge = |o, t| merge_lines("a\nb\nc", o, t);
        assert_eq!(merge("A\nb\nc", "a\nb\nC").as_deref(), Some("A\nb\nC"));
        assert_eq!(
            merge("A\nb\nc", "a\nb\nc\nd").as_deref(),
            Some("A\nb\nc\nd")
        );
        assert_eq!(merge("A\nb\nc", "a\nB\nc"), None);
    }

    #[test]
    fn common_finds_a_longest_run() {
        let (a, b) = (b"xabcy", b"zabqcy");
        let pairs = common(a.len(), b.len(), |i, j| a[i] == b[j]);
        assert_eq!(pairs, [(1, 1), (2, 2), (3, 4), (4, 5)]);
        assert_eq!(runs(&pairs, 5, 6), [(0, 1, 0, 1), (3, 3, 3, 4)]);
    }
}
