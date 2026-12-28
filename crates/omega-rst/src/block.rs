//! Block structure, following docutils 0.23's parser (`Body`, `Text`,
//! `Line`, `Definition` and `QuotedLiteralBlock` in
//! `parsers/rst/states.py`): section titles, transitions, paragraphs,
//! explicit markup, block quotes, literal blocks, definition lists, line
//! blocks and doctest blocks, (in [`list`]) bullet, enumerated, field and
//! option lists, (in [`table`]) grid and simple tables, and (in
//! [`admonition`]) the one family of directives whose content is read.
//!
//! The parser works on [`Row`]s, lines as seen from inside their enclosing
//! block, so the same code parses the document, a block quote, a definition
//! or a footnote body (docutils' `nested_parse`).

pub(crate) mod admonition;
pub(crate) mod list;
pub(crate) mod table;

use std::ops::Range;

use unicode_width::UnicodeWidthStr;

use crate::SrcLine;
use crate::SyntaxKind::{self, *};
use crate::explicit::{Explicit, explicit};
use crate::tree::{Child, Node};
use crate::{BLANKS, advance, indent_width};

/// A line as the block parser sees it at one nesting level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Row<'a> {
    /// Byte offset where the row starts: its line's start, or, for a body
    /// that starts mid-line (after a footnote label), its first character.
    pub(crate) start: usize,
    /// Indentation in columns, relative to the enclosing block.
    pub(crate) indent: usize,
    /// Content between leading and trailing whitespace; empty if blank.
    pub(crate) body: &'a str,
    /// Byte offset of `body`.
    pub(crate) body_at: usize,
    /// Absolute column of `body`'s first character, with tabs expanded from
    /// the line's own start: docutils expands every tab before parsing, so
    /// a tab inside the row is as wide as its position says.
    pub(crate) body_col: usize,
    /// Byte offset just past the line ending.
    pub(crate) end: usize,
}

impl<'a> Row<'a> {
    /// A whole source line, at the top level.
    pub(crate) fn new(line: &SrcLine<'a>) -> Self {
        Self {
            start: line.start,
            indent: indent_width(line.indent),
            body: line.body,
            body_at: line.start + line.indent.len(),
            body_col: indent_width(line.indent),
            end: line.end(),
        }
    }

    pub(crate) fn is_blank(&self) -> bool {
        self.body.is_empty()
    }

    /// Absolute byte range of `range`, given relative to the body.
    pub(crate) fn at(&self, range: Range<usize>) -> Range<usize> {
        self.body_at + range.start..self.body_at + range.end
    }

    /// The row from byte `from` of its body on, at indent 0 (docutils'
    /// `first_indent`).
    fn from(&self, from: usize) -> Self {
        Self {
            start: self.body_at + from,
            indent: 0,
            body: &self.body[from..],
            body_at: self.body_at + from,
            body_col: advance(self.body_col, &self.body[..from]),
            end: self.end,
        }
    }
}

/// docutils' minimum adornment length for transitions and for
/// overlines/underlines shorter than their title.
const MIN_ADORNMENT: usize = 4;

