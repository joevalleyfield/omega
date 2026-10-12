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

/// The text of a node, positioned in its source: its first non-blank
/// character on, with line endings as `\n`, each later line stripped of up
/// to `strip` columns of leading whitespace, and the final line ending
/// dropped. This is the position-independent "raw" of an opaque node.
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
        let mut width = 0;
        let mut cut = 0;
        for (at, c) in line.char_indices() {
            if width >= column || (c != ' ' && c != '\t') {
                break;
            }
            width = if c == '\t' {
                (width / 8 + 1) * 8
            } else {
                width + 1
            };
            cut = at + c.len_utf8();
        }
        out.push_str(&line[cut..]);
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
}
