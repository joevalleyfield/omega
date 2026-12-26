//! E3 of `tasks/open/261129-stage-1-styles.md` (slice 5b, README "The
//! residual", "After a write"): a write leaves the residual entries of the
//! nodes it did not edit as they were (law L4).
//!
//! The residual is computed from the text (`omega_rst::residual`), per node of
//! the meaning in preorder, and a session names a node by an [`Id`] that
//! survives a write that doesn't touch it. So the check pairs the two: the
//! entries of each node before a write and after it, by `Id`, with the
//! entries keyed (as they are) by choice and place within the node, never by a
//! position in the document. What counts as edited is the footprint of the
//! write, defined by [`footprint`].

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use omega_core::{Enclose, Id, Kind, Retype, Session};
use omega_roundtrip::{ALL, Format, discover};
use omega_rst::Rst;
use omega_rst::residual::{Choice, Entries, residual};
use omega_style::Config;

type S = Session<Rst>;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn style() -> Config {
    let path = root().join("docs/styles/drafts/community-rst.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn open(text: &str) -> S {
    Session::open(Rst, text.to_owned())
}

/// Each Markdown file of the corpus and dogfood, with its text.
fn documents() -> Vec<(String, String)> {
    discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == Format::Rst)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path.display().to_string(), text)
        })
        .collect()
}

/// A session's nodes and how they sit: entries, parent, previous sibling and
/// the node before in document order, all by [`Id`].
struct Snap {
    order: Vec<Id>,
    entries: HashMap<Id, Entries>,
    parent: HashMap<Id, Option<Id>>,
    previous_sibling: HashMap<Id, Option<Id>>,
    before_in_order: HashMap<Id, Option<Id>>,
    first_child: HashMap<Id, bool>,
    children: HashMap<Id, Vec<Id>>,
    /// The node after this one and everything inside it, in document order.
    after_subtree: HashMap<Id, Option<Id>>,
    /// Each section title with its level, in document order.
    titles: Vec<(Id, usize)>,
}

/// `None` if the text isn't one the residual covers.
fn snap(session: &S, style: &Config) -> Option<Snap> {
    let reading = residual(session.flush(), style).ok()?;
    let tree = session.tree();
    let order = tree.preorder();
    assert_eq!(order.len(), reading.residual.nodes().len());
    let mut out = Snap {
        order: order.iter().map(|&n| session.id(n)).collect(),
        entries: HashMap::new(),
        parent: HashMap::new(),
        previous_sibling: HashMap::new(),
        before_in_order: HashMap::new(),
        first_child: HashMap::new(),
        children: HashMap::new(),
        after_subtree: HashMap::new(),
        titles: Vec::new(),
    };
    for &node in &order {
        if let Kind::Section { level } = tree.node(node).kind
            && let Some(&title) = tree.node(node).children.first()
        {
            out.titles.push((session.id(title), level));
        }
    }
    for (i, (&node, entries)) in order.iter().zip(reading.residual.nodes()).enumerate() {
        let id = session.id(node);
        out.entries.insert(id, entries.clone());
        out.before_in_order
            .insert(id, (i > 0).then(|| session.id(order[i - 1])));
        out.parent.entry(id).or_insert(None);
        out.children.insert(
            id,
            tree.node(node)
                .children
                .iter()
                .map(|&c| session.id(c))
                .collect(),
        );
        for (k, &child) in tree.node(node).children.iter().enumerate() {
            let child_id = session.id(child);
            out.parent.insert(child_id, Some(id));
            out.previous_sibling.insert(
                child_id,
                (k > 0).then(|| session.id(tree.node(node).children[k - 1])),
            );
            out.first_child.insert(child_id, k == 0);
        }
    }
    let depths: Vec<usize> = out
        .order
        .iter()
        .map(|&id| out.ancestors(id).len())
        .collect();
    for (i, &id) in out.order.iter().enumerate() {
        let next = (i + 1..depths.len()).find(|&j| depths[j] <= depths[i]);
        out.after_subtree.insert(id, next.map(|j| out.order[j]));
    }
    Some(out)
}

