//! A task item's checkbox (README, "Task items").

use std::fmt;

use super::{Embed, Id, Row, Session, WriteError, row_of, splice};
use crate::tree::{Kind, NodeId};

/// Why a checkbox was not set. A refused write changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    /// The node is not a list item with a checkbox, nor the first block of
    /// one.
    NotATask(Id),
    /// As for the other writes.
    Write(WriteError),
}

impl From<WriteError> for TaskError {
    fn from(error: WriteError) -> Self {
        Self::Write(error)
    }
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotATask(_) => {
                "that row has no checkbox: name a list item that begins with [ ] or [x], or the \
                 paragraph it begins with"
            }
            Self::Write(WriteError::UnknownId(_)) => "no such node",
            Self::Write(_) => "the box can't be changed without changing what else the text says",
        })
    }
}

impl<E: Embed> Session<E> {
    /// The list item with a checkbox that `id` names: the item itself, or
    /// the first block in it.
    pub fn task_item(&self, id: Id) -> Option<Id> {
        let node = self.node(id)?;
        let item = if self.tree.node(node).kind == Kind::ListItem {
            node
        } else {
            let parent = self.tree.parent(node)?;
            (self.tree.node(parent).children.first() == Some(&node)).then_some(parent)?
        };
        let held = self.tree.node(item);
        (held.kind == Kind::ListItem && held.attrs.contains_key("task")).then(|| self.id(item))
    }

    /// Tick (`done`) or clear the checkbox of the task item `id` names, or
    /// whose first block it names. Only the byte inside the box changes, and
    /// nothing if the box already says so.
    ///
    /// # Errors
    ///
    /// [`TaskError`], changing nothing.
    pub fn set_task(&mut self, id: Id, done: bool) -> Result<(), TaskError> {
        self.past_mark(|s| s.set_task_in(id, done))
    }

    fn set_task_in(&mut self, id: Id, done: bool) -> Result<(), TaskError> {
        if self.node(id).is_none() {
            return Err(WriteError::UnknownId(id).into());
        }
        let item = self.task_item(id).ok_or(TaskError::NotATask(id))?;
        let target: NodeId = self.node(item).ok_or(TaskError::NotATask(id))?;
        let state = if done { "done" } else { "open" };
        if self.tree.node(target).attrs.get("task").map(String::as_str) == Some(state) {
            return Ok(());
        }
        // Nothing before the box in its item holds brackets: a marker, and in
        // rST at most a comment about hard breaks.
        let extent = self.tree.node(target).extent();
        let text = &self.source[extent.clone()];
        let at = ["[ ]", "[x]", "[X]"]
            .iter()
            .filter_map(|b| text.find(b))
            .min()
            .ok_or(TaskError::NotATask(id))?;
        let inside = extent.start + at + 1;
        // A tick is spelled as the document's others are.
        let tick = if self.source.contains("[X]") && !self.source.contains("[x]") {
            "X"
        } else {
            "x"
        };
        let new = splice(
            &self.source,
            &(inside..inside + 1),
            if done { tick } else { " " },
        );
        let rows = self.rows();
        let at = row_of(&rows, target);
        let mut expected: Vec<(Row, Option<NodeId>)> = rows
            .into_iter()
            .map(|(row, node)| (row, Some(node)))
            .collect();
        expected[at].0.2.insert("task".to_owned(), state.to_owned());
        self.realize(item, vec![new], expected)?;
        Ok(())
    }
}
