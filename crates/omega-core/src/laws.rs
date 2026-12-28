//! The lens laws for writes through a view (README, "Reading L3"), as
//! checks any front end's tests can run over real documents.
//!
//! Each check returns `Err` with a message naming the law and the offending
//! write. They mutate the session they are given, so run them on a fresh
//! session per document (or per write, for [`put_get`]).
//!
//! Most cover writes in the document's own format. [`put_through`] covers a
//! block written through a view in the other format.

use std::collections::HashSet;
use std::ops::Range;

use crate::session::{
    Among, Embed, Enclose, Id, Project, PutError, Retype, Session, Via, WriteError,
};
use crate::tree::{Kind, NodeId, link_key};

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
    named_once(session, what)
}

/// [`coherent`], for a text that may hold carriers: the nodes decoded from
/// one rST nesting carrier share its bytes.
fn coherent_with_carriers<E: Embed>(session: &Session<E>, what: &str) -> Result<(), String> {
    session
        .tree()
        .check_reading(session.flush().len())
        .map_err(|e| format!("{what}: tree not well formed: {e}"))?;
    named_once(session, what)
}

fn named_once<E: Embed>(session: &Session<E>, what: &str) -> Result<(), String> {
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

/// What an accepted [`put_through`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PutOutcome {
    /// The content was the block's view, or meant what the block did, and
    /// no byte changed.
    Unchanged,
    /// The block was rewritten. `exact` says whether reading the written
    /// blocks through the view gives the content back byte for byte (its
    /// final line ending aside), and `declared` whether a declaration was
    /// added at the document's start.
    Written { exact: bool, declared: bool },
}

/// **PutGet through a foreign view**, for writing `content` over the block
/// `id` names. A refusal must change nothing, and is returned as it is. An
/// accepted write must keep all of these:
///
/// - the document means the old tree with this block's subtree replaced by
///   what the view's front end reads in `content`;
/// - the tree is what a fresh embed of the new text gives;
/// - **PutGet** by meaning: each written block, read through the view and
///   back, means its part of `content`, or the write changed nothing;
/// - **locality** (L4): the old bytes before the block's first line and after
///   its last byte are there, in order, around what was written. The only
///   other addition is declarations at the start;
/// - a node outside the block keeps its ID and kind.
pub fn put_through<E: Embed>(
    session: &mut Session<E>,
    id: Id,
    content: &str,
    via: Via<'_>,
    native: &dyn Project,
) -> Result<Result<PutOutcome, PutError>, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let seen = survey(session);
    let Some(target) = session.node(id) else {
        return Err("PutThrough: unknown ID".to_owned());
    };
    let kind = session.tree().node(target).kind.clone();
    let extent = session.tree().node(target).extent();
    let what = format!("PutThrough: {kind:?} at {extent:?} <- {content:?}");

    // Only such a block keeps spelling of its own that its view shows.
    let is = |n: NodeId| session.tree().node(n).kind == Kind::Admonition;
    let mut stack = vec![target];
    let mut admonition = std::iter::successors(Some(target), |&n| session.tree().parent(n)).any(is);
    while let Some(n) = stack.pop() {
        admonition |= is(n);
        stack.extend(&session.tree().node(n).children);
    }

    // The meaning wanted, worked out here from the content alone and the names
    // the document defines for links.
    let reader = Among {
        embedder: via.reader,
        names: session.tree().link_names(),
    };
    let read = reader.read(content).tree;
    let mut wanted = Vec::new();
    let mut doomed = Vec::new();
    for (row, node) in session
        .tree()
        .semantic(&before)
        .into_iter()
        .zip(session.tree().preorder())
    {
        if node == target {
            for mut new in read.semantic(content).into_iter().skip(1) {
                new.0 += row.0 - 1;
                wanted.push(new);
            }
            let mut stack = vec![node];
            while let Some(n) = stack.pop() {
                doomed.push(session.id(n));
                stack.extend(&session.tree().node(n).children);
            }
        }
        if !doomed.contains(&session.id(node)) {
            wanted.push(row);
        }
    }

    let ids = match session.put(id, content, via, native) {
        Err(refused) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused write changed the document"));
            }
            return Ok(Err(refused));
        }
        Ok(ids) => ids,
    };
    coherent_with_carriers(session, &what)?;
    if session.flush() == before {
        if session.tree().outline() != outline || ids != [id] {
            return Err(format!("{what}: the text is the same and the tree is not"));
        }
        return Ok(Ok(PutOutcome::Unchanged));
    }
    let after = session.flush().to_owned();
    let fresh = session.embedder().embed(&after);
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    if session.tree().semantic(&after) != wanted {
        return Err(format!(
            "{what}: the document does not mean the intended one\n{after}"
        ));
    }

    // Locality.
    let bytes = before.as_bytes();
    let mut start = extent.start;
    while start < extent.end && matches!(bytes[start], b' ' | b'\t') {
        start += 1;
    }
    let line = before[..start].rfind('\n').map_or(0, |i| i + 1);
    // The block's own bytes end before the blank lines its span may take in,
    // and before its last line ending.
    let mut last = extent.end;
    while let Some(body) = before[start..last].strip_suffix('\n') {
        match body.rfind('\n') {
            Some(i) if body[i + 1..].trim().is_empty() => last = start + i + 1,
            _ => break,
        }
    }
    while last > start && matches!(bytes[last - 1], b'\n' | b'\r') {
        last -= 1;
    }
    let tail = &before[last..];
    let head = &before[..line];
    let declarations = |text: &str| {
        text.lines()
            .take_while(|l| l.is_empty() || l.starts_with(".. role:: omega-"))
            .filter(|l| !l.is_empty())
            .count()
    };
    let declared = declarations(&after) > declarations(&before);
    let body = if declared {
        // The declarations are whole lines, then a blank one.
        let (_, rest) = after
            .split_once("\n\n")
            .ok_or_else(|| format!("{what}: bytes before the block changed\n{after}"))?;
        let added = &after[..after.len() - rest.len()];
        if !added
            .lines()
            .all(|l| l.is_empty() || l.starts_with(".. role:: omega-"))
        {
            return Err(format!("{what}: bytes before the block changed\n{after}"));
        }
        rest
    } else {
        after.as_str()
    };
    if !body.starts_with(head) || !body.ends_with(tail) || body.len() < head.len() + tail.len() {
        return Err(format!("{what}: bytes outside the block changed\n{after}"));
    }
    // What a container puts before the block's first line stays.
    let prefix = &before[line..start];
    if !prefix.trim().is_empty() {
        let written = &body[head.len()..body.len() - tail.len()];
        if !written.lines().take(2).any(|l| l.starts_with(prefix)) {
            return Err(format!("{what}: the line's prefix changed\n{after}"));
        }
    }

    // IDs.
    for node in &seen {
        if doomed.contains(&node.id) {
            if node.id != id && session.node(node.id).is_some() {
                return Err(format!("{what}: a replaced node kept its ID"));
            }
            continue;
        }
        match session.node(node.id) {
            None => {
                return Err(format!("{what}: an untouched {:?} lost its ID", node.kind));
            }
            Some(n) if session.tree().node(n).kind != node.kind => {
                return Err(format!("{what}: an ID now names another kind"));
            }
            Some(_) => {}
        }
    }

    // PutGet through the view.
    let together = session
        .view_blocks(&ids, via)
        .map_err(|e| format!("{what}: a written block can't be viewed: {e:?}"))?;
    let back = reader.read(&together).tree.semantic(&together);
    if back[1..] != read.semantic(content)[1..] {
        return Err(format!(
            "{what}: PutGet: the view means something else: {together:?}"
        ));
    }
    let exact = together.trim_end_matches('\n') == content.trim_end_matches('\n');
    // Byte-exact PutGet holds exactly when the content is the view's own
    // spelling of what it says. Around an admonition it can hold for other
    // content too, since what the edit left alone is left as it was.
    let own = via.writer.project_own(&reader.read(content).tree, content);
    let predicted = own.trim_end_matches('\n') == content.trim_end_matches('\n');
    if exact != predicted && !(exact && admonition) {
        return Err(format!(
            "{what}: byte-exact PutGet is {exact}, which the content's own view doesn't predict: \
             {together:?}"
        ));
    }
    Ok(Ok(PutOutcome::Written { exact, declared }))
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
/// A delete must not renumber, rename or lose any other node.
pub fn delete<E: Embed>(session: &mut Session<E>, id: Id) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let seen = survey(session);
    let counted = counted_lists(session);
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
    still_counted(session, &counted, &what)?;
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