impl Snap {
    fn ancestors(&self, id: Id) -> Vec<Id> {
        let mut out = Vec::new();
        let mut at = id;
        while let Some(Some(p)) = self.parent.get(&at) {
            out.push(*p);
            at = *p;
        }
        out
    }

    /// The containers whose first line this node starts: the ancestors it is
    /// the first child chain of. A list item's marker is written where its
    /// first line starts, so the entries about it belong to this node.
    fn opens(&self, id: Id) -> Vec<Id> {
        let mut out = Vec::new();
        let mut at = id;
        while self.first_child.get(&at).copied().unwrap_or(false) {
            let Some(Some(p)) = self.parent.get(&at) else {
                break;
            };
            out.push(*p);
            at = *p;
        }
        out
    }

    fn subtree(&self, id: Id) -> Vec<Id> {
        self.parent
            .keys()
            .copied()
            .filter(|&n| n == id || self.ancestors(n).contains(&id))
            .collect()
    }
}

/// The choices a node's entries record about what comes before it, and not
/// about its own text: the blank lines to the node before, the separator
/// lines' endings and content, and the bullet or delimiter an adjacent list
/// is predicted to switch away from.
/// The choices that set where a container's content starts: what a node
/// inside it takes as the prediction for the start of its own lines.
const LAYOUT: &[Choice] = &[
    Choice::MarkerSpaces,
    Choice::ItemNumber,
    Choice::OrderedDelimiter,
    Choice::Bullet,
    Choice::LinePrefix,
    Choice::QuoteIndent,
    Choice::CodeIndent,
];

/// The choices of a section's adornment that the document keeps, one place
/// for each level.
const ADORNMENT: &[Choice] = &[Choice::Overline, Choice::SectionMark];

const BEFORE_IT: &[Choice] = &[
    Choice::BlankLines,
    Choice::ListGap,
    Choice::BlankLine,
    Choice::EmptyComment,
    Choice::CommentSpace,
    Choice::LineEnding,
    Choice::Bullet,
    Choice::OrderedDelimiter,
];

/// What a write may change, as sets of nodes that were there before and are
/// there after.
///
/// - `edited`: the nodes the write was asked about, and what is inside them;
/// - `containing`: the nodes that contain an edited node, or a node the write
///   added, retired or moved: their own text changed;
/// - `preceding`: the nodes whose successor changed, so the end of the last
///   line they cover may have been given a line ending, or lost it: only
///   their `LineEnding` entries may differ;
/// - `reindented`: the nodes whose containers changed, or sit inside a
///   container whose own markers or indentation entries changed: where a
///   line is predicted to start depends on the containers, so only their
///   `LinePrefix` entries may differ;
/// - `renumbered`: the children of a node whose children changed: an item's
///   number is predicted from its place in its list, and writes renumber a
///   numbered list from its first number (README, "V11"), so only their
///   `ItemNumber` entries may differ;
/// - `following`: the nodes whose predecessor changed (the previous sibling,
///   the parent, or the node before it in document order), together with the
///   first-child chain below each, which starts at the same place. Their
///   entries about what comes before them (`BEFORE_IT`) describe a gap that is
///   now another one.
struct Footprint {
    edited: BTreeSet<Id>,
    containing: BTreeSet<Id>,
    following: BTreeSet<Id>,
    preceding: BTreeSet<Id>,
    reindented: BTreeSet<Id>,
    renumbered: BTreeSet<Id>,
    reopened: BTreeSet<Id>,
    introduced: BTreeSet<Id>,
}