/// Parse `rows` into blocks. `match_titles` is false inside every nested
/// block, where docutils reports section titles and transitions as errors.
pub(crate) fn parse_rows(rows: &[Row<'_>], match_titles: bool) -> Vec<Child> {
    let mut parser = Parser {
        rows,
        match_titles,
        out: Vec::new(),
    };
    let mut i = 0;
    while i < rows.len() {
        let row = &rows[i];
        i = if row.is_blank() {
            i + 1
        } else if row.indent > 0 {
            parser.block_quotes(i)
        } else if let Some(end) = parser.list(i) {
            // Bullets, enumerators, field and option markers come first in
            // docutils' Body patterns.
            end
        } else if doctest_marker(row.body) {
            parser.doctest(i)
        } else if line_block_marker(row).is_some() {
            parser.line_block(i)
        } else if table::grid_top(row.body) {
            parser.grid_table(i)
        } else if table::simple_top(row.body) {
            parser.simple_table(i)
        } else if let Some(construct) = explicit(rows, i) {
            // docutils tries explicit markup before adornment lines, so
            // `..` is never a short transition.
            parser.explicit(construct)
        } else if let Some(len) = adornment_len(row) {
            parser.adornment(i, len)
        } else {
            parser.text(i)
        };
    }
    parser.out
}

/// Byte range covered by `rows`, which must be non-empty: from the first
/// row's start to the last row's line ending.
fn span(rows: &[Row<'_>]) -> Range<usize> {
    rows[0].start..rows[rows.len() - 1].end
}

/// `rows` with their common indentation removed (docutils' `get_indented`
/// with `strip_indent`). Blank rows don't count.
fn dedent<'a>(rows: &[Row<'a>]) -> Vec<Row<'a>> {
    let common = rows
        .iter()
        .filter(|r| !r.is_blank())
        .map(|r| r.indent)
        .min()
        .unwrap_or(0);
    rows.iter()
        .map(|r| Row {
            indent: r.indent.saturating_sub(common),
            ..*r
        })
        .collect()
}

