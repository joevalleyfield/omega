//! A checked replacement, in the document's own format (README, "Replacing a
//! block in the file's own format"): the caller spells the new block, or the
//! new text of a heading, in the format of the document itself, and the
//! session keeps the splice only if the re-read document is the intended one.
//!
//! [`Session::replace`] is the same edit unchecked, which the block view's
//! Text pane relies on. This one reuses the splice candidates and the check of
//! [`Session::put`] (through a foreign view), without a view in between.
//! [`Session::replace_typed`] is for a block box someone types into: checked
//! while the block stays the same kind, and otherwise reporting what it became.

use std::fmt;

use super::put::{meaning_of, under_root};
use super::{
    Astray, Embed, Id, Renaming, Row, Session, Write, WriteError, ensure_newline, last_line_ending,
    line_start, row_of, splice, subtree_len, with_line_ending,
};
use crate::lock;
use crate::tree::{Kind, NodeId, Tree, link_key, words};

/// Why a checked replacement in the document's own format was refused. A
/// refused write changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceError {
    /// The ID or the place is not one a write can use: as for the other
    /// writes ([`WriteError::UnknownId`], [`WriteError::NotABlock`],
    /// [`WriteError::NotContiguous`], [`WriteError::Locked`]).
    Write(WriteError),
    /// The node is a section, a list item or a table row (or the document): replace its
    /// title, or a block inside it.
    Container(Id),
    /// The front end can't read the text faithfully on its own.
    Unreadable,
    /// The text holds no block ([`Session::delete`] removes one).
    Empty,
    /// The text holds a heading, which would change the sections around it.
    Heading,
    /// The text restores locked text, which no structured write makes.
    LockedContent,
    /// A heading's text is empty.
    EmptyTitle,
    /// A heading's text is more than one line.
    TitleLines,
    /// A table cell's text is more than one line.
    CellLines,
    /// The text can't stand in the table cell without changing the table.
    Cell(Id),
    /// The text can be written, but no way of putting it in that place reads
    /// back as the intended document.
    Inexpressible(Id),
    /// Links that lead to a heading couldn't lead there any more.
    Links(Astray),
}

impl From<WriteError> for ReplaceError {
    fn from(error: WriteError) -> Self {
        match error {
            WriteError::Inexpressible(id) => Self::Inexpressible(id),
            other => Self::Write(other),
        }
    }
}

impl fmt::Display for ReplaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Links(astray) = self {
            return astray.fmt(f);
        }
        f.write_str(match self {
            Self::Write(WriteError::UnknownId(_)) => "no such node",
            Self::Write(WriteError::NotABlock(_)) => {
                "that row is not a block (the document, inline text and the parts of a heading \
                 are not replaced); replace the block that holds it"
            }
            Self::Write(WriteError::NotContiguous(_)) => "that block is not one run of text",
            Self::Write(WriteError::Locked(_)) => {
                "that block is locked: its text is not read, so a replacement can't be \
                 checked; delete it whole instead"
            }
            Self::Write(_) => "the write can't be expressed",
            Self::Container(_) => {
                "that row is a section, a list item or the document, or a table's row: replace its \
                 Title row to retitle a section, or the paragraph, cell or other block inside it"
            }
            Self::Unreadable => "the text can't be read faithfully in the file's format",
            Self::Empty => "the text holds no block (delete removes one)",
            Self::Heading => {
                "the text holds a heading, which would change the sections around it; \
                 replace a section's Title row to retitle it"
            }
            Self::LockedContent => "the text holds locked text, which a write can't make",
            Self::EmptyTitle => "a heading needs some text",
            Self::CellLines => "a table cell's text is one line",
            Self::Cell(_) => {
                "that text can't stand in the cell: it would change the table around it, or in \
                 rST it is wider than the cell's column; replace the table"
            }
            Self::TitleLines => "a heading's text is one line",
            Self::Inexpressible(_) => {
                "no way of writing that text there reads back as the intended document"
            }
            Self::Links(_) => unreachable!("written above"),
        })
    }
}

