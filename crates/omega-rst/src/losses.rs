//! The causes the rST view is known to lose by (README, "Loss codes";
//! `docs/loss-codes.md`).
//!
//! This finds constructs in a document. It does not say that a particular view
//! lost them: a caller reads the view back first, and reports these only if the
//! meaning differs.

use omega_core::{Kind, NodeId, Tree};

use crate::carrier;

/// One construct the rST view can't hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loss {
    /// The stable code.
    pub code: &'static str,
    /// What happens to it.
    pub message: &'static str,
    pub node: NodeId,
}

/// Every known cause in `tree`, in document order.
pub fn losses(tree: &Tree) -> Vec<Loss> {
    let mut found = Vec::new();
    // (node, whether its parent holds a document's or a section's blocks,
    // whether it is part of a title)
    let mut stack = vec![(tree.root(), false, false)];
    while let Some((id, top, titled)) = stack.pop() {
        let node = tree.node(id);
        let attr = |key: &str| node.attrs.get(key).map(String::as_str);
        let mut lose = |code, message| {
            found.push(Loss {
                code,
                message,
                node: id,
            });
        };
        match &node.kind {
            Kind::HardBreak => lose(
                "rst/hard-break-dropped",
                "a hard line break is read as an ordinary line end",
            ),
            Kind::ThematicBreak if !top => lose(
                "rst/transition-in-container",
                "a thematic break inside a list or quote becomes a paragraph of dashes",
            ),
            Kind::Title if has_line_break(tree, id) => lose(
                "rst/title-line-break-joined",
                "a heading over several lines becomes one line",
            ),
            Kind::Text if !titled && attr("value").is_some_and(|v| v.contains('\t')) => {
                lose("rst/tab-expanded", "a tab in running text becomes spaces");
            }
            Kind::CodeBlock
                if attr("language").is_some_and(|l| !carrier::is_argument(l))
                    && attr("value").is_some_and(|v| !v.trim().is_empty()) =>
            {
                lose(
                    "rst/code-language-dropped",
                    "the code block's language is one rST's code directive can't name",
                );
            }
            Kind::Link => {
                if attr("title").is_some() {
                    lose("rst/link-title-dropped", "a link's title is left out");
                }
                let odd =
                    |c: char| matches!(c, '\n' | '\r') || (c.is_whitespace() && !c.is_ascii());
                if attr("target").is_some_and(|t| t.trim().contains(odd)) {
                    lose(
                        "rst/link-destination-changed",
                        "a line break or unusual space in a link's destination is not kept",
                    );
                }
            }
            Kind::Emphasis | Kind::Strong if edge_space(tree, id) => lose(
                "rst/emphasis-edge-space-moved",
                "space just inside emphasis moves outside it",
            ),
            _ => {}
        }
        let top = matches!(node.kind, Kind::Document | Kind::Section { .. });
        let titled = titled || node.kind == Kind::Title;
        stack.extend(node.children.iter().rev().map(|&c| (c, top, titled)));
    }
    found
}

fn has_line_break(tree: &Tree, id: NodeId) -> bool {
    let node = tree.node(id);
    node.kind == Kind::HardBreak
        || (node.kind == Kind::Text && node.attrs.get("value").is_some_and(|v| v.contains('\n')))
        || node.children.iter().any(|&c| has_line_break(tree, c))
}

/// Whether emphasis of plain text starts or ends with space.
fn edge_space(tree: &Tree, id: NodeId) -> bool {
    let children = &tree.node(id).children;
    if children.iter().any(|&c| tree.node(c).kind != Kind::Text) {
        return false;
    }
    let value = |c: Option<&NodeId>| c.and_then(|&c| tree.node(c).attrs.get("value"));
    value(children.first()).is_some_and(|v| v.starts_with([' ', '\n']))
        || value(children.last()).is_some_and(|v| v.ends_with([' ', '\n']))
}