/// End (exclusive) of the indented block starting at `from`: rows that are
/// indented or blank, up to the first unindented text row.
fn indented_end(rows: &[Row<'_>], from: usize) -> usize {
    let mut end = from;
    while rows.get(end).is_some_and(|r| r.is_blank() || r.indent > 0) {
        end += 1;
    }
    end
}

/// One past the last non-blank row in `range`, or `range.start` if none.
fn trim_blank_end(rows: &[Row<'_>], range: Range<usize>) -> usize {
    (range.start..range.end)
        .rev()
        .find(|&k| !rows[k].is_blank())
        .map_or(range.start, |k| k + 1)
}

struct Parser<'r, 'a> {
    rows: &'r [Row<'a>],
    match_titles: bool,
    out: Vec<Child>,
}

impl Parser<'_, '_> {
    fn get(&self, i: usize) -> Option<&Row<'_>> {
        self.rows.get(i)
    }

    fn push(&mut self, kind: SyntaxKind, rows: Range<usize>, children: Vec<Child>) {
        self.out.push(Child::Node(Node {
            kind,
            range: span(&self.rows[rows]),
            children,
        }));
    }

    /// A node whose adornment rows' bodies are `ADORNMENT` tokens.
    /// A section title's text rows get their inline markup.
    fn adorned(&mut self, kind: SyntaxKind, rows: Range<usize>) {
        let (adornments, text): (Vec<&Row<'_>>, Vec<&Row<'_>>) = self.rows[rows.clone()]
            .iter()
            .partition(|r| adornment_len(r).is_some());
        let children = adornments
            .iter()
            .map(|r| Child::Token(ADORNMENT, r.at(0..r.body.len())))
            .collect();
        let segments: Vec<(usize, &str)> = text.iter().map(|r| (r.body_at, r.body)).collect();
        self.push(kind, rows, with_inline(children, &segments));
    }

    /// An adornment line at the block's column (docutils `Body.line` then
    /// `Line.*`): a transition, an overlined title, an error, or (if short)
    /// text. Returns the index of the next unconsumed row.
    fn adornment(&mut self, i: usize, over_len: usize) -> usize {
        let short = over_len < MIN_ADORNMENT;
        if !self.match_titles {
            // Nested: `::` and short lines are text; anything else is an
            // "unexpected section title or transition" error.
            if short || self.rows[i].body == "::" {
                return self.text(i);
            }
            self.push(ERROR, i..i + 1, Vec::new());
            return i + 1;
        }
        let next = i + 1;
        let Some(title) = self.get(next).filter(|l| !l.is_blank()) else {
            // Blank line or end of input: a transition (`Line.blank`/`eof`).
            if short {
                return self.text(i);
            }
            self.adorned(TRANSITION, i..next);
            return next;
        };
        if adornment_len(title).is_some() {
            // Adornment straight after adornment (`Line.underline`).
            if short {
                return self.text(i);
            }
            self.push(ERROR, i..next + 1, Vec::new());
            return next + 1;
        }
        // Overline, title (`Line.text` / `Line.indent`), then underline.
        let title_width = title.indent + title.body.width();
        let under = next + 1;
        let matched = self
            .get(under)
            .is_some_and(|u| adornment_len(u).is_some() && u.body == self.rows[i].body);
        if !matched {
            if short {
                return self.text(i);
            }
            let end = (under + 1).min(self.rows.len());
            self.push(ERROR, i..end, Vec::new());
            return end;
        }
        if title_width > over_len && short {
            return self.text(i);
        }
        self.adorned(SECTION_TITLE, i..under + 1);
        under + 1
    }

    /// A text line at the block's column (docutils `Text` state): an
    /// underlined title, a definition list, or a paragraph (perhaps
    /// followed by a literal block).
    fn text(&mut self, i: usize) -> usize {
        let next = i + 1;
        if let Some(row) = self.get(next).filter(|r| !r.is_blank()) {
            if row.indent > 0 {
                return self.definition_list(i);
            }
            if let Some(under_len) = adornment_len(row) {
                let too_short = self.rows[i].body.width() > under_len && under_len < MIN_ADORNMENT;
                if !too_short {
                    if self.match_titles {
                        self.adorned(SECTION_TITLE, i..next + 1);
                    } else {
                        self.push(ERROR, i..next + 1, Vec::new());
                    }
                    return next + 1;
                }
            }
        }
        // Paragraph: lines at the block's column up to a blank or indented
        // line (docutils reports the indented line as unexpected).
        let mut end = next;
        while self
            .get(end)
            .is_some_and(|r| !r.is_blank() && r.indent == 0)
        {
            end += 1;
        }
        if self.paragraph(i..end) {
            self.literal_block(end)
        } else {
            end
        }
    }

    /// A paragraph over `rows` (docutils `RSTState.paragraph`). Returns
    /// whether it ends in a literal-block marker.
    fn paragraph(&mut self, rows: Range<usize>) -> bool {
        let last = self.rows[rows.end - 1];
        let marker = literal_marker(last.body).map(|at| last.at(at..at + 2));
        match marker {
            // Expanded form: `::` alone is no paragraph at all.
            Some(ref marker) if rows.len() == 1 && last.body == "::" => {
                self.out.push(Child::Token(LITERAL_MARKER, marker.clone()));
            }
            _ => {
                let children = marker
                    .iter()
                    .map(|m| Child::Token(LITERAL_MARKER, m.clone()))
                    .collect();
                // docutils' paragraph text stops before a `::` marker (and
                // the space or line before it); in the fully minimized
                // `Text::` form it keeps one colon, which here is inside the
                // `LITERAL_MARKER` token, so inline parsing stops before it.
                let mut segments: Vec<(usize, &str)> = self.rows[rows.clone()]
                    .iter()
                    .map(|r| (r.body_at, r.body))
                    .collect();
                if let Some(m) = &marker {
                    let (at, body) = segments.pop().unwrap_or((0, ""));
                    let text = body[..m.start - at].trim_end();
                    if !text.is_empty() {
                        segments.push((at, text));
                    }
                }
                self.push(PARAGRAPH, rows, with_inline(children, &segments));
            }
        }
        marker.is_some()
    }

    /// The literal block after a `::` paragraph, looked for from row `from`
    /// (docutils `Text.literal_block`): the indented block that follows, or
    /// else a quoted block of unindented lines all starting with the same
    /// punctuation character. Returns the next unconsumed row.
    fn literal_block(&mut self, from: usize) -> usize {
        let end = indented_end(self.rows, from);
        let last = trim_blank_end(self.rows, from..end);
        if let Some(first) = (from..last).find(|&k| !self.rows[k].is_blank()) {
            self.push(LITERAL_BLOCK, first..last, Vec::new());
            return last;
        }
        // Quoted (`QuotedLiteralBlock`): `end` is the first unindented text
        // row, if any.
        let quote = self
            .get(end)
            .and_then(|r| r.body.chars().next())
            .filter(|&c| is_nonalphanum_7bit(c));
        let Some(quote) = quote else {
            return from;
        };
        let mut stop = end + 1;
        while self
            .get(stop)
            .is_some_and(|r| r.indent == 0 && r.body.starts_with(quote))
        {
            stop += 1;
        }
        self.push(LITERAL_BLOCK, end..stop, Vec::new());
        stop
    }

    /// Block quotes over the indented block starting at row `i` (docutils
    /// `Body.indent` and `block_quote`). An attribution ends a quote; what
    /// follows it starts another.
    fn block_quotes(&mut self, i: usize) -> usize {
        let end = indented_end(self.rows, i);
        let rows = dedent(&self.rows[i..end]);
        let mut k = 0;
        while k < rows.len() {
            if rows[k].is_blank() {
                k += 1;
                continue;
            }
            let rest = &rows[k..];
            let (quote_end, attribution) = match split_attribution(rest) {
                Some((start, stop, marker)) => (start, Some((start..stop, marker))),
                None => (rest.len(), None),
            };
            let mut children = parse_rows(&rest[..quote_end], false);
            let mut last = trim_blank_end(rest, 0..quote_end);
            if let Some((a_rows, marker)) = &attribution {
                let first = &rest[a_rows.start];
                let text = first.body[*marker..].trim_start_matches(BLANKS);
                let mut segments = vec![(first.body_at + first.body.len() - text.len(), text)];
                segments.extend(
                    rest[a_rows.start + 1..a_rows.end]
                        .iter()
                        .map(|r| (r.body_at, r.body)),
                );
                children.push(Child::Node(Node {
                    kind: ATTRIBUTION,
                    range: span(&rest[a_rows.clone()]),
                    children: with_inline(
                        vec![Child::Token(ATTRIBUTION_MARKER, first.at(0..*marker))],
                        &segments,
                    ),
                }));
                last = a_rows.end;
            }
            self.out.push(Child::Node(Node {
                kind: BLOCK_QUOTE,
                range: span(&rest[..last]),
                children,
            }));
            k += attribution.map_or(rest.len(), |(a_rows, _)| a_rows.end);
        }
        end
    }

    /// A doctest block (docutils `Body.doctest`): every row to the next
    /// blank one, indented or not.
    fn doctest(&mut self, i: usize) -> usize {
        let mut end = i + 1;
        while self.get(end).is_some_and(|r| !r.is_blank()) {
            end += 1;
        }
        self.push(DOCTEST_BLOCK, i..end, Vec::new());
        end
    }

    /// A line block (docutils `Body.line_block`, `LineBlock`): `|` lines,
    /// each continued by the indented rows after it, until a blank row or
    /// any other row. Lines are then nested by indent.
    fn line_block(&mut self, i: usize) -> usize {
        let mut lines = Vec::new();
        let mut indent = 0;
        let mut j = i;
        while let Some(own) = self.get(j).and_then(|r| line_block_marker(r)) {
            let mut end = j + 1;
            while self.get(end).is_some_and(|r| !r.is_blank() && r.indent > 0) {
                end += 1;
            }
            // An empty line inherits the previous line's indent.
            indent = own.unwrap_or(indent);
            let row = self.rows[j];
            let text = row.body[1..].trim_start_matches(BLANKS);
            let mut segments = Vec::new();
            if !text.is_empty() {
                segments.push((row.body_at + row.body.len() - text.len(), text));
            }
            segments.extend(self.rows[j + 1..end].iter().map(|r| (r.body_at, r.body)));
            let line = Node {
                kind: LINE,
                range: span(&self.rows[j..end]),
                children: with_inline(
                    vec![Child::Token(LINE_BLOCK_MARKER, row.at(0..1))],
                    &segments,
                ),
            };
            lines.push((line, indent));
            j = end;
        }
        let range = lines[0].0.range.start..lines[lines.len() - 1].0.range.end;
        self.out.push(Child::Node(Node {
            kind: LINE_BLOCK,
            range,
            children: nest_lines(lines),
        }));
        j
    }

    /// A definition list starting with the term at row `i`, whose next row
    /// is indented (docutils `Text.indent`, `DefinitionList`,
    /// `Definition`).
    fn definition_list(&mut self, i: usize) -> usize {
        let mut items = Vec::new();
        let mut term = i;
        let last = loop {
            let end = indented_end(self.rows, term + 1);
            let last = trim_blank_end(self.rows, term + 1..end);
            let mut children = self.term(term);
            children.push(Child::Node(Node {
                kind: DEFINITION,
                range: span(&self.rows[term + 1..last]),
                children: parse_rows(&dedent(&self.rows[term + 1..end]), false),
            }));
            items.push(Child::Node(Node {
                kind: DEFINITION_LIST_ITEM,
                range: span(&self.rows[term..last]),
                children,
            }));
            // Another item: a plain text line followed by an indented one.
            let continues = self.get(end).is_some_and(|_| is_plain_text(self.rows, end))
                && self
                    .get(end + 1)
                    .is_some_and(|r| !r.is_blank() && r.indent > 0);
            if !continues {
                break last;
            }
            term = end;
        };
        self.push(DEFINITION_LIST, i..last, items);
        last
    }

    /// A definition list item's first line: `TERM`, then a
    /// `CLASSIFIER_DELIMITER` and `CLASSIFIER` per classifier.
    fn term(&self, i: usize) -> Vec<Child> {
        let row = self.rows[i];
        // docutils inline-parses the whole line, then splits classifiers
        // off in the plain text between inline constructs.
        let (found, protected) = term_inline(row.body_at, row.body);
        let mut inline = found.into_iter().peekable();
        let mut out = Vec::new();
        let mut start = row.start;
        let mut kind = TERM;
        let mut take = |end: usize| {
            let mut children = Vec::new();
            while let Some(c) = inline.next_if(|c| c.range().end <= end) {
                children.push(c);
            }
            children
        };
        for (spaces, colon, after) in classifier_delimiters(row.body, &protected) {
            let end = row.body_at + spaces;
            out.push(Child::Node(Node {
                kind,
                range: start..end,
                children: take(end),
            }));
            out.push(Child::Token(CLASSIFIER_DELIMITER, row.at(colon..colon + 1)));
            start = row.body_at + after;
            kind = CLASSIFIER;
        }
        out.push(Child::Node(Node {
            kind,
            range: start..row.end,
            children: take(row.end),
        }));
        out
    }

    /// An explicit-markup construct; footnote and citation bodies are
    /// parsed as nested blocks.
    fn explicit(&mut self, construct: Explicit) -> usize {
        let first = self.rows[construct.rows.start];
        let mut children: Vec<Child> = construct
            .marks
            .iter()
            .map(|(kind, range)| Child::Token(*kind, first.at(range.clone())))
            .collect();
        if let Some(from) = construct.body_from {
            // docutils `get_first_known_indented`: the text after the label
            // is the first line at indent 0; later lines lose their common
            // indentation.
            let (rows, _) = self.item_rows(construct.rows.start, from, false);
            children.extend(parse_rows(&rows, false));
        }
        if construct.kind == DIRECTIVE {
            children.extend(self.admonition(&construct));
        }
        let end = construct.rows.end;
        self.push(construct.kind, construct.rows, children);
        end
    }

    /// The title, option and blocks of a directive that is an admonition; none
    /// for any other, which stays a leaf.
    fn admonition(&self, construct: &Explicit) -> Vec<Child> {
        let first = self.rows[construct.rows.start];
        let mark = |kind| {
            let marks = construct.marks.iter();
            marks.filter(move |(k, _)| *k == kind).map(|(_, at)| at)
        };
        let (Some(name), Some(colons)) = (mark(DIRECTIVE_NAME).next(), mark(DOUBLE_COLON).next())
        else {
            return Vec::new();
        };
        let after = &first.body[colons.end..];
        let from = first.body.len() - after.trim_start_matches(BLANKS).len();
        let (rows, _) = self.item_rows(construct.rows.start, from, false);
        let Some(parts) = admonition::parts(&first.body[name.clone()], &rows) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if let Some(title) = parts.title {
            let segments: Vec<(usize, &str)> = rows[title.clone()]
                .iter()
                .map(|r| (r.body_at, r.body))
                .collect();
            let last = rows[title.end - 1];
            out.push(Child::Node(Node {
                kind: DIRECTIVE_ARGUMENT,
                range: segments[0].0..last.body_at + last.body.len(),
                children: with_inline(Vec::new(), &segments),
            }));
        }
        if let Some(class) = parts.class {
            let row = &rows[class];
            out.push(Child::Node(Node {
                kind: DIRECTIVE_OPTION,
                range: row.at(0..row.body.len()),
                children: Vec::new(),
            }));
        }
        out.extend(parse_rows(&rows[parts.content], false));
        out
    }
}