/// What [`Session::replace_typed`] made of a block whose kind the edit
/// changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The kind of the block that was edited.
    pub was: Kind,
    /// The kinds of the blocks now in its place, in order. Empty if the block
    /// is gone, or if what stands there can't be told apart.
    pub now: Vec<Kind>,
    /// The edit left more text locked than there was.
    pub locked: bool,
}

impl<E: Embed> Session<E> {
    /// Write `raw` over the block `id` names, as [`Session::replace`] does
    /// (`raw` is what [`Session::text`] gives, container prefixes included),
    /// checked while the block stays the same kind.
    ///
    /// `Ok(None)`: the document reads back as the old one with just that
    /// block changed, and it is the same kind. `Ok(Some(change))`: the new
    /// text is another kind of block (read on its own), so it was written
    /// unchecked and `change` says what it became. A locked block that stops
    /// being one is reported the same way. A node that isn't a block is
    /// written as by [`Session::replace`], with `Ok(None)`.
    ///
    /// # Errors
    ///
    /// [`ReplaceError::Inexpressible`], changing nothing, if the new text is
    /// the same kind of block on its own but in its place would change
    /// something else too; and [`ReplaceError::Write`] for an ID that can't
    /// be written.
    pub fn replace_typed(&mut self, id: Id, raw: &str) -> Result<Option<Change>, ReplaceError> {
        self.past_mark(|s| s.replace_typed_in(id, raw))
    }

    fn replace_typed_in(&mut self, id: Id, raw: &str) -> Result<Option<Change>, ReplaceError> {
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let was = self.tree.node(target).kind.clone();
        let locked_before = locks(&self.tree);
        if matches!(was, Kind::Locked { .. }) {
            self.replace_in(id, raw)?;
            return Ok((locks(&self.tree) < locked_before).then(|| Change {
                was,
                now: self.alone(raw, "").unwrap_or_default(),
                locked: false,
            }));
        }
        if was == Kind::TableCell {
            return self.replace_cell(id, target, raw, false).map(|()| None);
        }
        let equation = was == Kind::Math
            && self
                .tree
                .parent(target)
                .is_some_and(|parent| self.is_container(parent));
        let container = matches!(
            was,
            Kind::Section { .. }
                | Kind::ListItem
                | Kind::DefinitionItem
                | Kind::TableRow
                | Kind::Document
        );
        // A term or classifier is written as the text it is, and checked as a
        // block is.
        let term = matches!(was, Kind::Term | Kind::Classifier | Kind::AdmonitionTitle);
        if container || !(self.is_block(target) || equation || term) {
            self.replace_in(id, raw)?;
            return Ok(None);
        }

        let span = self.single_span(id)?;
        let cont = self.continuation(&[target]);
        let held = self.alone(&self.source[span.clone()], &cont);
        let typed = self.alone(raw, &cont);
        let text = splice(&self.source, &span, raw);
        if text == self.source {
            return Ok(None);
        }

        let rows = self.rows();
        let at = row_of(&rows, target);
        let len = subtree_len(&rows, at);
        let depth = rows[at].0.0;
        let tree = self.embedder.embed(&text);
        let got = tree.semantic(&text);
        let tail = rows.len() - at - len;
        // The rows now standing where the block's were, if every row before
        // and after them is as it was.
        let window = (got.len() >= at + tail
            && got[..at].iter().eq(rows[..at].iter().map(|(row, _)| row))
            && got[got.len() - tail..]
                .iter()
                .eq(rows[at + len..].iter().map(|(row, _)| row)))
        .then(|| &got[at..got.len() - tail]);
        // An edited definition of a substitution changes the images by its name.
        let redefined = if window.is_none() {
            let new: Vec<(Row, NodeId)> = got.iter().cloned().zip(tree.preorder()).collect();
            let old = |rows: &[(Row, NodeId)]| -> Vec<(Row, Option<NodeId>)> {
                let rows = rows.iter();
                rows.map(|(row, node)| (row.clone(), Some(*node))).collect()
            };
            let (before, after) = (old(&rows[..at]), old(&rows[at + len..]));
            self.with_images_defined_anew(&tree, &text, &new, &before)
                .and_then(|(from, before)| {
                    (from..=got.len()).find_map(|to| {
                        let (read, after) =
                            self.with_images_defined_anew(&tree, &text, &new[to..], &after)?;
                        (to + read == got.len()).then_some((from..to, before.clone(), after))
                    })
                })
        } else {
            None
        };
        let locked = locks(&tree) > locked_before;
        if let Some((within, before, after)) = redefined
            && let [first, rest @ ..] = &got[within]
            && !locked
            && first.0 == depth
            && first.1 == was
            && rest.iter().all(|row| row.0 > depth)
        {
            let mut aligned: Vec<Option<NodeId>> = before.iter().map(|(old, _)| *old).collect();
            aligned.push(Some(target));
            aligned.extend(std::iter::repeat_n(None, rest.len()));
            aligned.extend(after.iter().map(|(old, _)| *old));
            self.commit(text, tree, Write::Aligned(aligned));
            return Ok(None);
        }
        if let Some([first, rest @ ..]) = window
            && !locked
            && first.0 == depth
            && first.1 == was
            && rest.iter().all(|row| row.0 > depth)
        {
            let new = got.len() - tail - at;
            let mut aligned: Vec<Option<NodeId>> =
                rows[..at].iter().map(|(_, node)| Some(*node)).collect();
            aligned.push(Some(target));
            aligned.extend(std::iter::repeat_n(None, new - 1));
            aligned.extend(rows[at + len..].iter().map(|(_, node)| Some(*node)));
            self.commit(text, tree, Write::Aligned(aligned));
            return Ok(None);
        }
        if !locked && typed.is_some() && typed == held {
            return Err(ReplaceError::Inexpressible(id));
        }
        let now = match window {
            Some(window) => window
                .iter()
                .filter(|row| row.0 == depth)
                .map(|row| row.1.clone())
                .collect(),
            None => typed.unwrap_or_default(),
        };
        self.replace_in(id, raw)?;
        Ok(Some(Change { was, now, locked }))
    }

