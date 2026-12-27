//! Adding to a document: an item to a list, a list under an item, and a
//! section with its first text (README, "Adding items and sections").

use std::fmt;
use std::ops::Range;

use super::{
    Embed, Id, Row, Session, WriteError, ensure_newline, insertion_row, is_blank, line_start,
    row_of, wrap_item,
};
use crate::lock;
use crate::tree::{Kind, NodeId};

/// Why an addition was refused. A refused write changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddError {
    /// [`Session::insert_item`] was given a node that is not a list.
    NotAList(Id),
    /// [`Session::insert_sub_item`] was given a node that is not a list item.
    NotAnItem(Id),
    /// The front end can't read the text faithfully on its own.
    Unreadable,
    /// The text holds no block.
    Empty,
    /// The text holds a heading, which would change the sections around it.
    Heading,
    /// The text of an item is itself a list and nothing else.
    ListText,
    /// A section was to go before blocks, which would become its content.
    BlocksAfter(Id),
    /// A heading needs one line of text.
    Title,
    /// As for the other writes.
    Write(WriteError),
}

impl From<WriteError> for AddError {
    fn from(error: WriteError) -> Self {
        Self::Write(error)
    }
}

impl fmt::Display for AddError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAList(_) => "that row is not a list",
            Self::NotAnItem(_) => "`sub` goes on the row of a list item",
            Self::Unreadable => "the text can't be read faithfully in the file's format",
            Self::Empty => "the text holds no block",
            Self::Heading => {
                "the text holds a heading, which would change the sections around it \
                 (insert-section adds a section)"
            }
            Self::ListText => {
                "the text is a list; give what the item says without a marker (`[ ] ship it`, \
                 not `- [ ] ship it`)"
            }
            Self::BlocksAfter(_) => {
                "a section there would take the blocks after it as its content; add it at a \
                 position followed only by sections"
            }
            Self::Title => "a heading's text is one line, and not empty",
            Self::Write(WriteError::UnknownId(_)) => "no such node",
            Self::Write(WriteError::BadIndex(_)) => "there is no such position there",
            Self::Write(WriteError::NotAContainer(_)) => "that row can't hold what is being added",
            Self::Write(WriteError::Locked(_)) => {
                "that is locked text, which Ω doesn't read and so doesn't write into"
            }
            Self::Write(_) => "no way of writing that there reads back as the intended document",
        })
    }
}

/// Whether `text` begins with a task item's box.
fn starts_with_box(text: &str) -> bool {
    ["[ ]", "[x]", "[X]"].iter().any(|b| text.starts_with(b))
}

/// The comment that makes a list's boxes checkboxes in rST.
const RST_TASKS: &str = ".. omega:tasks";

impl<E: Embed> Session<E> {
    fn is_list(&self, node: NodeId) -> bool {
        matches!(
            self.tree.node(node).kind,
            Kind::BulletList | Kind::OrderedList
        )
    }

    /// Whether the boxes of the list `id` names are checkboxes: always in
    /// Markdown; in rST only under the `.. omega:tasks` comment.
    pub fn list_reads_boxes(&self, id: Id) -> bool {
        self.embedder.format() != "rst"
            || self.node(id).is_some_and(|list| {
                self.source[self.tree.node(list).extent()]
                    .trim_start()
                    .starts_with(RST_TASKS)
            })
    }

    /// Add one item that says `source` (the file's format, no marker) to the
    /// list `list`, as its item number `index`, spelled as the list is. Returns
    /// the new item's ID. Every other node keeps its own.
    ///
    /// # Errors
    ///
    /// [`AddError`], changing nothing.
    pub fn insert_item(&mut self, list: Id, index: usize, source: &str) -> Result<Id, AddError> {
        self.checked(list, |s| s.insert_item_in(list, index, source))
    }