impl<'a> Parser<'_, 'a> {
    /// The body rows of an item whose marker ends at byte `from` of row
    /// `i`'s body, and the end (exclusive, untrimmed) of the item's rows.
    ///
    /// With `known` (docutils `get_known_indented`, for list items with
    /// text after the marker), continuation lines must reach the column
    /// where that text starts and lose exactly that much indentation;
    /// otherwise (`get_first_known_indented`) any indentation continues the
    /// item and the common indentation is removed.
    fn item_rows(&self, i: usize, from: usize, known: bool) -> (Vec<Row<'a>>, usize) {
        let row = self.rows[i];
        let mut rows = vec![row.from(from)];
        if known {
            let column = row.indent + advance(row.body_col, &row.body[..from]) - row.body_col;
            let mut end = i + 1;
            while self
                .rows
                .get(end)
                .is_some_and(|r| r.is_blank() || r.indent >= column)
            {
                end += 1;
            }
            rows.extend(self.rows[i + 1..end].iter().map(|r| Row {
                indent: r.indent.saturating_sub(column),
                ..*r
            }));
            (rows, end)
        } else {
            let end = indented_end(self.rows, i + 1);
            rows.extend(dedent(&self.rows[i + 1..end]));
            (rows, end)
        }
    }
}

/// docutils `nest_line_block_segment`: runs of lines indented more than
/// the least indent become nested `LINE_BLOCK`s, recursively.
fn nest_lines(lines: Vec<(Node, usize)>) -> Vec<Child> {
    let least = lines.iter().map(|(_, indent)| *indent).min().unwrap_or(0);
    let mut out = Vec::new();
    let mut run: Vec<(Node, usize)> = Vec::new();
    let flush = |run: &mut Vec<(Node, usize)>, out: &mut Vec<Child>| {
        if run.is_empty() {
            return;
        }
        let range = run[0].0.range.start..run[run.len() - 1].0.range.end;
        out.push(Child::Node(Node {
            kind: LINE_BLOCK,
            range,
            children: nest_lines(std::mem::take(run)),
        }));
    };
    for (line, indent) in lines {
        if indent > least {
            run.push((line, indent));
        } else {
            flush(&mut run, &mut out);
            out.push(Child::Node(line));
        }
    }
    flush(&mut run, &mut out);
    out
}

