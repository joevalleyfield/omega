//! What printing a document in a style gives (README, "Printing a document in
//! a style"). The front ends do the printing, since each knows its syntax;
//! these are the types and the reading of residual entries they share.

use std::collections::BTreeMap;

use crate::residual::Value;

/// A document printed in a style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    pub text: String,
    /// How many of the document's choices the style or Ω's rules took over,
    /// by the choice's name.
    pub rewritten: BTreeMap<&'static str, usize>,
}

/// What the document's blank lines inside a list keep: at most one in a
/// place, which leaves a list tight or loose as it was. `None` drops the
/// entry, so the writer's prediction stands.
pub fn list_gap(between_items: bool, value: &Value) -> Option<Value> {
    match value {
        // Between items Ω predicts none, so the entry says there is one.
        Value::Count(n) if between_items => Some(Value::Count((*n).min(1))),
        // Between an item's blocks the style predicts a blank line, so only
        // the absence of one has to be kept.
        Value::Count(0) => Some(Value::Count(0)),
        _ => None,
    }
}

/// For each node of a meaning given as preorder depths, whether it is inside a
/// node that `is_item` marks.
pub fn inside_items(nodes: impl IntoIterator<Item = (usize, bool)>) -> Vec<bool> {
    let mut open: Vec<(usize, bool)> = Vec::new();
    nodes
        .into_iter()
        .map(|(depth, is_item)| {
            while open.last().is_some_and(|&(d, _)| d >= depth) {
                open.pop();
            }
            let inside = open.iter().any(|&(_, item)| item);
            open.push((depth, is_item));
            inside
        })
        .collect()
}