/// Whether `err` is a refusal that must leave the document untouched.
fn is_refusal(err: &WriteError) -> bool {
    matches!(
        err,
        WriteError::NotABlock(_)
            | WriteError::NotContiguous(_)
            | WriteError::Inexpressible(_)
            | WriteError::NotAContainer(_)
            | WriteError::BadIndex(_)
            | WriteError::Locked(_)
    )
}

/// IDs and kinds in preorder, for "nothing existing was renamed".
fn named<E: Embed>(session: &Session<E>) -> Vec<(Id, Kind)> {
    session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| (session.id(n), session.tree().node(n).kind.clone()))
        .collect()
}

/// The IDs among [`named`] nodes, for asking whether a node was there before.
/// A set, because the answer is wanted for every node after a write.
fn ids_of(nodes: &[(Id, Kind)]) -> HashSet<Id> {
    nodes.iter().map(|(id, _)| *id).collect()
}

/// **Insert**: writing `source` as child `index` of `parent` either
///
/// - is refused (`Ok(false)`) and changes nothing, or
/// - succeeds (`Ok(true)`) and then
///   - the tree is what a fresh embed of the text gives,
///   - every existing node keeps its ID and kind, in the same order,
///   - the returned IDs are new, live, and are `parent`'s children from
///     position `index` on,
///   - and deleting them again (where the document allows it) gives back a
///     document that means what the original did.
pub fn insert<E: Embed>(
    session: &mut Session<E>,
    parent: Id,
    index: usize,
    source: &str,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let meaning = session.tree().semantic(&before);
    let old = named(session);
    let what = format!("Insert {source:?} at {index} of {parent:?}");

    let new = match session.insert_source(parent, index, source) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused insert changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(new) => new,
    };

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let now = named(session);
    let had = ids_of(&old);
    let kept: Vec<_> = now
        .iter()
        .filter(|(id, _)| had.contains(id))
        .cloned()
        .collect();
    if kept != old {
        return Err(format!(
            "{what}: existing nodes were renamed, lost or reordered"
        ));
    }
    let container = session
        .node(parent)
        .ok_or_else(|| format!("{what}: the container is gone"))?;
    let kids: Vec<Id> = session
        .tree()
        .node(container)
        .children
        .iter()
        .map(|&c| session.id(c))
        .collect();
    if new.is_empty() || kids.get(index..index + new.len()) != Some(new.as_slice()) {
        return Err(format!(
            "{what}: the new blocks are not at the requested place"
        ));
    }
    if new.iter().any(|id| had.contains(id)) {
        return Err(format!("{what}: a new block reused an old ID"));
    }
    // The inverse: delete what was inserted.
    for id in &new {
        match session.delete(*id) {
            Ok(()) => {}
            Err(e) if is_refusal(&e) => return Ok(true),
            Err(e) => return Err(format!("{what}: undoing: {e:?}")),
        }
    }
    if session.tree().semantic(session.flush()) != meaning {
        return Err(format!(
            "{what}: deleting the inserted blocks did not restore the meaning"
        ));
    }
    Ok(true)
}

/// **Move**: relocating the block `id` names to child `index` of `parent`
/// either is refused (`Ok(false)`, nothing changes) or succeeds (`Ok(true)`)
/// and then
///
/// - the tree is what a fresh embed of the text gives,
/// - the same IDs exist with the same kinds (a move creates and destroys
///   nothing),
/// - the moved block is child `index` of `parent`,
/// - and every other node is in the same order relative to the others.
pub fn move_block<E: Embed>(
    session: &mut Session<E>,
    id: Id,
    parent: Id,
    index: usize,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let what = format!("Move {id:?} to {index} of {parent:?}");

    match session.move_block(id, parent, index) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused move changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let now = named(session);
    let (mut a, mut b) = (old.clone(), now.clone());
    a.sort_by_key(|(id, _)| *id);
    b.sort_by_key(|(id, _)| *id);
    if a != b {
        return Err(format!(
            "{what}: a move created, destroyed or renamed nodes"
        ));
    }
    let moved = session
        .node(id)
        .ok_or_else(|| format!("{what}: the block is gone"))?;
    let container = session
        .node(parent)
        .ok_or_else(|| format!("{what}: the container is gone"))?;
    if session.tree().node(container).children.get(index) != Some(&moved) {
        return Err(format!("{what}: the block is not at the requested place"));
    }
    // The others keep their relative order. (The moved block's descendants
    // travel with it.)
    let mut inside = vec![id];
    let mut stack = vec![moved];
    while let Some(n) = stack.pop() {
        for &c in &session.tree().node(n).children {
            inside.push(session.id(c));
            stack.push(c);
        }
    }
    let rest = |v: &[(Id, Kind)]| -> Vec<Id> {
        v.iter()
            .map(|(i, _)| *i)
            .filter(|i| !inside.contains(i))
            .collect()
    };
    if rest(&old) != rest(&now) {
        return Err(format!("{what}: other nodes changed their relative order"));
    }
    Ok(true)
}

/// The words under `id`, whitespace removed: text runs, code and opaque
/// nodes, in order (see `Session::split`).
fn words<E: Embed>(session: &Session<E>, id: Id) -> String {
    let Some(start) = session.node(id) else {
        return String::new();
    };
    let tree = session.tree();
    let mut out = String::new();
    let mut stack = vec![start];
    while let Some(n) = stack.pop() {
        let node = tree.node(n);
        let text = match node.kind {
            Kind::Text | Kind::InlineCode => node.attrs.get("value").cloned(),
            Kind::Math => node.attrs.get("source").cloned(),
            Kind::Opaque { .. } | Kind::Locked { .. } => {
                Some(tree.raw(n, session.flush()).into_owned())
            }
            _ => None,
        };
        out.extend(
            text.iter()
                .flat_map(|t| t.chars())
                .filter(|c| !c.is_whitespace()),
        );
        stack.extend(node.children.iter().rev());
    }
    out
}

/// Every node under `id` (not `id` itself).
fn below<E: Embed>(session: &Session<E>, id: Id) -> Vec<Id> {
    let mut out = Vec::new();
    let mut stack: Vec<_> = session
        .node(id)
        .map(|n| session.tree().node(n).children.clone())
        .unwrap_or_default();
    while let Some(n) = stack.pop() {
        out.push(session.id(n));
        stack.extend(&session.tree().node(n).children);
    }
    out
}