/// docutils' `nonalphanum7bit`: printable 7-bit ASCII that isn't a letter,
/// digit or space.
fn is_nonalphanum_7bit(c: char) -> bool {
    matches!(c, '!'..='/' | ':'..='@' | '['..='`' | '{'..='~')
}

/// If `row` is an adornment (at the block's column, one printable 7-bit
/// non-alphanumeric character repeated), its length in characters.
pub(crate) fn adornment_len(row: &Row<'_>) -> Option<usize> {
    if row.indent > 0 {
        return None;
    }
    let mut chars = row.body.chars();
    let first = chars.next()?;
    (is_nonalphanum_7bit(first) && chars.all(|c| c == first)).then_some(row.body.len())
}

/// Offset of a trailing literal-block marker in a paragraph's last line:
/// `::` at the end, not escaped (`(?<!\\)(\\\\)*::$`).
fn literal_marker(body: &str) -> Option<usize> {
    let before = body.strip_suffix("::")?;
    let backslashes = before.len() - before.trim_end_matches('\\').len();
    (backslashes % 2 == 0).then_some(before.len())
}

/// Whether row `i` would reach docutils' `text` transition: no other Body
/// pattern claims it, so definition lists stop where docutils stops them.
fn is_plain_text(rows: &[Row<'_>], i: usize) -> bool {
    let row = &rows[i];
    !row.is_blank()
        && row.indent == 0
        && !list::starts_list_pattern(row)
        && !doctest_marker(row.body)
        && line_block_marker(row).is_none()
        && !table::grid_top(row.body)
        && !table::simple_top(row.body)
        && explicit(rows, i).is_none()
        && adornment_len(row).is_none()
}

/// docutils' `doctest` pattern: `>>>( +|$)`.
fn doctest_marker(body: &str) -> bool {
    body.strip_prefix(">>>")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(BLANKS))
}