/// Whether the entries a node keeps about its own indentation and markers
/// differ before and after a write.
fn layout_changed(before: &Snap, after: &Snap, id: Id) -> bool {
    let (Some(old), Some(new)) = (before.entries.get(&id), after.entries.get(&id)) else {
        return false;
    };
    let layout = |e: &Entries| -> Entries {
        e.iter()
            .filter(|((c, _), _)| LAYOUT.contains(c))
            .map(|(k, v)| (*k, v.clone()))
            .collect()
    };
    layout(old) != layout(new)
}

fn footprint(before: &Snap, after: &Snap, asked: &[Id]) -> Footprint {
    let mut edited = BTreeSet::new();
    for &id in asked {
        edited.extend(before.subtree(id));
    }
    let mut changed: BTreeSet<Id> = BTreeSet::new();
    for id in before.entries.keys() {
        if !after.entries.contains_key(id) {
            changed.insert(*id);
        }
    }
    for id in after.entries.keys() {
        if !before.entries.contains_key(id) {
            changed.insert(*id);
        }
    }
    for (id, parent) in &before.parent {
        if after.parent.get(id).is_some_and(|p| p != parent) {
            changed.insert(*id);
        }
    }
    let mut containing = BTreeSet::new();
    for &id in asked.iter().chain(changed.iter()) {
        containing.extend(before.ancestors(id));
        containing.extend(after.ancestors(id));
    }
    let mut following = BTreeSet::new();
    for &id in &after.order {
        let Some(old) = before.before_in_order.get(&id) else {
            continue;
        };
        let moved = old != &after.before_in_order[&id]
            || before.previous_sibling.get(&id) != after.previous_sibling.get(&id)
            || before.parent.get(&id) != after.parent.get(&id);
        let leads = after.first_child.get(&id).copied().unwrap_or(false)
            && after.parent[&id].is_some_and(|p| following.contains(&p));
        if moved || leads {
            following.insert(id);
        }
    }
    let preceding = after
        .order
        .iter()
        .filter(|id| {
            before
                .after_subtree
                .get(id)
                .is_some_and(|b| b != &after.after_subtree[id])
        })
        .copied()
        .collect();
    let renumbered: BTreeSet<Id> = after
        .order
        .iter()
        .filter(|id| {
            after.parent.get(id).copied().flatten().is_some_and(|p| {
                before
                    .children
                    .get(&p)
                    .is_some_and(|c| c != &after.children[&p])
            })
        })
        .copied()
        .collect();
    let mut reindented = BTreeSet::new();
    for &id in &after.order {
        if !before.entries.contains_key(&id) {
            continue;
        }
        let (old, new) = (before.ancestors(id), after.ancestors(id));
        let shifted = old != new
            || new.iter().any(|a| {
                (containing.contains(a) || renumbered.contains(a))
                    && layout_changed(before, after, *a)
            });
        if shifted {
            reindented.insert(id);
        }
    }
    // A node that starts the first line of another container than before
    // takes over (or gives up) that container's marker entries.
    let reopened = after
        .order
        .iter()
        .filter(|&&id| before.entries.contains_key(&id) && before.opens(id) != after.opens(id))
        .copied()
        .collect();
    // A literal block's marker is predicted from the text the paragraph before
    // it ends in, so an edit of that paragraph can change the block's entry.
    let introduced = after
        .order
        .iter()
        .filter(|id| {
            let near = |snap: &Snap| snap.previous_sibling.get(id).copied().flatten();
            [near(before), near(after)]
                .into_iter()
                .flatten()
                .any(|p| edited.contains(&p) || changed.contains(&p))
        })
        .copied()
        .collect();
    Footprint {
        introduced,
        reopened,
        renumbered,
        reindented,
        edited,
        containing,
        following,
        preceding,
    }
}

/// What the write disturbed that it should not have, and how many nodes with
/// entries were held to it.
struct Verdict {
    broken: Vec<String>,
    held: usize,
}

