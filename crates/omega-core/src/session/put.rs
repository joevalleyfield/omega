//! Writes through a foreign-format view (README, "Writes through a foreign
//! view"): the caller spells new blocks in a view's format `G`, and the
//! session writes what they mean in the document's own format `F`.
//!
//! Nothing here reads either format's syntax. `G`'s front end says what the
//! content means, `F`'s projector spells it, and a candidate splice is kept
//! only if the checked re-read means exactly the intended document.

use std::collections::BTreeSet;
use std::fmt;

use super::save::{Op, hunks, overlap, pairing};
use super::{
    Embed, Id, Project, Row, Session, WriteError, ensure_newline, indent, indent_after_first,
    is_blank, line_start, row_of, splice, subtree_len,
};
use crate::canon::Canon;
use crate::lock;
use crate::tree::{Kind, NodeId, Tree};

/// A foreign view of a document: the format its blocks are read and written
/// in. `reader` and `writer` are that format's front end and projector.
#[derive(Clone, Copy)]
pub struct Via<'a> {
    pub reader: &'a dyn Embed,
    pub writer: &'a dyn Project,
}

/// Why a write through a foreign view was refused. A refused write changes
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PutError {
    /// The ID or the place is not one a write can use: as for a write in the
    /// document's own format ([`WriteError::UnknownId`],
    /// [`WriteError::NotABlock`], [`WriteError::NotContiguous`],
    /// [`WriteError::NotAContainer`], [`WriteError::BadIndex`],
    /// [`WriteError::Locked`]).
    Write(WriteError),
    /// The view's format is the document's own ([`Session::replace`] and
    /// [`Session::insert_source`] write that), or the projectors given are
    /// not for the view's format and the document's.
    Formats,
    /// The block is a section or a list item. This slice doesn't write
    /// those through a view.
    Target(Id),
    /// The view's front end can't read the content faithfully.
    Unreadable,
    /// The content holds markup that a front end reports it couldn't parse,
    /// the first such text given here, and the block's own view doesn't hold
    /// it already.
    Unparsed(String),
    /// The content holds no block. [`Session::delete`] removes one.
    Empty,
    /// The content holds a heading, which would change the sections around
    /// it.
    Heading,
    /// The content restores locked text, which no structured write makes.
    LockedContent,
    /// Reading the block's own view doesn't give back what the block means,
    /// so the view hides part of it, and a write through the view would drop
    /// that part.
    Hidden(Id),
    /// The document's format, as its projector writes it, can't say what the
    /// content means.
    Untranslatable,
    /// The content can be written in the document's format, but no way of
    /// putting it in that place reads back as the intended document.
    Inexpressible(Id),
}

impl From<WriteError> for PutError {
    fn from(error: WriteError) -> Self {
        match error {
            WriteError::Inexpressible(id) => Self::Inexpressible(id),
            other => Self::Write(other),
        }
    }
}

impl fmt::Display for PutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Unparsed(found) = self {
            return write!(
                f,
                "the content holds markup that couldn't be parsed, so it isn't stored as it \
                 stands: {found:?}"
            );
        }
        let text = match self {
            Self::Unparsed(_) => unreachable!("written above"),
            Self::Write(WriteError::UnknownId(_)) => "no such node",
            Self::Write(WriteError::NotABlock(_)) => "that node is not a block",
            Self::Write(WriteError::NotContiguous(_)) => "that block is not one run of text",
            Self::Write(WriteError::NotAContainer(_)) => "blocks can't be put into that node",
            Self::Write(WriteError::BadIndex(_)) => "no such position in that node",
            Self::Write(WriteError::Locked(_)) => {
                "that block is locked: only its own text can be edited"
            }
            Self::Write(WriteError::Inexpressible(_)) => "the write can't be expressed",
            Self::Formats => "a view must be in the other format",
            Self::Target(_) => {
                "sections and list items can't be written through a view; write a block inside one"
            }
            Self::Unreadable => "the content can't be read faithfully in the view's format",
            Self::Empty => "the content holds no block (delete removes one)",
            Self::Heading => "the content holds a heading, which can't be written through a view",
            Self::LockedContent => {
                "the content holds locked text, which can't be written through a view"
            }
            Self::Hidden(_) => {
                "this view doesn't show all of the block, so a write through it would drop what it \
                 hides; edit the block in the document's own format"
            }
            Self::Untranslatable => "the document's format can't say what the content says",
            Self::Inexpressible(_) => {
                "no way of putting the content there reads back as the intended document"
            }
        };
        f.write_str(text)
    }
}

impl std::error::Error for PutError {}

/// The part of a list item's marker that a style can respell.
struct ListMark {
    /// Where the bullet stands, or a number's closing delimiter.
    at: usize,
    bullet: bool,
    /// How many bullet lists the item is in, those outside the text
    /// included.
    depth: usize,
    /// The list is one that a neighbour in the document could join: a bullet
    /// list in no other bullet list, a numbered list in no list.
    top: bool,
    /// The list is the second, fourth, ... of neighbouring lists of a kind.
    second: bool,
}