    /// Add one item that says `source` under the list item `item`: at the end
    /// of the list that ends the item, or in a new list at its end.
    ///
    /// # Errors
    ///
    /// [`AddError`], changing nothing.
    pub fn insert_sub_item(&mut self, item: Id, source: &str) -> Result<Id, AddError> {
        self.checked(item, |s| s.insert_sub_item_in(item, source))
    }

    /// [`Session::insert_section`], with a title that may hold inline markup,
    /// and `body` (if any) as the section's first blocks, as one write.
    ///
    /// # Errors
    ///
    /// [`AddError`], changing nothing.
    pub fn add_section(
        &mut self,
        parent: Id,
        index: usize,
        title: &str,
        body: Option<&str>,
    ) -> Result<Id, AddError> {
        let title = title.trim();
        if title.is_empty() || title.contains(['\n', '\r']) {
            return Err(AddError::Title);
        }
        if let Some(body) = body {
            self.item_content(body)?;
        }
        let p = self.node(parent).ok_or(WriteError::UnknownId(parent))?;
        if !matches!(
            self.tree.node(p).kind,
            Kind::Document | Kind::Section { .. }
        ) {
            return Err(WriteError::NotAContainer(parent).into());
        }
        let after = self.tree.node(p).children.get(index..).unwrap_or(&[]);
        if index >= self.first_block(p)
            && after
                .iter()
                .any(|&k| !matches!(self.tree.node(k).kind, Kind::Section { .. }))
        {
            return Err(AddError::BlocksAfter(parent));
        }
        let add = |session: &mut Self| {
            let section = session.titled_section(parent, index, title)?;
            if let Some(body) = body {
                let at = session
                    .node(section)
                    .map_or(1, |n| session.tree.node(n).children.len());
                session.insert_source(section, at, body)?;
            }
            Ok(section)
        };
        self.checked(parent, |session| session.atomically(add))
    }

    /// A new section titled `title` as the file's format reads it. The plain
    /// spelling is tried first; a title with markup is written over a
    /// placeholder, as retitling does.
    fn titled_section(&mut self, parent: Id, index: usize, title: &str) -> Result<Id, AddError> {
        let plain = match self.insert_section(parent, index, title) {
            Ok(id) => return Ok(id),
            Err(error @ WriteError::Inexpressible(_)) => error,
            Err(error) => return Err(error.into()),
        };
        let id = self.insert_section(parent, index, "x")?;
        let heading = self
            .node(id)
            .and_then(|n| self.tree.node(n).children.first().copied())
            .map(|n| self.id(n))
            .ok_or(plain.clone())?;
        self.replace_block(heading, title).map_err(|_| plain)?;
        Ok(id)
    }

    /// Check that `source` can stand as blocks of its own: read faithfully,
    /// not empty, and with no heading. Returns whether it is only a list.
    fn item_content(&self, source: &str) -> Result<bool, AddError> {
        let src = self.in_document_endings(ensure_newline(source));
        let alone = lock::strict(&self.among(&self.embedder), &src).ok_or(AddError::Unreadable)?;
        let kids = &alone.node(alone.root()).children;
        if kids.is_empty() {
            return Err(AddError::Empty);
        }
        if alone
            .preorder()
            .into_iter()
            .any(|n| matches!(alone.node(n).kind, Kind::Section { .. }))
        {
            return Err(AddError::Heading);
        }
        Ok(kids.len() == 1
            && matches!(
                alone.node(kids[0]).kind,
                Kind::BulletList | Kind::OrderedList
            ))
    }

    /// The rows of the one-item list `text` reads as on its own, the list's
    /// row first, placed at `depth`.
    fn list_alone(&self, text: &str, depth: usize) -> Result<Vec<Row>, AddError> {
        let text = self.in_document_endings(text.to_owned());
        let alone = lock::strict(&self.among(&self.embedder), &text).ok_or(AddError::Unreadable)?;
        let kids = &alone.node(alone.root()).children;
        let [list] = kids.as_slice() else {
            return Err(AddError::Unreadable);
        };
        if alone.node(*list).children.len() != 1 {
            return Err(AddError::Unreadable);
        }
        Ok(alone
            .semantic(&text)
            .into_iter()
            .skip(1)
            .map(|(d, kind, attrs)| (d + depth - 1, kind, attrs))
            .collect())
    }

