//! Reading one node's own text out of the file (README, "Reading a block").

use super::{Embed, Id, Session, WriteError, line_start};
use crate::lock::BYTE_ORDER_MARK;
use crate::tree::{Kind, NodeId};

impl<E: Embed> Session<E> {
    /// What the node `id` names holds, from the file's own bytes, in the form
    /// [`Session::replace_block`] takes.
    ///
    /// The text starts after the markers of the node's containers, and each
    /// later line loses the container's prefix; indentation that is the
    /// block's own stays. Blank lines after it are left off, and the line
    /// ending that follows it in the file is kept. A title is its inline text,
    /// the document and a locked block are exactly as held, and a node of
    /// several spans is its spans joined.
    ///
    /// # Errors
    ///
    /// [`WriteError::UnknownId`] for an ID that names nothing.
    pub fn own_text(&self, id: Id) -> Result<String, WriteError> {
        let node = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let held = self.tree.node(node);
        let joined = || {
            held.spans
                .iter()
                .map(|s| &self.source[s.clone()])
                .collect::<String>()
        };
        let range = match held.kind {
            Kind::Document => return Ok(self.source.clone()),
            Kind::Locked { .. } => return Ok(joined()),
            // A line break in a cell is a space.
            _ if held.spans.len() > 1 && self.in_a_cell(node) => {
                let lines = held.spans.iter().map(|s| self.source[s.clone()].trim());
                return Ok(lines.collect::<Vec<_>>().join(" "));
            }
            Kind::TableCell => return Ok(joined()),
            Kind::Title => match (held.children.first(), held.children.last()) {
                (Some(&first), Some(&last)) => {
                    self.tree.node(first).extent().start..self.tree.node(last).extent().end
                }
                _ => return Ok(String::new()),
            },
            _ if held.spans.len() > 1 => return Ok(joined()),
            _ => held.extent(),
        };
        // The block the node is, or is inside: its container's prefix is what
        // the later lines carry.
        let mut block = node;
        while !self.is_block(block) {
            match self.tree.parent(block) {
                Some(parent) => block = parent,
                None => break,
            }
        }
        let (start, cont) = if block == node {
            self.own_start(node)
        } else {
            // An inline node that starts a line starts after the prefix.
            let cont = self.own_start(block).1;
            let line = line_start(self.source.as_bytes(), range.start);
            let prefixed = line == range.start && self.source[line..].starts_with(&cont);
            (range.start + if prefixed { cont.len() } else { 0 }, cont)
        };
        let end = self.own_end(start, range.end);
        let visible = self.source[start..end].len()
            - self.source[start..end]
                .trim_start_matches([' ', '\t'])
                .len();
        let mut out = self.source[start..start + visible].to_owned();
        if let Some(dedent) = self.dedent_range(start, end, &cont) {
            out.push_str(&dedent.plain);
        }
        let after = &self.source[end..];
        if after.starts_with("\r\n") {
            out.push_str("\r\n");
        } else if after.starts_with('\n') {
            out.push('\n');
        }
        Ok(out)
    }

    fn in_a_cell(&self, node: NodeId) -> bool {
        std::iter::successors(Some(node), |&n| self.tree.parent(n))
            .any(|n| self.tree.node(n).kind == Kind::TableCell)
    }

    /// Where the own text of the block `node` begins, and what the later
    /// lines of it carry for its containers.
    fn own_start(&self, node: NodeId) -> (usize, String) {
        let bytes = self.source.as_bytes();
        let start = self.tree.node(node).extent().start;
        let mut visible = start;
        while matches!(bytes.get(visible), Some(b' ' | b'\t')) {
            visible += 1;
        }
        let mark = if self.source.starts_with(BYTE_ORDER_MARK) {
            BYTE_ORDER_MARK.len()
        } else {
            0
        };
        let line = line_start(bytes, start).max(mark);
        let mut cont = self.continuation(&[node]);
        let code = self.tree.node(node).kind == Kind::CodeBlock;
        // A code block after a quote's marker starts with its own indentation,
        // which the prefix learned from its first character includes.
        let quoted = self
            .tree
            .parent(node)
            .is_some_and(|p| matches!(self.tree.node(p).kind, Kind::BlockQuote | Kind::Admonition));
        if code && quoted && start > line {
            cont.truncate(cont.len().saturating_sub(visible - start));
        }
        let before = &self.source[line..visible.max(line)];
        let own = match before.strip_prefix(cont.as_str()) {
            Some(rest) if rest.bytes().all(|b| matches!(b, b' ' | b'\t')) => line + cont.len(),
            _ if code => start,
            _ => visible,
        };
        (own, cont)
    }

    /// Where a block that starts at `start` and whose span ends at `end` stops:
    /// before its last line ending and any blank lines after it, as a
    /// replacement of it does.
    fn own_end(&self, start: usize, mut end: usize) -> usize {
        let bytes = self.source.as_bytes();
        while end > start && matches!(bytes[end - 1], b'\n' | b'\r') {
            let line = line_start(bytes, end - 1);
            if line > start && bytes[line..end - 1].iter().all(|b| b" \t\r".contains(b)) {
                end = line;
            } else {
                break;
            }
        }
        while end > start && matches!(bytes[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        end
    }
}