/// The markers of the lists of `tree`, read from `body` inside `outer`
/// bullet lists.
fn list_marks(tree: &Tree, body: &str, outer: usize) -> Vec<ListMark> {
    let mut marks = Vec::new();
    let mut stack = vec![(tree.root(), outer, true, false)];
    while let Some((node, depth, top, second)) = stack.pop() {
        let mut kind = tree.node(node).kind.clone();
        // Markdown's marked bullet list (README, "Definition lists") is one as
        // far as its neighbours and its bullets go.
        let marked = |node: NodeId| {
            tree.node(node).kind == Kind::DefinitionList
                && body[tree.node(node).extent().start..]
                    .trim_start_matches([' ', '\t'])
                    .starts_with("<!--")
                && tree.node(node).children.iter().all(|&item| {
                    let line =
                        body[tree.node(item).extent().start..].trim_start_matches([' ', '\t']);
                    ["- ", "* ", "+ "].iter().any(|b| line.starts_with(b))
                })
        };
        if marked(node) {
            kind = Kind::BulletList;
        }
        let list = matches!(kind, Kind::BulletList | Kind::OrderedList);
        let depth = depth + usize::from(kind == Kind::BulletList);
        let mut before: Option<(Kind, bool)> = None;
        for &child in &tree.node(node).children {
            if list {
                let from = tree.node(child).extent().start;
                let rest = body[from..].trim_start_matches([' ', '\t']);
                let at = body.len() - rest.len();
                if kind == Kind::BulletList {
                    if rest.starts_with(['-', '*', '+', '•', '‣', '⁃']) {
                        marks.push(ListMark {
                            at,
                            bullet: true,
                            depth,
                            top: depth == outer + 1,
                            second,
                        });
                    }
                } else {
                    let open = usize::from(rest.starts_with('('));
                    let word = rest[open..]
                        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
                        .unwrap_or(0);
                    if word > 0 && rest[open + word..].starts_with(['.', ')']) {
                        marks.push(ListMark {
                            at: at + open + word,
                            bullet: false,
                            depth,
                            top,
                            second,
                        });
                    }
                }
            }
            let mut child_kind = tree.node(child).kind.clone();
            if marked(child) {
                child_kind = Kind::BulletList;
            }
            let turn = matches!(child_kind, Kind::BulletList | Kind::OrderedList)
                && before
                    .as_ref()
                    .is_some_and(|(k, turn)| *k == child_kind && !turn);
            before = Some((child_kind, turn));
            stack.push((child, depth, top && !list, turn));
        }
    }
    marks
}

/// Content read through a view and spelled in the document's format.
pub(super) struct Translated {
    /// The view front end's reading of the content, without the document row.
    pub(super) meaning: Vec<Row>,
    /// Blocks in the document's format, ending in a newline, without
    /// declarations.
    pub(super) body: String,
    /// Declaration lines `body` relies on, which belong at the document's
    /// start.
    pub(super) declarations: Vec<String>,
}

/// What a view's front end read in the content of a write, and the projector
/// for the document's own format.
struct Read<'a> {
    tree: &'a Tree,
    content: &'a str,
    native: &'a dyn Project,
}

/// How similar two blocks are by their words, 0 if they are of two kinds
/// ([`overlap`]).
fn alike(a: &[Row], b: &[Row]) -> u32 {
    let words = |rows: &[Row]| -> BTreeSet<String> {
        let said = rows.iter().flat_map(|row| row.2.values());
        said.flat_map(|value| value.split_whitespace().map(str::to_owned))
            .collect()
    };
    if a[0].1 == b[0].1 {
        overlap(&words(a), &words(b))
    } else {
        0
    }
}

impl<E: Embed> Session<E> {
    /// The blocks `ids` name, as `via` shows them: the view's projection of
    /// those blocks alone, with any declaration it relies on. This is the
    /// `get` of a write through the view. The blocks are ones a view can
    /// write ([`Session::put`]).
    pub fn view_blocks(&self, ids: &[Id], via: Via<'_>) -> Result<String, PutError> {
        let nodes = ids
            .iter()
            .map(|&id| self.writable(id))
            .collect::<Result<Vec<_>, _>>()?;
        self.formats(via, None)?;
        Ok(via.writer.project(&self.tree.forest(&nodes), &self.source))
    }