    /// Whether a blank line stands between the two items nearest the place
    /// `index` among `items`. In rST the blank line after a nested list is
    /// required, so it says nothing about how the items are set apart, and
    /// such a pair is passed over.
    fn set_apart(&self, items: &[NodeId], index: usize) -> bool {
        let rst = self.embedder.format() == "rst";
        let mut seconds: Vec<usize> = (1..items.len())
            .filter(|&i| {
                let first = self.tree.node(items[i - 1]).children.last();
                !(rst && first.is_some_and(|&c| self.is_list(c)))
            })
            .collect();
        seconds.sort_by_key(|&i| i.abs_diff(index));
        let Some(&second) = seconds.first() else {
            return false;
        };
        let start = self.tree.node(items[second]).extent().start;
        let before = &self.source[..line_start(self.source.as_bytes(), start)];
        before
            .lines()
            .next_back()
            .is_some_and(|line| line.chars().all(|c| c == '>' || c.is_whitespace()))
    }

    fn insert_item_in(&mut self, id: Id, index: usize, source: &str) -> Result<Id, AddError> {
        self.unlocked(id)?;
        let list = self.node(id).ok_or(WriteError::UnknownId(id))?;
        if !self.is_list(list) {
            return Err(AddError::NotAList(id));
        }
        let items = self.tree.node(list).children.clone();
        if index > items.len() {
            return Err(WriteError::BadIndex(id).into());
        }
        if self.item_content(source)? {
            return Err(AddError::ListText);
        }
        let src = self.in_document_endings(ensure_newline(source));
        let rows = self.rows();
        let at_list = row_of(&rows, list);
        let comment = if self.embedder.format() == "rst" && self.list_reads_boxes(id) {
            format!("{RST_TASKS}\n\n")
        } else {
            String::new()
        };
        let probe = format!("{comment}{}", wrap_item(&src, "- "));
        let added: Vec<Row> = self.list_alone(&probe, rows[at_list].0.0)?.split_off(1);

        let (marker, marks) = self.item_marker_at(list, &items, index)?;
        let block = wrap_item(&src, &marker);
        let cont = self.continuation(&items);
        let tight = !self.set_apart(&items, index);
        let puts = self.added_insertions(&items, index, &block, &cont, tight);

        let into = insertion_row(&rows, at_list, index);
        let mut expected: Vec<(Row, Option<NodeId>)> =
            rows.into_iter().map(|(r, n)| (r, Some(n))).collect();
        expected.splice(into..into, added.into_iter().map(|r| (r, None)));

        // An item whose marker grew has its later lines moved over to stay
        // under its text; where that doesn't read back they are left alone.
        let nowhere: [Range<usize>; 1] = [0..0];
        let moved = self.moved_over(&items, &marks);
        let mut texts = Vec::new();
        if !moved.is_empty() {
            let all: Vec<_> = marks.iter().chain(&moved).cloned().collect();
            texts.extend(self.relocated(&nowhere, &puts, &all));
        }
        texts.extend(self.relocated(&nowhere, &puts, &marks));
        let fresh = self.realize(id, texts, expected)?;
        fresh
            .first()
            .map(|&(_, id)| id)
            .ok_or_else(|| WriteError::Inexpressible(id).into())
    }

