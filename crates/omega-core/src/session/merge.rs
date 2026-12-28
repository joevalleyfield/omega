//! Merging two edits of one document (README, "Merging two edits of one
//! document"): three texts in one format, the base and two edits of it, are
//! cut into pieces at line starts, aligned piece by piece, and put together
//! again. The result is read back, and refused unless it says what the pieces
//! said where they came from. [`append3`] gives text added at the end of the
//! base the same check without merging. [`compare3`] also lists the places that need a
//! decision, and [`settle3`] merges with one made for each.

use std::collections::{BTreeMap, BTreeSet};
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

/// What a [`Place`] is there for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Meeting {
    /// The two conflict. Never [`Clash::ReadsDifferently`], which has no place.
    Clash(Clash),
    /// The merge puts changes of both in one piece.
    SameBlock,
    /// One side's respelling gives way to the other side's change.
    RespellingDropped,
}

impl Meeting {
    /// The stable code (README, "Merging two edits of one document").
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Clash(clash) => clash.code(),
            Self::SameBlock => "merge/same-block",
            Self::RespellingDropped => "merge/respelling-dropped",
        }
    }
}

/// Which text to put at a [`Place`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pick {
    Ours,
    Theirs,
    /// OURS's pieces and then THEIRS's; for [`Meeting::SameBlock`], the one
    /// piece with the changes of both.
    Both,
}

/// One place where a merge needs a decision, or where someone should look at
/// what it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub meeting: Meeting,
    /// The line in OURS, from 1.
    pub line: usize,
    /// The text of each there, without the blank lines and the line ending
    /// after it. Empty where a side has nothing.
    pub base: String,
    pub ours: String,
    pub theirs: String,
    /// The piece with the changes of both, for [`Meeting::SameBlock`].
    pub together: Option<String>,
    /// The picks it takes.
    pub picks: Vec<Pick>,
    /// What the merge does there by itself, if it isn't refused for it.
    pub suggested: Option<Pick>,
}

/// A merge and the places in it that need a decision ([`compare3`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    /// What [`merge3`] gives.
    pub merge: Result<Merged, Unmerged>,
    /// In document order.
    pub places: Vec<Place>,
}

/// Why [`settle3`] settled nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettleError {
    /// There isn't one pick for each place, or a place doesn't take its pick.
    Picks,
    /// The text with these picks wouldn't read as the pieces picked.
    Refused(Unmerged),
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
    /// The addresses in it that lead to a place in the document, and the piece
    /// with the heading each leads to (README, "Addresses of headings in
    /// Markdown").
    leads: Vec<(String, Option<usize>)>,
    /// The images in it that go by the name of a definition elsewhere, and what
    /// each is; what it says has only their names (README, "Images").
    images: Vec<(String, Vec<Row>)>,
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

/// What the leaf `node` means, with what goes by the name of a substitution, as
/// `|name|` in the text, said by that name alone and added to `images`.
fn says(tree: &Tree, text: &str, node: NodeId, images: &mut Vec<(String, Vec<Row>)>) -> Vec<Row> {
    let mut out = Vec::new();
    let mut stack = vec![(node, 0)];
    while let Some((id, depth)) = stack.pop() {
        let at = tree.node(id);
        let image = |n: NodeId| tree.node(n).kind == Kind::Image;
        let shows =
            image(id) || at.kind == Kind::Link && matches!(at.children[..], [only] if image(only));
        let shows = shows || matches!(at.kind, Kind::Opaque { .. });
        let written = &text[at.extent()];
        let name = written.strip_prefix('|').and_then(|n| n.strip_suffix('|'));
        if shows && name.is_some_and(|name| !name.contains('|')) {
            let name = [("name".to_owned(), written.to_owned())];
            out.push((depth, Kind::Image, name.into_iter().collect()));
            images.push((written.to_owned(), tree.semantic_subtree(text, id)));
            continue;
        }
        let mut rows = tree.semantic_subtree(text, id);
        rows.truncate(1);
        out.extend(
            rows.into_iter()
                .map(|(_, kind, attrs)| (depth, kind, attrs)),
        );
        stack.extend(at.children.iter().rev().map(|&c| (c, depth + 1)));
    }
    out
}

