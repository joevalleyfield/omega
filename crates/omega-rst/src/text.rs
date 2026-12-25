//! Text helpers shared by the embedder and the projector: docutils' view of
//! whitespace and escapes.

use crate::advance;

/// Characters that docutils (through Python's `str.splitlines`) treats as
/// line boundaries beyond `\n`, plus NUL, which docutils uses internally. A
/// carrier can't hold them literally.
pub(crate) fn is_line_special(c: char) -> bool {
    matches!(
        c,
        '\r' | '\u{0b}' | '\u{0c}' | '\u{1c}'
            ..='\u{1f}' | '\u{85}' | '\u{2028}' | '\u{2029}' | '\0'
    )
}

/// What Python's `str.strip` calls whitespace (docutils' blank lines).
pub(crate) fn is_blank_char(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}

/// White space that docutils strips from the end of a line. The characters it
/// breaks lines at are left out: they end the line there and start another.
pub(crate) fn is_trailing_blank(c: char) -> bool {
    is_blank_char(c) && (matches!(c, '\u{0b}' | '\u{0c}' | '\u{1f}') || !is_line_special(c))
}

/// Absolute column of byte `offset` in `source`, tabs expanded from the
/// line's start.
pub(crate) fn column_at(source: &str, offset: usize) -> usize {
    let line_start = source[..offset].rfind(['\n', '\r']).map_or(0, |i| i + 1);
    advance(0, &source[line_start..offset])
}

/// `text`, which starts at absolute column `col`, with tabs expanded to the
/// next multiple of 8 (docutils expands them before parsing) and vertical
/// tabs and form feeds turned into spaces.
pub(crate) fn expand(text: &str, col: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut col = col;
    for c in text.chars() {
        match c {
            '\t' => {
                let next = (col / 8 + 1) * 8;
                out.extend(std::iter::repeat_n(' ', next - col));
                col = next;
            }
            '\u{0b}' | '\u{0c}' => {
                out.push(' ');
                col += 1;
            }
            _ => {
                out.push(c);
                col += 1;
            }
        }
    }
    out
}

/// docutils' `unescape`: a backslash escapes the next character, and an
/// escaped space or line ending disappears with its backslash. A backslash
/// at the very end disappears.
pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some(' ' | '\n') | None => {}
            Some(escaped) => out.push(escaped),
        }
    }
    out
}

/// Whether a tab in `line`'s indentation begins before `column` and reaches
/// past it. docutils expands tabs before it parses, so it removes only the
/// tab's columns up to `column`. A blank line never counts: docutils strips
/// it.
pub(crate) fn tab_reaches_past(line: &str, column: usize) -> bool {
    if line.chars().all(is_blank_char) {
        return false;
    }
    let mut width = 0;
    for c in line.chars() {
        if width >= column || (c != ' ' && c != '\t') {
            return false;
        }
        if c == '\t' {
            width = (width / 8 + 1) * 8;
            if width > column {
                return true;
            }
        } else {
            width += 1;
        }
    }
    false
}

/// The text of a node, positioned in its source: its first non-blank
/// character on, with line endings as `\n`, each later line stripped of up
/// to `strip` columns of leading whitespace, and the final line ending
/// dropped. This is the position-independent "raw" of an opaque node.
///
/// Columns are docutils': a tab reaches the next multiple of 8, counted from
/// the start of the line. A line where a tab [reaches past](tab_reaches_past)
/// the column being stripped has all its tabs written as spaces. Other
/// tabs stay as they are, so a tab kept here is sure to be as wide as in the
/// source only where the text is put back at a column that differs from the
/// node's by a multiple of 8. The embedder checks that against the column
/// the rST view's default spelling gives the node, and where they disagree
/// takes [`dedented_untabbed`] instead.
pub(crate) fn dedented(source: &str, start: usize, end: usize, strip: Option<usize>) -> String {
    let lead = source[start..end]
        .find(|c| c != ' ' && c != '\t')
        .unwrap_or(end - start);
    let start = start + lead;
    let column = strip.unwrap_or_else(|| column_at(source, start));
    let normalized = source[start..end].replace("\r\n", "\n").replace('\r', "\n");
    let text = normalized.strip_suffix('\n').unwrap_or(&normalized);
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if i == 0 {
            out.push_str(line);
            continue;
        }
        if tab_reaches_past(line, column) {
            // docutils keeps some of that tab's columns, so the line is
            // taken as docutils reads it, with every tab as spaces: a later
            // tab would be measured from another column in this text.
            out.push_str(&expand(line, 0)[column..]);
            continue;
        }
        let mut width = 0;
        let mut cut = 0;
        for (at, c) in line.char_indices() {
            if width >= column || (c != ' ' && c != '\t') {
                break;
            }
            width = advance(width, &line[at..at + c.len_utf8()]);
            cut = at + c.len_utf8();
        }
        out.push_str(&line[cut..]);
    }
    out
}