    /// The new item's marker, and the other items' markers that change with
    /// it. A list that counts up from its first number is renumbered; one
    /// written with a single number repeats it; any other is left alone.
    #[allow(clippy::type_complexity)]
    fn item_marker_at(
        &self,
        list: NodeId,
        items: &[NodeId],
        index: usize,
    ) -> Result<(String, Vec<(Range<usize>, String)>), AddError> {
        let refuse = || AddError::Write(WriteError::Inexpressible(self.id(list)));
        let plain = |number| {
            self.list_marker(list, items, index, number)
                .ok_or_else(refuse)
        };
        if self.tree.node(list).kind != Kind::OrderedList {
            return Ok((plain(None)?, Vec::new()));
        }
        let words: Vec<&str> = items
            .iter()
            .filter_map(|&k| self.marker_word(k).map(|r| &self.source[r]))
            .collect();
        let start: u64 = self
            .tree
            .node(list)
            .attrs
            .get("start")
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        let existing: Vec<Option<NodeId>> = items.iter().map(|&k| Some(k)).collect();
        let counts_up = self
            .renumbering(list, &existing)
            .is_some_and(|(edits, _)| edits.is_empty());
        if counts_up {
            let mut order = existing;
            order.insert(index, None);
            let (edits, number) = self.renumbering(list, &order).ok_or_else(refuse)?;
            return Ok((plain(number)?, edits));
        }
        if words.len() == items.len() && words.windows(2).all(|w| w[0] == w[1]) {
            let span = self.marker_span(items[0]).ok_or_else(refuse)?;
            return Ok((self.source[span].trim_start().to_owned(), Vec::new()));
        }
        let number = index
            .checked_sub(1)
            .and_then(|i| words.get(i))
            .and_then(|w| w.parse::<u64>().ok())
            .map_or(start + index as u64, |n| n + 1);
        Ok((plain(Some(number))?, Vec::new()))
    }

    /// Spaces to put in front of the later lines of each item whose marker
    /// `marks` makes wider.
    fn moved_over(
        &self,
        items: &[NodeId],
        marks: &[(Range<usize>, String)],
    ) -> Vec<(Range<usize>, String)> {
        let mut out = Vec::new();
        for (word, to) in marks {
            let Some(more) = to.len().checked_sub(word.len()).filter(|&n| n > 0) else {
                continue;
            };
            let Some(&item) = items
                .iter()
                .find(|&&k| self.tree.node(k).extent().contains(&word.start))
            else {
                continue;
            };
            let cont = self.item_cont(item);
            let extent = self.tree.node(item).extent();
            let mut at = extent.start;
            for (i, line) in self.source[extent].split_inclusive('\n').enumerate() {
                if i > 0 && line.starts_with(&cont) && !is_blank(line.as_bytes()) {
                    let pos = at + cont.len();
                    out.push((pos..pos, " ".repeat(more)));
                }
                at += line.len();
            }
        }
        out
    }

    /// Markers, best first, for a new numbered list under an item of a list
    /// whose marker is `theirs`, and how many follow the chosen style: the
    /// style's delimiters, where it fixes them, then the parent's marker. The
    /// list starts at 1, or is auto-numbered as the parent is.
    fn new_list_numbers(&self, theirs: &str) -> (Vec<String>, usize) {
        let open = usize::from(theirs.starts_with('('));
        let len: usize = theirs[open..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '#')
            .map(char::len_utf8)
            .sum();
        let word = &theirs[open..open + len];
        let word = if word == "#" { "#" } else { "1" };
        let rest = &theirs[open + len..];
        let copied = format!("{}{word}{rest}", &theirs[..open]);
        // The parent's delimiter and the space after it.
        let delimiter = rest.trim_end();
        let spacing = &rest[delimiter.len()..];
        let shaped = |delimiter: &str| {
            let (before, after) = match delimiter {
                "()" => ("(", ")"),
                after => ("", after),
            };
            let mark = format!("{before}{word}{after}");
            match self.canon.spaces_after_list_marker {
                Some(_) => self.canon.spaced(&mark),
                None => format!("{mark}{spacing}"),
            }
        };
        let mut styled: Vec<String> = self.canon.delimiters().into_iter().map(shaped).collect();
        if styled.is_empty() && self.canon.spaces_after_list_marker.is_some() {
            styled = vec![self.canon.spaced(copied.trim_end())];
        }
        let following = if styled.is_empty() { 1 } else { styled.len() };
        if !styled.contains(&copied) {
            styled.push(copied);
        }
        (styled, following)
    }