/// docutils' `line_block` pattern `\|( +|$)`: the line's indent (spaces
/// after the bar, minus one), or `Some(None)` for an empty line, which
/// inherits its indent.
fn line_block_marker(row: &Row<'_>) -> Option<Option<usize>> {
    let rest = row.body.strip_prefix('|')?;
    if rest.is_empty() {
        return Some(None);
    }
    let white = rest.len() - rest.trim_start_matches(BLANKS).len();
    let spaces = advance(row.body_col + 1, &rest[..white]) - (row.body_col + 1);
    (spaces > 0).then(|| Some(spaces - 1))
}

/// A block quote's attribution (docutils `split_attribution`): the first
/// row that follows a blank row and some content, sits at the quote's
/// column, and starts with `--`, `---` or `—` and then text; continuation
/// rows must share one indentation. Returns the attribution's rows and the
/// marker's length.
fn split_attribution(rows: &[Row<'_>]) -> Option<(usize, usize, usize)> {
    let mut seen_content = false;
    for (i, row) in rows.iter().enumerate() {
        if row.is_blank() {
            continue;
        }
        if seen_content
            && rows[i - 1].is_blank()
            && row.indent == 0
            && let Some(marker) = attribution_marker(row.body)
            && let Some(end) = attribution_end(rows, i)
        {
            return Some((i, end, marker));
        }
        seen_content = true;
    }
    None
}

/// `(---?(?!-)|—) *(?=[^ ])`: the marker's length in bytes.
fn attribution_marker(body: &str) -> Option<usize> {
    let marker = if body.starts_with('\u{2014}') {
        '\u{2014}'.len_utf8()
    } else {
        let dashes = body.len() - body.trim_start_matches('-').len();
        if !(2..=3).contains(&dashes) {
            return None;
        }
        dashes
    };
    let text = body[marker..].trim_start_matches(BLANKS);
    (!text.is_empty()).then_some(marker)
}

/// docutils `check_attribution`: the attribution runs to the next blank row;
/// its continuation rows must all have the same indentation.
fn attribution_end(rows: &[Row<'_>], start: usize) -> Option<usize> {
    let mut indent = None;
    for (i, row) in rows.iter().enumerate().skip(start + 1) {
        if row.is_blank() {
            return Some(i);
        }
        if *indent.get_or_insert(row.indent) != row.indent {
            return None;
        }
    }
    Some(rows.len())
}

/// The inline constructs of a term's line, whose text starts at `at`, and
/// where in the line they stand.
fn term_inline(at: usize, line: &str) -> (Vec<Child>, Vec<Range<usize>>) {
    let found = crate::inline::parse(&[(at, line)]);
    let protected = found
        .iter()
        .map(|c| c.range().start - at..c.range().end - at)
        .collect();
    (found, protected)
}

/// The byte offsets of the colons that split `line`, a term's line, into a
/// term and classifiers.
pub(crate) fn classifier_colons(line: &str) -> Vec<usize> {
    let (_, protected) = term_inline(0, line);
    classifier_delimiters(line, &protected)
        .into_iter()
        .map(|(_, colon, _)| colon)
        .collect()
}

/// Classifier delimiters ` +: +` in a definition-list term, as `(spaces
/// start, colon, end)` byte offsets. docutils splits only plain text, so
/// nothing inside `protected` (the term's inline constructs, as body
/// offsets) can be part of a delimiter.
fn classifier_delimiters(term: &str, protected: &[Range<usize>]) -> Vec<(usize, usize, usize)> {
    let bytes = term.as_bytes();
    let free = |p: usize| !protected.iter().any(|r| r.contains(&p));
    let mut out = Vec::new();
    let mut p = 0;
    while p < bytes.len() {
        if bytes[p] != b' ' || !free(p) {
            p += 1;
            continue;
        }
        let spaces = p;
        while bytes.get(p) == Some(&b' ') {
            p += 1;
        }
        if bytes.get(p) == Some(&b':') && free(p) && bytes.get(p + 1) == Some(&b' ') {
            let colon = p;
            p += 1;
            while bytes.get(p) == Some(&b' ') {
                p += 1;
            }
            if p < bytes.len() {
                out.push((spaces, colon, p));
            }
        }
    }
    out
}

/// `children` plus the inline markup of the text in `segments`, in byte
/// order.
fn with_inline(mut children: Vec<Child>, segments: &[(usize, &str)]) -> Vec<Child> {
    children.extend(crate::inline::parse(segments));
    children.sort_by_key(|c| c.range().start);
    children
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_markers() {
        assert_eq!(literal_marker("Para::"), Some(4));
        assert_eq!(literal_marker("Para ::"), Some(5));
        assert_eq!(literal_marker("::"), Some(0));
        assert_eq!(literal_marker("a\\::"), None);
        assert_eq!(literal_marker("a\\\\::"), Some(3));
        assert_eq!(literal_marker("a:"), None);
    }

    #[test]
    fn attribution_markers() {
        assert_eq!(attribution_marker("-- A"), Some(2));
        assert_eq!(attribution_marker("--- A"), Some(3));
        assert_eq!(attribution_marker("--A"), Some(2));
        assert_eq!(attribution_marker("\u{2014} A"), Some(3));
        assert_eq!(attribution_marker("---- A"), None);
        assert_eq!(attribution_marker("---"), None);
        assert_eq!(attribution_marker("- A"), None);
    }

    #[test]
    fn classifiers() {
        let d = classifier_delimiters;
        assert_eq!(d("term", &[]), []);
        assert_eq!(d("a : b", &[]), [(1, 2, 4)]);
        assert_eq!(d("a  :  b : c", &[]), [(1, 3, 6), (7, 8, 10)]);
        assert_eq!(d("a : : b", &[]), [(1, 2, 4)]);
        assert_eq!(d("a :b", &[]), []);
        let emphasis = std::slice::from_ref(&(0..7));
        assert_eq!(d("*a : b*", emphasis), []);
        assert_eq!(d("`a : b` : c", emphasis), [(7, 8, 10)]);
    }
}