/// **Split**: cutting the paragraph `id` names at byte `at` of its text
/// either is refused (`Ok(false)`, nothing changes) or succeeds (`Ok(true)`)
/// and then
///
/// - the tree is what a fresh embed of the text gives,
/// - the original is still a paragraph under its own ID, directly followed by
///   the returned one,
/// - the two together hold the original's words (cutting through emphasis, a
///   link or a code span is refused, not done),
/// - every node outside the paragraph keeps its ID, kind and order.
pub fn split<E: Embed>(session: &mut Session<E>, id: Id, at: usize) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let inside = below(session, id);
    let said = words(session, id);
    let what = format!("Split {id:?} at {at}");

    let second = match session.split(id, at) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused split changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(second) => second,
    };

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let first = session
        .node(id)
        .ok_or_else(|| format!("{what}: the original is gone"))?;
    let next = session.tree().parent(first).and_then(|p| {
        let kids = &session.tree().node(p).children;
        let i = kids.iter().position(|&k| k == first)?;
        kids.get(i + 1).copied()
    });
    if next != session.node(second) || session.tree().node(first).kind != Kind::Paragraph {
        return Err(format!("{what}: the halves are not adjacent paragraphs"));
    }
    if format!("{}{}", words(session, id), words(session, second)) != said {
        return Err(format!(
            "{what}: the halves do not hold the original's words"
        ));
    }
    let outside = |v: &[(Id, Kind)]| -> Vec<(Id, Kind)> {
        v.iter()
            .filter(|(i, _)| !inside.contains(i))
            .cloned()
            .collect()
    };
    let now = named(session);
    let kept: Vec<_> = outside(&now)
        .into_iter()
        .filter(|(i, _)| *i != second)
        .collect();
    // The halves' own inline content is new; only what is outside them counts.
    let (below_first, below_second) = (below(session, id), below(session, second));
    let kept: Vec<_> = kept
        .into_iter()
        .filter(|(i, _)| !below_first.contains(i) && !below_second.contains(i))
        .collect();
    if kept != outside(&old) {
        return Err(format!("{what}: nodes outside the paragraph changed"));
    }
    Ok(true)
}

/// **Merge**: joining the paragraph `second` onto `first` either is refused
/// (`Ok(false)`, nothing changes) or succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed of the text gives,
/// - `first` is still a paragraph under its own ID and holds both
///   paragraphs' words, and `second` is gone,
/// - every node outside the two paragraphs keeps its ID, kind and order.
pub fn merge<E: Embed>(session: &mut Session<E>, first: Id, second: Id) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let gone: Vec<Id> = [first, second]
        .into_iter()
        .flat_map(|i| [vec![i], below(session, i)].concat())
        .collect();
    let said = format!("{}{}", words(session, first), words(session, second));
    let what = format!("Merge {second:?} into {first:?}");

    match session.merge(first, second) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused merge changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let node = session
        .node(first)
        .ok_or_else(|| format!("{what}: the first paragraph is gone"))?;
    if session.tree().node(node).kind != Kind::Paragraph || session.node(second).is_some() {
        return Err(format!("{what}: the paragraphs were not joined"));
    }
    if words(session, first) != said {
        return Err(format!("{what}: the words changed"));
    }
    let outside = |v: &[(Id, Kind)]| -> Vec<(Id, Kind)> {
        v.iter()
            .filter(|(i, _)| !gone.contains(i))
            .cloned()
            .collect()
    };
    let inside_first = below(session, first);
    let now: Vec<_> = named(session)
        .into_iter()
        .filter(|(i, _)| !inside_first.contains(i))
        .collect();
    if outside(&now) != outside(&old) {
        return Err(format!("{what}: nodes outside the paragraphs changed"));
    }
    Ok(true)
}

/// **Insert a described node**: writing the block `spec` describes, spelled
/// by `projector`, as child `index` of `parent` either is refused
/// (`Ok(false)`, nothing changes) or succeeds (`Ok(true)`) and then
///
/// - the new block means exactly what `spec` says,
/// - the tree is what a fresh embed gives, and every existing node keeps its
///   ID, kind and order,
/// - the block is child `index` of `parent`,
/// - and deleting it again (where the document allows it) restores the
///   document's meaning.
pub fn insert_node<E: Embed>(
    session: &mut Session<E>,
    parent: Id,
    index: usize,
    spec: &crate::Spec,
    projector: &impl crate::Project,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let meaning = session.tree().semantic(&before);
    let old = named(session);
    let what = format!("Insert node {:?} at {index} of {parent:?}", spec.kind);

    let new = match session.insert_node(parent, index, spec, projector) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused insert changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(new) => new,
    };

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let node = session
        .node(new)
        .ok_or_else(|| format!("{what}: the new block is gone"))?;
    let wanted = spec.to_tree();
    let want = wanted.semantic_subtree("", wanted.node(wanted.root()).children[0]);
    if session.tree().semantic_subtree(session.flush(), node) != want {
        return Err(format!(
            "{what}: the spelling {:?} does not mean what the spec says",
            session.text(new).unwrap_or("?")
        ));
    }
    let had = ids_of(&old);
    let kept: Vec<_> = named(session)
        .into_iter()
        .filter(|(id, _)| had.contains(id))
        .collect();
    if kept != old {
        return Err(format!(
            "{what}: existing nodes were renamed, lost or reordered"
        ));
    }
    let container = session
        .node(parent)
        .ok_or_else(|| format!("{what}: the container is gone"))?;
    if session.tree().node(container).children.get(index) != Some(&node) {
        return Err(format!("{what}: the block is not at the requested place"));
    }
    match session.delete(new) {
        Ok(()) => {
            if session.tree().semantic(session.flush()) != meaning {
                return Err(format!("{what}: deleting it did not restore the meaning"));
            }
        }
        Err(e) if is_refusal(&e) => {}
        Err(e) => return Err(format!("{what}: undoing: {e:?}")),
    }
    Ok(true)
}

/// Whether any text run under `id` holds a line break (so a retype that joins
/// lines can't be undone exactly).
fn has_line_break<E: Embed>(session: &Session<E>, id: Id) -> bool {
    let Some(start) = session.node(id) else {
        return false;
    };
    let tree = session.tree();
    let mut stack = vec![start];
    while let Some(n) = stack.pop() {
        let node = tree.node(n);
        if node.kind == Kind::Text && node.attrs.get("value").is_some_and(|v| v.contains('\n')) {
            return true;
        }
        stack.extend(&node.children);
    }
    false
}

/// **Retype**: turning the block `id` names into another kind either is
/// refused (`Ok(false)`, nothing changes) or succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives,
/// - the returned block is the requested kind (a section of the right level,
///   or a paragraph) and the old ID is retired, as an ID never changes kind,
/// - every other node keeps its ID and kind, except a heading's title node,
///   which goes with it; so the text inside keeps its IDs,
/// - the heading's title and the paragraph hold the same words,
/// - and, when no line was joined, retyping back restores the document's
///   meaning exactly.
pub fn retype<E: Embed>(
    session: &mut Session<E>,
    id: Id,
    to: crate::Retype,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let meaning = session.tree().semantic(&before);
    let old = named(session);
    let old_node = session
        .node(id)
        .ok_or_else(|| "Retype: unknown ID".to_owned())?;
    let old_kind = session.tree().node(old_node).kind.clone();
    let title_id = (old_kind != Kind::Paragraph)
        .then(|| session.tree().node(old_node).children.first().copied())
        .flatten()
        .map(|t| session.id(t));
    let said = match (&old_kind, title_id) {
        (Kind::Paragraph, _) => words(session, id),
        (_, Some(title)) => words(session, title),
        _ => String::new(),
    };
    let joined_lines = match title_id {
        Some(title) => has_line_break(session, title),
        None => session.text(id).is_ok_and(|t| t.trim().contains('\n')),
    };
    let what = format!("Retype {old_kind:?} {id:?} to {to:?}");

    let new = match session.retype(id, to) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused retype changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(new) => new,
    };

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let node = session
        .node(new)
        .ok_or_else(|| format!("{what}: the new block is gone"))?;
    let kind = session.tree().node(node).kind.clone();
    let wanted = match to {
        crate::Retype::Heading { level } => Kind::Section { level },
        crate::Retype::Paragraph => Kind::Paragraph,
    };
    if kind != wanted {
        return Err(format!("{what}: the new block is {kind:?}, not {wanted:?}"));
    }
    if session.node(id).is_some() {
        return Err(format!("{what}: the old ID outlived its kind"));
    }
    let gone: Vec<Id> = [id].into_iter().chain(title_id).collect();
    let had = ids_of(&old);
    let kept: Vec<_> = named(session)
        .into_iter()
        .filter(|(i, _)| had.contains(i))
        .collect();
    let expect: Vec<_> = old
        .iter()
        .filter(|(i, _)| !gone.contains(i))
        .cloned()
        .collect();
    if kept != expect {
        return Err(format!(
            "{what}: other nodes were renamed, lost or reordered"
        ));
    }
    let now = match to {
        crate::Retype::Heading { .. } => {
            let title = session.tree().node(node).children[0];
            words(session, session.id(title))
        }
        crate::Retype::Paragraph => words(session, new),
    };
    if now != said {
        return Err(format!("{what}: the words changed"));
    }
    if joined_lines {
        return Ok(true);
    }
    let back = match (&old_kind, to) {
        (Kind::Paragraph, _) => crate::Retype::Paragraph,
        (Kind::Section { level }, _) => crate::Retype::Heading { level: *level },
        _ => return Ok(true),
    };
    match session.retype(new, back) {
        Ok(_) => {
            if session.tree().semantic(session.flush()) != meaning {
                return Err(format!("{what}: retyping back did not restore the meaning"));
            }
        }
        Err(e) if is_refusal(&e) => {}
        Err(e) => return Err(format!("{what}: undoing: {e:?}")),
    }
    Ok(true)
}