fn compare(before: &Snap, after: &Snap, asked: &[Id]) -> Verdict {
    let fp = footprint(before, after, asked);
    let mut verdict = Verdict {
        broken: Vec::new(),
        held: 0,
    };
    // The document keeps the adornment of each level, as the entries at the
    // place that is the level. They follow the first title at that level
    // (rST gives a level the adornment that first appears): while it is the
    // same title and the write didn't edit it, they stay.
    let root = before.order[0];
    if let (Some(old), Some(new)) = (before.entries.get(&root), after.entries.get(&root)) {
        let at = |snap: &Snap, level| -> Vec<Id> {
            snap.titles
                .iter()
                .filter(|&&(_, l)| l == level)
                .map(|&(id, _)| id)
                .collect()
        };
        let levels = |e: &Entries, level| -> Entries {
            e.iter()
                .filter(|((c, place), _)| ADORNMENT.contains(c) && *place == level)
                .map(|(k, v)| (*k, v.clone()))
                .collect()
        };
        for level in 1..=6 {
            let (was, is) = (at(before, level), at(after, level));
            let first = |ids: &[Id]| ids.first().copied();
            if first(&was).is_some() && first(&was) == first(&is) && !fp.edited.contains(&was[0]) {
                verdict.held += 1;
                if levels(old, level) != levels(new, level) {
                    verdict.broken.push(format!(
                        "the document's adornment of level {level}: {:?} -> {:?}",
                        levels(old, level),
                        levels(new, level)
                    ));
                }
            }
        }
    }
    for (id, old) in &before.entries {
        let Some(new) = after.entries.get(id) else {
            continue;
        };
        if fp.edited.contains(id) || fp.containing.contains(id) {
            continue;
        }
        let mut loose: Vec<Choice> = Vec::new();
        if fp.following.contains(id) {
            loose.extend(BEFORE_IT);
            // An empty comment that separated what went is now before this
            // node, with the blanks at the end of its line.
            let comment = |e: &Entries| e.keys().any(|(c, _)| *c == Choice::EmptyComment);
            if comment(new) && !comment(old) {
                loose.push(Choice::TrailingSpace);
            }
        }
        if fp.preceding.contains(id) {
            loose.push(Choice::LineEnding);
        }
        if fp.renumbered.contains(id) {
            loose.push(Choice::ItemNumber);
        }
        if fp.reindented.contains(id) {
            loose.push(Choice::LinePrefix);
        }
        if fp.introduced.contains(id) {
            loose.push(Choice::LiteralMarker);
        }
        if fp.reopened.contains(id) {
            loose.push(Choice::MarkerSpaces);
        }
        if !loose.is_empty() {
            let rest = |e: &Entries| -> Entries {
                e.iter()
                    .filter(|((c, _), _)| !loose.contains(c))
                    .map(|(k, v)| (*k, v.clone()))
                    .collect()
            };
            if rest(old) != rest(new) {
                verdict
                    .broken
                    .push(format!("{id:?} (next to the write): {old:?} -> {new:?}"));
            }
            continue;
        }
        if !old.is_empty() {
            verdict.held += 1;
        }
        if old != new {
            verdict.broken.push(format!("{id:?}: {old:?} -> {new:?}"));
        }
    }
    verdict
}

/// A write: the nodes it was asked about if it was accepted, or `None`.
type Write = fn(&mut S, Id) -> Option<Vec<Id>>;

fn child_index(s: &S, id: Id) -> Option<(Id, usize)> {
    let node = s.node(id)?;
    let parent = s.tree().parent(node)?;
    let at = s
        .tree()
        .node(parent)
        .children
        .iter()
        .position(|&c| c == node)?;
    Some((s.id(parent), at))
}

