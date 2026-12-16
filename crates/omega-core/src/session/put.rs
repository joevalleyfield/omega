//! Writes through a foreign-format view (README, "Writes through a foreign
//! view"): the caller spells new blocks in a view's format `G`, and the
//! session writes what they mean in the document's own format `F`.
//!
//! Nothing here reads either format's syntax. `G`'s front end says what the
//! content means, `F`'s projector spells it, and a candidate splice is kept
//! only if the checked re-read means exactly the intended document.

use std::fmt;

use super::{
    Embed, Id, Project, Row, Session, WriteError, ensure_newline, indent, indent_after_first,
    is_blank, line_start, row_of, splice, subtree_len,
};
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

/// Content read through a view and spelled in the document's format.
struct Translated {
    /// The view front end's reading of the content, without the document row.
    meaning: Vec<Row>,
    /// Blocks in the document's format, ending in a newline, without
    /// declarations.
    body: String,
    /// Declaration lines `body` relies on, which belong at the document's
    /// start.
    declarations: Vec<String>,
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
        self.past_mark(|s| s.put_in(id, content, via, native))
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
        let alone = read_content(content, via)?;
        let meaning = meaning_of(&alone, content);
        let held = under_root(self.tree.semantic_subtree(&self.source, target));
        if meaning == held {
            return Ok(vec![id]);
        }
        // What the view says the block is. If that isn't what the block is,
        // the content was written without sight of the difference.
        let Some(seen) =
            lock::strict(via.reader, &shown).filter(|tree| meaning_of(tree, &shown) == held)
        else {
            return Err(PutError::Hidden(id));
        };
        // The block may go on holding what couldn't be parsed in it before,
        // as its view shows it; nothing more of it may arrive.
        self.no_new_unparsed(&alone, content, via, self.unparsed_in(&seen, &shown, via))?;
        let new = self.translate(&alone, content, meaning, native)?;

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
        let replaced = &self.source[self.tree.node(target).extent()];
        let texts = self
            .bodies(outer, &new.body, replaced, native)
            .iter()
            .flat_map(|body| self.replacements(target, body))
            .map(|(edit, text)| {
                let written = splice(&self.source, &edit, &text);
                self.declared(written, &new.declarations, edit.start)
            })
            .collect();
        let fresh = self.realize(id, texts, expected)?;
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
        self.past_mark(|s| s.put_insert_in(parent, index, content, via, native))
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
        let alone = read_content(content, via)?;
        self.no_new_unparsed(&alone, content, via, Vec::new())?;
        let meaning = meaning_of(&alone, content);
        let new = self.translate(&alone, content, meaning, native)?;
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
        let texts = self
            .bodies(outer, &new.body, "", native)
            .iter()
            .flat_map(|body| {
                self.added_insertions(&kids, index, &ensure_newline(body), &cont, false)
            })
            .map(|(pos, text)| {
                let written = splice(&self.source, &(pos..pos), &text);
                self.declared(written, &new.declarations, pos)
            })
            .collect();
        let fresh = self.realize(parent, texts, expected)?;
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
            Kind::Section { .. } | Kind::ListItem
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
    fn translate(
        &self,
        alone: &Tree,
        content: &str,
        meaning: Vec<Row>,
        native: &dyn Project,
    ) -> Result<Translated, PutError> {
        let text = ensure_newline(&native.project(alone, content));
        let again = lock::strict(&self.embedder, &text).ok_or(PutError::Untranslatable)?;
        if meaning_of(&again, &text) != meaning {
            return Err(PutError::Untranslatable);
        }
        let (declarations, body) = native.declarations(&text);
        Ok(Translated {
            meaning,
            declarations: declarations.into_iter().map(str::to_owned).collect(),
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
    fn no_new_unparsed(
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
    /// lists and where `replaced` was: each of [`Session::rebulleted`], after
    /// what the format says fits better in that place
    /// ([`Project::in_place`]).
    fn bodies(
        &self,
        outer: usize,
        body: &str,
        replaced: &str,
        native: &dyn Project,
    ) -> Vec<String> {
        self.rebulleted(outer, body)
            .into_iter()
            .flat_map(|body| {
                let mut fitted: Vec<String> = native
                    .in_place(&body, replaced)
                    .into_iter()
                    .map(|body| self.in_document_endings(body))
                    .collect();
                fitted.push(body);
                fitted
            })
            .collect()
    }

    /// `body` with the bullet the document uses (README, "Writes copy the
    /// document"), then as the projector spelled it, then with another
    /// bullet, for a list that would join its neighbour.
    fn rebulleted(&self, outer: usize, body: &str) -> Vec<String> {
        let Some(tree) = lock::strict(&self.embedder, body) else {
            return vec![body.to_owned()];
        };
        // Each bullet marker in `body`: where it is, and its list's depth.
        let mut marks: Vec<(usize, usize, bool)> = Vec::new();
        let mut stack = vec![(tree.root(), outer)];
        while let Some((node, depth)) = stack.pop() {
            let kind = &tree.node(node).kind;
            let depth = depth + usize::from(*kind == Kind::BulletList);
            for &child in &tree.node(node).children {
                if *kind == Kind::BulletList {
                    let from = tree.node(child).extent().start;
                    let at = from
                        + (body[from..].len() - body[from..].trim_start_matches([' ', '\t']).len());
                    if matches!(body.as_bytes().get(at), Some(b'-' | b'*' | b'+')) {
                        marks.push((at, depth, depth == outer + 1));
                    }
                }
                stack.push((child, depth));
            }
        }
        if marks.is_empty() {
            return vec![body.to_owned()];
        }
        let spellings = self.embedder.spellings(&self.tree, &self.source);
        let respelled = |choose: &dyn Fn(usize, bool) -> Option<char>| {
            let mut bytes = body.as_bytes().to_vec();
            for &(at, depth, top) in &marks {
                if let Some(c) = choose(depth, top) {
                    bytes[at] = c as u8;
                }
            }
            String::from_utf8(bytes).expect("an ASCII byte for an ASCII byte")
        };
        let mut out = vec![respelled(&|depth, _| {
            let usual = spellings.usual("bullet", Some(("depth", depth)))?;
            usual
                .chars()
                .next()
                .filter(|c| matches!(c, '-' | '*' | '+'))
        })];
        out.push(body.to_owned());
        for other in ['*', '+'] {
            out.push(respelled(&|_, top| top.then_some(other)));
        }
        let mut seen = Vec::new();
        out.retain(|text| {
            let new = !seen.contains(text);
            seen.push(text.clone());
            new
        });
        out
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
        out
    }

    /// `text` with each of `declarations` that the document doesn't already
    /// make before byte `before` added at its start.
    fn declared(&self, text: String, declarations: &[String], before: usize) -> String {
        let made = &self.source[..line_start(self.source.as_bytes(), before)];
        let missing: String = declarations
            .iter()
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
fn read_content(content: &str, via: Via<'_>) -> Result<Tree, PutError> {
    let tree = lock::strict(via.reader, content).ok_or(PutError::Unreadable)?;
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