/// The IDs of everything that isn't a section or inside a title, in document
/// order: the blocks and what is inside them.
fn content_order<E: Embed>(session: &Session<E>) -> Vec<Id> {
    let tree = session.tree();
    let mut out = Vec::new();
    let mut stack = vec![tree.root()];
    while let Some(n) = stack.pop() {
        let node = tree.node(n);
        match node.kind {
            Kind::Title => continue,
            Kind::Section { .. } => {}
            _ => out.push(session.id(n)),
        }
        stack.extend(node.children.iter().rev());
    }
    out
}

/// **Shift a heading**: moving the heading of the section `id` names past
/// `by` blocks either is refused (`Ok(false)`, nothing changes) or succeeds
/// (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives,
/// - every node keeps its ID and kind (nothing is created or destroyed),
/// - the blocks and their contents are in the same order in the document, with
///   only the headings moved among them,
/// - and shifting back by `-by` restores the document's meaning.
pub fn shift_heading<E: Embed>(
    session: &mut Session<E>,
    id: Id,
    by: isize,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let meaning = session.tree().semantic(&before);
    let old = named(session);
    let order = content_order(session);
    let what = format!("Shift heading {id:?} by {by}");

    match session.shift_heading(id, by) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused shift changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let (mut a, mut b) = (old.clone(), named(session));
    a.sort_by_key(|(i, _)| *i);
    b.sort_by_key(|(i, _)| *i);
    if a != b {
        return Err(format!("{what}: nodes were created, destroyed or renamed"));
    }
    if content_order(session) != order {
        return Err(format!("{what}: the blocks changed order"));
    }
    if by != 0 {
        match session.shift_heading(id, -by) {
            Ok(()) => {
                if session.tree().semantic(session.flush()) != meaning {
                    return Err(format!("{what}: shifting back did not restore the meaning"));
                }
            }
            Err(e) if is_refusal(&e) => {}
            Err(e) => return Err(format!("{what}: undoing: {e:?}")),
        }
    }
    Ok(true)
}

/// Kinds with a section's level taken out: moving a section changes the
/// levels of the headings in it, and nothing else about their kind.
fn named_without_levels<E: Embed>(session: &Session<E>) -> Vec<(Id, Kind)> {
    named(session)
        .into_iter()
        .map(|(id, kind)| match kind {
            Kind::Section { .. } => (id, Kind::Section { level: 0 }),
            other => (id, other),
        })
        .collect()
}

/// **Section out and in**: taking the section `id` out of its parent
/// (`out`), or putting it into the section after it, either is refused
/// (`Ok(false)`, nothing changes) or succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives, and no node is created, destroyed
///   or renamed (the levels of headings change, nothing else),
/// - the section sits where it should: out, directly above its old parent in
///   that parent's parent; in, as the first subsection of the section that
///   followed it,
/// - every heading in the moved subtree changed level by the same amount, and
///   no other heading changed.
pub fn section_move<E: Embed>(session: &mut Session<E>, id: Id, out: bool) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named_without_levels(session);
    let node = session
        .node(id)
        .ok_or_else(|| "Section move: unknown ID".to_owned())?;
    let parent = session.tree().parent(node);
    let siblings: Vec<Id> = parent
        .map(|p| {
            session
                .tree()
                .node(p)
                .children
                .iter()
                .map(|&c| session.id(c))
                .collect()
        })
        .unwrap_or_default();
    let at = siblings.iter().position(|&s| s == id).unwrap_or(0);
    let old_parent = parent.map(|p| session.id(p));
    let old_grandparent = parent
        .and_then(|p| session.tree().parent(p))
        .map(|g| session.id(g));
    let next = siblings.get(at + 1).copied();
    let levels = |session: &Session<E>| -> Vec<(Id, usize)> {
        session
            .tree()
            .preorder()
            .into_iter()
            .filter_map(|n| match session.tree().node(n).kind {
                Kind::Section { level } => Some((session.id(n), level)),
                _ => None,
            })
            .collect()
    };
    let level_before = levels(session);
    let inside: Vec<Id> = {
        let mut ids = vec![id];
        ids.extend(below(session, id));
        ids
    };
    let what = format!("Section {} {id:?}", if out { "out" } else { "in" });

    let result = if out {
        session.section_out(id)
    } else {
        session.section_in(id)
    };
    match result {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused move changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let (mut a, mut b) = (old, named_without_levels(session));
    a.sort_by_key(|(i, _)| *i);
    b.sort_by_key(|(i, _)| *i);
    if a != b {
        return Err(format!("{what}: nodes were created, destroyed or renamed"));
    }
    let moved = session
        .node(id)
        .ok_or_else(|| format!("{what}: the section is gone"))?;
    let new_parent = session.tree().parent(moved).map(|p| session.id(p));
    if out {
        let g = session.node(old_grandparent.ok_or_else(|| format!("{what}: no grandparent"))?);
        let g = g.ok_or_else(|| format!("{what}: the grandparent is gone"))?;
        let kids = &session.tree().node(g).children;
        let me = kids.iter().position(|&k| session.id(k) == id);
        let next_is_old_parent =
            me.and_then(|m| kids.get(m + 1)).map(|&k| session.id(k)) == old_parent;
        if new_parent != old_grandparent || !next_is_old_parent {
            return Err(format!("{what}: not directly above its old parent"));
        }
    } else {
        let target = next.ok_or_else(|| format!("{what}: nothing followed it"))?;
        let t = session
            .node(target)
            .ok_or_else(|| format!("{what}: the new parent is gone"))?;
        let held = &session.tree().node(t).children;
        let first_section = held
            .iter()
            .position(|&c| matches!(session.tree().node(c).kind, Kind::Section { .. }));
        let at_front = first_section.is_some_and(|i| session.id(held[i]) == id);
        if new_parent != Some(target) || !at_front {
            return Err(format!(
                "{what}: not the first subsection of the next section"
            ));
        }
    }
    // The headings in it moved by one amount; no others moved.
    let after = levels(session);
    let level_of = |v: &[(Id, usize)], i: Id| v.iter().find(|(x, _)| *x == i).map(|(_, l)| *l);
    let delta = level_of(&after, id)
        .zip(level_of(&level_before, id))
        .map(|(n, o)| n as isize - o as isize);
    for (i, was) in &level_before {
        let now = level_of(&after, *i);
        let want = if inside.contains(i) {
            delta.map(|d| (*was as isize + d) as usize)
        } else {
            Some(*was)
        };
        if now != want {
            return Err(format!("{what}: a heading changed level it shouldn't have"));
        }
    }
    Ok(true)
}