    /// The kinds of the blocks `raw` reads as on its own, the container
    /// prefix `cont` taken off its later lines. `None` if it can't be read
    /// faithfully.
    fn alone(&self, raw: &str, cont: &str) -> Option<Vec<Kind>> {
        let mut body = String::new();
        for (i, line) in raw.split_inclusive('\n').enumerate() {
            let line = if i == 0 {
                line
            } else {
                line.strip_prefix(cont)
                    .or_else(|| line.strip_prefix(cont.trim_end()))
                    .unwrap_or(line)
            };
            body.push_str(line);
        }
        let body = ensure_newline(&body);
        let tree = lock::strict(&self.among(&self.embedder), &body)?;
        Some(
            tree.node(tree.root())
                .children
                .iter()
                .map(|&child| tree.node(child).kind.clone())
                .collect(),
        )
    }

    /// Replace the block `id` names with `source`, spelled in the document's
    /// own format, and return the IDs of the blocks now in that place (a write
    /// that changes nothing returns `id` alone). Given a section's title,
    /// `source` is the heading's new inline text, on one line, and the
    /// heading's markers stay.
    ///
    /// The result is checked: the re-read document must equal the old tree
    /// with that block's subtree replaced by what `source` reads as on its
    /// own, and no byte outside the block changes (a blank line may be added
    /// beside it). Else a [`ReplaceError`] and nothing changes.
    ///
    /// `source` is one or more blocks, none a heading or locked text; it is
    /// written as given, prefixed for the container, with the line endings of
    /// the block it replaces (a CR of its own is kept). The block keeps its ID
    /// if `source` is one block of the same kind; every node outside it keeps
    /// its own. Unlike [`Session::replace`], this refuses a locked block
    /// rather than unlocking it.
    pub fn replace_block(&mut self, id: Id, source: &str) -> Result<Vec<Id>, ReplaceError> {
        self.past_mark(|s| s.keeping_links(|s| s.replace_block_in(id, source), ReplaceError::Links))
    }

