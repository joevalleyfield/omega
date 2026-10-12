//! Explicit markup: which construct a `..` (or `__`) line starts, how far it
//! extends, and how its first line splits into tokens. Follows docutils 0.23
//! (`Body.explicit_markup`, `Body.anonymous`, `explicit.constructs`,
//! `comment`, `hyperlink_target`, `substitution_def`, and
//! `StringList.get_indented` for extents).

use std::ops::Range;

use crate::SrcLine;
use crate::SyntaxKind::{self, *};

/// A recognized explicit-markup construct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Explicit {
    /// `COMMENT`, `DIRECTIVE`, `TARGET`, `SUBSTITUTION_DEFINITION`,
    /// `FOOTNOTE`, `CITATION`, or `ERROR` (a substitution definition
    /// without a directive, which docutils drops with an error).
    pub(crate) kind: SyntaxKind,
    /// Lines covered, excluding trailing blank lines.
    pub(crate) lines: Range<usize>,
    /// Tokens covering the first line's body exactly, in order.
    pub(crate) head: Vec<(SyntaxKind, Range<usize>)>,
}

/// If line `i` starts explicit markup at column 0, the construct.
pub(crate) fn explicit(lines: &[SrcLine<'_>], i: usize) -> Option<Explicit> {
    let line = &lines[i];
    if !line.indent.is_empty() {
        return None;
    }
    let body = line.body;

    // `__` anonymous-target shorthand: `__( +|$)`.
    if body == "__" || body.starts_with("__ ") {
        return Some(Explicit {
            kind: TARGET,
            lines: i..extent(lines, i, true),
            head: tokens(body, &[(TARGET_NAME, 0..2)]),
        });
    }

    // `\.\.( +|$)`.
    if !(body == ".." || body.starts_with(".. ")) {
        return None;
    }
    let after = 2 + body[2..].len() - body[2..].trim_start_matches(' ').len();
    let rest = &body[after..];
    let marker = (EXPLICIT_MARKER, 0..2);

    if let Some(len) = bracket_label(rest, is_footnote_label) {
        return Some(construct(
            lines,
            i,
            FOOTNOTE,
            &[marker, (LABEL, after..after + len)],
        ));
    }
    if let Some(len) = bracket_label(rest, |s| simplename_len(s) == Some(s.len())) {
        return Some(construct(
            lines,
            i,
            CITATION,
            &[marker, (LABEL, after..after + len)],
        ));
    }
    // `_` or `|` followed by a non-space character (`(?![ ]|$)`). A malformed
    // target or substitution falls through to a comment, as in docutils.
    let opens = |c: char| rest.starts_with(c) && rest.len() > 1 && !rest[1..].starts_with(' ');
    if opens('_') {
        if let Some(found) = target(lines, i, after) {
            return Some(found);
        }
    } else if opens('|') {
        if let Some(found) = substitution(lines, i, after) {
            return Some(found);
        }
    } else if let Some((name, colons)) = directive_head(rest, true) {
        return Some(construct(
            lines,
            i,
            DIRECTIVE,
            &[
                marker,
                (DIRECTIVE_NAME, after..after + name),
                (DOUBLE_COLON, after + colons..after + colons + 2),
            ],
        ));
    }

    // Comment. "A tiny but practical wart": `..` alone followed by a blank
    // line is an empty comment that ends there.
    let end = if rest.is_empty() && lines.get(i + 1).is_some_and(SrcLine::is_blank) {
        i + 1
    } else {
        extent(lines, i, false)
    };
    Some(Explicit {
        kind: COMMENT,
        lines: i..end,
        head: tokens(body, &[marker]),
    })
}

fn construct(
    lines: &[SrcLine<'_>],
    i: usize,
    kind: SyntaxKind,
    head: &[(SyntaxKind, Range<usize>)],
) -> Explicit {
    Explicit {
        kind,
        lines: i..extent(lines, i, false),
        head: tokens(lines[i].body, head),
    }
}

/// End (exclusive) of the block starting at line `i`: the line itself plus
/// following lines that are indented or blank, up to the first unindented
/// text line, or to the first blank line if `until_blank`. Trailing blank
/// lines are left out (they belong to the parent).
fn extent(lines: &[SrcLine<'_>], i: usize, until_blank: bool) -> usize {
    let mut end = i + 1;
    while let Some(line) = lines.get(end) {
        if line.is_blank() {
            if until_blank {
                break;
            }
        } else if line.indent.is_empty() {
            break;
        }
        end += 1;
    }
    while end > i + 1 && lines[end - 1].is_blank() {
        end -= 1;
    }
    end
}

/// Fill the gaps between `marks` (byte ranges into `body`, in order) so the
/// result covers `body` exactly: spaces become `WHITESPACE`, anything else
/// `TEXT`.
fn tokens(body: &str, marks: &[(SyntaxKind, Range<usize>)]) -> Vec<(SyntaxKind, Range<usize>)> {
    let mut out = Vec::new();
    let mut pos = 0;
    let gap = |out: &mut Vec<_>, from: usize, to: usize| {
        let text = &body[from..to];
        let spaces = text.len() - text.trim_start_matches(' ').len();
        if spaces > 0 {
            out.push((WHITESPACE, from..from + spaces));
        }
        if from + spaces < to {
            out.push((TEXT, from + spaces..to));
        }
    };
    for (kind, range) in marks {
        gap(&mut out, pos, range.start);
        out.push((*kind, range.clone()));
        pos = range.end;
    }
    gap(&mut out, pos, body.len());
    out
}

/// `\[label\]( +|$)` at the start of `text`, with `valid(label)`: the length
/// of `[label]`.
fn bracket_label(text: &str, valid: impl Fn(&str) -> bool) -> Option<usize> {
    let inner = text.strip_prefix('[')?;
    let close = inner.find(']')?;
    let after = &inner[close + 1..];
    (valid(&inner[..close]) && (after.is_empty() || after.starts_with(' '))).then_some(close + 2)
}

/// Footnote labels: `[0-9]+`, `#`, `#simplename`, or `*`.
fn is_footnote_label(label: &str) -> bool {
    (!label.is_empty() && label.bytes().all(|b| b.is_ascii_digit()))
        || label == "#"
        || label == "*"
        || label
            .strip_prefix('#')
            .is_some_and(|name| simplename_len(name) == Some(name.len()))
}

/// Length of the longest docutils "simple name" at the start of `text`:
/// word characters other than `_`, optionally joined by single `-`, `.`,
/// `_`, `+` or `:` characters.
pub(crate) fn simplename_len(text: &str) -> Option<usize> {
    let word = |c: char| c.is_alphanumeric();
    let mut chars = text.char_indices().peekable();
    let mut end = 0;
    let mut in_word = false;
    while let Some((at, c)) = chars.next() {
        if word(c) {
            in_word = true;
            end = at + c.len_utf8();
        } else if in_word && matches!(c, '-' | '.' | '_' | '+' | ':') {
            match chars.peek() {
                Some(&(_, next)) if word(next) => in_word = false,
                _ => break,
            }
        } else {
            break;
        }
    }
    (end > 0).then_some(end)
}

/// `simplename[ ]?::( +|$)` at the start of `text` (`optional_space`
/// allows the space; embedded directives in substitution definitions don't).
/// Returns the name length and the offset of the `::`.
fn directive_head(text: &str, optional_space: bool) -> Option<(usize, usize)> {
    let name = simplename_len(text)?;
    let colons = if optional_space && text[name..].starts_with(" ::") {
        name + 1
    } else {
        name
    };
    let after = text[colons..].strip_prefix("::")?;
    (after.is_empty() || after.starts_with(' ')).then_some((name, colons))
}

/// A hyperlink target `.. _name: ...` whose `_` is at byte `after` of line
/// `i`'s body. `None` when docutils would report it malformed (it becomes a
/// comment).
fn target(lines: &[SrcLine<'_>], i: usize, after: usize) -> Option<Explicit> {
    let end = extent(lines, i, true);
    // docutils joins the block's raw lines (indentation kept, no separator)
    // and matches the target pattern against the text after the `_`.
    let first = &lines[i].body[after + 1..];
    let mut joined = first.to_owned();
    for line in &lines[i + 1..end] {
        joined.push_str(line.indent);
        joined.push_str(line.body);
    }
    let head_end = target_name_end(&joined)?;
    let marker = (EXPLICIT_MARKER, 0..2);
    let head = if head_end <= first.len() {
        tokens(
            lines[i].body,
            &[marker, (TARGET_NAME, after..after + 1 + head_end)],
        )
    } else {
        tokens(lines[i].body, &[marker])
    };
    Some(Explicit {
        kind: TARGET,
        lines: i..end,
        head,
    })
}

/// docutils' target-name pattern, applied to the text after `_`: an
/// anonymous `_`, a backquoted name, or a plain name (shortest match), then
/// an optional space, `:`, and whitespace or end. Returns the offset just
/// past the `:`.
fn target_name_end(text: &str) -> Option<usize> {
    let colon_end = |at: usize| -> Option<usize> {
        let at = if text[at..].starts_with(" :") {
            at + 1
        } else {
            at
        };
        let after = text[at..].strip_prefix(':')?;
        (after.is_empty() || after.starts_with(' ')).then_some(at + 1)
    };
    let name_ok = |name: &str| {
        name.chars()
            .last()
            .is_some_and(|c| !c.is_whitespace() && c != '\\' && c != ':')
    };
    if text.starts_with('_') {
        return colon_end(1);
    }
    if let Some(quoted) = text.strip_prefix('`') {
        if quoted.starts_with([' ', '`']) {
            return None;
        }
        return quoted.match_indices('`').find_map(|(q, _)| {
            let name = &quoted[..q];
            (!name.is_empty() && name_ok(name))
                .then(|| colon_end(q + 2))
                .flatten()
        });
    }
    if text.starts_with(' ') {
        return None;
    }
    text.char_indices()
        .skip(1)
        .map(|(at, _)| at)
        .chain(std::iter::once(text.len()))
        .find_map(|at| name_ok(&text[..at]).then(|| colon_end(at)).flatten())
}

/// A substitution definition `.. |name| directive:: ...` whose `|` is at
/// byte `after` of line `i`'s body. `None` when the name never closes (it
/// becomes a comment); an `ERROR` construct when the content isn't a
/// directive (docutils drops it with an error).
fn substitution(lines: &[SrcLine<'_>], i: usize, after: usize) -> Option<Explicit> {
    let end = extent(lines, i, false);
    let body = lines[i].body;
    let first = &body[after + 1..];
    let marker = (EXPLICIT_MARKER, 0..2);
    match substitution_name_end(first) {
        Some(name_end) => {
            let name = (SUBSTITUTION_NAME, after..after + 1 + name_end);
            let rest_start = after + 1 + name_end;
            let rest = body[rest_start..].trim_start_matches(' ');
            let rest_at = body.len() - rest.len();
            let (content, content_at) = if rest.is_empty() {
                match lines[i + 1..end].iter().find(|l| !l.is_blank()) {
                    Some(line) => (line.body, None),
                    None => ("", None),
                }
            } else {
                (rest, Some(rest_at))
            };
            match (directive_head(content, false), content_at) {
                (Some((name_len, colons)), Some(at)) => Some(Explicit {
                    kind: SUBSTITUTION_DEFINITION,
                    lines: i..end,
                    head: tokens(
                        body,
                        &[
                            marker,
                            name,
                            (DIRECTIVE_NAME, at..at + name_len),
                            (DOUBLE_COLON, at + colons..at + colons + 2),
                        ],
                    ),
                }),
                (Some(_), None) => Some(Explicit {
                    kind: SUBSTITUTION_DEFINITION,
                    lines: i..end,
                    head: tokens(body, &[marker, name]),
                }),
                (None, _) => Some(Explicit {
                    kind: ERROR,
                    lines: i..end,
                    head: tokens(body, &[marker]),
                }),
            }
        }
        None => {
            // The name may close on a later line; docutils joins the
            // stripped lines with spaces before giving up. The content after
            // the name must still be a directive.
            let mut joined = first.to_owned();
            for k in i + 1..end {
                joined.push(' ');
                joined.push_str(lines[k].body);
                let Some(name_end) = substitution_name_end(&joined) else {
                    continue;
                };
                // Content follows the name on line `k`, or else starts on
                // the next non-blank line.
                let content = match joined[name_end..].trim_start_matches(' ') {
                    "" => lines[k + 1..end]
                        .iter()
                        .find(|l| !l.is_blank())
                        .map_or("", |l| l.body),
                    rest => rest,
                };
                let kind = if directive_head(content, false).is_some() {
                    SUBSTITUTION_DEFINITION
                } else {
                    ERROR
                };
                return Some(Explicit {
                    kind,
                    lines: i..end,
                    head: tokens(body, &[marker]),
                });
            }
            None
        }
    }
}

/// docutils' substitution pattern on the text after the opening `|`: a name
/// not starting with a space and not ending with whitespace or `\`, then
/// `|`, then whitespace or end. Returns the offset just past the closing `|`.
fn substitution_name_end(text: &str) -> Option<usize> {
    if text.starts_with(' ') {
        return None;
    }
    text.match_indices('|').find_map(|(at, _)| {
        let name = &text[..at];
        let after = &text[at + 1..];
        let name_ok = name
            .chars()
            .last()
            .is_some_and(|c| !c.is_whitespace() && c != '\\');
        (name_ok && (after.is_empty() || after.starts_with(' '))).then_some(at + 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_names() {
        assert_eq!(simplename_len("note"), Some(4));
        assert_eq!(simplename_len("py:function:: x"), Some(11));
        assert_eq!(simplename_len("code-block"), Some(10));
        assert_eq!(simplename_len("a__b"), Some(1));
        assert_eq!(simplename_len("_x"), None);
        assert_eq!(simplename_len("x-"), Some(1));
        assert_eq!(simplename_len("CIT2002"), Some(7));
    }

    #[test]
    fn target_names() {
        assert_eq!(target_name_end("name: url"), Some(5));
        assert_eq!(target_name_end("name : url"), Some(6));
        assert_eq!(target_name_end("_: url"), Some(2));
        assert_eq!(target_name_end("`a: b`: url"), Some(7));
        assert_eq!(target_name_end("name"), None);
        assert_eq!(target_name_end("a\\: b: url"), Some(6));
        assert_eq!(target_name_end("name:"), Some(5));
    }

    #[test]
    fn substitution_names() {
        assert_eq!(substitution_name_end("sub| replace:: x"), Some(4));
        assert_eq!(substitution_name_end("a b|"), Some(4));
        assert_eq!(substitution_name_end(" x|"), None);
        assert_eq!(substitution_name_end("x |y|"), Some(5));
    }
}