/// **Section placed**: moving the section `id` names to be child `index` of
/// `parent` (the document or a section) either is refused (`Ok(false)`,
/// nothing changes) or succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives, and no node is created, destroyed
///   or renamed (only the levels of headings change),
/// - the section is child `index` of `parent`, one level below it,
/// - every heading in the moved subtree changed level by the same amount, and
///   no other heading changed.
pub fn section_place<E: Embed>(
    session: &mut Session<E>,
    id: Id,
    parent: Id,
    index: usize,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named_without_levels(session);
    let what = format!("Place section {id:?} in {parent:?} at {index}");
    let levels = |session: &Session<E>| -> Vec<(Id, usize)> {
        session
            .tree()
            .preorder()
            .into_iter()
            .filter_map(|n| match session.tree().node(n).kind {
                Kind::Section { level } => Some((session.id(n), level)),
                _ => None,
            })
            .collect()
    };
    let level_before = levels(session);
    let inside: Vec<Id> = {
        let mut ids = vec![id];
        ids.extend(below(session, id));
        ids
    };

    match session.move_block(id, parent, index) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused move changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let (mut a, mut b) = (old, named_without_levels(session));
    a.sort_by_key(|(i, _)| *i);
    b.sort_by_key(|(i, _)| *i);
    if a != b {
        return Err(format!("{what}: nodes were created, destroyed or renamed"));
    }
    let moved = session
        .node(id)
        .ok_or_else(|| format!("{what}: the section is gone"))?;
    let tree = session.tree();
    let home = tree.parent(moved).map(|p| session.id(p));
    let at = home
        .and_then(|h| session.node(h))
        .and_then(|h| tree.node(h).children.iter().position(|&c| c == moved));
    if home != Some(parent) || at != Some(index) {
        return Err(format!("{what}: it landed at {home:?} / {at:?}"));
    }
    // The headings in it moved by one amount, to the level its place gives
    // it; no others moved.
    let after = levels(session);
    let level_of = |v: &[(Id, usize)], i: Id| v.iter().find(|(x, _)| *x == i).map(|(_, l)| *l);
    let parent_level = match session.node(parent).map(|p| &tree.node(p).kind) {
        Some(Kind::Section { level }) => *level,
        _ => 0,
    };
    if level_of(&after, id) != Some(parent_level + 1) {
        return Err(format!("{what}: it is not one level below its parent"));
    }
    let delta = level_of(&after, id)
        .zip(level_of(&level_before, id))
        .map(|(n, o)| n as isize - o as isize);
    for (i, was) in &level_before {
        let now = level_of(&after, *i);
        let want = if inside.contains(i) {
            delta.map(|d| (*was as isize + d) as usize)
        } else {
            Some(*was)
        };
        if now != want {
            return Err(format!("{what}: a heading changed level it shouldn't have"));
        }
    }
    Ok(true)
}

/// The numbers an ordered list's markers show, if every one has digits.
fn marker_numbers<E: Embed>(session: &Session<E>, list: Id) -> Option<Vec<u64>> {
    let node = session.node(list)?;
    let tree = session.tree();
    if tree.node(node).kind != Kind::OrderedList {
        return None;
    }
    tree.node(node)
        .children
        .iter()
        .map(|&item| {
            let start = tree.node(item).extent().start;
            let end = tree
                .node(item)
                .children
                .first()
                .map(|&c| tree.node(c).extent().start)?;
            let marker = session.flush().get(start..end.max(start))?;
            let digits: String = marker
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(char::is_ascii_digit)
                .collect();
            digits.parse().ok()
        })
        .collect()
}

/// The lists that count up by one from their first number, by ID.
fn counted_lists<E: Embed>(session: &Session<E>) -> Vec<(Id, u64)> {
    session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .filter_map(|id| {
            let numbers = marker_numbers(session, id)?;
            let first = *numbers.first()?;
            numbers
                .iter()
                .enumerate()
                .all(|(i, &n)| n == first + i as u64)
                .then_some((id, first))
        })
        .collect()
}

/// Numbered lists that counted up by one still do, from the same number.
fn still_counted<E: Embed>(
    session: &Session<E>,
    counted: &[(Id, u64)],
    what: &str,
) -> Result<(), String> {
    for (list, first) in counted {
        if session.node(*list).is_none() {
            continue;
        }
        let numbers = marker_numbers(session, *list).unwrap_or_default();
        if !numbers
            .iter()
            .enumerate()
            .all(|(i, &n)| n == first + i as u64)
        {
            return Err(format!(
                "{what}: a numbered list lost its count: {numbers:?} from {first}"
            ));
        }
    }
    Ok(())
}

/// **Move with conversion**: moving the block `id` names to child `index` of
/// `parent`, where the move turns a block into an item, an item into blocks,
/// or an item into an item, either is refused (`Ok(false)`, nothing changes)
/// or succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives,
/// - every node keeps its ID and kind, except the item that dissolves and a
///   list it leaves empty, and at most one new node (the item that wraps a
///   block) appears,
/// - what moved is where it was sent: a block as the content of an item that is
///   child `index` of the list; an item as child `index` of the list; the
///   blocks of a dissolved item as children of `parent` from `index` on.
pub fn move_convert<E: Embed>(
    session: &mut Session<E>,
    id: Id,
    parent: Id,
    index: usize,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let counted = counted_lists(session);
    let node = session
        .node(id)
        .ok_or_else(|| "Move: unknown ID".to_owned())?;
    let was_item = session.tree().node(node).kind == Kind::ListItem;
    let held: Vec<Id> = session
        .tree()
        .node(node)
        .children
        .iter()
        .map(|&c| session.id(c))
        .collect();
    let old_parent = session.tree().parent(node).map(|p| session.id(p));
    let into_list = session.node(parent).is_some_and(|p| {
        matches!(
            session.tree().node(p).kind,
            Kind::BulletList | Kind::OrderedList
        )
    });
    let what = format!("Move {id:?} to {index} of {parent:?}");

    match session.move_block(id, parent, index) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused move changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    still_counted(session, &counted, &what)?;
    let now = named(session);
    let gone: Vec<&(Id, Kind)> = old
        .iter()
        .filter(|(i, _)| session.node(*i).is_none())
        .collect();
    let allowed = |(i, kind): &(Id, Kind)| {
        (was_item && !into_list && *i == id)
            || (*kind == Kind::BulletList || *kind == Kind::OrderedList) && Some(*i) == old_parent
    };
    if let Some(lost) = gone.iter().find(|g| !allowed(g)) {
        return Err(format!("{what}: {:?} was destroyed", lost.1));
    }
    let had = ids_of(&old);
    let created: Vec<&(Id, Kind)> = now.iter().filter(|(i, _)| !had.contains(i)).collect();
    if created.len() > usize::from(!was_item && into_list)
        || created.iter().any(|(_, k)| *k != Kind::ListItem)
    {
        return Err(format!("{what}: unexpected new nodes {created:?}"));
    }
    for (i, kind) in &old {
        if let Some(n) = session.node(*i)
            && session.tree().node(n).kind != *kind
        {
            return Err(format!("{what}: {kind:?} changed kind"));
        }
    }
    // Where it landed.
    let p = session
        .node(parent)
        .ok_or_else(|| format!("{what}: the destination is gone"))?;
    let kids: Vec<Id> = session
        .tree()
        .node(p)
        .children
        .iter()
        .map(|&c| session.id(c))
        .collect();
    let landed = match (was_item, into_list) {
        (_, true) if was_item => kids.get(index) == Some(&id),
        (_, true) => {
            let item = kids.get(index).and_then(|&i| session.node(i));
            item.is_some_and(|it| {
                session.tree().node(it).kind == Kind::ListItem
                    && session
                        .tree()
                        .node(it)
                        .children
                        .first()
                        .map(|&c| session.id(c))
                        == Some(id)
            })
        }
        (true, false) => kids.get(index..index + held.len()) == Some(held.as_slice()),
        (false, false) => kids.get(index) == Some(&id),
    };
    if !landed {
        return Err(format!("{what}: it is not where it was sent"));
    }
    Ok(true)
}