    fn replace_block_in(&mut self, id: Id, source: &str) -> Result<Vec<Id>, ReplaceError> {
        self.unlocked(id)?;
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let kind = self.tree.node(target).kind.clone();
        if kind == Kind::Title {
            return self.retitle(id, target, source);
        }
        if kind == Kind::TableCell {
            return self
                .replace_cell(id, target, source, true)
                .map(|()| vec![id]);
        }
        // A displayed equation may stand as a block of its own.
        let equation = kind == Kind::Math
            && self
                .tree
                .parent(target)
                .is_some_and(|parent| self.is_container(parent));
        if matches!(
            kind,
            Kind::Section { .. }
                | Kind::ListItem
                | Kind::DefinitionItem
                | Kind::TableRow
                | Kind::Document
        ) {
            return Err(ReplaceError::Container(id));
        }
        if !self.is_block(target) && !equation {
            return Err(WriteError::NotABlock(id).into());
        }
        self.single_span(id)?;
        let extent = self.tree.node(target).extent();
        let ending = last_line_ending(&self.source, extent.end);
        let body = with_line_ending(&ensure_newline(source), ending);
        let alone =
            lock::strict(&self.among(&self.embedder), &body).ok_or(ReplaceError::Unreadable)?;
        if alone.node(alone.root()).children.is_empty() {
            return Err(ReplaceError::Empty);
        }
        for node in alone.preorder() {
            match &alone.node(node).kind {
                Kind::Section { .. } => return Err(ReplaceError::Heading),
                Kind::Locked { .. } => return Err(ReplaceError::LockedContent),
                Kind::Opaque { kind, .. } if kind == "LOCKED" => {
                    return Err(ReplaceError::LockedContent);
                }
                _ => {}
            }
        }
        let meaning = meaning_of(&alone, &body);
        let held = under_root(self.tree.semantic_subtree(&self.source, target));
        if meaning == held {
            return Ok(vec![id]);
        }

        let rows = self.rows();
        let at = row_of(&rows, target);
        let len = subtree_len(&rows, at);
        let depth = rows[at].0.0;
        let tops = meaning.iter().filter(|row| row.0 == 1).count();
        let keeps = tops == 1 && meaning[0].1 == rows[at].0.1;
        let mut expected: Vec<(Row, Option<NodeId>)> = rows[..at]
            .iter()
            .map(|(row, node)| (row.clone(), Some(*node)))
            .collect();
        expected.extend(meaning.iter().enumerate().map(|(i, (d, kind, attrs))| {
            let old = (i == 0 && keeps).then_some(target);
            ((d + depth - 1, kind.clone(), attrs.clone()), old)
        }));
        expected.extend(
            rows[at + len..]
                .iter()
                .map(|(row, node)| (row.clone(), Some(*node))),
        );
        let texts = self
            .replacements(target, &body)
            .into_iter()
            .map(|(edit, text)| splice(&self.source, &edit, &text))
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

    /// Write `text` in the table cell `target`, on one line (README, "Tables").
    /// The rest of the table keeps its bytes, apart from the blanks after the
    /// cell's text: they give way or grow so that what follows on the line
    /// stays in its column, unless the table's columns don't line up anyway.
    /// `by_meaning`: text that says what the cell says already changes nothing.
    fn replace_cell(
        &mut self,
        id: Id,
        target: NodeId,
        text: &str,
        by_meaning: bool,
    ) -> Result<(), ReplaceError> {
        let text = text.trim();
        if text.contains(['\n', '\r']) {
            return Err(ReplaceError::CellLines);
        }
        if by_meaning && self.own_text(id).is_ok_and(|held| held.trim() == text) {
            return Ok(());
        }
        let spans = self.tree.node(target).spans.clone();
        // An empty cell of a line that ends before its column stands at the
        // line's end; the header says how far away the column is.
        let short = if spans.iter().all(std::ops::Range::is_empty)
            && self.source[spans[0].end..].starts_with(['\n', '\r'])
        {
            self.columns_short(target, spans[0].start)
        } else {
            0
        };
        let padded_text = format!("{}{text}", " ".repeat(short));
        let text = if text.is_empty() {
            text
        } else {
            padded_text.as_str()
        };
        let (first, others) = spans.split_first().ok_or(WriteError::NotContiguous(id))?;
        let place = |span: &std::ops::Range<usize>, new: &str| splice(&self.source, span, new);
        let mut texts = Vec::new();
        // In its place, with what follows moved over.
        if others.is_empty() {
            let before = self.source[..first.start].ends_with(['|']);
            let after = self.source[first.end..].starts_with('|');
            let pad = |needed: bool| if needed && !text.is_empty() { " " } else { "" };
            texts.push(place(
                first,
                &format!("{}{text}{}", pad(before), pad(after)),
            ));
        }
        // In its column. The cell's later lines are left blank.
        let line = &self.source[first.end..];
        let line = &line[..line.find(['\n', '\r']).unwrap_or(line.len())];
        let blanks = line.len() - line.trim_start_matches(' ').len();
        let (old, new) = (
            self.source[first.clone()].chars().count(),
            text.chars().count(),
        );
        let room = if blanks == line.len() {
            usize::MAX
        } else {
            old + blanks.saturating_sub(1)
        };
        if new <= room {
            let taken = new.saturating_sub(old).min(blanks);
            let padded = if blanks == line.len() {
                text.to_owned()
            } else {
                format!("{text}{}", " ".repeat(old.saturating_sub(new)))
            };
            let mut whole = self.source.clone();
            for span in others.iter().rev() {
                let blank = " ".repeat(self.source[span.clone()].chars().count());
                whole.replace_range(span.clone(), &blank);
            }
            whole.replace_range(first.start..first.end + taken, &padded);
            let at = if self.columns_matter(target) {
                0
            } else {
                texts.len()
            };
            texts.insert(at, whole);
        }

        let rows = self.rows();
        let at = row_of(&rows, target);
        let len = subtree_len(&rows, at);
        let depth = rows[at].0.0;
        let tail = rows.len() - at - len;
        let locked = locks(&self.tree);
        for whole in texts {
            if whole == self.source {
                return Ok(());
            }
            let tree = self.embedder.embed(&whole);
            let got = tree.semantic(&whole);
            let same = |a: &[Row], b: &[(Row, NodeId)]| a.iter().eq(b.iter().map(|(row, _)| row));
            let fits = got.len() > at + tail
                && same(&got[..at], &rows[..at])
                && same(&got[got.len() - tail..], &rows[at + len..])
                && got[at].0 == depth
                && got[at].1 == Kind::TableCell
                && got[at + 1..got.len() - tail]
                    .iter()
                    .all(|row| row.0 > depth)
                && locks(&tree) <= locked;
            if !fits {
                continue;
            }
            if by_meaning && same(&got, &rows) {
                return Ok(());
            }
            let mut aligned: Vec<Option<NodeId>> =
                rows[..=at].iter().map(|(_, node)| Some(*node)).collect();
            aligned.extend(std::iter::repeat_n(None, got.len() - tail - at - 1));
            aligned.extend(rows[at + len..].iter().map(|(_, node)| Some(*node)));
            self.commit(whole, tree, Write::Aligned(aligned));
            return Ok(());
        }
        Err(ReplaceError::Cell(id))
    }

    /// How many columns after `at`, where the text of a line ends, the column of
    /// the cell `target` begins in the table's header, in rST.
    fn columns_short(&self, target: NodeId, at: usize) -> usize {
        let column = |at: usize| {
            let line = line_start(self.source.as_bytes(), at);
            self.source[line..at].chars().count()
        };
        let place = self.tree.parent(target).and_then(|row| {
            let nth = self
                .tree
                .node(row)
                .children
                .iter()
                .position(|&c| c == target)?;
            let header = *self.tree.node(self.tree.parent(row)?).children.first()?;
            let cell = *self.tree.node(header).children.get(nth)?;
            Some(self.tree.node(cell).extent().start)
        });
        match place {
            Some(place) if self.embedder.format() == "rst" => {
                column(place).saturating_sub(column(at))
            }
            _ => 0,
        }
    }

    /// Whether what follows the cell `target` on its line should stay in its
    /// column: always in rST, where a column is a place on the line, and in
    /// Markdown where the rows of the table are all as long.
    fn columns_matter(&self, target: NodeId) -> bool {
        if self.embedder.format() == "rst" {
            return true;
        }
        let table = self
            .tree
            .parent(target)
            .and_then(|row| self.tree.parent(row));
        let mut widths = table.into_iter().flat_map(|table| {
            self.tree.node(table).children.iter().map(|&row| {
                self.source[self.tree.node(row).extent()]
                    .trim()
                    .chars()
                    .count()
            })
        });
        let first = widths.next();
        widths.all(|width| Some(width) == first)
    }

    /// Rewrite the title `target` of a section to say `source`: the heading's
    /// own markers stay, and an underline or overline shorter than the new
    /// text is made as long as it.
    fn retitle(&mut self, id: Id, target: NodeId, source: &str) -> Result<Vec<Id>, ReplaceError> {
        let in_section = self
            .tree
            .parent(target)
            .is_some_and(|p| matches!(self.tree.node(p).kind, Kind::Section { .. }));
        if !in_section {
            return Err(WriteError::NotABlock(id).into());
        }
        self.single_span(id)?;
        let text = source.trim();
        if text.is_empty() {
            return Err(ReplaceError::EmptyTitle);
        }
        if text.contains(['\n', '\r']) {
            return Err(ReplaceError::TitleLines);
        }
        let runs = self.tree.node(target).children.clone();
        let (Some(&first), Some(&last)) = (runs.first(), runs.last()) else {
            return Err(ReplaceError::Inexpressible(id));
        };
        let whole = self.tree.node(target).extent();
        let inline = self.tree.node(first).extent().start..self.tree.node(last).extent().end;
        let heading = retitled(&self.source, &whole, &inline, text);

        // What the new heading means, read on its own: the section holds
        // nothing but that title.
        let alone =
            lock::strict(&self.among(&self.embedder), &heading).ok_or(ReplaceError::Unreadable)?;
        let top = alone.node(alone.root()).children.clone();
        let [section] = top.as_slice() else {
            return Err(ReplaceError::Heading);
        };
        let [title] = alone.node(*section).children.as_slice() else {
            return Err(ReplaceError::Heading);
        };
        if !matches!(alone.node(*section).kind, Kind::Section { .. })
            || alone.node(*title).kind != Kind::Title
        {
            return Err(ReplaceError::Heading);
        }
        let new = alone.semantic_subtree(&heading, *title);
        let held = self.tree.semantic_subtree(&self.source, target);
        if new == held {
            return Ok(vec![id]);
        }

        let rows = self.rows();
        let at = row_of(&rows, target);
        let len = subtree_len(&rows, at);
        let depth = rows[at].0.0;
        let mut expected: Vec<(Row, Option<NodeId>)> = rows[..at]
            .iter()
            .map(|(row, node)| (row.clone(), Some(*node)))
            .collect();
        expected.extend(
            new.into_iter().enumerate().map(|(i, (d, kind, attrs))| {
                ((d + depth, kind, attrs), (i == 0).then_some(target))
            }),
        );
        expected.extend(
            rows[at + len..]
                .iter()
                .map(|(row, node)| (row.clone(), Some(*node))),
        );
        let mut edits = vec![(whole, heading)];
        let mut renamed = None;
        if let Some(renaming) = self.renaming(target, &expected[at..]) {
            renaming.apply(&mut expected, &self.tree, &self.source);
            edits.extend(renaming.edits);
            renamed = Some(renaming.old);
        }
        edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        let mut written = self.source.clone();
        for (range, text) in edits {
            written.replace_range(range, &text);
        }
        self.realize(id, vec![written], expected)?;
        if let Some(old) = renamed {
            self.note_unread_links(&old);
        }
        Ok(vec![id])
    }

    /// What it does to the links in the document that the title `title`
    /// becomes the one `rows` begin with, if there are links by its words
    /// (README, "Links to a heading").
    pub(super) fn renaming(
        &self,
        title: NodeId,
        rows: &[(Row, Option<NodeId>)],
    ) -> Option<Renaming> {
        let old = self.tree.title_words(title)?;
        let depth = rows.first()?.0.0;
        let inline = rows[1..].iter().take_while(|(row, _)| row.0 > depth);
        let new = words(inline.map(|(row, _)| (&row.1, &row.2)))?;
        let key = link_key(&old);
        let named = self.tree.heading_names();
        if key == link_key(&new) || !named.iter().any(|name| link_key(name) == key) {
            return None;
        }
        // A name that leads to an address keeps leading there. The links are
        // left as they are then, and the write is refused.
        let mut defined = self.tree.defined_names();
        if defined.any(|name| link_key(&name) == link_key(&new)) {
            return None;
        }
        let edits = self
            .embedder
            .rename_links(&self.tree, &self.source, &old, &new);
        Some(Renaming { old, new, edits })
    }
}

/// The heading that was at `whole` of `src`, saying `text` where its inline
/// content (`inline`) was. A line of one repeated punctuation character
/// before or after is an over- or underline, made as long as the title when
/// it was shorter.
fn retitled(
    src: &str,
    whole: &std::ops::Range<usize>,
    inline: &std::ops::Range<usize>,
    text: &str,
) -> String {
    let width = text.chars().count();
    let ruled = |line: &str| {
        let mut chars = line.chars();
        match chars.next() {
            Some(c) if !c.is_alphanumeric() && !c.is_whitespace() => {
                chars.all(|d| d == c).then_some((c, line.chars().count()))
            }
            _ => None,
        }
    };
    // A CRLF line, split at its `\n`, keeps its `\r`.
    let fix = |lines: Vec<&str>| -> String {
        lines
            .iter()
            .map(|l| {
                let bare = l.strip_suffix('\r').unwrap_or(l);
                match ruled(bare) {
                    Some((c, n)) if n < width => c.to_string().repeat(width) + &l[bare.len()..],
                    _ => (*l).to_owned(),
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    // Whole lines before the title's line (an overline), and after it.
    let head = &src[whole.start..inline.start];
    let (over, lead) = head.rsplit_once('\n').map_or(("", head), |(o, l)| (o, l));
    let over = if head.contains('\n') {
        format!("{}\n", fix(over.split('\n').collect()))
    } else {
        String::new()
    };
    let after = &src[inline.end..whole.end];
    let (rest, below) = after.split_once('\n').map_or((after, ""), |(r, b)| (r, b));
    let below = if after.contains('\n') {
        format!("\n{}", fix(below.split('\n').collect()))
    } else {
        String::new()
    };
    format!("{over}{lead}{text}{rest}{below}")
}

/// How many locked blocks `tree` holds.
fn locks(tree: &Tree) -> usize {
    tree.preorder()
        .into_iter()
        .filter(|&n| matches!(tree.node(n).kind, Kind::Locked { .. }))
        .count()
}