    /// Replace the block `id` names with `content`, blocks spelled in the
    /// format of the view `via`. `native` is the projector for the
    /// document's own format. Returns the IDs of the blocks now in that
    /// place; a write that changes nothing returns `id` alone.
    ///
    /// - Content that is the block's own view, or means what the block
    ///   already means, changes nothing (GetPut).
    /// - Otherwise the view must show all the block means, and the document
    ///   must come to mean the old tree with this block replaced by what the
    ///   view's front end reads in `content`, with no byte outside the block
    ///   changed. Blank lines may be added beside it, and a declaration the
    ///   new text relies on at the document's start.
    /// - A block that is, holds or is in an admonition keeps its spelling
    ///   where it says what it did: of an admonition whose kind and title are
    ///   the same, and of the lists and quotes around it, only the blocks
    ///   inside that differ are written. Where that can't be done it is written
    ///   whole, as other blocks are. IDs are as they are for any block, below.
    /// - The new blocks are spelled by `native`. The old block's spelling is
    ///   not kept, apart from the document's bullet and what
    ///   [`Project::in_place`] takes from the old text. So reading them
    ///   through the view gives `content` byte for byte only if it is the
    ///   view's own spelling of what it says.
    ///
    /// The block keeps its ID if `content` is one block of the same kind. The
    /// nodes inside it are retired; every node outside it keeps its ID.
    pub fn put(
        &mut self,
        id: Id,
        content: &str,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Result<Vec<Id>, PutError> {
        self.checked(id, |s| s.put_in(id, content, via, native))
    }

    fn put_in(
        &mut self,
        id: Id,
        content: &str,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Result<Vec<Id>, PutError> {
        let target = self.writable(id)?;
        self.formats(via, Some(native))?;
        let shown = self.view_blocks(&[id], via)?;
        if content.trim_end_matches(['\n', '\r']) == shown.trim_end_matches(['\n', '\r']) {
            return Ok(vec![id]);
        }
        let alone = read_content(content, &self.among(via.reader))?;
        let meaning = meaning_of(&alone, content);
        let held = under_root(self.tree.semantic_subtree(&self.source, target));
        if meaning == held {
            return Ok(vec![id]);
        }
        // What the view says the block is. If that isn't what the block is,
        // the content was written without sight of the difference.
        let Some(seen) = lock::strict(&self.among(via.reader), &shown)
            .filter(|tree| meaning_of(tree, &shown) == held)
        else {
            return Err(PutError::Hidden(id));
        };
        // The block may go on holding what couldn't be parsed in it before,
        // as its view shows it; nothing more of it may arrive.
        self.no_new_unparsed(&alone, content, via, self.unparsed_in(&seen, &shown, via))?;
        if let [only] = alone.node(alone.root()).children[..]
            && self.keeps_what_surrounds(target)
        {
            let read = Read {
                tree: &alone,
                content,
                native,
            };
            // The view must then say, in its own spelling, what the content
            // does: how a list is spaced isn't in the meaning.
            let wanted = via.writer.project_own(&alone, content);
            let kept = self.atomically(|s| {
                s.write_inside(id, &read, only)?;
                let view = s.view_blocks(&[id], via)?;
                let read = s.among(via.reader).embed(&view);
                let shows = view == wanted || via.writer.project_own(&read, &view) == wanted;
                let means = s.semantic_of(id) == Some(meaning.clone());
                (shows && means)
                    .then_some(())
                    .ok_or(PutError::Inexpressible(id))
            });
            if kept.is_ok() {
                self.retire_inside(id);
                return Ok(vec![id]);
            }
        }
        self.write_over(id, &alone, content, meaning, native)
    }

    /// Give every node inside the block `id` a new ID, as a write over the
    /// whole block does.
    fn retire_inside(&mut self, id: Id) {
        let mut stack = self.node(id).map_or_else(Vec::new, |node| vec![node]);
        while let Some(node) = stack.pop() {
            for child in self.tree.node(node).children.clone() {
                self.nodes.remove(&self.id(child));
                self.fresh(child);
                stack.push(child);
            }
        }
    }

    fn semantic_of(&self, id: Id) -> Option<Vec<Row>> {
        let rows = self.tree.semantic_subtree(&self.source, self.node(id)?);
        Some(under_root(rows))
    }

    /// Whether a write over the block `node` first tries to change only the
    /// blocks inside it that differ: where it is, holds or is in an
    /// admonition, whose own lines have a spelling of the author's that a view
    /// doesn't show (README, "Admonitions").
    fn keeps_what_surrounds(&self, node: NodeId) -> bool {
        let is = |n: NodeId| self.tree.node(n).kind == Kind::Admonition;
        let mut stack = vec![node];
        let holds = std::iter::from_fn(|| {
            let n = stack.pop()?;
            stack.extend(&self.tree.node(n).children);
            Some(n)
        })
        .any(is);
        holds || std::iter::successors(Some(node), |&n| self.tree.parent(n)).any(is)
    }

    /// Make the container `id` say what `new` of `read` says by writing only
    /// the blocks inside it that differ. Refused where the two differ in more
    /// than such blocks: in their kind, a title, or how many items they have.
    fn write_inside(&mut self, id: Id, read: &Read<'_>, new: NodeId) -> Result<(), PutError> {
        let refused = PutError::Inexpressible(id);
        let old = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let (was, now) = (self.tree.node(old), read.tree.node(new));
        if was.kind != now.kind || was.attrs != now.attrs {
            return Err(refused);
        }
        let ids = |kids: &[NodeId]| -> Vec<Id> { kids.iter().map(|&k| self.id(k)).collect() };
        let (olds, news) = (was.children.clone(), now.children.clone());
        let rows = |tree: &Tree, source: &str, nodes: &[NodeId]| -> Vec<Vec<Row>> {
            let each = nodes.iter().map(|&n| tree.semantic_subtree(source, n));
            each.collect()
        };
        let old_rows = rows(&self.tree, &self.source, &olds);
        let new_rows = rows(read.tree, read.content, &news);
        if matches!(
            was.kind,
            Kind::BulletList | Kind::OrderedList | Kind::DefinitionList | Kind::DefinitionItem
        ) {
            if olds.len() != news.len() {
                return Err(refused);
            }
            let ids = ids(&olds);
            for at in (0..olds.len()).rev() {
                if old_rows[at] != new_rows[at] {
                    self.write_inside(ids[at], read, news[at])?;
                }
            }
            return Ok(());
        }
        if !matches!(
            was.kind,
            Kind::Admonition | Kind::BlockQuote | Kind::ListItem | Kind::Definition
        ) {
            return Err(refused);
        }
        let titled = |rows: &[Vec<Row>]| {
            let title = rows.first().filter(|r| r[0].1 == Kind::AdmonitionTitle);
            title.cloned()
        };
        if titled(&old_rows) != titled(&new_rows) || olds.is_empty() || news.is_empty() {
            return Err(refused);
        }
        let ids = ids(&olds);
        // Later places first, so the earlier ones keep their positions.
        for hunk in hunks(&old_rows, &new_rows, |a, b| a == b).iter().rev() {
            let (m, n) = (hunk.old.1 - hunk.old.0, hunk.new.1 - hunk.new.0);
            let ops = if m == n {
                (0..m).map(|k| Op::Pair(k, k)).collect()
            } else {
                let sim: Vec<Vec<u32>> = old_rows[hunk.old.0..hunk.old.1]
                    .iter()
                    .map(|a| {
                        let news = &new_rows[hunk.new.0..hunk.new.1];
                        news.iter().map(|b| alike(a, b)).collect()
                    })
                    .collect();
                // Where nothing says which block became which, the first ones
                // are written over in order.
                pairing(&sim, n).unwrap_or_else(|| {
                    let mut ops: Vec<Op> = (0..m.min(n)).map(|k| Op::Pair(k, k)).collect();
                    ops.extend((n..m).map(Op::Delete));
                    if n > m {
                        ops.push(Op::Insert(m, n));
                    }
                    ops
                })
            };
            // Where each insertion goes, counted in the blocks as they were.
            let mut place = hunk.old.0;
            let mut placed = Vec::new();
            for op in ops {
                if let Op::Pair(i, _) | Op::Delete(i) = op {
                    place = hunk.old.0 + i + 1;
                }
                placed.push((op, place));
            }
            for (op, place) in placed.into_iter().rev() {
                match op {
                    Op::Pair(i, j) => {
                        let (i, j) = (hunk.old.0 + i, hunk.new.0 + j);
                        self.write_one(ids[i], read, news[j])?;
                    }
                    Op::Delete(i) => self.delete(ids[hunk.old.0 + i])?,
                    Op::Insert(from, to) => {
                        let nodes = &news[hunk.new.0 + from..hunk.new.0 + to];
                        let blocks = read.tree.forest(nodes);
                        let meaning = meaning_of(&blocks, read.content);
                        let new = self.translate(&blocks, read.content, meaning, read.native)?;
                        self.insert_read(id, place, &blocks, &new, read.native)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Write the block `new` of `read` over the block `id`: inside it where
    /// that will do, else whole.
    fn write_one(&mut self, id: Id, read: &Read<'_>, new: NodeId) -> Result<(), PutError> {
        if self.atomically(|s| s.write_inside(id, read, new)).is_ok() {
            return Ok(());
        }
        self.writable(id)?;
        let block = read.tree.forest(&[new]);
        let meaning = meaning_of(&block, read.content);
        self.write_over(id, &block, read.content, meaning, read.native)?;
        Ok(())
    }

    /// Write `alone`, read from `content` and meaning `meaning`, over the whole
    /// block `id`.
    fn write_over(
        &mut self,
        id: Id,
        alone: &Tree,
        content: &str,
        meaning: Vec<Row>,
        native: &dyn Project,
    ) -> Result<Vec<Id>, PutError> {
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let new = self.translate(alone, content, meaning, native)?;
        let rows = self.rows();
        let at = row_of(&rows, target);
        let len = subtree_len(&rows, at);
        let depth = rows[at].0.0;
        let tops = new.meaning.iter().filter(|row| row.0 == 1).count();
        let keeps = tops == 1 && new.meaning[0].1 == rows[at].0.1;
        let mut expected: Vec<(Row, Option<NodeId>)> = rows[..at]
            .iter()
            .map(|(row, node)| (row.clone(), Some(*node)))
            .collect();
        expected.extend(new.meaning.iter().enumerate().map(|(i, (d, kind, attrs))| {
            let old = (i == 0 && keeps).then_some(target);
            ((d + depth - 1, kind.clone(), attrs.clone()), old)
        }));
        expected.extend(
            rows[at + len..]
                .iter()
                .map(|(row, node)| (row.clone(), Some(*node))),
        );

        let outer = self.bullet_lists_around(self.tree.parent(target));
        // The old text as it would stand outside its container.
        let cont = self.continuation(&[target]);
        let replaced: String = self.source[self.tree.node(target).extent()]
            .split_inclusive('\n')
            .enumerate()
            .map(|(n, line)| {
                let bare = line.strip_prefix(cont.as_str()).filter(|_| n > 0);
                bare.unwrap_or(line)
            })
            .collect();
        let (texts, notes): (Vec<String>, Vec<Option<String>>) = self
            .bodies(outer, &new.body, &replaced, native)
            .iter()
            .flat_map(|(body, note)| {
                self.replacements(target, body)
                    .into_iter()
                    .map(move |edit| (edit, note))
            })
            .map(|((edit, text), note)| {
                let written = splice(&self.source, &edit, &text);
                let written = self.declared(written, &new.declarations, edit.start);
                (written, note.clone())
            })
            .unzip();
        let fresh = self.realize(id, texts, expected)?;
        self.note_view_write(&new.body, notes);
        let mut ids: Vec<Id> = Vec::new();
        if keeps {
            ids.push(id);
        }
        ids.extend(
            fresh
                .into_iter()
                .filter(|(d, _)| *d == depth)
                .map(|(_, id)| id),
        );
        Ok(ids)
    }

    /// [`Session::insert_source`] with `content` spelled in the format of the
    /// view `via`. `native` is the projector for the document's own format.
    pub fn put_insert(
        &mut self,
        parent: Id,
        index: usize,
        content: &str,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Result<Vec<Id>, PutError> {
        self.checked(parent, |s| {
            s.put_insert_in(parent, index, content, via, native)
        })
    }

    fn put_insert_in(
        &mut self,
        parent: Id,
        index: usize,
        content: &str,
        via: Via<'_>,
        native: &dyn Project,
    ) -> Result<Vec<Id>, PutError> {
        self.unlocked(parent)?;
        self.formats(via, Some(native))?;
        let p = self.node(parent).ok_or(WriteError::UnknownId(parent))?;
        let kids = self.container_children(parent, p)?;
        if index < self.first_block(p) || index > kids.len() {
            return Err(WriteError::BadIndex(parent).into());
        }
        let alone = read_content(content, &self.among(via.reader))?;
        self.no_new_unparsed(&alone, content, via, Vec::new())?;
        let meaning = meaning_of(&alone, content);
        let new = self.translate(&alone, content, meaning, native)?;
        self.insert_read(parent, index, &alone, &new, native)
    }

    /// Insert `new`, the spelling of the blocks `alone`, as children of
    /// `parent` from position `index` on.
    fn insert_read(
        &mut self,
        parent: Id,
        index: usize,
        alone: &Tree,
        new: &Translated,
        native: &dyn Project,
    ) -> Result<Vec<Id>, PutError> {
        let p = self.node(parent).ok_or(WriteError::UnknownId(parent))?;
        let kids = self.container_children(parent, p)?;
        let rows = self.rows();
        let pr = row_of(&rows, p);
        let depth = rows[pr].0.0;
        let at = super::insertion_row(&rows, pr, index);
        let mut expected: Vec<(Row, Option<NodeId>)> = rows
            .iter()
            .map(|(row, node)| (row.clone(), Some(*node)))
            .collect();
        expected.splice(
            at..at,
            new.meaning
                .iter()
                .map(|(d, kind, attrs)| ((d + depth, kind.clone(), attrs.clone()), None)),
        );
        let cont = self.continuation(&kids);
        let outer = self.bullet_lists_around(Some(p));
        let run = self.runs_on(&kids, index, alone);
        let (texts, notes): (Vec<String>, Vec<Option<String>>) = self
            .bodies(outer, &new.body, "", native)
            .iter()
            .flat_map(|(body, note)| {
                self.added_insertions(&kids, index, &ensure_newline(body), &cont, run)
                    .into_iter()
                    .map(move |edit| (edit, note))
            })
            .map(|((pos, text), note)| {
                let written = splice(&self.source, &(pos..pos), &text);
                let written = self.declared(written, &new.declarations, pos);
                (written, note.clone())
            })
            .unzip();
        let fresh = self.realize(parent, texts, expected)?;
        self.note_view_write(&new.body, notes);
        Ok(fresh
            .into_iter()
            .filter(|(d, _)| *d == depth + 1)
            .map(|(_, id)| id)
            .collect())
    }

    /// The node `id` names, if it is a block a view can write.
    fn writable(&self, id: Id) -> Result<NodeId, PutError> {
        self.unlocked(id)?;
        let node = self.node(id).ok_or(WriteError::UnknownId(id))?;
        // A displayed equation may stand as a block of its own, which the
        // structural operations don't count as one yet.
        let equation = self.tree.node(node).kind == Kind::Math
            && self
                .tree
                .parent(node)
                .is_some_and(|parent| self.is_container(parent));
        if !self.is_block(node) && !equation {
            return Err(WriteError::NotABlock(id).into());
        }
        if matches!(
            self.tree.node(node).kind,
            Kind::Section { .. } | Kind::ListItem | Kind::DefinitionItem | Kind::TableRow
        ) {
            return Err(PutError::Target(id));
        }
        self.single_span(id)?;
        Ok(node)
    }

    pub(super) fn formats(
        &self,
        via: Via<'_>,
        native: Option<&dyn Project>,
    ) -> Result<(), PutError> {
        let own = self.embedder.format();
        let view = via.reader.format();
        if view == own
            || via.writer.format() != view
            || native.is_some_and(|native| native.format() != own)
        {
            return Err(PutError::Formats);
        }
        Ok(())
    }

    /// Spell the view's reading `alone` of `content` in the document's
    /// format, and check that the spelling, read on its own, means the same.
    pub(super) fn translate(
        &self,
        alone: &Tree,
        content: &str,
        meaning: Vec<Row>,
        native: &dyn Project,
    ) -> Result<Translated, PutError> {
        let mut known = alone.clone();
        known.know_definitions(&self.tree);
        let text = native.project_into(&known, content, self.tree.substitutions());
        let text = ensure_newline(&text);
        let again =
            lock::strict(&self.among(&self.embedder), &text).ok_or(PutError::Untranslatable)?;
        if meaning_of(&again, &text) != meaning {
            return Err(PutError::Untranslatable);
        }
        let (declarations, body) = native.declarations(&text);
        Ok(Translated {
            meaning,
            declarations,
            body: self.in_document_endings(body.to_owned()),
        })
    }

    /// What couldn't be parsed in `text`, which the view's front end read as
    /// `tree`: what that front end reports in it, and what the document's
    /// format reports in the constructs of its own that `text` carries (a
    /// carrier is written into the document as the raw text it holds). Line
    /// endings and trailing blank space don't count.
    fn unparsed_in(&self, tree: &Tree, text: &str, via: Via<'_>) -> Vec<String> {
        let mut found = via.reader.unparsed(text);
        for node in tree.preorder() {
            let Kind::Opaque { format, kind } = &tree.node(node).kind else {
                continue;
            };
            if *format != self.embedder.format() {
                continue;
            }
            let raw = tree.raw(node, text);
            if self.embedder.reports_error(kind) {
                found.push(raw.into_owned());
            } else {
                found.extend(self.embedder.unparsed(&raw));
            }
        }
        found
            .iter()
            .map(|text| text.replace("\r\n", "\n").trim_end().to_owned())
            .collect()
    }

    /// Refuse `content` if it holds something unparsed that `allowed` doesn't
    /// account for, each entry of which accounts for one occurrence of the
    /// same text.
    pub(super) fn no_new_unparsed(
        &self,
        tree: &Tree,
        content: &str,
        via: Via<'_>,
        mut allowed: Vec<String>,
    ) -> Result<(), PutError> {
        for found in self.unparsed_in(tree, content, via) {
            match allowed.iter().position(|a| *a == found) {
                Some(i) => {
                    allowed.swap_remove(i);
                }
                None => return Err(PutError::Unparsed(found)),
            }
        }
        Ok(())
    }

    /// How many bullet lists `from` and its ancestors are.
    fn bullet_lists_around(&self, from: Option<NodeId>) -> usize {
        std::iter::successors(from, |&n| self.tree.parent(n))
            .filter(|&n| self.tree.node(n).kind == Kind::BulletList)
            .count()
    }

    /// The spellings of `body` to try, best first, inside `outer` bullet
    /// lists and where `replaced` was: each of [`Session::remarked`], after
    /// what the format says fits better in that place
    /// ([`Project::in_place`]). With each, what to say if it is the one
    /// written.
    fn bodies(
        &self,
        outer: usize,
        body: &str,
        replaced: &str,
        native: &dyn Project,
    ) -> Vec<(String, Option<String>)> {
        self.remarked(outer, body)
            .into_iter()
            .flat_map(|(body, note)| {
                let mut fitted: Vec<String> = native
                    .in_place(&body, replaced)
                    .into_iter()
                    .map(|body| self.in_document_endings(body))
                    .collect();
                fitted.push(body);
                fitted.into_iter().map(move |body| (body, note.clone()))
            })
            .collect()
    }

    /// `body` with its list markers as the chosen style has them, then with
    /// the bullet the document uses (README, "Writes copy the document"),
    /// then as the projector spelled it, then with another bullet, for a
    /// list that would join its neighbour.
    fn remarked(&self, outer: usize, body: &str) -> Vec<(String, Option<String>)> {
        let Some(tree) = lock::strict(&self.among(&self.embedder), body) else {
            return vec![(body.to_owned(), None)];
        };
        let marks = list_marks(&tree, body, outer);
        if marks.is_empty() {
            return vec![(body.to_owned(), None)];
        }
        let spellings = self.embedder.spellings(&self.tree, &self.source);
        let copied = |depth: usize| {
            spellings
                .usual("bullet", Some(("depth", depth)))?
                .chars()
                .next()
                .filter(|c| matches!(c, '-' | '*' | '+'))
        };
        let bullets = self.canon.bullets();
        // A delimiter is replaced where it stands, so only one of one byte.
        let delimiters: Vec<&str> = self
            .canon
            .delimiters()
            .into_iter()
            .filter(|d| d.len() == 1)
            .collect();
        let respelled = |choose: &dyn Fn(&ListMark) -> Option<char>| {
            let mut text = body.to_owned();
            // Last first, so earlier offsets stay good.
            let mut ordered: Vec<&ListMark> = marks.iter().collect();
            ordered.sort_by_key(|m| std::cmp::Reverse(m.at));
            for mark in ordered {
                if let Some(c) = choose(mark) {
                    let old = text[mark.at..].chars().next().map_or(0, char::len_utf8);
                    text.replace_range(mark.at..mark.at + old, &c.to_string());
                }
            }
            text
        };
        let mut out = Vec::new();
        if !bullets.is_empty() || !delimiters.is_empty() {
            // Lists side by side take turns; the second candidate starts the
            // outermost ones on the other marker, for a neighbour in the
            // document.
            for flip in [false, true] {
                out.push(respelled(&|mark| {
                    let turn = usize::from(mark.second ^ (flip && mark.top));
                    if mark.bullet {
                        match bullets.len() {
                            0 => copied(mark.depth),
                            n => Some(bullets[turn % n]),
                        }
                    } else {
                        let n = delimiters.len();
                        (n > 0).then(|| delimiters[turn % n].chars().next())?
                    }
                }));
            }
        }
        // Without a style, only the three bullets Markdown has are changed.
        let plain = |mark: &ListMark| mark.bullet && body[mark.at..].starts_with(['-', '*', '+']);
        out.push(respelled(&|mark| {
            plain(mark).then(|| copied(mark.depth)).flatten()
        }));
        out.push(body.to_owned());
        for other in ['*', '+'] {
            out.push(respelled(&|mark| {
                (plain(mark) && mark.top).then_some(other)
            }));
        }
        let mut seen = Vec::new();
        out.retain(|text| {
            let new = !seen.contains(text);
            seen.push(text.clone());
            new
        });
        out.into_iter()
            .map(|text| {
                let note = self.departing_marks(&text, outer);
                (text, note)
            })
            .collect()
    }

    /// What to say of the list markers of `body` that the chosen style
    /// doesn't give.
    fn departing_marks(&self, body: &str, outer: usize) -> Option<String> {
        let bullets = self.canon.bullets();
        let delimiters = self.canon.delimiters();
        if bullets.is_empty() && delimiters.is_empty() {
            return None;
        }
        let tree = lock::strict(&self.among(&self.embedder), body)?;
        let departing = list_marks(&tree, body, outer)
            .into_iter()
            .find_map(|mark| {
                let c = body[mark.at..].chars().next()?;
                let departs = if mark.bullet {
                    !bullets.is_empty() && !bullets.contains(&c)
                } else {
                    !delimiters.is_empty()
                        && !delimiters.iter().any(|d| {
                            let wanted = if *d == "()" { ")" } else { d };
                            wanted.starts_with(c)
                        })
                };
                departs.then_some(c)
            })?;
        Some(format!(
            "a list was written with `{departing}`, not as the style `{}` says: its own marker \
             doesn't read back there",
            self.canon.name
        ))
    }

    /// Say what a write through a view spelled otherwise than the chosen
    /// style says: in the marker it took (`notes`, one per candidate), and in
    /// the choices such a write doesn't apply to `body` yet.
    fn note_view_write(&mut self, body: &str, notes: Vec<Option<String>>) {
        if let Some(Some(note)) = notes.into_iter().nth(self.accepted) {
            self.style_note(note);
        }
        if self.canon == Canon::default() {
            return;
        }
        let Some(tree) = lock::strict(&self.among(&self.embedder), body) else {
            return;
        };
        let inventory = self.embedder.spellings(&tree, body);
        let mut said = Vec::new();
        for (name, wanted) in &self.canon.unapplied {
            let written = inventory
                .choices()
                .filter(|(choice, _)| choice.name == *name)
                .flat_map(|(_, spellings)| spellings)
                .filter_map(|spelling| spelling.value)
                .find(|value| value != wanted);
            if let Some(written) = written {
                said.push(format!(
                    "wrote {name} `{written}` where the style `{}` says `{wanted}`: writes \
                     through a view don't apply that yet",
                    self.canon.name
                ));
            }
        }
        if self.canon.spaces_after_list_marker.is_some_and(|n| n != 1)
            && !list_marks(&tree, body, 0).is_empty()
        {
            said.push(format!(
                "wrote one space after a list marker: writes through a view don't apply the \
                 spacing of the style `{}` yet",
                self.canon.name
            ));
        }
        for note in said {
            self.style_note(note);
        }
    }

    /// `(range, text)` edits that put the blocks `body` where `target` is,
    /// best first. Only the block's own bytes are replaced: not its last
    /// line ending, the blank lines after it, or the prefix its first line
    /// shares with a container. A blank line may be added on either side.
    pub(super) fn replacements(
        &self,
        target: NodeId,
        body: &str,
    ) -> Vec<(std::ops::Range<usize>, String)> {
        let bytes = self.source.as_bytes();
        let extent = self.tree.node(target).extent();
        let cont = self.continuation(&[target]);
        let mut visible = extent.start;
        while visible < extent.end && matches!(bytes[visible], b' ' | b'\t') {
            visible += 1;
        }
        // A list item's later blocks start their span at the start of the
        // line, the prefix of any quote around the item included.
        let starts_line = line_start(bytes, extent.start) == extent.start;
        if starts_line && !cont.trim().is_empty() && self.source[extent.start..].starts_with(&cont)
        {
            visible = extent.start + cont.len();
        }
        let mut end = extent.end;
        while end > visible && bytes[end - 1] == b'\n' {
            let line = line_start(bytes, end - 1);
            if line > visible && is_blank(&bytes[line..end - 1]) {
                end = line;
            } else {
                break;
            }
        }
        while end > visible && matches!(bytes[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        let body = body.trim_end_matches(['\n', '\r']);
        let at = line_start(bytes, visible);
        let before = &self.source[at..visible];
        // The edits without added blank lines, as (start, text).
        let mut plain = Vec::new();
        if before.bytes().all(|b| matches!(b, b' ' | b'\t')) && before.starts_with(&cont) {
            // The block starts its line, so indentation past the
            // container's is the block's own (an rST quote is nothing else).
            plain.push((at, indent(body, &cont)));
        }
        plain.push((visible, indent_after_first(body, &cont)));

        let gap = cont.trim_end();
        let ending = if bytes.get(end) == Some(&b'\r') {
            "\r\n"
        } else {
            "\n"
        };
        let next = self.source[end..]
            .find('\n')
            .map_or("", |i| &self.source[end + i + 1..]);
        let next = next.split_inclusive('\n').next().unwrap_or("");
        let crowded_after = !next.is_empty() && !is_blank(next.as_bytes());
        let previous = self.source[..at]
            .strip_suffix('\n')
            .map(|s| s.rsplit('\n').next().unwrap_or(""));
        let crowded_before = previous.is_some_and(|line| !is_blank(line.as_bytes()));

        let mut out = Vec::new();
        for (start, text) in &plain {
            out.push((*start..end, text.clone()));
        }
        for (lead, trail) in [(false, true), (true, false), (true, true)] {
            if lead && !crowded_before || trail && !crowded_after {
                continue;
            }
            for (start, text) in &plain {
                let trail = if trail {
                    format!("{ending}{gap}")
                } else {
                    String::new()
                };
                if !lead {
                    out.push((*start..end, format!("{text}{trail}")));
                } else if *start == at {
                    out.push((*start..end, format!("{gap}{ending}{text}{trail}")));
                }
            }
        }
        // What can't stand on the line of an rST admonition's `::` goes below.
        let first_line = self.tree.parent(target).is_some_and(|p| {
            let held = self.tree.node(p);
            held.kind == Kind::Admonition && at <= held.extent().start
        });
        if first_line && self.embedder.format() == "rst" {
            let blanks = before.len() - before.trim_end_matches([' ', '\t']).len();
            let below = format!("{ending}{ending}{}", indent(body, &cont));
            out.push((visible - blanks..end, below));
        }
        out
    }

    /// `text` with each of `declarations` that the document doesn't already
    /// make before byte `before` added at its start, or in the list it belongs
    /// in ([`Project::declarations`]).
    pub(super) fn declared(
        &self,
        mut text: String,
        declarations: &[String],
        before: usize,
    ) -> String {
        let listed = declarations.iter().filter_map(|d| d.split_once("\n\n"));
        let mut lists: Vec<(&str, String)> = Vec::new();
        for (list, entry) in listed {
            match lists.iter_mut().find(|(l, _)| *l == list) {
                Some((_, entries)) => *entries += &format!("{entry}\n"),
                None => lists.push((list, format!("{entry}\n"))),
            }
        }
        for (list, entries) in lists {
            // Only a list of the document's own text, not a line that says so
            // inside a block.
            let mut at = 0;
            let place = text.split_inclusive('\n').find_map(|line| {
                at += line.len();
                let blank = text[at..].split_inclusive('\n').next()?;
                (line.trim_end() == list && blank.trim().is_empty()).then(|| at + blank.len())
            });
            text = match place {
                Some(at) => format!("{}{entries}{}", &text[..at], &text[at..]),
                None => format!("{list}\n\n{entries}\n{text}"),
            };
        }
        let made = &self.source[..line_start(self.source.as_bytes(), before)];
        let missing: String = declarations
            .iter()
            .filter(|d| !d.contains("\n\n"))
            .filter(|d| !made.lines().any(|line| line == d.as_str()))
            .map(|d| format!("{d}\n"))
            .collect();
        if missing.is_empty() {
            text
        } else {
            format!("{missing}\n{text}")
        }
    }
}

/// The view front end's reading of `content`, if it is blocks a write can
/// place.
fn read_content(content: &str, reader: &impl Embed) -> Result<Tree, PutError> {
    let tree = lock::strict(reader, content).ok_or(PutError::Unreadable)?;
    let kids = &tree.node(tree.root()).children;
    if kids.is_empty() {
        return Err(PutError::Empty);
    }
    for node in tree.preorder() {
        match &tree.node(node).kind {
            Kind::Section { .. } => return Err(PutError::Heading),
            Kind::Locked { .. } => return Err(PutError::LockedContent),
            Kind::Opaque { kind, .. } if kind == "LOCKED" => return Err(PutError::LockedContent),
            _ => {}
        }
    }
    Ok(tree)
}

/// What `tree`'s blocks mean: its rows without the document's own.
pub(super) fn meaning_of(tree: &Tree, source: &str) -> Vec<Row> {
    tree.semantic(source).split_off(1)
}

/// A subtree's rows with the depths they would have under a document.
pub(super) fn under_root(mut rows: Vec<Row>) -> Vec<Row> {
    for row in &mut rows {
        row.0 += 1;
    }
    rows
}
