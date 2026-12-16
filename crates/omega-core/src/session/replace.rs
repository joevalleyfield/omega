//! A checked replacement, in the document's own format (README, "Replacing a
//! block in the file's own format"): the caller spells the new block, or the
//! new text of a heading, in the format of the document itself, and the
//! session keeps the splice only if the re-read document is the intended one.
//!
//! [`Session::replace`] is the same edit unchecked, which the block view's
//! Text pane relies on. This one reuses the splice candidates and the check of
//! [`Session::put`] (through a foreign view), without a view in between.

use std::fmt;

use super::put::{meaning_of, under_root};
use super::{
    Embed, Id, Row, Session, WriteError, ensure_newline, last_line_ending, row_of, splice,
    subtree_len, with_line_ending,
};
use crate::lock;
use crate::tree::{Kind, NodeId};

/// Why a checked replacement in the document's own format was refused. A
/// refused write changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceError {
    /// The ID or the place is not one a write can use: as for the other
    /// writes ([`WriteError::UnknownId`], [`WriteError::NotABlock`],
    /// [`WriteError::NotContiguous`], [`WriteError::Locked`]).
    Write(WriteError),
    /// The node is a section or a list item (or the document): replace its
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
    /// The text can be written, but no way of putting it in that place reads
    /// back as the intended document.
    Inexpressible(Id),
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
                "that row is a section, a list item or the document: replace its Title row to retitle a \
                 section, or the paragraph or other block inside it"
            }
            Self::Unreadable => "the text can't be read faithfully in the file's format",
            Self::Empty => "the text holds no block (delete removes one)",
            Self::Heading => {
                "the text holds a heading, which would change the sections around it; \
                 replace a section's Title row to retitle it"
            }
            Self::LockedContent => "the text holds locked text, which a write can't make",
            Self::EmptyTitle => "a heading needs some text",
            Self::TitleLines => "a heading's text is one line",
            Self::Inexpressible(_) => {
                "no way of writing that text there reads back as the intended document"
            }
        })
    }
}

impl<E: Embed> Session<E> {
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
        self.past_mark(|s| s.replace_block_in(id, source))
    }

    fn replace_block_in(&mut self, id: Id, source: &str) -> Result<Vec<Id>, ReplaceError> {
        self.unlocked(id)?;
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let kind = self.tree.node(target).kind.clone();
        if kind == Kind::Title {
            return self.retitle(id, target, source);
        }
        // A displayed equation may stand as a block of its own.
        let equation = kind == Kind::Math
            && self
                .tree
                .parent(target)
                .is_some_and(|parent| self.is_container(parent));
        if matches!(kind, Kind::Section { .. } | Kind::ListItem | Kind::Document) {
            return Err(ReplaceError::Container(id));
        }
        if !self.is_block(target) && !equation {
            return Err(WriteError::NotABlock(id).into());
        }
        self.single_span(id)?;
        let extent = self.tree.node(target).extent();
        let ending = last_line_ending(&self.source, extent.end);
        let body = with_line_ending(&ensure_newline(source), ending);
        let alone = lock::strict(&self.embedder, &body).ok_or(ReplaceError::Unreadable)?;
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
        let alone = lock::strict(&self.embedder, &heading).ok_or(ReplaceError::Unreadable)?;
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
        let written = splice(&self.source, &whole, &heading);
        self.realize(id, vec![written], expected)?;
        Ok(vec![id])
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