/// **Enclose**: wrapping the neighbouring blocks `ids` in a quote, an item
/// or a list either is refused (`Ok(false)`, nothing changes) or succeeds
/// (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives,
/// - every existing node keeps its ID and kind, and exactly the wrapper
///   nodes are new (a quote; a list and an item; a list and an item for each
///   block),
/// - the returned ID is the outermost wrapper, in the place the blocks were,
///   and each block sits inside it, in order.
pub fn enclose<E: Embed>(
    session: &mut Session<E>,
    ids: &[Id],
    with: Enclose,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let what = format!("Enclose {ids:?} as {with:?}");
    let place = ids
        .first()
        .and_then(|&i| session.node(i))
        .and_then(|n| session.tree().parent(n))
        .and_then(|p| {
            let at = session
                .tree()
                .node(p)
                .children
                .iter()
                .position(|&c| Some(c) == session.node(ids[0]))?;
            Some((session.id(p), at))
        });

    let outer = match session.enclose(ids, with) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused enclose changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(id) => id,
    };

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    for (i, kind) in &old {
        let n = session
            .node(*i)
            .ok_or_else(|| format!("{what}: {kind:?} was destroyed"))?;
        if session.tree().node(n).kind != *kind {
            return Err(format!("{what}: {kind:?} changed kind"));
        }
    }
    let had = ids_of(&old);
    let made = named(session)
        .into_iter()
        .filter(|(i, _)| !had.contains(i))
        .count();
    let wanted = match with {
        Enclose::Quote => 1,
        Enclose::Item => 2,
        Enclose::List => 1 + ids.len(),
    };
    if made != wanted {
        return Err(format!("{what}: {made} new nodes, expected {wanted}"));
    }
    let o = session
        .node(outer)
        .ok_or_else(|| format!("{what}: the wrapper has no node"))?;
    let (parent, at) = place.ok_or_else(|| format!("{what}: no place"))?;
    let p = session
        .node(parent)
        .ok_or_else(|| format!("{what}: the container is gone"))?;
    if session.tree().node(p).children.get(at) != Some(&o) {
        return Err(format!("{what}: the wrapper is not where the blocks were"));
    }
    // Each block is a descendant of the wrapper, in order.
    let inside: Vec<Id> = {
        let mut order = vec![];
        let mut stack = vec![o];
        while let Some(n) = stack.pop() {
            order.push(session.id(n));
            stack.extend(session.tree().node(n).children.iter().rev());
        }
        order
    };
    let positions: Vec<Option<usize>> = ids
        .iter()
        .map(|i| inside.iter().position(|x| x == i))
        .collect();
    if positions.iter().any(Option::is_none) || !positions.windows(2).all(|w| w[0] < w[1]) {
        return Err(format!("{what}: the blocks are not inside, in order"));
    }
    Ok(true)
}

/// **Enclose as section**: putting the neighbouring blocks `ids` under a new
/// heading `title` either is refused (`Ok(false)`, nothing changes) or
/// succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives,
/// - every existing node keeps its ID and kind, and exactly a section, its
///   title and the title's text are new,
/// - the returned section sits where the blocks were, and its content is
///   exactly those blocks, in order (nothing else was pulled in).
pub fn enclose_section<E: Embed>(
    session: &mut Session<E>,
    ids: &[Id],
    title: &str,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let what = format!("Enclose {ids:?} as section {title:?}");
    let place = ids
        .first()
        .and_then(|&i| session.node(i))
        .and_then(|n| session.tree().parent(n).map(|p| (p, n)))
        .and_then(|(p, n)| {
            let at = session
                .tree()
                .node(p)
                .children
                .iter()
                .position(|&c| c == n)?;
            Some((session.id(p), at))
        });

    let section = match session.enclose_section(ids, title) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused enclose changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(id) => id,
    };

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    for (i, kind) in &old {
        let n = session
            .node(*i)
            .ok_or_else(|| format!("{what}: {kind:?} was destroyed"))?;
        if session.tree().node(n).kind != *kind {
            return Err(format!("{what}: {kind:?} changed kind"));
        }
    }
    let had = ids_of(&old);
    let made = named(session)
        .into_iter()
        .filter(|(i, _)| !had.contains(i))
        .count();
    if made != 3 {
        return Err(format!("{what}: {made} new nodes, expected 3"));
    }
    let s = session
        .node(section)
        .ok_or_else(|| format!("{what}: the section has no node"))?;
    if !matches!(session.tree().node(s).kind, Kind::Section { .. }) {
        return Err(format!("{what}: the new node is not a section"));
    }
    let (parent, at) = place.ok_or_else(|| format!("{what}: no place"))?;
    let p = session
        .node(parent)
        .ok_or_else(|| format!("{what}: the container is gone"))?;
    if session.tree().node(p).children.get(at) != Some(&s) {
        return Err(format!("{what}: the section is not where the blocks were"));
    }
    let content: Vec<Id> = session
        .tree()
        .node(s)
        .children
        .iter()
        .skip(1)
        .map(|&c| session.id(c))
        .collect();
    if content != ids {
        return Err(format!(
            "{what}: the section holds {content:?}, not the blocks"
        ));
    }
    Ok(true)
}

/// **Insert a section**: adding a section `title` as child `index` of the
/// container `parent` either is refused (`Ok(false)`, nothing changes) or
/// succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives,
/// - every existing node keeps its ID and kind, and exactly a section, its
///   title and the title's text are new,
/// - the section is child `index` of `parent` and holds only its title.
pub fn insert_section<E: Embed>(
    session: &mut Session<E>,
    parent: Id,
    index: usize,
    title: &str,
) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let what = format!("Insert section {title:?} at {index} of {parent:?}");

    let section = match session.insert_section(parent, index, title) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused insert changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(id) => id,
    };

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    for (i, kind) in &old {
        let n = session
            .node(*i)
            .ok_or_else(|| format!("{what}: {kind:?} was destroyed"))?;
        if session.tree().node(n).kind != *kind {
            return Err(format!("{what}: {kind:?} changed kind"));
        }
    }
    let had = ids_of(&old);
    let made = named(session)
        .into_iter()
        .filter(|(i, _)| !had.contains(i))
        .count();
    if made != 3 {
        return Err(format!("{what}: {made} new nodes, expected 3"));
    }
    let s = session
        .node(section)
        .ok_or_else(|| format!("{what}: the section has no node"))?;
    if !matches!(session.tree().node(s).kind, Kind::Section { .. }) {
        return Err(format!("{what}: the new node is not a section"));
    }
    let p = session
        .node(parent)
        .ok_or_else(|| format!("{what}: the container is gone"))?;
    if session.tree().node(p).children.get(index) != Some(&s) {
        return Err(format!("{what}: the section is not at child {index}"));
    }
    if session.tree().node(s).children.len() != 1 {
        return Err(format!("{what}: the new section holds more than its title"));
    }
    Ok(true)
}