const WRITES: &[(&str, Write)] = &[
    ("delete", |s, id| s.delete(id).ok().map(|()| vec![id])),
    ("insert", |s, id| {
        let (parent, at) = child_index(s, id)?;
        s.insert_source(parent, at + 1, "Inserted paragraph.\n")
            .ok()
            .map(|_| vec![])
    }),
    ("replace", |s, id| {
        let text = s.text(id).ok()?;
        let body = text.trim_end_matches(['\n', '\r']);
        let new = format!("{body} extra{}", &text[body.len()..]);
        s.replace(id, &new).ok().map(|()| vec![id])
    }),
    ("move", |s, id| {
        let root = s.id(s.tree().root());
        s.move_block(id, root, 0).ok().map(|()| vec![id])
    }),
    ("retype to heading", |s, id| {
        s.retype(id, Retype::Heading { level: 2 })
            .ok()
            .map(|_| vec![id])
    }),
    ("retype to paragraph", |s, id| {
        s.retype(id, Retype::Paragraph).ok().map(|_| vec![id])
    }),
    ("enclose in quote", |s, id| {
        s.enclose(&[id], Enclose::Quote).ok().map(|_| vec![id])
    }),
    ("enclose as list", |s, id| {
        s.enclose(&[id], Enclose::List).ok().map(|_| vec![id])
    }),
    ("insert section", |s, id| {
        let node = s.node(id)?;
        if !matches!(
            s.tree().node(node).kind,
            Kind::Document | Kind::Section { .. }
        ) {
            return None;
        }
        let at = 1.min(s.tree().node(node).children.len());
        s.insert_section(id, at, "New heading").ok().map(|_| vec![])
    }),
    ("section in", |s, id| {
        s.section_in(id).ok().map(|()| vec![id])
    }),
    ("section out", |s, id| {
        s.section_out(id).ok().map(|()| vec![id])
    }),
    ("nest item", |s, id| s.nest_item(id).ok().map(|()| vec![id])),
    ("unnest item", |s, id| {
        s.unnest_item(id).ok().map(|()| vec![id])
    }),
    ("dissolve", |s, id| s.dissolve(id).ok().map(|()| vec![id])),
    ("split", |s, id| {
        let text = s.text(id).ok()?;
        let mut at = text.len() / 2;
        while !text.is_char_boundary(at) {
            at += 1;
        }
        s.split(id, at).ok().map(|_| vec![id])
    }),
    ("merge", |s, id| {
        let (parent, at) = child_index(s, id)?;
        let next = {
            let p = s.node(parent)?;
            s.id(*s.tree().node(p).children.get(at + 1)?)
        };
        s.merge(id, next).ok().map(|()| vec![id, next])
    }),
];

/// E3: after each write, the entries of the nodes it did not edit are the
/// ones they had.
#[test]
fn a_write_leaves_the_entries_of_other_nodes_as_they_were() {
    let style = style();
    let mut done: BTreeMap<&str, usize> = BTreeMap::new();
    let mut held = 0;
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut broken = Vec::new();
    for (path, text) in documents() {
        let base = open(&text);
        let Some(before) = snap(&base, &style) else {
            continue;
        };
        let nodes = base.tree().preorder();
        // Every fourth node; `OMEGA_E3_EVERY=n` takes every n-th node (1 is
        // every node, about twenty seconds).
        let stride = std::env::var("OMEGA_E3_EVERY")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(4);
        for &node in nodes.iter().step_by(stride) {
            let id = base.id(node);
            for &(name, write) in WRITES {
                let mut session = base.clone();
                let Some(asked) = write(&mut session, id) else {
                    continue;
                };
                // A write that leaves an empty quote makes text the residual
                // doesn't write (README, "The residual"): nothing to compare.
                let Some(after) = snap(&session, &style) else {
                    *skipped.entry(name).or_default() += 1;
                    continue;
                };
                *done.entry(name).or_default() += 1;
                let verdict = compare(&before, &after, &asked);
                held += verdict.held;
                broken.extend(
                    verdict
                        .broken
                        .into_iter()
                        .map(|why| format!("{path}: {name} at {id:?}: {why}")),
                );
            }
        }
    }
    eprintln!(
        "writes checked {done:?}\nnot readable after the write {skipped:?}\nnodes with entries held {held}"
    );
    assert!(broken.is_empty(), "{}", broken.join("\n"));
    // Not vacuous: every kind of write happened, and many entries were held.
    for &(name, _) in WRITES {
        assert!(
            done.get(name).copied().unwrap_or(0) >= 1,
            "{name}: {done:?}"
        );
    }
    assert!(held >= 1000, "only {held} nodes with entries were compared");
}