    /// Say that a new numbered list got `marker` if that is not what the
    /// style says.
    fn note_delimiter(&mut self, marker: &str, departs: bool) {
        if departs {
            let note = format!(
                "the new list is numbered `{}`, not as the style `{}` says: its own marker \
                 doesn't read back there",
                marker.trim_end(),
                self.canon.name
            );
            self.style_note(note);
        }
    }

    fn insert_sub_item_in(&mut self, id: Id, source: &str) -> Result<Id, AddError> {
        self.unlocked(id)?;
        let item = self.node(id).ok_or(WriteError::UnknownId(id))?;
        if self.tree.node(item).kind != Kind::ListItem {
            return Err(AddError::NotAnItem(id));
        }
        let kids = self.tree.node(item).children.clone();
        if let Some(&last) = kids.last()
            && self.is_list(last)
        {
            let len = self.tree.node(last).children.len();
            return self.insert_item_in(self.id(last), len, source);
        }
        if self.item_content(source)? {
            return Err(AddError::ListText);
        }
        let rst = self.embedder.format() == "rst";
        let src = self.in_document_endings(ensure_newline(source));
        let parent = self.tree.parent(item).ok_or(AddError::NotAnItem(id))?;
        let siblings = self.tree.node(parent).children.clone();
        // A list of the parent list's kind, with the markers to try for it:
        // the first `following` of them follow the chosen style.
        let ordered = self.tree.node(parent).kind == Kind::OrderedList;
        let (markers, following) = if ordered {
            let theirs = self
                .marker_span(siblings[0])
                .map(|m| self.source[m].trim_start().to_owned())
                .ok_or(WriteError::Inexpressible(id))?;
            self.new_list_numbers(&theirs)
        } else {
            self.new_list_bullets(item)
        };
        let comment = if rst && starts_with_box(&src) {
            self.in_document_endings(format!("{RST_TASKS}\n\n"))
        } else {
            String::new()
        };

        let rows = self.rows();
        let at_item = row_of(&rows, item);
        let into = insertion_row(&rows, at_item, kids.len());
        let cont = self.item_cont(item);
        let tight = !rst && !self.set_apart(&siblings, siblings.len());
        for (rank, marker) in markers.iter().enumerate() {
            let block = format!("{comment}{}", wrap_item(&src, marker));
            let added = match self.list_alone(&block, rows[at_item].0.0 + 1) {
                Ok(added) => added,
                // A marker that makes no list here: try the next one.
                Err(_) if rank + 1 < markers.len() => continue,
                Err(error) => return Err(error),
            };
            let mut puts = self.added_insertions(&kids, kids.len(), &block, &cont, tight);
            if rst {
                // rST wants a blank line after a nested list too.
                let spaced: Vec<(usize, String)> = puts
                    .iter()
                    .filter(|(at, _)| {
                        let next = self.source[*at..].lines().next();
                        next.is_some_and(|line| !line.trim().is_empty())
                    })
                    .map(|(at, text)| {
                        let ending = if text.ends_with("\r\n") { "\r\n" } else { "\n" };
                        (*at, format!("{text}{ending}"))
                    })
                    .collect();
                puts.splice(0..0, spaced);
            }
            let mut expected: Vec<(Row, Option<NodeId>)> =
                rows.iter().map(|(r, n)| (r.clone(), Some(*n))).collect();
            expected.splice(into..into, added.into_iter().map(|r| (r, None)));
            let texts = self.relocated(&[0..0], &puts, &[]);
            if let Ok(fresh) = self.realize(id, texts, expected) {
                if ordered {
                    self.note_delimiter(marker, rank >= following);
                } else {
                    self.note_bullet(marker, rank >= following);
                }
                // The new list, then its item.
                return fresh
                    .get(1)
                    .map(|&(_, id)| id)
                    .ok_or_else(|| WriteError::Inexpressible(id).into());
            }
        }
        Err(WriteError::Inexpressible(id).into())
    }
}