/// **Nest and unnest an item**: `Session::nest_item` (or, with `out`,
/// `Session::unnest_item`) on the item `id` either is refused (`Ok(false)`,
/// nothing changes) or succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives, and numbered lists still count,
/// - every node keeps its ID and kind, in the same reading order, except that
///   one list may be created (nesting into an item with no list) or one
///   emptied list may vanish (un-nesting a lone item),
/// - the item sits where it was sent: as the last item of a list that ends
///   the item before it (nest), or as the sibling just after the item it was
///   in (unnest),
/// - when an item comes out, the items that followed it in its list are now
///   inside it.
pub fn nest_item<E: Embed>(session: &mut Session<E>, id: Id, out: bool) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let counted = counted_lists(session);
    let what = format!("{} {id:?}", if out { "Unnest" } else { "Nest" });
    let tree = session.tree();
    let item = session
        .node(id)
        .ok_or_else(|| format!("{what}: unknown ID"))?;
    // The item it is in, or the item before it, as it is now.
    let anchor = if out {
        tree.parent(item)
            .and_then(|l| tree.parent(l))
            .map(|h| session.id(h))
    } else {
        tree.parent(item).and_then(|l| {
            let kids = &tree.node(l).children;
            let at = kids.iter().position(|&k| k == item)?;
            at.checked_sub(1).map(|i| session.id(kids[i]))
        })
    };

    // The items after this one in its list, which come out with it.
    let followers: Vec<Id> = if out {
        tree.parent(item)
            .map(|l| {
                let kids = &tree.node(l).children;
                let at = kids.iter().position(|&k| k == item).map_or(0, |i| i + 1);
                kids[at..].iter().map(|&k| session.id(k)).collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let result = if out {
        session.unnest_item(id)
    } else {
        session.nest_item(id)
    };
    match result {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused change altered the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    still_counted(session, &counted, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let now = named(session);
    let kept: Vec<&(Id, Kind)> = old
        .iter()
        .filter(|(i, _)| session.node(*i).is_some())
        .collect();
    let gone = old.len() - kept.len();
    let had = ids_of(&old);
    let created: Vec<&(Id, Kind)> = now.iter().filter(|(i, _)| !had.contains(i)).collect();
    let is_list = |k: &Kind| matches!(k, Kind::BulletList | Kind::OrderedList);
    if gone > 1
        || old
            .iter()
            .any(|(i, k)| session.node(*i).is_none() && !is_list(k))
        || created.len() > 1
        || created.iter().any(|(_, k)| !is_list(k))
    {
        return Err(format!("{what}: nodes were created or destroyed"));
    }
    let survivors: Vec<Id> = now
        .iter()
        .map(|(i, _)| *i)
        .filter(|i| had.contains(i))
        .collect();
    if survivors != kept.iter().map(|(i, _)| *i).collect::<Vec<_>>() {
        return Err(format!("{what}: the reading order changed"));
    }
    if kept.iter().any(|(i, k)| {
        session
            .node(*i)
            .is_some_and(|n| session.tree().node(n).kind != *k)
    }) {
        return Err(format!("{what}: a node changed kind"));
    }
    // Where the item landed.
    let item = session
        .node(id)
        .ok_or_else(|| format!("{what}: the item is gone"))?;
    let anchor = anchor
        .and_then(|a| session.node(a))
        .ok_or_else(|| format!("{what}: no anchor"))?;
    let tree = session.tree();
    let list = tree
        .parent(item)
        .ok_or_else(|| format!("{what}: no list"))?;
    let landed = if out {
        let kids = &tree.node(list).children;
        tree.parent(anchor) == Some(list)
            && kids
                .iter()
                .position(|&k| k == anchor)
                .map(|i| kids.get(i + 1))
                == Some(Some(&item))
    } else {
        tree.parent(list) == Some(anchor) && tree.node(list).children.last() == Some(&item)
    };
    if !landed {
        return Err(format!("{what}: the item is not where it was sent"));
    }
    for follower in followers {
        let node = session
            .node(follower)
            .ok_or_else(|| format!("{what}: a following item is gone"))?;
        let mut up = session.tree().parent(node);
        while up.is_some_and(|u| u != item) {
            up = up.and_then(|u| session.tree().parent(u));
        }
        if up.is_none() {
            return Err(format!("{what}: a following item did not come along"));
        }
    }
    Ok(true)
}

/// The links that go by a heading's words, and what they hold.
fn led_to_headings<E: Embed>(session: &Session<E>) -> std::collections::HashSet<Id> {
    let tree = session.tree();
    let headings: Vec<String> = tree.heading_names().iter().map(|h| link_key(h)).collect();
    let mut out = std::collections::HashSet::new();
    for id in tree.preorder() {
        let node = tree.node(id);
        let by = node.attrs.get("reference");
        if by.is_some_and(|name| headings.contains(&link_key(name))) {
            out.insert(session.id(id));
            out.extend(node.children.iter().map(|&child| session.id(child)));
        }
    }
    out
}

/// **Dissolve**: unwrapping the quote, list or section `id` names either is
/// refused (`Ok(false)`, nothing changes) or succeeds (`Ok(true)`) and then
///
/// - the tree is what a fresh embed gives,
/// - nothing is created, and what is destroyed is the container alone (for a
///   list also its items, for a section also its title): every other node
///   keeps its ID and kind, in the same reading order,
/// - what the container held is now in its parent, in order, where the
///   container was.
pub fn dissolve<E: Embed>(session: &mut Session<E>, id: Id) -> Result<bool, String> {
    let before = session.flush().to_owned();
    let outline = session.tree().outline();
    let old = named(session);
    let what = format!("Dissolve {id:?}");
    let target = session
        .node(id)
        .ok_or_else(|| format!("{what}: unknown ID"))?;
    let tree = session.tree();
    let kind = tree.node(target).kind.clone();
    let parent = tree.parent(target).map(|p| session.id(p));
    let at = tree
        .parent(target)
        .and_then(|p| tree.node(p).children.iter().position(|&c| c == target));
    // What goes, and what should land in the parent in the container's place.
    let mut goes = vec![id];
    let mut held: Vec<Id> = Vec::new();
    match kind {
        Kind::BulletList | Kind::OrderedList => {
            for &item in &tree.node(target).children {
                goes.push(session.id(item));
                held.extend(tree.node(item).children.iter().map(|&c| session.id(c)));
            }
        }
        Kind::Section { .. } => {
            let kids = &tree.node(target).children;
            if let Some(&title) = kids.first() {
                let mut stack = vec![title];
                while let Some(n) = stack.pop() {
                    goes.push(session.id(n));
                    stack.extend(tree.node(n).children.iter());
                }
            }
            held.extend(kids.iter().skip(1).map(|&c| session.id(c)));
        }
        _ => held.extend(tree.node(target).children.iter().map(|&c| session.id(c))),
    }

    match session.dissolve(id) {
        Err(e) if is_refusal(&e) => {
            if session.flush() != before || session.tree().outline() != outline {
                return Err(format!("{what}: a refused dissolve changed the document"));
            }
            return Ok(false);
        }
        Err(e) => return Err(format!("{what}: {e:?}")),
        Ok(()) => {}
    }

    coherent(session, &what)?;
    let fresh = session.embedder().embed(session.flush());
    if session.tree().outline() != fresh.outline() {
        return Err(format!("{what}: the tree is not what a fresh embed gives"));
    }
    let now = named(session);
    let had = ids_of(&old);
    let led = led_to_headings(session);
    if let Some((_, k)) = now
        .iter()
        .find(|(i, _)| !had.contains(i) && !led.contains(i))
    {
        return Err(format!("{what}: a {k:?} was created"));
    }
    for (i, k) in &old {
        match session.node(*i) {
            None if goes.contains(i) => {}
            // A reference that led nowhere is a link once the heading that had
            // its words too is gone.
            None if !led.is_empty() && matches!(k, Kind::Opaque { .. }) => {}
            None => return Err(format!("{what}: {k:?} was destroyed")),
            Some(n) if goes.contains(i) => {
                return Err(format!(
                    "{what}: {:?} should have gone",
                    session.tree().node(n).kind
                ));
            }
            Some(n) if session.tree().node(n).kind != *k => {
                return Err(format!("{what}: {k:?} changed kind"));
            }
            Some(_) => {}
        }
    }
    let survivors: Vec<Id> = now
        .iter()
        .map(|(i, _)| *i)
        .filter(|i| !goes.contains(i) && had.contains(i))
        .collect();
    let expected_order: Vec<Id> = old
        .iter()
        .map(|(i, _)| *i)
        .filter(|i| !goes.contains(i) && session.node(*i).is_some())
        .collect();
    if survivors != expected_order {
        return Err(format!("{what}: the reading order changed"));
    }
    let (Some(parent), Some(at)) = (parent, at) else {
        return Err(format!("{what}: no place"));
    };
    let p = session
        .node(parent)
        .ok_or_else(|| format!("{what}: the parent is gone"))?;
    let kids: Vec<Id> = session
        .tree()
        .node(p)
        .children
        .iter()
        .map(|&c| session.id(c))
        .collect();
    if kids.get(at..at + held.len()) != Some(held.as_slice()) {
        return Err(format!("{what}: what it held is not where it was"));
    }
    Ok(true)
}

/// What [`line_endings`] did on one document.
#[derive(Clone, Copy, Debug, Default)]
pub struct Writes {
    /// Operations tried, each on both copies.
    pub tried: usize,
    /// Those that were accepted.
    pub written: usize,
}

type Operation<E> = Box<dyn Fn(&mut Session<E>) -> Result<(), WriteError>>;

/// **Line endings** (README, "Line endings"): a structured write does the same
/// thing to a CRLF document as to the same document with `\n` endings. Both
/// accept it or both refuse it, and the CRLF result is the `\n` result with
/// every line ending made CRLF, so no write adds a bare `\n`.
///
/// `source` must have no carriage return. Each operation is tried on at most
/// `sample` places spread over the document. Snippets to insert are in the
/// caller's `\n` endings, as a program would write them.
pub fn line_endings<E: Embed + Clone + 'static>(
    embedder: &E,
    source: &str,
    snippets: &[&'static str],
    sample: usize,
) -> Result<Writes, String> {
    if source.contains('\r') {
        return Err("line_endings: the source has a carriage return".to_owned());
    }
    let crlf = source.replace('\n', "\r\n");
    let probe = Session::open(embedder.clone(), source.to_owned());
    let other = Session::open(embedder.clone(), crlf.clone());
    let tree = probe.tree();
    let order = tree.preorder();
    let kinds = |s: &Session<E>| -> Vec<Kind> {
        let tree = s.tree();
        tree.preorder()
            .into_iter()
            .map(|n| tree.node(n).kind.clone())
            .collect()
    };
    if kinds(&probe) != kinds(&other) {
        return Err("line_endings: the CRLF copy reads as other blocks".to_owned());
    }
    // Nodes are named by their place in preorder, the same in both copies.
    let places = |wanted: &dyn Fn(&Kind) -> bool| -> Vec<usize> {
        let all: Vec<usize> = (0..order.len())
            .filter(|&i| wanted(&tree.node(order[i]).kind))
            .collect();
        let step = (all.len() / sample.max(1)).max(1);
        all.into_iter().step_by(step).take(sample).collect()
    };
    let id = |s: &Session<E>, at: usize| s.id(s.tree().preorder()[at]);
    let blocks = places(&|k| {
        !matches!(
            k,
            Kind::Document | Kind::Title | Kind::Text | Kind::ListItem
        )
    });
    let containers = places(&|k| {
        matches!(
            k,
            Kind::Document
                | Kind::Section { .. }
                | Kind::BlockQuote
                | Kind::ListItem
                | Kind::Definition
                | Kind::Admonition
        )
    });
    let lists = places(&|k| matches!(k, Kind::BulletList | Kind::OrderedList));
    let items = places(&|k| *k == Kind::ListItem);
    let paragraphs = places(&|k| *k == Kind::Paragraph);
    let sections = places(&|k| matches!(k, Kind::Section { .. }));
    let size = |at: usize| tree.node(order[at]).children.len();

    let mut operations: Vec<(String, Operation<E>)> = Vec::new();
    let mut add = |name: String, op: Operation<E>| operations.push((name, op));
    for &b in blocks.iter().chain(&items) {
        add(format!("delete {b}"), Box::new(move |s| s.delete(id(s, b))));
        for &c in &containers {
            for index in [usize::from(sections.contains(&c)), size(c)] {
                add(
                    format!("move {b} to {c} at {index}"),
                    Box::new(move |s| s.move_block(id(s, b), id(s, c), index)),
                );
            }
        }
        for (name, with) in [
            ("quote", Enclose::Quote),
            ("item", Enclose::Item),
            ("list", Enclose::List),
        ] {
            add(
                format!("enclose {b} in a {name}"),
                Box::new(move |s| s.enclose(&[id(s, b)], with).map(|_| ())),
            );
        }
        add(
            format!("enclose {b} in a section"),
            Box::new(move |s| s.enclose_section(&[id(s, b)], "New").map(|_| ())),
        );
        for &l in &lists {
            add(
                format!("move {b} into list {l}"),
                Box::new(move |s| s.move_block(id(s, b), id(s, l), 0)),
            );
        }
    }
    for &c in containers.iter().chain(&lists) {
        let first = usize::from(sections.contains(&c));
        for (n, &snippet) in snippets.iter().enumerate() {
            for index in [first, size(c)] {
                add(
                    format!("insert snippet {n} into {c} at {index}"),
                    Box::new(move |s| s.insert_source(id(s, c), index, snippet).map(|_| ())),
                );
            }
        }
        let end = size(c);
        add(
            format!("insert a section into {c}"),
            Box::new(move |s| s.insert_section(id(s, c), end, "New").map(|_| ())),
        );
    }
    for &p in &paragraphs {
        // Cut at the first space or line break of the paragraph's own text.
        let text = probe.text(probe.id(order[p])).unwrap_or_default();
        if let Some(at) = text.trim_end().find([' ', '\n']) {
            // In the CRLF copy the paragraph's text is longer by one byte
            // for each line break before the cut.
            let long = at + text[..at].matches('\n').count();
            add(
                format!("split {p} at byte {at}"),
                Box::new(move |s| {
                    let at = if s.flush().contains('\r') { long } else { at };
                    s.split(id(s, p), at)?;
                    Ok(())
                }),
            );
        }
        if p + 1 < order.len() {
            for next in (p + 1..order.len())
                .filter(|&i| tree.node(order[i]).kind == Kind::Paragraph)
                .take(1)
            {
                add(
                    format!("merge {p} and {next}"),
                    Box::new(move |s| s.merge(id(s, p), id(s, next))),
                );
            }
        }
        for level in [1, 3] {
            add(
                format!("retype {p} to heading {level}"),
                Box::new(move |s| s.retype(id(s, p), Retype::Heading { level }).map(|_| ())),
            );
        }
    }
    for &s_at in &sections {
        add(
            format!("retype {s_at} to a paragraph"),
            Box::new(move |s| s.retype(id(s, s_at), Retype::Paragraph).map(|_| ())),
        );
        add(
            format!("section out {s_at}"),
            Box::new(move |s| s.section_out(id(s, s_at))),
        );
        add(
            format!("section in {s_at}"),
            Box::new(move |s| s.section_in(id(s, s_at))),
        );
        for by in [-1, 1] {
            add(
                format!("shift {s_at} by {by}"),
                Box::new(move |s| s.shift_heading(id(s, s_at), by)),
            );
        }
    }
    for &d in blocks.iter().chain(&sections) {
        add(
            format!("dissolve {d}"),
            Box::new(move |s| s.dissolve(id(s, d))),
        );
    }
    for &i in &items {
        add(
            format!("nest {i}"),
            Box::new(move |s| s.nest_item(id(s, i))),
        );
        add(
            format!("unnest {i}"),
            Box::new(move |s| s.unnest_item(id(s, i))),
        );
    }

    let mut done = Writes::default();
    let mut wrong = Vec::new();
    for (name, operation) in &operations {
        let mut plain = probe.clone();
        let mut long = other.clone();
        let (a, b) = (operation(&mut plain), operation(&mut long));
        done.tried += 1;
        match (a, b) {
            (Ok(()), Ok(())) => {
                done.written += 1;
                let want = plain.flush().replace('\n', "\r\n");
                if long.flush() != want {
                    wrong.push(format!("{name}: wrote {:?}", long.flush()));
                }
            }
            (Err(_), Err(_)) => {}
            (a, b) => wrong.push(format!("{name}: `\\n` gave {a:?}, CRLF gave {b:?}")),
        }
    }
    if wrong.is_empty() {
        Ok(done)
    } else {
        Err(format!(
            "line endings: {} of {} operations differ, first:\n{}",
            wrong.len(),
            done.tried,
            wrong
                .iter()
                .take(6)
                .map(|w| w.chars().take(260).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        ))
    }
}