/// The check can fail: an entry changed on a node far from the write is found.
#[test]
fn a_changed_entry_on_an_unedited_node_is_found() {
    let style = style();
    let text = "One.   \n\n\n\nTwo.\n\nThree.\n";
    let base = open(text);
    let before = snap(&base, &style).unwrap();
    let nodes = base.tree().preorder();
    let paragraphs: Vec<_> = nodes
        .into_iter()
        .filter(|&n| base.tree().node(n).kind == Kind::Paragraph)
        .map(|n| base.id(n))
        .collect();
    let (one, three) = (paragraphs[0], paragraphs[2]);
    let mut session = base.clone();
    let asked = WRITES[0].1(&mut session, three).unwrap();
    let mut after = snap(&session, &style).unwrap();
    // As written, the delete disturbs nothing outside its footprint.
    assert!(compare(&before, &after, &asked).broken.is_empty());
    // A stray change to the first paragraph's entries is caught.
    assert!(!before.entries[&one].is_empty());
    after.entries.get_mut(&one).unwrap().clear();
    assert_eq!(compare(&before, &after, &asked).broken.len(), 1);
}

/// Where the footprint reaches: an insert changes what precedes the block
/// after it, so that block's blank-line entry is about another gap, and
/// nothing else changes.
#[test]
fn the_block_after_a_write_has_another_gap_and_nothing_else_moves() {
    let style = style();
    let text = "Title\n=====\n\nOne.\n\n\nTwo.\n\n\nThree.\n";
    let base = open(text);
    let before = snap(&base, &style).unwrap();
    let paragraphs: Vec<_> = base
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| base.tree().node(n).kind == Kind::Paragraph)
        .map(|n| base.id(n))
        .collect();
    let (one, two, three) = (paragraphs[0], paragraphs[1], paragraphs[2]);
    let mut session = base.clone();
    let (parent, at) = child_index(&session, one).unwrap();
    session.insert_source(parent, at + 1, "New.\n").unwrap();
    let after = snap(&session, &style).unwrap();
    // `Two.` kept two blank lines before it (one more than the style) and now
    // follows the new paragraph; `Three.` is unchanged.
    assert_ne!(before.entries[&two], after.entries[&two]);
    assert_eq!(before.entries[&three], after.entries[&three]);
    assert_eq!(before.entries[&one], after.entries[&one]);
    assert!(compare(&before, &after, &[]).broken.is_empty());
}

fn ids(session: &S, kind: Kind) -> Vec<Id> {
    session
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| session.tree().node(n).kind == kind)
        .map(|n| session.id(n))
        .collect()
}

/// An entry that depends on another node is owned by the node the walk reads
/// it at, and the footprint says where it follows: a literal block's marker
/// is the block's, predicted from how the paragraph before it ends, so an
/// edit of that paragraph can change it.
#[test]
fn a_literal_blocks_marker_follows_the_paragraph_before_it() {
    let style = style();
    // The text before ` ::` ends in a colon, so `partial` is predicted and
    // `spaced` is kept.
    let base = open("Intro: ::\n\n   code\n");
    let before = snap(&base, &style).unwrap();
    let code = ids(&base, Kind::CodeBlock)[0];
    let paragraph = ids(&base, Kind::Paragraph)[0];
    assert_eq!(
        before.entries[&code].get(&(Choice::LiteralMarker, 0)),
        Some(&omega_rst::residual::Value::Name("spaced"))
    );
    let mut session = base.clone();
    session.replace(paragraph, "Intro ::\n").unwrap();
    let after = snap(&session, &style).unwrap();
    // The block wasn't edited and its text is as it was; the prediction moved.
    assert!(
        !after.entries[&code].contains_key(&(Choice::LiteralMarker, 0)),
        "{:?}",
        after.entries[&code]
    );
    // The footprint of the write names that block, and the check holds.
    let verdict = compare(&before, &after, &[paragraph]);
    assert!(verdict.broken.is_empty(), "{:?}", verdict.broken);
    assert!(
        footprint(&before, &after, &[paragraph])
            .introduced
            .contains(&code)
    );
}

