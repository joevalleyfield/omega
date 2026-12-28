//! Headings changed in a view (README, "Saving a whole edited view", rule 4):
//! the document's outline, a flat sequence of headings and blocks, is brought
//! to the one the edited view has, by writing headings alone.

use std::collections::BTreeMap;
use std::ops::Range;

use super::put::meaning_of;
use super::save::{Item as Shown, SaveError};
use super::{
    Embed, HeadingSpellings, Id, Item, Project, Row, Session, Via, ensure_newline,
    last_line_ending, outline_items, renest, with_line_ending,
};
use crate::lock;
use crate::tree::{Kind, NodeId, Tree};

/// Text to write over a range of the document.
type Splice = (Range<usize>, String);

/// A heading as the document's format is to have it.
#[derive(Clone)]
pub(super) struct Heading {
    level: usize,
    /// Its inline text in the document's format, on one line.
    pub(super) words: String,
    /// Declarations `words` relies on.
    pub(super) declarations: Vec<String>,
    /// The title's rows, the title at depth 1.
    title: Vec<Row>,
}

/// An item of the outline a save is to give.
#[derive(Clone)]
pub(super) struct Target {
    /// The block, or the title, that it is now; `None` for a new heading.
    is: Option<Id>,
    /// What it becomes, for a new or changed heading.
    becomes: Option<Heading>,
}

/// The heading whose title is `title`, alone in a document, at level 1: a
/// level says something only among other headings.
fn alone(tree: &Tree, title: NodeId) -> Tree {
    let mut out = Tree::new(tree.node(tree.root()).extent().end);
    let root = out.root();
    let section = out.push(
        root,
        Kind::Section { level: 1 },
        tree.node(title).spans.clone(),
    );
    let mut stack = vec![(title, section)];
    while let Some((from, parent)) = stack.pop() {
        let node = tree.node(from);
        let new = out.push(parent, node.kind.clone(), node.spans.clone());
        for (key, value) in &node.attrs {
            out.set_attr(new, key, value.clone());
        }
        stack.extend(node.children.iter().rev().map(|&c| (c, new)));
    }
    out
}

fn first_title(tree: &Tree) -> Option<NodeId> {
    let is_title = |&n: &NodeId| tree.node(n).kind == Kind::Title;
    tree.preorder().into_iter().find(is_title)
}

