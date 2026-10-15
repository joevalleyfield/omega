//! The lens laws for writes through a view (README, "Reading L3"), as
//! checks any front end's tests can run over real documents.
//!
//! Each check returns `Err` with a message naming the law and the offending
//! write. They mutate the session they are given, so run them on a fresh
//! session per document (or per write, for [`put_get`]).
//!
//! These cover the document's own format. A write through a *foreign* view
//! is the next stage.

use std::ops::Range;

use crate::session::{Embed, Id, Session, WriteError};
use crate::tree::Kind;

/// What a check needs to remember about a node before a write.
struct Seen {
    id: Id,
    kind: Kind,
    /// The node's text, if it is contiguous.
    text: Option<String>,
    extent: Range<usize>,
}

fn survey<E: Embed>(session: &Session<E>) -> Vec<Seen> {
    session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| {
            let id = session.id(n);
            Seen {
                id,
                kind: session.tree().node(n).kind.clone(),
                text: session.text(id).ok().map(str::to_owned),
                extent: session.tree().node(n).extent(),
            }
        })
        .collect()
}

/// Every node has exactly one ID and every ID names the node that has it,
/// and the tree is well formed over the flushed text.
fn coherent<E: Embed>(session: &Session<E>, what: &str) -> Result<(), String> {
    session
        .tree()
        .check(session.flush().len())
        .map_err(|e| format!("{what}: tree not well formed: {e}"))?;
    for n in session.tree().preorder() {
        if session.node(session.id(n)) != Some(n) {
            return Err(format!("{what}: ID table disagrees with the tree"));
        }
    }
    Ok(())
}

/// **GetPut**: reading each node and writing it back, in turn, changes
/// nothing: not the text, not the tree, not any ID.
pub fn get_put<E: Embed>(session: &mut Session<E>) -> Result<(), String> {
    let text = session.flush().to_owned();
    let outline = session.tree().outline();
    let seen = survey(session);
    for node in &seen {
        let Some(own) = &node.text else { continue };
        session
            .replace(node.id, own)
            .map_err(|e| format!("GetPut: {:?} refused its own text: {e:?}", node.kind))?;
        if session.flush() != text {
            return Err(format!(
                "GetPut: writing {:?} back changed the text",
                node.kind
            ));
        }
        if session.tree().outline() != outline {
            return Err(format!(
                "GetPut: writing {:?} back changed the tree",
                node.kind
            ));
        }
    }
    if let Some(lost) = seen.iter().find(|n| session.node(n.id).is_none()) {
        return Err(format!("GetPut: {:?} lost its ID", lost.kind));
    }
    coherent(session, "GetPut")
}

/// **PutGet** and the write's locality, for one write of `new` over the node
/// `id` names:
///
/// - the text is exactly the old text with the node's bytes swapped for `new`;
/// - the tree is what the front end makes of that text (nothing is cached
///   that a fresh embed would not give);
/// - if `id` is still live, it reads back `new`, as the same kind;
/// - a node entirely outside the written range that keeps its ID keeps its
///   kind and text.
///
/// A write may legitimately retire IDs (the replacement parses as something
/// else, or changes how a neighbour parses); the law is that nothing is ever
/// *misnamed*.
pub fn put_get<E: Embed>(session: &mut Session<E>, id: Id, new: &str) -> Result<(), String> {
    let before = session.flush().to_owned();
    let seen = survey(session);
    let target = seen
        .iter()
        .find(|n| n.id == id)
        .ok_or_else(|| "PutGet: unknown ID".to_owned())?;
    let Some(old) = target.text.clone() else {
        return Ok(()); // not contiguous: nothing to write
    };
    let edit = target.extent.clone();
    let kind = target.kind.clone();
    let what = format!("PutGet: {kind:?} {old:?} -> {new:?}");

    session
        .replace(id, new)
        .map_err(|e| format!("{what}: refused: {e:?}"))?;

    let expected = format!("{}{}{}", &before[..edit.start], new, &before[edit.end..]);
    if session.flush() != expected {
        return Err(format!("{what}: the text is not the splice"));
    }
    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    if let Some(node) = session.node(id) {
        if session.tree().node(node).kind != kind {
            return Err(format!("{what}: the ID now names another kind"));
        }
        if session.text(id).ok() != Some(new) {
            return Err(format!("{what}: the ID does not read back the new text"));
        }
    }
    for other in &seen {
        let outside = other.extent.end <= edit.start || other.extent.start >= edit.end;
        if other.id == id || !outside {
            continue;
        }
        if session.node(other.id).is_some()
            && (session.text(other.id).ok().map(str::to_owned) != other.text
                || session.tree().node(session.node(other.id).unwrap()).kind != other.kind)
        {
            return Err(format!(
                "{what}: an untouched {:?} changed under its ID",
                other.kind
            ));
        }
    }
    Ok(())
}

/// **Delete**: removing the block `id` names either
///
/// - is refused (`Ok(false)`: not a block, not contiguous, or no spelling of
///   the rest means the same) and changes nothing, or
/// - succeeds (`Ok(true)`) and then
///   - the document means exactly the old tree without that subtree,
///   - the tree is what a fresh embed of the new text gives,
///   - the deleted node and its descendants are retired,
///   - every other node keeps its ID and its kind (its spelling may shift:
///     a paragraph that shared a line with the removed block starts
///     elsewhere).
///
/// "Changes only what it names" is the point of IDs: a delete must never
/// renumber, misname or lose a neighbour.
pub fn delete<E: Embed>(session: &mut Session<E>, id: Id) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let seen = survey(session);
    let target = session
        .node(id)
        .ok_or_else(|| "Delete: unknown ID".to_owned())?;
    let kind = session.tree().node(target).kind.clone();
    let expected = session.tree().semantic_without(&before, Some(target));
    let mut doomed = vec![id];
    let mut stack = vec![target];
    while let Some(n) = stack.pop() {
        for &c in &session.tree().node(n).children {
            doomed.push(session.id(c));
            stack.push(c);
        }
    }
    let extent = session.tree().node(target).extent();
    let what = format!("Delete {kind:?} at {extent:?}");

    match session.delete(id) {
        Err(
            WriteError::NotABlock(_) | WriteError::NotContiguous(_) | WriteError::Inexpressible(_),
        ) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused delete changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    if session.flush().len() >= before.len() {
        return Err(format!("{what}: the text did not shrink"));
    }
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    if session.tree().semantic(session.flush()) != expected {
        return Err(format!("{what}: the rest does not mean what it meant"));
    }
    for node in &seen {
        let gone = doomed.contains(&node.id);
        match (gone, session.node(node.id)) {
            (true, Some(_)) => return Err(format!("{what}: a deleted node kept its ID")),
            (false, None) => {
                return Err(format!(
                    "{what}: an untouched {:?} {:?} lost its ID",
                    node.kind, node.extent
                ));
            }
            (false, Some(n)) => {
                if session.tree().node(n).kind != node.kind {
                    return Err(format!("{what}: an ID now names another kind"));
                }
            }
            (true, None) => {}
        }
    }
    Ok(true)
}