/// A list item's marker is written where its first line starts, which is its
/// first child chain's. Retiring the first child hands the entry to the next.
#[test]
fn an_items_marker_entry_moves_to_the_node_that_starts_its_line() {
    let style = style();
    let base = open("*   One.\n\n    * Nested.\n");
    let before = snap(&base, &style).unwrap();
    let paragraphs = ids(&base, Kind::Paragraph);
    let (one, nested) = (paragraphs[0], paragraphs[1]);
    let marker = (Choice::MarkerSpaces, 0);
    assert_eq!(
        before.entries[&one].get(&marker),
        Some(&omega_rst::residual::Value::Count(3))
    );
    let mut session = base.clone();
    session.delete(one).unwrap();
    let after = snap(&session, &style).unwrap();
    assert!(
        after.entries[&nested].contains_key(&marker),
        "{:?}",
        after.entries[&nested]
    );
    let fp = footprint(&before, &after, &[one]);
    assert!(fp.reopened.contains(&nested));
    assert!(compare(&before, &after, &[one]).broken.is_empty());
}

/// The adornment of a level is an entry of the document at the place that is
/// the level, not of any title: deleting the first title at a level leaves
/// the entry (the next title has the same adornment) and the titles' own
/// entries empty.
#[test]
fn the_adornment_of_a_level_is_the_documents_and_names_the_level() {
    let style = style();
    let text = "Top\n===\n\nA\n-\n\nText.\n\nB\n-\n\nMore.\n";
    let base = open(text);
    let before = snap(&base, &style).unwrap();
    let root = before.order[0];
    let kept = |snap: &Snap, choice, level| snap.entries[&root].get(&(choice, level)).cloned();
    // `=` and `-` are not the style's `#` and `*` for the first two levels.
    assert_eq!(
        kept(&before, Choice::SectionMark, 1),
        Some(omega_rst::residual::Value::Mark('='))
    );
    assert_eq!(
        kept(&before, Choice::SectionMark, 2),
        Some(omega_rst::residual::Value::Mark('-'))
    );
    let titles: Vec<Id> = before.titles.iter().map(|&(id, _)| id).collect();
    for title in &titles {
        let section = before.parent[title].unwrap();
        assert!(
            !before.entries[&section]
                .keys()
                .any(|(c, _)| ADORNMENT.contains(c)),
            "{:?}",
            before.entries[&section]
        );
        assert!(
            !before.entries[title]
                .keys()
                .any(|(c, _)| ADORNMENT.contains(c))
        );
    }
    // Deleting the first section at level 2: the second one is first now.
    let first = before.parent[&titles[1]].unwrap();
    let mut session = base.clone();
    session.delete(first).unwrap();
    let after = snap(&session, &style).unwrap();
    assert_eq!(
        kept(&after, Choice::SectionMark, 2),
        kept(&before, Choice::SectionMark, 2)
    );
    assert!(compare(&before, &after, &[first]).broken.is_empty());
    // Deleting both leaves no entry for the level.
    let second = before.parent[&titles[2]].unwrap();
    session.delete(second).unwrap();
    let after = snap(&session, &style).unwrap();
    assert_eq!(kept(&after, Choice::SectionMark, 2), None);
    assert_eq!(
        kept(&after, Choice::SectionMark, 1),
        kept(&before, Choice::SectionMark, 1)
    );
}
