//! Block structure at the top level: section titles, transitions,
//! paragraphs and explicit markup, following docutils 0.23's parser
//! (`Body.line`, `Text.underline`, `Text.text`, `Line.*` and
//! `Body.explicit_markup` in `parsers/rst/states.py`). Everything not yet
//! recognized stays a plain `LINE`.

use std::ops::Range;

use unicode_width::UnicodeWidthStr;

use crate::explicit::{Explicit, explicit};
use crate::{SrcLine, indent_width};

/// A block found by [`blocks`], as a range of line indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Block {
    /// A line outside any recognized block (blank, indented, or not yet
    /// supported).
    Line(usize),
    Paragraph(Range<usize>),
    SectionTitle(Range<usize>),
    Transition(usize),
    /// Lines docutils reports as an error and swallows (no element).
    Error(Range<usize>),
    /// A comment, directive, target, substitution definition, footnote or
    /// citation.
    Explicit(Explicit),
}

/// docutils' minimum adornment length for transitions and for
/// overlines/underlines shorter than their title.
const MIN_ADORNMENT: usize = 4;

/// Group `lines` into top-level blocks, in order, covering every line once.
pub(crate) fn blocks(lines: &[SrcLine<'_>]) -> Vec<Block> {
    let mut parser = Parser {
        lines,
        out: Vec::new(),
    };
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        i = if line.is_blank() || !line.indent.is_empty() {
            parser.out.push(Block::Line(i));
            i + 1
        } else if let Some(construct) = explicit(lines, i) {
            // docutils tries explicit markup before adornment lines, so
            // `..` is never a short transition.
            let end = construct.lines.end;
            parser.out.push(Block::Explicit(construct));
            end
        } else if let Some(len) = adornment_len(line) {
            parser.adornment(i, len)
        } else {
            parser.text(i)
        };
    }
    parser.out
}

struct Parser<'l, 's> {
    lines: &'l [SrcLine<'s>],
    out: Vec<Block>,
}

impl Parser<'_, '_> {
    fn get(&self, i: usize) -> Option<&SrcLine<'_>> {
        self.lines.get(i)
    }

    /// An adornment line at column 0 (docutils `Body.line` then `Line.*`):
    /// a transition, an overlined title, an error, or (if short) text.
    /// Returns the index of the next unconsumed line.
    fn adornment(&mut self, i: usize, over_len: usize) -> usize {
        let short = over_len < MIN_ADORNMENT;
        let next = i + 1;
        let Some(title) = self.get(next).filter(|l| !l.is_blank()) else {
            // Blank line or end of input: a transition (`Line.blank`/`eof`).
            if short {
                return self.text(i);
            }
            self.out.push(Block::Transition(i));
            return next;
        };
        if adornment_len(title).is_some() {
            // Adornment straight after adornment (`Line.underline`).
            if short {
                return self.text(i);
            }
            self.out.push(Block::Error(i..next + 1));
            return next + 1;
        }
        // Overline, title (`Line.text` / `Line.indent`), then underline.
        let under = next + 1;
        let matched = self
            .get(under)
            .is_some_and(|u| adornment_len(u).is_some() && u.body == self.lines[i].body);
        if !matched {
            if short {
                return self.text(i);
            }
            let end = (under + 1).min(self.lines.len());
            self.out.push(Block::Error(i..end));
            return end;
        }
        let title_width = indent_width(title.indent) + title.body.width();
        if title_width > over_len && short {
            return self.text(i);
        }
        self.out.push(Block::SectionTitle(i..under + 1));
        under + 1
    }

    /// A text line at column 0 (docutils `Text` state): an underlined title
    /// if the next line is an adornment long enough, otherwise a paragraph.
    fn text(&mut self, i: usize) -> usize {
        let next = i + 1;
        if let Some(under_len) = self
            .get(next)
            .filter(|l| l.indent.is_empty())
            .and_then(adornment_len)
        {
            let too_short = self.lines[i].body.width() > under_len && under_len < MIN_ADORNMENT;
            if !too_short {
                self.out.push(Block::SectionTitle(i..next + 1));
                return next + 1;
            }
        }
        // Paragraph: column-0 lines up to a blank or indented line.
        let mut end = next;
        while self
            .get(end)
            .is_some_and(|l| !l.is_blank() && l.indent.is_empty())
        {
            end += 1;
        }
        self.out.push(Block::Paragraph(i..end));
        end
    }
}

/// If `line` is an adornment (column 0, one printable 7-bit non-alphanumeric
/// character repeated), its length in characters.
pub(crate) fn adornment_len(line: &SrcLine<'_>) -> Option<usize> {
    if !line.indent.is_empty() {
        return None;
    }
    let mut chars = line.body.chars();
    let first = chars.next()?;
    let is_adornment_char = matches!(first, '!'..='/' | ':'..='@' | '['..='`' | '{'..='~');
    (is_adornment_char && chars.all(|c| c == first)).then_some(line.body.len())
}
