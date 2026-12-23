//! E3 of `tasks/open/261129-stage-1-styles.md` (slice 5b, README "The
//! residual", "After a write"): a write leaves the residual entries of the
//! nodes it did not edit as they were (law L4).
//!
//! The residual is computed from the text (`omega_md::residual`), per node of
//! the meaning in preorder, and a session names a node by an [`Id`] that
//! survives a write that doesn't touch it. So the check pairs the two: the
//! entries of each node before a write and after it, by `Id`, with the
//! entries keyed (as they are) by choice and place within the node, never by a
//! position in the document. What counts as edited is the footprint of the
//! write, defined by [`footprint`].

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use omega_core::{Enclose, Id, Kind, Retype, Session};
use omega_md::residual::{Choice, Entries, residual};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{ALL, Format, discover};
use omega_style::Config;

type S = Session<Panache>;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn style() -> Config {
    let path = root().join("docs/styles/drafts/community-commonmark.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn open(text: &str) -> S {
    Session::open(Panache::new(Flavor::CommonMark), text.to_owned())
}

/// Each Markdown file of the corpus and dogfood, with its text.
fn documents() -> Vec<(String, String)> {
    discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == Format::Markdown)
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
    };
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
    Choice::MarkerAlone,
    Choice::MarkerSpaces,
    Choice::ItemNumber,
    Choice::OrderedDelimiter,
    Choice::Bullet,
    Choice::LinePrefix,
    Choice::QuoteSpace,
];

const BEFORE_IT: &[Choice] = &[
    Choice::BlankLines,
    Choice::ListGap,
    Choice::BlankLine,
    Choice::LineEnding,
    Choice::Bullet,
    Choice::OrderedDelimiter,
];

/// The choices a node's entries record about what comes after it.
const AFTER_IT: &[Choice] = &[Choice::LineEnding, Choice::QuoteTail, Choice::QuoteLine];

/// What a write may change, as sets of nodes that were there before and are
/// there after.
///
/// - `edited`: the nodes the write was asked about, and what is inside them;
/// - `containing`: the nodes that contain an edited node, or a node the write
///   added, retired or moved: their own text changed;
/// - `preceding`: the nodes whose successor changed, so the end of the last
///   line they cover may have been given a line ending, or lost it, and a
///   quote's closing lines of only `>`, which writes take for separation,
///   may have gone: only those entries (`AFTER_IT`) may differ;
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
    Footprint {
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
        }
        if fp.preceding.contains(id) {
            loose.extend(AFTER_IT);
        }
        if fp.renumbered.contains(id) {
            loose.push(Choice::ItemNumber);
        }
        if fp.reindented.contains(id) {
            loose.push(Choice::LinePrefix);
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
    ("task", |s, id| {
        let item = s.task_item(id)?;
        s.set_task(item, true).ok().map(|()| vec![item])
    }),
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
        // About ten nodes of each document; `OMEGA_E3_EVERY=n` takes every
        // n-th node (1 is every node, which takes many minutes).
        let stride = std::env::var("OMEGA_E3_EVERY")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| (nodes.len() / 10).max(1));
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
            done.get(name).copied().unwrap_or(0) >= 3,
            "{name}: {done:?}"
        );
    }
    assert!(held >= 1000, "only {held} nodes with entries were compared");
}

/// The same at every node of a text that holds the layout with entries of its
/// own (`tasks/closed/261222-residual-refused-shapes.md`), which the corpus
/// doesn't.
#[test]
fn layout_with_its_own_entry_stays_with_its_node_through_writes() {
    let style = style();
    let text = "# T\n\nOne.\n\n>   two\n>\n\nThree \\\nfour [a](/u  \"t\").\n\n-\tfive\n-\tsix\n\n\
                        seven\n    eight\n\n```math\nx\n```\n\n> - nine\n>\n> ten\n>\n\n## U\n\nLast.\n";
    let base = open(text);
    let before = snap(&base, &style).unwrap();
    let mut broken = Vec::new();
    let mut done = 0;
    for node in base.tree().preorder() {
        let id = base.id(node);
        for &(name, write) in WRITES {
            let mut session = base.clone();
            let Some(asked) = write(&mut session, id) else {
                continue;
            };
            let Some(after) = snap(&session, &style) else {
                continue;
            };
            done += 1;
            broken.extend(
                compare(&before, &after, &asked)
                    .broken
                    .into_iter()
                    .map(|why| format!("{name} at {id:?}: {why}")),
            );
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
    assert!(done >= 100, "{done}");
}

/// The check can fail: an entry changed on a node far from the write is found.
#[test]
fn a_changed_entry_on_an_unedited_node_is_found() {
    let style = style();
    let text = "One.  \n\n\n\nTwo.\n\nThree.\n";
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
    let text = "# Title\n\nOne.\n\n\nTwo.\n\n\nThree.\n";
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