fn is_container(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Section { .. }
            | Kind::BlockQuote
            | Kind::BulletList
            | Kind::OrderedList
            | Kind::ListItem
            | Kind::DefinitionList
            | Kind::DefinitionItem
            | Kind::Definition
            | Kind::Table
            | Kind::Admonition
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

/// For each piece that has some, its addresses in this document and the piece
/// each leads to. The pieces of `text`, whose tree is `tree`, start at `starts`.
#[allow(clippy::type_complexity)]
fn leads<E: Embed + ?Sized>(
    reader: &E,
    tree: &Tree,
    text: &str,
    starts: &[usize],
) -> BTreeMap<usize, Vec<(String, Option<usize>)>> {
    let mut out: BTreeMap<usize, Vec<_>> = BTreeMap::new();
    let found = reader
        .has_addresses(text)
        .then(|| reader.addresses(tree, text));
    let Some(found) = found.flatten() else {
        return out;
    };
    let piece = |at: usize| starts.partition_point(|&start| start <= at).checked_sub(1);
    for (link, to) in found.links.iter().zip(found.leads()) {
        if let Some(from) = piece(link.at.start) {
            let to = to.and_then(|heading| piece(found.headings[heading].0));
            out.entry(from).or_default().push((link.place.clone(), to));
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
    let mut leads = leads(reader, &tree, text, &starts);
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
            // An admonition may be a quote.
            let quote = |kind: &Kind| matches!(kind, Kind::BlockQuote | Kind::Admonition);
            let quoted = reader.format() == "md" && last.path.iter().any(quote);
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
            let mut images = Vec::new();
            for leaf in &group {
                says.extend(
                    leaf.opens
                        .iter()
                        .filter(|(_, kind, _)| {
                            matches!(kind, Kind::Section { .. } | Kind::ListItem)
                        })
                        .cloned(),
                );
                says.extend(self::says(&tree, text, leaf.node, &mut images));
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
                images,
                leads: leads.remove(&i).unwrap_or_default(),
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

/// Whether `read` holds the changes that `ours` and `theirs` each made to
/// `base`, on different words, and is made of the parts (text, emphasis, a
/// link) that they made it of.
fn grew_apart(base: &Piece, ours: &Piece, theirs: &Piece, read: &Piece) -> bool {
    let parts = |piece: &Piece| -> Vec<String> {
        let rows = piece.says.iter();
        rows.map(|row| format!("{} {:?}\n", row.0, row.1)).collect()
    };
    let [b, o, t] = [base, ours, theirs].map(parts);
    let [b, o, t] = [&b, &o, &t].map(|p| p.iter().map(String::as_str).collect::<Vec<_>>());
    merge_words(&base.body, &ours.body, &theirs.body).as_ref() == Some(&read.body)
        && weave(&b, &o, &t) == Some(parts(read).concat())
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
    /// Whether it is a second version of the list item before it.
    second_item: bool,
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

/// Where in the base a [`Place`] is, which names it from one run to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Site {
    /// The text before the first piece.
    Head,
    /// Before this base piece, or at the end.
    Added(usize),
    Piece(usize),
}

struct Merger<'a> {
    base: &'a [Piece],
    sides: [&'a [Piece]; 2],
    edits: [Edits; 2],
    /// Whether to merge a respelling with a change word by word.
    by_words: bool,
    picks: &'a BTreeMap<Site, Pick>,
    places: Vec<(Site, Place)>,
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
            second_item: false,
        }));
    }

    /// The last piece placed is also `at` of `side`.
    fn also(&mut self, side: usize, at: usize) {
        if let Some(Out::Piece(placed)) = self.out.last_mut() {
            placed.of[side] = Some(at);
            placed.like.push((side, at));
        }
    }

    /// Note a place where the sides have these pieces, and return the pick
    /// made for it.
    fn place(
        &mut self,
        site: Site,
        meeting: Meeting,
        [base, ours, theirs]: [&[usize]; 3],
        together: Option<String>,
        suggested: Option<Pick>,
    ) -> Option<Pick> {
        let text = |pieces: &[Piece], at: &[usize]| -> String {
            let Some((&last, rest)) = at.split_last() else {
                return String::new();
            };
            let mut out: String = rest.iter().map(|&i| pieces[i].whole()).collect();
            out.push_str(&pieces[last].body);
            out
        };
        let mut picks = vec![Pick::Ours, Pick::Theirs];
        if matches!(
            meeting,
            Meeting::Clash(Clash::BothChanged | Clash::BothAdded) | Meeting::SameBlock
        ) {
            picks.push(Pick::Both);
        }
        let place = Place {
            meeting,
            line: ours.first().map_or(self.line, |&i| self.sides[0][i].line),
            base: text(self.base, base),
            ours: text(self.sides[0], ours),
            theirs: text(self.sides[1], theirs),
            together,
            picks,
            suggested,
        };
        self.places.push((site, place));
        self.picks.get(&site).copied()
    }

    /// Put the picked pieces at a place.
    fn put(&mut self, pick: Pick, site: Site, ours: &[usize], theirs: &[usize]) {
        // Where both have the base's piece, its gap is merged as elsewhere.
        let gap = match (site, ours.last(), theirs.last()) {
            (Site::Piece(at), Some(&i), Some(&j)) => Some(self.gap(at, i, j)),
            _ => None,
        };
        let sides = [ours, theirs];
        // A side that deleted what stood here may have closed the gap before
        // it; pieces kept after all need the one they had.
        let first = usize::from(pick == Pick::Theirs);
        if let Some(&next) = sides[first].first()
            && let Some(Out::Piece(before)) = self.out.last_mut()
            && next > 0
            && before.of[first] == Some(next - 1)
        {
            let had = &self.sides[first][next - 1].gap;
            if before.gap.matches('\n').count() < had.matches('\n').count() {
                before.gap.clone_from(had);
            }
        }
        if pick == Pick::Both {
            for &i in ours {
                self.take(0, i, None);
            }
            let item = |side: usize| {
                let opens = sides[side].first().map(|&i| &self.sides[side][i].opens);
                opens.is_some_and(|o| o.last().is_some_and(|row| row.1 == Kind::ListItem))
            };
            let second_item = matches!(site, Site::Piece(_)) && item(0) && item(1);
            for (k, &j) in theirs.iter().enumerate() {
                let last = k + 1 == theirs.len();
                self.take(1, j, gap.clone().filter(|_| last));
                if k == 0
                    && let Some(Out::Piece(placed)) = self.out.last_mut()
                {
                    placed.second_item = second_item;
                }
            }
            return;
        }
        let side = usize::from(pick == Pick::Theirs);
        for (k, &i) in sides[side].iter().enumerate() {
            let last = k + 1 == sides[side].len();
            self.take(side, i, gap.clone().filter(|_| last));
        }
        // One piece in place of one like it stands where the other stood.
        if let (&[one], &[other]) = (sides[side], sides[1 - side])
            && self.sides[side][one].is_like(&self.sides[1 - side][other])
            && let Some(Out::Piece(placed)) = self.out.last_mut()
        {
            placed.of[1 - side] = Some(other);
        }
    }

    fn count_pick(&mut self, pick: Pick) {
        match pick {
            Pick::Ours => self.merged.ours += 1,
            Pick::Theirs => self.merged.theirs += 1,
            Pick::Both => self.merged.both += 1,
        }
    }

    fn clash(
        &mut self,
        clash: Clash,
        site: Site,
        base: &[usize],
        ours: &[usize],
        theirs: &[usize],
    ) {
        let meeting = Meeting::Clash(clash);
        if let Some(pick) = self.place(site, meeting, [base, ours, theirs], None, None) {
            self.put(pick, site, ours, theirs);
            self.count_pick(pick);
            return;
        }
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
            (false, false) => {
                let site = Site::Added(at);
                self.clash(Clash::BothAdded, site, &[], middle[0], middle[1]);
            }
            (_, none_theirs) => {
                let side = usize::from(!none_theirs);
                if gone(1 - side) {
                    let site = Site::Added(at);
                    self.clash(Clash::AddedAfterDeleted, site, &[], middle[0], middle[1]);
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
    /// pieces for it. If both changed it, the one with more line endings, so
    /// that neither side's blocks run together.
    fn gap(&self, at: usize, ours: usize, theirs: usize) -> String {
        let base = self.base[at].gap.as_str();
        let (ours, theirs) = (&self.sides[0][ours].gap, &self.sides[1][theirs].gap);
        let lines = |gap: &str| gap.matches('\n').count();
        let kept = if ours != base && theirs != base && lines(ours) > lines(theirs) {
            ours
        } else if ours != base && theirs != base && lines(ours) < lines(theirs) {
            theirs
        } else {
            either(base, ours, theirs)
        };
        kept.to_owned()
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
        // One of another kind doesn't stand where the old one stood: what the
        // other side put beside that may need a blank line before this.
        if let &[one] = new
            && self.sides[side][one].is_like(&self.sides[1 - side][kept])
            && let Some(Out::Piece(placed)) = self.out.last_mut()
        {
            placed.of[1 - side] = Some(kept);
        }
    }

    /// One side respelled base piece `at` as `spelled`; the other, `side`,
    /// has `new` for it.
    fn change_respelled(&mut self, side: usize, at: usize, new: &[usize], spelled: usize) {
        let site = Site::Piece(at);
        let (kept, spelled_alone) = (new, [spelled]);
        let sides: [&[usize]; 2] = if side == 0 {
            [kept, &spelled_alone]
        } else {
            [&spelled_alone, kept]
        };
        let note = |merger: &mut Self| {
            let suggested = [Pick::Ours, Pick::Theirs][side];
            merger.place(
                site,
                Meeting::RespellingDropped,
                [&[at], sides[0], sides[1]],
                None,
                Some(suggested),
            )
        };
        if self.picks.contains_key(&site) {
            if let Some(pick) = note(self) {
                self.put(pick, site, sides[0], sides[1]);
            }
            return;
        }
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
            _ => {
                self.merged.dropped.push(self.base[at].line);
                note(self);
            }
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
                        let pick = self.place(
                            Site::Piece(at),
                            Meeting::SameBlock,
                            [&[at], &a, &b],
                            Some(text.clone()),
                            Some(Pick::Both),
                        );
                        if let Some(pick) = pick {
                            self.count_pick(pick);
                            if pick != Pick::Both {
                                self.put(pick, Site::Piece(at), &a, &b);
                                return;
                            }
                        }
                        let gap = self.gap(at, i, j);
                        self.take(0, i, Some(gap));
                        self.also(1, j);
                        if let Some(Out::Piece(placed)) = self.out.last_mut() {
                            placed.body = text;
                            placed.woven = true;
                        }
                        if pick.is_none() {
                            self.merged.woven.push(x[i].line);
                        }
                        return;
                    }
                    self.clash(Clash::BothChanged, Site::Piece(at), &[at], &a, &b);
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
                self.clash(Clash::ChangedAndDeleted, Site::Piece(at), &[at], &[], &new);
            }
            (Did::Changed(new), Did::Deleted) => {
                self.clash(Clash::ChangedAndDeleted, Site::Piece(at), &[at], &new, &[]);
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
                            && !placed.second_item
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

    /// What the image by the name `name` is in the text of `pieces`.
    fn drawn<'s>(&self, pieces: &'s [Piece], name: &str) -> Option<&'s Vec<Row>> {
        let mut images = pieces.iter().flat_map(|piece| &piece.images);
        images.find(|(n, _)| n == name).map(|(_, is)| is)
    }

    /// Whether the pieces of the text, read again, say what the pieces placed
    /// said; else where they first don't.
    fn check(&self, read: &[Piece]) -> Result<(), Conflict> {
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
            // A link has to lead where it did on a side that this is from.
            let led = got.leads.iter().all(|(place, to)| {
                let mut had = want.like.iter().flat_map(|&(side, at)| {
                    let leads = self.sides[side][at].leads.iter();
                    leads
                        .filter(|(was, _)| was == place)
                        .map(move |(_, to)| to.map(|to| (side, to)))
                });
                let there = |(side, heading): (usize, usize)| {
                    let to = to.and_then(|to| placed.get(to));
                    to.is_some_and(|to| {
                        to.like.contains(&(side, heading)) || to.of[side] == Some(heading)
                    })
                };
                had.clone().next().is_none() || had.any(|was| was.is_none_or(there))
            });
            // An image by name is what it was on a side that this is from, or
            // what the other side's edit of the definition makes it.
            let drawn = got.images.iter().all(|(name, is)| {
                let on = |side: usize| self.drawn(self.sides[side], name);
                let was = self.drawn(self.base, name);
                let mut from = want.like.iter().filter_map(|&(side, _)| {
                    let had = on(side)?;
                    Some(if Some(had) == was {
                        on(1 - side).unwrap_or(had)
                    } else {
                        had
                    })
                });
                from.all(|wanted| wanted == is)
            });
            let mut together = self.neighbours(before, want).peekable();
            let joined = together.peek().is_none() || together.any(|p| p.opens_like(got));
            if !said || !joined || !led || !drawn {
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

/// Three texts cut for merging.
struct Cuts<'a, E: ?Sized> {
    reader: &'a E,
    mark: &'static str,
    /// The text before the first piece of the base, of OURS and of THEIRS.
    heads: [String; 3],
    pieces: [Vec<Piece>; 3],
    eol: &'static str,
}

impl<'a, E: Embed + ?Sized> Cuts<'a, E> {
    fn new(reader: &'a E, texts: [&str; 3]) -> Self {
        let marks = texts.map(|t| t.starts_with(lock::BYTE_ORDER_MARK));
        let texts = texts.map(|t| t.strip_prefix(lock::BYTE_ORDER_MARK).unwrap_or(t));
        let [(base_head, base), (our_head, ours), (their_head, theirs)] =
            texts.map(|text| cut(reader, text));
        let eol = texts
            .iter()
            .rev()
            .find_map(|t| line_ending(t))
            .unwrap_or("\n");
        Self {
            reader,
            mark: if *either(&marks[0], &marks[1], &marks[2]) {
                lock::BYTE_ORDER_MARK
            } else {
                ""
            },
            heads: [base_head, our_head, their_head],
            pieces: [base, ours, theirs],
            eol,
        }
    }

    fn merger<'m>(&'m self, by_words: bool, picks: &'m BTreeMap<Site, Pick>) -> Merger<'m> {
        let [base, ours, theirs] = &self.pieces;
        Merger {
            base,
            sides: [ours, theirs],
            edits: [edits(base, ours), edits(base, theirs)],
            by_words,
            picks,
            places: Vec::new(),
            out: Vec::new(),
            line: 1,
            merged: Merged::default(),
        }
    }

    /// Whether `text`, which is OURS and then what THEIRS has after the base,
    /// reads as both have it ([`append3`]).
    fn appends(&self, text: &str) -> bool {
        let [base, ours, theirs] = &self.pieces;
        let bare = text.strip_prefix(lock::BYTE_ORDER_MARK).unwrap_or(text);
        let (head, read) = cut(self.reader, bare);
        // Text before the first piece isn't read, so its bytes have to be
        // those of one side.
        let [base_head, our_head, their_head] = self.heads.each_ref().map(|h| h.trim());
        let one_head = our_head == base_head || their_head == base_head;
        if !one_head
            || head.trim() != *either(&base_head, &our_head, &their_head)
            || theirs.len() < base.len()
            || read.len() != ours.len() + theirs.len() - base.len()
        {
            return false;
        }
        let picks = BTreeMap::new();
        let mut merger = self.merger(false, &picks);
        for at in 0..ours.len() {
            merger.take(0, at, None);
        }
        for (at, old) in base.iter().enumerate() {
            let new = &theirs[at];
            let arrived = !(old.means(new) && old.opens == new.opens);
            let (one, kept) = match &merger.edits[0].did[at] {
                Did::Nothing(j) | Did::Respelled(j) => (*j, true),
                Did::Changed(new) if new.len() == 1 => (new[0], false),
                // What went on is gone from OURS, or in several pieces.
                _ if arrived => return false,
                _ => continue,
            };
            if !arrived {
                continue;
            }
            if !kept && !grew_apart(old, &ours[one], new, &read[one]) {
                return false;
            }
            let Out::Piece(placed) = &mut merger.out[one] else {
                unreachable!("only pieces were placed");
            };
            if kept {
                placed.like = vec![(1, at)];
            } else {
                placed.like.push((1, at));
                placed.woven = true;
            }
        }
        for at in base.len()..theirs.len() {
            // A list of THEIRS that goes on with one of OURS is another list.
            if !theirs[at].opens_like(&read[ours.len() + at - base.len()]) {
                return false;
            }
            merger.take(1, at, None);
        }
        merger.check(&read).is_ok()
    }

    fn run(
        &self,
        by_words: bool,
        picks: &BTreeMap<Site, Pick>,
    ) -> (Vec<(Site, Place)>, Result<Merged, Unmerged>) {
        let base = &self.pieces[0];
        let [base_head, our_head, their_head] = &self.heads;
        let mut merger = self.merger(by_words, picks);
        // Text that no piece holds and two sides changed would be lost.
        let mut head = either(base_head, our_head, their_head).as_str();
        if our_head != their_head
            && our_head != base_head
            && their_head != base_head
            && [our_head, their_head].iter().any(|h| !blank(h, false))
        {
            merger.places.push((
                Site::Head,
                Place {
                    meeting: Meeting::Clash(Clash::BothChanged),
                    line: 1,
                    base: base_head.trim_end().to_owned(),
                    ours: our_head.trim_end().to_owned(),
                    theirs: their_head.trim_end().to_owned(),
                    together: None,
                    picks: vec![Pick::Ours, Pick::Theirs],
                    suggested: None,
                },
            ));
            if let Some(&pick) = picks.get(&Site::Head) {
                head = if pick == Pick::Theirs {
                    their_head
                } else {
                    our_head
                };
                merger.count_pick(pick);
            } else {
                head = "";
                merger.out.push(Out::Clash {
                    clash: Clash::BothChanged,
                    line: 1,
                    excerpt: our_head.trim().chars().take(50).collect(),
                    texts: self.heads.clone(),
                });
            }
        }
        for at in 0..base.len() {
            merger.additions(at);
            merger.piece(at);
        }
        merger.additions(base.len());
        let start = format!("{}{head}", self.mark);
        let (parts, conflicts) = merger.assemble(&start, self.eol);
        let places = std::mem::take(&mut merger.places);
        if !conflicts.is_empty() {
            return (places, Err(Unmerged { conflicts, parts }));
        }
        let text: String = parts
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.as_str(),
                Part::Clash { .. } => "",
            })
            .collect();
        let bare = text.strip_prefix(lock::BYTE_ORDER_MARK).unwrap_or(&text);
        let result = match merger.check(&cut(self.reader, bare).1) {
            Ok(()) => Ok(Merged {
                text,
                ..merger.merged
            }),
            Err(conflict) => Err(Unmerged {
                conflicts: vec![conflict],
                parts,
            }),
        };
        (places, result)
    }

    fn merge(
        &self,
        picks: &BTreeMap<Site, Pick>,
    ) -> (Vec<(Site, Place)>, Result<Merged, Unmerged>) {
        // A respelling and a change joined word by word may not read as
        // either; the change alone then stands.
        let first = self.run(true, picks);
        match &first.1 {
            Err(refused) if refused.conflicts[0].clash == Clash::ReadsDifferently => {
                self.run(false, picks)
            }
            _ => first,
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
    Cuts::new(reader, [base, ours, theirs])
        .merge(&BTreeMap::new())
        .1
}

/// Text that another writer added at the end of a base, to put at the end of
/// other edits of that base ([`append3`]), with the base read once for all.
pub struct Added<'a, E: ?Sized> {
    base: &'a str,
    added: &'a str,
    /// With nothing in the place of OURS until there is one.
    cuts: Cuts<'a, E>,
}

impl<'a, E: Embed + ?Sized> Added<'a, E> {
    pub fn new(reader: &'a E, base: &'a str, added: &'a str) -> Self {
        let cuts = Cuts::new(reader, [base, "", &format!("{base}{added}")]);
        Self { base, added, cuts }
    }

    /// [`append3`] for this text and `ours`.
    pub fn onto(&mut self, ours: &str) -> Option<String> {
        let text = format!("{ours}{}", self.added);
        if ours != self.base {
            let bare = ours.strip_prefix(lock::BYTE_ORDER_MARK).unwrap_or(ours);
            (self.cuts.heads[1], self.cuts.pieces[1]) = cut(self.cuts.reader, bare);
            if !self.cuts.appends(&text) {
                return None;
            }
        }
        Some(text)
    }
}

/// `ours` with `added` at its end, where another writer added that to the end
/// of `base`, if it reads as both have it: each piece of `ours` as there, or
/// as the addition changed it in `base`, and each added piece as it does
/// after `base`. `None` if it doesn't; [`merge3`] may still merge the two.
#[must_use]
pub fn append3<E: Embed + ?Sized>(
    reader: &E,
    base: &str,
    ours: &str,
    added: &str,
) -> Option<String> {
    Added::new(reader, base, added).onto(ours)
}

/// [`merge3`], with the places that need a decision or a look.
#[must_use]
pub fn compare3<E: Embed + ?Sized>(reader: &E, base: &str, ours: &str, theirs: &str) -> Compared {
    let cuts = Cuts::new(reader, [base, ours, theirs]);
    let (places, merge) = cuts.merge(&BTreeMap::new());
    // Where the merge as it stands is refused for how it reads, what it does
    // by itself is no suggestion.
    let refused = matches!(&merge, Err(e) if e.conflicts[0].clash == Clash::ReadsDifferently);
    let places = places
        .into_iter()
        .map(|(_, mut place)| {
            place.suggested = place.suggested.filter(|_| !refused);
            place
        })
        .collect();
    Compared { merge, places }
}

/// Merge with a pick for each of [`compare3`]'s places, in order. What isn't
/// at a place merges as [`merge3`] does it, and the result gets the same check.
///
/// # Errors
///
/// [`SettleError::Picks`] if the picks don't fit the places, and
/// [`SettleError::Refused`] if the text wouldn't read as the pieces picked.
pub fn settle3<E: Embed + ?Sized>(
    reader: &E,
    base: &str,
    ours: &str,
    theirs: &str,
    picks: &[Pick],
) -> Result<Merged, SettleError> {
    let cuts = Cuts::new(reader, [base, ours, theirs]);
    let (places, _) = cuts.merge(&BTreeMap::new());
    let fit = places.len() == picks.len()
        && places
            .iter()
            .zip(picks)
            .all(|((_, place), pick)| place.picks.contains(pick));
    if !fit {
        return Err(SettleError::Picks);
    }
    let picks = places.iter().map(|p| p.0).zip(picks.iter().copied());
    cuts.merge(&picks.collect()).1.map_err(SettleError::Refused)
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
