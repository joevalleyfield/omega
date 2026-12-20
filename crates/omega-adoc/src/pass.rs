//! The Ω-side pass in front of `asciidoc-parser`: it takes out what the
//! crate's own preprocessing would rewrite, so that every span the crate
//! reports maps back to the original bytes.
//!
//! The crate parses a preprocessed copy of its input and reports spans into
//! that copy: it strips a byte order mark and the final newline, evaluates
//! conditionals (`ifdef::`, `ifndef::`, `ifeval::`, `endif::`) and replaces
//! `include::` lines. This pass hands it a text with
//!
//! - no byte order mark,
//! - no directive line (the line table remembers where each one was),
//! - `\n` after every line, whatever the original ending (`\r\n`, `\n`, or
//!   none on the last line),
//!
//! and keeps a line table from which [`Pass::map_start`] and
//! [`Pass::map_end`] translate an offset in that text to one in the original.
//! Within a line the bytes are the original's, so a column is the same
//! number in both. Decision record: `tasks/closed/261218-choose-asciidoc-parser.md`
//! (Decisions) and `tasks/closed/261220-omega-adoc-stage-0.md`.

use std::ops::Range;

/// One line of the original source (after any byte order mark).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Line {
    /// Byte offset of the line in the original source.
    pub(crate) start: usize,
    /// Byte offset just past the line's content, before its ending.
    pub(crate) content_end: usize,
    /// Byte offset just past the line's ending (`\n` or `\r\n`; equal to
    /// `content_end` on a last line without one).
    pub(crate) end: usize,
}

impl Line {
    pub(crate) fn content<'s>(&self, source: &'s str) -> &'s str {
        &source[self.start..self.content_end]
    }

    pub(crate) fn is_blank(&self, source: &str) -> bool {
        self.content(source).trim_matches([' ', '\t']).is_empty()
    }
}

/// The original's lines, split at `\n`; a `\r` right before the `\n` belongs
/// to the ending. A lone `\r` is content, as in Asciidoctor, which splits
/// lines at `\n` only.
pub(crate) fn lines(source: &str, from: usize) -> Vec<Line> {
    let mut out = Vec::new();
    let mut start = from;
    while start < source.len() {
        let (content_end, end) = match source[start..].find('\n') {
            Some(i) => {
                let newline = start + i;
                let content_end = if source[start..newline].ends_with('\r') {
                    newline - 1
                } else {
                    newline
                };
                (content_end, newline + 1)
            }
            None => (source.len(), source.len()),
        };
        out.push(Line {
            start,
            content_end,
            end,
        });
        start = end;
    }
    out
}

/// The five preprocessor directives, as Ω recognizes them: a whole line
/// that is, after an optional escaping `\`, one of `include::`, `ifdef::`,
/// `ifndef::`, `ifeval::` or `endif::`, followed by a `[`…`]` attribute
/// list at the end of the line (trailing spaces and tabs ignored). This is
/// the crate's own test (`INCLUDE_DIRECTIVE` and `CONDITIONAL_DIRECTIVE` in
/// its `preprocessor.rs`), loosened on the target: a line the crate would
/// not take for a directive is still held whole, which loses nothing.
pub(crate) fn is_directive(content: &str) -> bool {
    let line = content.trim_end_matches([' ', '\t']);
    let line = line.strip_prefix('\\').unwrap_or(line);
    let Some(rest) = ["include::", "ifdef::", "ifndef::", "ifeval::", "endif::"]
        .iter()
        .find_map(|keyword| line.strip_prefix(keyword))
    else {
        return false;
    };
    rest.ends_with(']') && rest.contains('[')
}

/// The text the crate parses, and the way back.
#[derive(Debug)]
pub(crate) struct Pass {
    /// What the crate is given.
    pub(crate) text: String,
    /// For each line of `text`: its offset there and the original line it
    /// came from.
    kept: Vec<(usize, Line)>,
}

impl Pass {
    /// Build the parser's text from the original `lines`, leaving out those
    /// for which `drop` holds.
    pub(crate) fn new(source: &str, lines: &[Line], drop: impl Fn(&Line) -> bool) -> Self {
        let mut text = String::with_capacity(source.len() + 1);
        let mut kept = Vec::with_capacity(lines.len());
        for line in lines.iter().filter(|line| !drop(line)) {
            kept.push((text.len(), *line));
            text.push_str(line.content(source));
            text.push('\n');
        }
        Self { text, kept }
    }

