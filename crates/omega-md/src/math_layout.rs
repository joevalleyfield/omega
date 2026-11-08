//! The layout of a displayed equation, carried in a LaTeX comment (README,
//! Math expressions, M7).
//!
//! In math a line break and the indentation after it are whitespace that
//! LaTeX ignores, so a line that a Markdown reader would take for something
//! else (a list marker, a heading, an indented line) can be joined onto the
//! line before it without changing what the equation renders. To keep the
//! source exact, the last line of the equation then records where each
//! break was:
//!
//! ```text
//! $$
//! a - b
//! = c 1. d
//! % omega:layout 1 9
//! $$
//! ```
//!
//! Each entry is the byte offset, in the text above the comment, of the
//! space that stands for a break, optionally followed by `+N` for the `N`
//! spaces of indentation that came after it. The comment is inert wherever
//! the equation is read as LaTeX.

/// Where the comment starts.
pub const MARK: &str = "% omega:layout";

/// The comment recording `joins`: (offset of the space, indentation).
pub fn comment(joins: &[(usize, usize)]) -> String {
    let entries: Vec<String> = joins
        .iter()
        .map(|&(at, indent)| {
            if indent == 0 {
                at.to_string()
            } else {
                format!("{at}+{indent}")
            }
        })
        .collect();
    format!("{MARK} {}", entries.join(" "))
}

/// The source an equation's text holds once its layout comment, if it ends in
/// one that reads, is applied. `None` when it does not end in one.
pub fn restore(text: &str) -> Option<String> {
    let (body, last) = text.rsplit_once('\n')?;
    let entries = last.strip_prefix(MARK)?.strip_prefix(' ')?;
    let mut joins: Vec<(usize, usize)> = Vec::new();
    for entry in entries.split(' ') {
        let (at, indent) = match entry.split_once('+') {
            Some((at, indent)) => (at, indent),
            None => (entry, "0"),
        };
        let (at, indent): (usize, usize) = (at.parse().ok()?, indent.parse().ok()?);
        if joins.last().is_some_and(|&(previous, _)| previous >= at) {
            return None;
        }
        if body.as_bytes().get(at) != Some(&b' ') {
            return None;
        }
        joins.push((at, indent));
    }
    if joins.is_empty() {
        return None;
    }
    let mut out = body.to_owned();
    for &(at, indent) in joins.iter().rev() {
        out.replace_range(at..=at, &format!("\n{}", " ".repeat(indent)));
    }
    Some(out)
}