impl<E: Embed + Clone> Session<E> {
    /// The outline to write, once the blocks are written: `new`, the edited
    /// view's items, where `headings` says which of them are old headings and
    /// whether each changed.
    pub(super) fn targets(
        &self,
        new: &[Shown],
        headings: &[Option<(Id, bool)>],
        edited: &str,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Result<Vec<Target>, SaveError> {
        let tree = super::Among {
            embedder: via.reader,
            names: self.coming_substitutions.clone(),
        }
        .embed(edited);
        let mut blocks = self
            .outline_nodes()
            .into_iter()
            .filter(|&(_, l)| l.is_none());
        let mut out = Vec::with_capacity(new.len());
        for (item, was) in new.iter().zip(headings) {
            let refused = || self.no_heading(item.text.lines().find_title());
            let Some(level) = item.level else {
                let (node, _) = blocks.next().ok_or_else(refused)?;
                out.push(Target {
                    is: Some(self.id(node)),
                    becomes: None,
                });
                continue;
            };
            let is = was.map(|(id, _)| id);
            if let Some((_, false)) = was {
                out.push(Target { is, becomes: None });
                continue;
            }
            if let Some(id) = is
                && !self.heading_shows(id, via)
            {
                return Err(refused());
            }
            let becomes = self
                .heading_across(&tree, edited, item.node, level, via, native)
                .ok_or_else(refused)?;
            out.push(Target {
                is,
                becomes: Some(becomes),
            });
        }
        Ok(out)
    }

    /// The titles and blocks of the document in order, a title with its level.
    fn outline_nodes(&self) -> Vec<(NodeId, Option<usize>)> {
        outline_items(&self.rows())
            .iter()
            .filter_map(|item| match item {
                Item::Heading(level, rows) => Some((rows.get(1)?.1?, Some(*level))),
                Item::Block(rows) => Some((rows[0].1?, None)),
            })
            .collect()
    }

    /// Whether the view shows all that the title `id` names means, as
    /// [`Session::put`] asks of a block it writes over.
    pub(super) fn heading_shows(&self, id: Id, via: Via<'_>) -> bool {
        self.node(id).is_some_and(|title| {
            let alone = alone(&self.tree, title);
            let shown = via.writer.project(&alone, &self.source);
            lock::strict(&self.among(via.reader), &shown)
                .is_some_and(|read| meaning_of(&read, &shown) == meaning_of(&alone, &self.source))
        })
    }

    /// The heading with the title `title` of the view's `tree`, in the
    /// document's format.
    pub(super) fn heading_across(
        &self,
        tree: &Tree,
        edited: &str,
        title: NodeId,
        level: usize,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Option<Heading> {
        let alone = alone(tree, title);
        // Its markup, wherever in the text it stood, read by itself.
        let shown = via.writer.project(&alone, edited);
        let read = lock::strict(&self.among(via.reader), &shown)?;
        self.no_new_unparsed(&read, &shown, via, Vec::new()).ok()?;
        let meaning = meaning_of(&alone, edited);
        let rows = meaning.get(1..)?.to_vec();
        let new = self.translate(&alone, edited, meaning, native).ok()?;
        let body = lock::strict(&self.among(&self.embedder), &new.body)?;
        let inline = &body.node(first_title(&body)?).children;
        let from = body.node(*inline.first()?).extent().start;
        let to = body.node(*inline.last()?).extent().end;
        let words = new.body.get(from..to)?.trim();
        if words.is_empty() || words.contains(['\n', '\r']) {
            return None;
        }
        Some(Heading {
            level,
            words: words.to_owned(),
            declarations: new.declarations,
            title: rows
                .into_iter()
                .map(|(depth, kind, attrs)| (depth - 1, kind, attrs))
                .collect(),
        })
    }

    /// Write headings until the document's outline is `targets`: one at a
    /// time from the first, or from the last, or else all at once.
    pub(super) fn write_outline(&mut self, targets: &[Target]) -> Result<(), SaveError> {
        let first = match self.write_each(targets, false) {
            Ok(written) => {
                *self = written;
                return Ok(());
            }
            Err(error) => error,
        };
        if let Ok(written) = self.write_each(targets, true) {
            *self = written;
            return Ok(());
        }
        let mut trial = self.clone();
        trial.past_mark(|s| s.write_at_once(targets)).ok_or(first)?;
        *self = trial;
        Ok(())
    }

    fn write_each(&self, targets: &[Target], backward: bool) -> Result<Self, SaveError> {
        let mut trial = self.clone();
        // The outline as it stands: old headings that go are in it too.
        let kept: Vec<Id> = targets.iter().filter_map(|t| t.is).collect();
        let still = |id: Id| Target {
            is: Some(id),
            becomes: None,
        };
        let mut now: Vec<Target> = Vec::new();
        let mut edits: Vec<(Option<usize>, Option<Id>)> = Vec::new();
        // Merge the two sequences: `edits` are target positions to write, or
        // headings to remove, in document order.
        let mut next = targets.iter().enumerate();
        for (node, _) in trial.outline_nodes() {
            let id = trial.id(node);
            if kept.contains(&id) {
                for (at, target) in next.by_ref() {
                    if target.becomes.is_some() {
                        edits.push((Some(at), None));
                    }
                    if target.is == Some(id) {
                        break;
                    }
                }
            } else {
                edits.push((None, Some(id)));
            }
            now.push(still(id));
        }
        for (at, _) in next {
            edits.push((Some(at), None));
        }
        if backward {
            edits.reverse();
        }
        for edit in edits {
            let name;
            match edit {
                (Some(at), _) => {
                    let target = &targets[at];
                    let heading = target.becomes.as_ref();
                    name = heading.map(|h| h.words.clone()).unwrap_or_default();
                    if let Some(id) = target.is {
                        // The markers stay where they can.
                        if let Some(heading) = heading
                            && trial.level_of_title(id) == Some(heading.level)
                            && heading.declarations.is_empty()
                            && trial.replace_block(id, &heading.words).is_ok()
                        {
                            continue;
                        }
                        let place = now.iter().position(|t| t.is == Some(id));
                        now[place.expect("a kept item is in the outline")] = target.clone();
                    } else {
                        // After the nearest target before it that is there.
                        let before = targets[..at].iter().rev().find_map(|t| {
                            let id = t.is?;
                            now.iter().position(|n| n.is == Some(id))
                        });
                        let place = if backward {
                            before.map_or(0, |b| b + 1)
                        } else {
                            // New headings written before this one follow
                            // that target too.
                            let new = targets[..at].iter().rev();
                            let run = new.take_while(|t| t.is.is_none()).count();
                            before.map_or(0, |b| b + 1) + run
                        };
                        now.insert(place, target.clone());
                    }
                }
                (None, Some(id)) => {
                    name = trial.title_text(id);
                    now.retain(|t| t.is != Some(id));
                }
                (None, None) => unreachable!("an edit writes or removes"),
            }
            trial
                .past_mark(|s| s.write_at_once(&now))
                .ok_or_else(|| self.no_heading(name))?;
            // The IDs of what is there now, the new heading's included.
            now = trial
                .outline_nodes()
                .into_iter()
                .map(|(node, _)| still(trial.id(node)))
                .collect();
        }
        Ok(trial)
    }

    fn no_heading(&self, title: String) -> SaveError {
        SaveError::Heading {
            title,
            format: self.embedder.format(),
        }
    }

    pub(super) fn level_of_title(&self, id: Id) -> Option<usize> {
        let node = self.node(id)?;
        match self.tree.node(self.tree.parent(node)?).kind {
            Kind::Section { level } => Some(level),
            _ => None,
        }
    }

    fn title_text(&self, id: Id) -> String {
        let text = self
            .node(id)
            .map(|n| &self.source[self.tree.node(n).extent()]);
        text.unwrap_or_default().lines().find_title()
    }

    /// Bring the outline to `targets` in one write; `None` if no spelling
    /// gives it.
    fn write_at_once(&mut self, targets: &[Target]) -> Option<()> {
        let rows = self.rows();
        let nodes = self.outline_nodes();
        let mut old: BTreeMap<NodeId, Item> = nodes
            .iter()
            .map(|&(node, _)| node)
            .zip(outline_items(&rows))
            .collect();
        let mut items = Vec::new();
        // Text to write over a range, by candidate.
        let mut edits: Vec<(Vec<Splice>, Option<HeadingSpellings>)> = Vec::new();
        let mut declarations: Vec<String> = Vec::new();
        let mut renamings = Vec::new();
        for (at, target) in targets.iter().enumerate() {
            let node = target.is.map(|id| self.node(id)).unwrap_or_default();
            let was = node.and_then(|n| old.remove(&n));
            let Some(heading) = &target.becomes else {
                items.push(was?);
                continue;
            };
            for line in &heading.declarations {
                if !declarations.contains(line) {
                    declarations.push(line.clone());
                }
            }
            let ways = self.headings(heading.level, &heading.words);
            // A changed heading's section and title keep their IDs.
            let kept = match &was {
                Some(Item::Heading(_, rows)) => [rows[0].1, rows[1].1],
                _ => [None, None],
            };
            let kind = Kind::Section {
                level: heading.level,
            };
            let mut rows = vec![((0, kind, BTreeMap::new()), kept[0])];
            rows.extend(heading.title.iter().cloned().map(|row| (row, None)));
            rows[1].1 = kept[1];
            renamings.extend(kept[1].and_then(|title| self.renaming(title, &rows[1..])));
            items.push(Item::Heading(heading.level, rows));
            let places: Vec<Splice> = if let Some(node) = node {
                let extent = self.tree.node(node).extent();
                let ending = last_line_ending(&self.source, extent.end);
                let ended = self.source[extent.clone()].ends_with('\n');
                let spell = |way: &String| {
                    let text = with_line_ending(&ensure_newline(way), ending);
                    let text = if ended {
                        text
                    } else {
                        text.trim_end().to_owned()
                    };
                    (extent.clone(), text)
                };
                ways.ways.iter().map(spell).collect()
            } else {
                let there = |t: &Target| t.is.and_then(|id| self.node(id));
                let (kids, index) = match targets[at + 1..].iter().find_map(there) {
                    Some(next) => (vec![next], 0),
                    None => match nodes.last() {
                        Some(&(last, _)) => (vec![last], 1),
                        None => (Vec::new(), 0),
                    },
                };
                ways.ways
                    .iter()
                    .flat_map(|way| {
                        self.insertions_as(
                            &kids,
                            index,
                            &ensure_newline(way),
                            "",
                            false,
                            true,
                            None,
                        )
                    })
                    .map(|(at, text)| (at..at, text))
                    .collect()
            };
            if places.is_empty() {
                return None;
            }
            edits.push((places, Some(ways)));
        }
        // What no target is goes; only a heading may.
        for (&node, item) in &old {
            if matches!(item, Item::Block(_)) {
                return None;
            }
            let gone = self.removals(&self.tree.node(node).extent(), false);
            let gone = gone.into_iter().map(|range| (range, String::new()));
            edits.push((gone.collect(), None));
        }
        // Each link edit is a write of its own, the same in every candidate.
        for renaming in &renamings {
            let links = renaming.edits.iter().cloned();
            edits.extend(links.map(|edit| (vec![edit], None)));
        }
        let choices = edits.iter().map(|(places, _)| places.len()).max()?;
        let mut texts = Vec::new();
        for choice in 0..choices {
            let mut chosen: Vec<&Splice> = edits
                .iter()
                .map(|(places, _)| &places[choice.min(places.len() - 1)])
                .collect();
            // In order, what is put at one place in the order of the outline.
            chosen.sort_by_key(|(range, _)| (range.start, range.end));
            let mut text = String::new();
            let mut done = 0;
            for (range, new) in &chosen {
                // A place inside what has gone is where that was.
                if range.start > done {
                    text.push_str(&self.source[done..range.start]);
                }
                text.push_str(new);
                done = done.max(range.end);
            }
            text.push_str(&self.source[done..]);
            let first = chosen.first().map_or(0, |(range, _)| range.start);
            texts.push(self.declared(text, &declarations, first));
        }
        let mut expected = renest(&rows[0], items);
        for renaming in &renamings {
            renaming.apply(&mut expected, &self.tree, &self.source);
        }
        let root = self.id(self.tree.root());
        self.realize(root, texts, expected).ok()?;
        let accepted = self.accepted;
        for renaming in &renamings {
            self.note_unread_links(&renaming.old);
        }
        for (places, ways) in &edits {
            if let Some(ways) = ways {
                // A new heading has several places for each spelling.
                let each = (places.len() / ways.ways.len().max(1)).max(1);
                self.note_heading(ways, accepted.min(places.len() - 1) / each);
            }
        }
        Some(())
    }
}

/// The words of a heading among its lines, for a message.
pub(super) trait FindTitle {
    fn find_title(self) -> String;
}

impl<'a, I: Iterator<Item = &'a str>> FindTitle for I {
    fn find_title(mut self) -> String {
        let worded = |line: &&str| line.contains(char::is_alphanumeric);
        self.find(worded).unwrap_or_default().trim().to_owned()
    }
}