/// Like [`dedented`], with every tab written as the spaces docutils expands it
/// to: the first line's from the node's own column, later lines' from the
/// start of their line, and then the node's column taken off their start.
/// This is a text that means the same at any column.
pub(crate) fn dedented_untabbed(source: &str, start: usize, end: usize) -> String {
    let lead = source[start..end]
        .find(|c| c != ' ' && c != '\t')
        .unwrap_or(end - start);
    let start = start + lead;
    let column = column_at(source, start);
    let normalized = source[start..end].replace("\r\n", "\n").replace('\r', "\n");
    let text = normalized.strip_suffix('\n').unwrap_or(&normalized);
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let line = expand_tabs(line, if i == 0 { column } else { 0 });
        if i == 0 {
            out.push_str(&line);
            continue;
        }
        let cut = line.chars().take(column).take_while(|&c| c == ' ').count();
        out.push_str(&line[cut..]);
    }
    out
}

/// `text`, which starts at absolute column `col`, with each tab written as
/// the spaces that reach the next multiple of 8.
fn expand_tabs(text: &str, col: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut col = col;
    for c in text.chars() {
        if c == '\t' {
            let next = (col / 8 + 1) * 8;
            out.extend(std::iter::repeat_n(' ', next - col));
            col = next;
        } else {
            out.push(c);
            col += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_follows_docutils() {
        assert_eq!(unescape(r"a\*b"), "a*b");
        assert_eq!(unescape(r"a\\b"), r"a\b");
        assert_eq!(unescape("a\\ b"), "ab");
        assert_eq!(unescape("a\\\nb"), "ab");
        assert_eq!(unescape("a\\"), "a");
    }

    #[test]
    fn expand_tabs_from_the_absolute_column() {
        assert_eq!(expand("\t", 0), "        ");
        assert_eq!(expand("\t", 3), "     ");
        assert_eq!(expand("a\tb", 0), "a       b");
        assert_eq!(expand("\u{0c}", 0), " ");
    }

    #[test]
    fn dedent_removes_the_nodes_own_column_from_later_lines() {
        let source = "- .. note:: hi\n    more\n";
        // The directive starts at column 2.
        assert_eq!(
            dedented(source, 2, source.len(), None),
            ".. note:: hi\n  more"
        );
        let source = "  .. a\n     b\n";
        assert_eq!(dedented(source, 0, source.len(), None), ".. a\n   b");
    }

    #[test]
    fn dedent_keeps_the_columns_a_tab_reaches_past_the_nodes_column() {
        let dedent = |source: &str| dedented(source, 2, source.len(), None);
        // The tab reaches column 8, 6 past the node's.
        assert_eq!(dedent("- a\n\t  b\n"), "a\n        b");
        assert_eq!(dedent("- a\n \tb\n"), "a\n      b");
        // A further tab reaches column 16, so it can't stay a tab.
        assert_eq!(dedent("- a\n\t\tb\n"), "a\n              b");
        // A tab inside such a line is spaces too, as docutils reads it.
        assert_eq!(dedent("- a\n\tb\tc\n"), "a\n      b       c");
        // A tab inside any other line stays.
        assert_eq!(dedent("- a\n  b\tc\n"), "a\nb\tc");
        // A tab that begins at or past the column stays.
        assert_eq!(dedent("- a\n  \tb\n"), "a\n\tb");
        // docutils strips blank lines, so theirs add nothing.
        assert_eq!(dedent("- a\n\t\n  b\n"), "a\n\nb");
        // Inline text loses all indentation.
        assert_eq!(dedented("- a\n\t  b", 2, 8, Some(usize::MAX)), "a\nb");
    }

    #[test]
    fn untabbed_text_has_no_tab_and_means_what_the_source_means() {
        let untabbed = |source: &str| dedented_untabbed(source, 4, source.len());
        // The first line's tab is measured from the node's column 4.
        assert_eq!(untabbed("-   a\tb\n"), "a   b");
        // A later line's tabs are measured from its start, and the node's
        // column is taken off after.
        assert_eq!(untabbed("-   a\n    \tb\n"), "a\n    b");
        assert_eq!(untabbed("-   a\n  \tb\tc\n"), "a\n    b       c");
        // A line less indented than the node's column loses what it has.
        assert_eq!(untabbed("-   a\n  b\n"), "a\nb");
    }
}