    /// The index in `kept` of the line of `text` holding `offset`.
    fn line_at(&self, offset: usize) -> Option<usize> {
        let i = self.kept.partition_point(|(start, _)| *start <= offset);
        i.checked_sub(1)
    }

    /// The original offset of a node that starts at `offset` in `text`.
    pub(crate) fn map_start(&self, offset: usize) -> usize {
        let Some(i) = self.line_at(offset) else {
            return 0;
        };
        let (start, line) = self.kept[i];
        Self::column(line, offset - start)
    }

    /// The original offset of a node that ends at `offset` in `text`. An end
    /// at the start of a line is the end of the line before, so that a
    /// directive line between the two stays outside the node; an end at a
    /// line's content end takes in its ending, so that a block owns its last
    /// line's ending, as in `omega-rst` (the crate's spans stop before it).
    pub(crate) fn map_end(&self, offset: usize) -> usize {
        match self.line_at(offset) {
            Some(i) if i > 0 && self.kept[i].0 == offset => self.kept[i - 1].1.end,
            Some(i) => {
                let (start, line) = self.kept[i];
                match Self::column(line, offset - start) {
                    end if end == line.content_end => line.end,
                    end => end,
                }
            }
            None => 0,
        }
    }

    /// The original offset of `column` bytes into `line`: past the content
    /// it is the line's end, so the `\n` the pass wrote stands for the
    /// original ending, whatever it was.
    fn column(line: Line, column: usize) -> usize {
        if line.start + column <= line.content_end {
            line.start + column
        } else {
            line.end
        }
    }

    /// The original range of `range` in `text`.
    pub(crate) fn map(&self, range: Range<usize>) -> Range<usize> {
        let start = self.map_start(range.start);
        let end = self.map_end(range.end).max(start);
        start..end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(source: &str) -> Vec<(&str, &str)> {
        lines(source, 0)
            .iter()
            .map(|l| {
                (
                    &source[l.start..l.content_end],
                    &source[l.content_end..l.end],
                )
            })
            .collect()
    }

    #[test]
    fn lines_keep_their_endings() {
        assert_eq!(spans(""), []);
        assert_eq!(spans("a"), [("a", "")]);
        assert_eq!(
            spans("a\r\nb\n\nc"),
            [("a", "\r\n"), ("b", "\n"), ("", "\n"), ("c", "")]
        );
        assert_eq!(spans("a\rb\n"), [("a\rb", "\n")]);
        assert_eq!(spans("a\r"), [("a\r", "")]);
    }

    #[test]
    fn directives_by_the_crates_rule() {
        for line in [
            "include::a.adoc[]",
            "\\include::a.adoc[]",
            "ifdef::backend-html5[]",
            "ifndef::a,b[]",
            "ifeval::[{x} > 1]",
            "endif::[]",
            "ifdef::a[inline text]",
            "endif::a[]  ",
        ] {
            assert!(is_directive(line), "{line}");
        }
        for line in [
            "include::a.adoc",
            " include::a.adoc[]",
            "if you like",
            "endif::",
            "includes::a[]",
            "image::a.png[]",
        ] {
            assert!(!is_directive(line), "{line}");
        }
    }

    #[test]
    fn offsets_map_around_dropped_lines_and_crlf() {
        let source = "a\r\nifdef::x[]\r\nbc\r\nd";
        let all = lines(source, 0);
        let pass = Pass::new(source, &all, |l| is_directive(l.content(source)));
        assert_eq!(pass.text, "a\nbc\nd\n");
        // "bc" starts at 2 in the text and at 15 in the original.
        assert_eq!(pass.map_start(2), 15);
        // A node ending after "a\n" ends after "a\r\n", before the directive.
        assert_eq!(pass.map_end(2), 3);
        // So does one ending before the "\n": a block owns its line ending.
        assert_eq!(pass.map_end(1), 3);
        // A node ending inside a line ends there.
        assert_eq!(pass.map_end(3), 16);
        // A node covering "a\nbc\n" covers the directive line too.
        assert_eq!(pass.map(0..5), 0..19);
        // The last line had no ending; the pass's `\n` maps to the file's end.
        assert_eq!(pass.map(5..7), 19..20);
        assert_eq!(pass.map(5..6), 19..20);
    }
}
