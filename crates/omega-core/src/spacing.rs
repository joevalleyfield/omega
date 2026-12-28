//! Whether a list is loose or tight, which Ω's meaning doesn't record (README,
//! "A list's spacing across views"). CommonMark shows the difference, so a view
//! in another format keeps it, by reading the source's blank lines.

use crate::{Kind, NodeId, Tree};

/// Whether the line before the one holding byte `at` holds nothing but what
/// `blank` accepts. `false` at the first line, and past the end of `source`.
fn blank_line_before(source: &str, at: usize, blank: fn(char) -> bool) -> bool {
    let Some(head) = source.get(..at) else {
        return false;
    };
    let Some(end) = head.rfind(['\n', '\r']) else {
        return false;
    };
    let before = head[..end].strip_suffix('\r').unwrap_or(&head[..end]);
    let start = before.rfind(['\n', '\r']).map_or(0, |i| i + 1);
    before[start..].chars().all(blank)
}

/// What a blank line may hold in Markdown, quote markers included.
fn markdown_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '>')
}

/// What a blank line may hold in rST: all that Python calls white space.
fn rst_blank(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}

/// Whether the Markdown list `list`, read from `source`, is loose: a blank
/// line between two of its items, or between two blocks of one.
pub fn markdown_loose(tree: &Tree, source: &str, list: NodeId) -> bool {
    let spaced = |&node: &NodeId| {
        let at = tree.node(node).extent().start;
        // An annotation of Ω's own on a block has a blank line after it,
        // which spaces nothing.
        let head = source.get(..at).unwrap_or("").trim_end();
        let line = head.rsplit(['\n', '\r']).next().unwrap_or("");
        let annotated = line.trim_start_matches([' ', '\t', '>']);
        if annotated.starts_with("<!-- omega:") && annotated.ends_with("-->") {
            blank_line_before(source, head.len(), markdown_blank)
        } else {
            blank_line_before(source, at, markdown_blank)
        }
    };
    let items = &tree.node(list).children;
    items.iter().skip(1).any(spaced)
        || items
            .iter()
            .any(|&i| tree.node(i).children.iter().skip(1).any(spaced))
}

/// Whether the rST list `list`, read from `source`, is a loose one: a blank
/// line where rST didn't need one; where it needs every one, what the comment
/// before the list says, or else whether rST shows the list loosely.
pub fn rst_loose(tree: &Tree, source: &str, list: NodeId) -> bool {
    let items = &tree.node(list).children;
    let start = |node: NodeId| tree.node(node).extent().start;
    let mut free = (1..items.len())
        .filter(|&n| !forced_gap(tree, list, n))
        .peekable();
    if free.peek().is_some() {
        return free.any(|n| blank_line_before(source, start(items[n]), rst_blank));
    }
    // The comment stands before the list's first item.
    let head = items
        .first()
        .and_then(|&item| source.get(start(list)..start(item)))
        .unwrap_or("");
    let says = |comment: &str| head.lines().any(|l| l.trim().ends_with(comment));
    if says(".. omega:tight") {
        false
    } else {
        says(".. omega:loose") || loose_by_default(tree, list)
    }
}

/// Whether every item of `list` is a paragraph, such lists, or a paragraph and
/// then such lists: what docutils shows compactly.
fn compact_list(tree: &Tree, list: NodeId) -> bool {
    tree.node(list).children.iter().all(|&item| {
        tree.node(item)
            .children
            .iter()
            .enumerate()
            .all(|(n, &child)| match tree.node(child).kind {
                Kind::Paragraph => n == 0,
                Kind::BulletList | Kind::OrderedList => compact_list(tree, child),
                _ => false,
            })
    })
}

/// Whether `list` would be shown differently loose than tight: it has an item
/// with a paragraph of its own, and more than one item or block.
pub fn spacing_shows(tree: &Tree, list: NodeId) -> bool {
    let items = &tree.node(list).children;
    let blocks = |&item: &NodeId| &tree.node(item).children;
    (items.len() > 1 || items.iter().any(|i| blocks(i).len() > 1))
        && items
            .iter()
            .flat_map(blocks)
            .any(|&c| tree.node(c).kind == Kind::Paragraph)
}

/// Whether a list whose blank lines say nothing is read as loose: rST would
/// not show it compactly, and it shows.
pub fn loose_by_default(tree: &Tree, list: NodeId) -> bool {
    spacing_shows(tree, list) && !compact_list(tree, list)
}

/// Whether rST needs a blank line between items `n - 1` and `n` of `list`,
/// however the list is spaced: the first ends in an indented block, or the
/// second is an empty numbered item, which docutils takes for text otherwise.
pub fn forced_gap(tree: &Tree, list: NodeId, n: usize) -> bool {
    let items = &tree.node(list).children;
    if tree.node(list).kind == Kind::OrderedList && tree.node(items[n]).children.is_empty() {
        return true;
    }
    let Some(&last) = tree.node(items[n - 1]).children.last() else {
        return false;
    };
    let node = tree.node(last);
    // A displayed equation in a paragraph is a directive in rST, and so is an
    // image that is the paragraph.
    node.kind != Kind::Paragraph
        || tree.sole_image(last).is_some()
        || node
            .children
            .iter()
            .any(|&c| tree.node(c).attrs.contains_key("display"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_line_is_found_before_a_line() {
        let source = "- a\n\n- b\n- c\r\n>\r\n> - d\n";
        let before =
            |text: &str| blank_line_before(source, source.find(text).unwrap(), markdown_blank);
        assert!(!before("- a"));
        assert!(before("- b"));
        assert!(!before("- c"));
        assert!(before("> - d"));
        assert!(!blank_line_before("", 7, markdown_blank));
        // docutils reads a line of any white space as blank; CommonMark doesn't.
        let source = "- a\n\u{2009}\n- b\n";
        let at = source.find("- b").unwrap();
        assert!(blank_line_before(source, at, rst_blank));
        assert!(!blank_line_before(source, at, markdown_blank));
    }
}
