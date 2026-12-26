//! Grid and simple tables, following docutils 0.23: `Body.grid_table_top`,
//! `simple_table_top`, `isolate_grid_table`, `isolate_simple_table` in
//! `parsers/rst/states.py`, and `GridTableParser` and `SimpleTableParser`
//! in `parsers/rst/tableparser.py`.
//!
//! In the CST a table is flat: a `TABLE` node whose border runs are
//! `TABLE_BORDER` tokens and whose cell text is ordinary tokens. Cells
//! aren't nodes, because a rowan node covers one contiguous byte range and
//! a grid cell is a rectangle across several lines. The cell structure is
//! recomputed from a `TABLE` node by [`structure`].

use std::ops::Range;

use unicode_width::UnicodeWidthChar;

use super::{Parser, Row};
use crate::SyntaxKind::*;
use crate::tree::Child;
use crate::{SyntaxNode, src_lines};

/// A table as docutils' table parser describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// Column widths, in columns.
    pub columns: Vec<usize>,
    /// Header rows (above a `=` separator), then body rows. A row has one
    /// slot per column; `None` where another cell's span covers it.
    pub head: Vec<Vec<Option<Cell>>>,
    pub body: Vec<Vec<Option<Cell>>>,
}

/// One cell of a [`Table`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// Extra rows and columns the cell spans.
    pub more_rows: usize,
    pub more_cols: usize,
    /// The table line (0-based) where the cell's text starts.
    pub line: usize,
    /// The cell's text lines, with the cell's common indentation removed,
    /// as docutils passes them to its nested parse.
    pub text: Vec<String>,
}

/// The cell structure of a `TABLE` node, or `None` for any other node.
///
/// The node's text plus the column where it starts (from the line it's on)
/// is all that's needed: the structure is locally decidable, just not
/// tree-shaped.
pub fn structure(node: &SyntaxNode) -> Option<Table> {
    if node.kind() != TABLE {
        return None;
    }
    let root = node.ancestors().last()?.to_string();
    read_rows(node, &root, |rows, block| {
        parsed(rows[0].body, block).map(|(table, _)| table)
    })
}

/// The table on the lines `block`, the first of which is `top`, and whether it
/// is a grid.
fn parsed(top: &str, block: &[ColLine<'_>]) -> Option<(Table, bool)> {
    if grid_top(top) {
        parse_grid(block).ok().map(|(table, _)| (table, true))
    } else {
        parse_simple(block).ok().map(|table| (table, false))
    }
}

/// A table that Ω reads as structure (README, "Tables"): one header row, more
/// rows, and no cell over several rows or columns.
pub(crate) struct Plain {
    pub rows: Vec<PlainRow>,
}

pub(crate) struct PlainRow {
    /// The row's whole lines, with the border under them if there is one that
    /// belongs to it.
    pub range: Range<usize>,
    pub cells: Vec<PlainCell>,
}

/// A cell's text lines and where each is in the source. A line with no text is
/// an empty range at a place in the cell.
pub(crate) struct PlainCell {
    pub lines: Vec<(String, Range<usize>)>,
}

/// The table `node`, a `TABLE` of the document `source`, if it is [`Plain`].
pub(crate) fn plain(node: &SyntaxNode, source: &str) -> Option<Plain> {
    if node.kind() != TABLE || node.text().contains_char('\t') {
        return None;
    }
    read_rows(node, source, |rows, block| {
        let (table, grid) = parsed(rows[0].body, block)?;
        if table.head.len() != 1 || table.body.is_empty() {
            return None;
        }
        // Where each column starts.
        let starts: Vec<usize> = if grid {
            table
                .columns
                .iter()
                .scan(1, |at, width| {
                    let start = *at;
                    *at += width + 1;
                    Some(start)
                })
                .collect()
        } else {
            let top = &block[0].chars;
            (0..top.len())
                .filter(|&c| top[c] == '=' && (c == 0 || top[c - 1] == ' '))
                .collect()
        };
        let all: Vec<&Vec<Option<Cell>>> = table.head.iter().chain(&table.body).collect();
        let mut out = Vec::new();
        for (n, row) in all.iter().enumerate() {
            let mut cells = Vec::new();
            let (mut from, mut to) = (0, 0);
            for (cell, &start) in row.iter().zip(&starts) {
                let cell = cell.as_ref()?;
                if cell.more_rows + cell.more_cols > 0 {
                    return None;
                }
                (from, to) = (cell.line, cell.line + cell.text.len());
                let lines = cell.text.iter().zip(from..to);
                let lines = lines
                    .map(|(text, k)| placed(text, &rows[k], &block[k], start, source))
                    .collect::<Option<Vec<_>>>()?;
                cells.push(PlainCell { lines });
            }
            // The border under a row goes with it, in a simple table only one
            // between rows: the last one closes the table.
            let border = grid
                || (n + 1 < all.len()
                    && block
                        .get(to)
                        .is_some_and(|line| simple_border(&line.chars) || span_line(&line.chars)));
            let last = if border { to } else { to.checked_sub(1)? };
            let start = rows[from].start.max(rows[0].body_at);
            out.push(PlainRow {
                range: start..rows[last].end,
                cells,
            });
        }
        Some(Plain { rows: out })
    })
}

/// Where `text`, a line of a cell whose column starts at `start`, is in the
/// source.
fn placed(
    text: &str,
    row: &Row<'_>,
    line: &ColLine<'_>,
    start: usize,
    source: &str,
) -> Option<(String, Range<usize>)> {
    let end = row.body_at + row.body.trim_end().len();
    if text.is_empty() {
        // Past the blank that pads a cell, where the line goes that far.
        let blank = |c: usize| line.chars.get(c) == Some(&' ');
        let at = if blank(start)
            && blank(start + 1)
            && start > 0
            && line.chars.get(start - 1) == Some(&'|')
        {
            start + 1
        } else {
            start
        };
        let at = line.spans.get(at).map_or(end, |span| span.start).min(end);
        return Some((String::new(), at..at));
    }
    let first = (start..line.len()).find(|&c| !line.chars[c].is_whitespace())?;
    let lead = text.len() - text.trim_start().len();
    let from = line.spans[first].start.checked_sub(lead)?;
    let range = from..from + text.len();
    (source.get(range.clone()) == Some(text)).then(|| (text.to_owned(), range))
}

/// Read the lines of the `TABLE` node `node` of the document `root`.
fn read_rows<T>(
    node: &SyntaxNode,
    root: &str,
    read: impl FnOnce(&[Row<'_>], &[ColLine<'_>]) -> Option<T>,
) -> Option<T> {
    let start = usize::from(node.text_range().start());
    let end = usize::from(node.text_range().end());
    let lines = src_lines(root);
    let first = lines.partition_point(|l| l.end() <= start);
    let last = lines.partition_point(|l| l.end() < end);
    // Columns are relative to where the table's first line starts.
    let first_line = &lines[first];
    let base = column_of(&root[first_line.start..start.max(first_line.body_at())]);
    let rows: Vec<Row<'_>> = (first..=last.min(lines.len() - 1))
        .map(|k| {
            let line = &lines[k];
            let from = if k == first {
                start.max(line.body_at())
            } else {
                line.body_at()
            };
            let column = column_of(&root[line.start..from]);
            let body = &root[from..line.body_at() + line.body.len()];
            Row {
                start: line.start,
                indent: column.saturating_sub(base),
                body,
                body_at: from,
                body_col: column,
                end: line.end(),
            }
        })
        .collect();
    let block: Vec<ColLine<'_>> = rows.iter().map(ColLine::new).collect();
    read(&rows, &block)
}

/// Column reached after `prefix`, with tabs expanded to 8-column stops and
/// wide characters counting two.
fn column_of(prefix: &str) -> usize {
    prefix.chars().fold(0, |col, c| match c {
        '\t' => (col / 8 + 1) * 8,
        _ => col + c.width().unwrap_or(1),
    })
}

/// docutils' `grid_table_top_pat` `\+-[-+]+-\+ *$`.
pub(super) fn grid_top(body: &str) -> bool {
    body.len() >= 5
        && body.starts_with("+-")
        && body.ends_with("-+")
        && body[1..body.len() - 1]
            .bytes()
            .all(|b| b == b'-' || b == b'+')
}

/// docutils' `simple_table_top_pat` `=+( +=+)+ *$`.
pub(super) fn simple_top(body: &str) -> bool {
    let columns: Vec<&str> = body.split(' ').filter(|c| !c.is_empty()).collect();
    body.starts_with('=')
        && columns.len() >= 2
        && columns.iter().all(|c| c.bytes().all(|b| b == b'='))
}

/// docutils' `simple_table_border_pat` `=+[ =]*$`.
fn simple_border(line: &[char]) -> bool {
    line.first() == Some(&'=') && line.iter().all(|&c| c == '=' || c == ' ')
}

/// A table line as docutils' table parsers see it: one entry per column,
/// relative to the enclosing block. A wide character is followed by a pad
/// column (`\0`, docutils' `pad_double_width`); combining characters ride
/// with the column before them (`column_indices`).
struct ColLine<'a> {
    chars: Vec<char>,
    /// Source text of each column: the character with any combining
    /// characters after it, `" "` for indentation, `"\0"` for a pad.
    texts: Vec<&'a str>,
    /// Absolute byte range of each column.
    spans: Vec<Range<usize>>,
}

impl<'a> ColLine<'a> {
    fn new(row: &Row<'a>) -> Self {
        let mut line = Self {
            chars: vec![' '; row.indent],
            texts: vec![" "; row.indent],
            spans: vec![row.body_at..row.body_at; row.indent],
        };
        for (at, c) in row.body.char_indices() {
            let span = row.body_at + at..row.body_at + at + c.len_utf8();
            match c.width() {
                Some(0) if !line.chars.is_empty() => {
                    let last = line.spans.len() - 1;
                    line.spans[last].end = span.end;
                    let start = line.spans[last].start - row.body_at;
                    line.texts[last] = &row.body[start..span.end - row.body_at];
                }
                width => {
                    line.chars.push(c);
                    line.texts.push(&row.body[at..at + c.len_utf8()]);
                    line.spans.push(span.clone());
                    if width == Some(2) {
                        line.chars.push('\0');
                        line.texts.push("\0");
                        line.spans.push(span.end..span.end);
                    }
                }
            }
        }
        line
    }

    fn len(&self) -> usize {
        self.chars.len()
    }
}

/// A docutils `TableMarkupError` (or a failed assertion in its parser):
/// the table is malformed.
#[derive(Debug)]
struct Malformed;

impl Parser<'_, '_> {
    /// A grid table from row `i` (docutils `isolate_grid_table`, then
    /// `GridTableParser`). Returns the next unconsumed row.
    pub(super) fn grid_table(&mut self, i: usize) -> usize {
        // `get_text_block(flush_left=True)`: to a blank or indented row.
        let mut end = i + 1;
        while self
            .get(end)
            .is_some_and(|r| !r.is_blank() && r.indent == 0)
        {
            end += 1;
        }
        let width = ColLine::new(&self.rows[i]).len();
        // Left edge: rows not starting with `+` or `|` go back to the parser.
        if let Some(k) = (i..end).find(|&k| !self.rows[k].body.starts_with(['+', '|'])) {
            end = k;
        }
        // Bottom border, searched upwards from the second-last row to the
        // third.
        if !grid_top(self.rows[end - 1].body) {
            let found = (i + 2..end.saturating_sub(1))
                .rev()
                .find(|&k| grid_top(self.rows[k].body));
            match found {
                Some(k) => end = k + 1,
                None => return self.malformed(i..end),
            }
        }
        // Right edge.
        let block: Vec<ColLine<'_>> = self.rows[i..end].iter().map(ColLine::new).collect();
        let ragged = self.rows[i..end]
            .iter()
            .zip(&block)
            .any(|(r, l)| l.len() != width || !r.body.ends_with(['+', '|']));
        if ragged {
            return self.malformed(i..end);
        }
        match parse_grid(&block) {
            Ok((_, border)) => {
                let tokens = border_tokens(&block, |line, col| border[line][col]);
                self.push(TABLE, i..end, tokens);
            }
            Err(Malformed) => return self.malformed(i..end),
        }
        end
    }

    /// A simple table from row `i` (docutils `isolate_simple_table`, then
    /// `SimpleTableParser`). Returns the next unconsumed row.
    pub(super) fn simple_table(&mut self, i: usize) -> usize {
        let top_len = self.rows[i].body.chars().count();
        let border_len = |k: usize| {
            let line = ColLine::new(&self.rows[k]);
            simple_border(&line.chars).then(|| self.rows[k].body.chars().count())
        };
        let last = self.rows.len() - 1;
        let mut found = None;
        let mut end = None;
        for k in i + 1..self.rows.len() {
            let Some(len) = border_len(k) else {
                continue;
            };
            if len != top_len {
                return self.malformed(i..k + 1);
            }
            let second = found.is_some();
            found = Some(k);
            if second || k == last || self.rows[k + 1].is_blank() {
                end = Some(k + 1);
                break;
            }
        }
        let Some(end) = end else {
            // No closing border: up to the last border found, or the rest.
            // The blank lines after it are the container's.
            let mut stop = found.map_or(self.rows.len(), |k| k + 1);
            while stop > i + 1 && self.rows[stop - 1].is_blank() {
                stop -= 1;
            }
            return self.malformed(i..stop);
        };
        let block: Vec<ColLine<'_>> = self.rows[i..end].iter().map(ColLine::new).collect();
        if parse_simple(&block).is_err() {
            return self.malformed(i..end);
        }
        let tokens = border_tokens(&block, |line, col| {
            let chars = &block[line].chars;
            let border = simple_border(chars) || span_line(chars);
            border && chars[col] != ' '
        });
        self.push(TABLE, i..end, tokens);
        end
    }

    /// docutils `malformed_table`: an error that swallows `rows`.
    fn malformed(&mut self, rows: Range<usize>) -> usize {
        let end = rows.end;
        self.push(ERROR, rows, Vec::new());
        end
    }
}

/// `TABLE_BORDER` tokens for every run of border columns.
fn border_tokens(block: &[ColLine<'_>], is_border: impl Fn(usize, usize) -> bool) -> Vec<Child> {
    let mut out = Vec::new();
    for (l, line) in block.iter().enumerate() {
        let mut run: Option<Range<usize>> = None;
        for col in 0..line.len() {
            let span = &line.spans[col];
            if is_border(l, col) && !span.is_empty() {
                run = Some(match run {
                    Some(r) if r.end == span.start => r.start..span.end,
                    Some(r) => {
                        out.push(Child::Token(TABLE_BORDER, r));
                        span.clone()
                    }
                    None => span.clone(),
                });
            } else if let Some(r) = run.take() {
                out.push(Child::Token(TABLE_BORDER, r));
            }
        }
        if let Some(r) = run {
            out.push(Child::Token(TABLE_BORDER, r));
        }
    }
    out
}

/// docutils' `StringList.get_2D_block(top, left, bottom, right)` then
/// removing pads: each line cut to `left..right` and right-stripped, then
/// the common indentation removed if it's between 0 and `right`.
fn block_2d(block: &[ColLine<'_>], lines: Range<usize>, left: usize, right: usize) -> Vec<String> {
    let cut: Vec<String> = block[lines]
        .iter()
        .map(|line| {
            let from = left.min(line.len());
            let to = right.min(line.len());
            let text: String = line.texts[from..to.max(from)].concat();
            text.trim_end().to_owned()
        })
        .collect();
    let indent = cut
        .iter()
        .filter(|l| !l.is_empty())
        .map(|l| l.chars().take_while(|c| c.is_whitespace()).count())
        .min()
        .unwrap_or(right)
        .min(right);
    cut.into_iter()
        .map(|l| {
            let l = if indent > 0 && indent < right {
                l.chars().skip(indent).collect()
            } else {
                l
            };
            l.replace('\0', "")
        })
        .collect()
}

/// docutils' `GridTableParser`: trace cells from their upper-left corners.
/// Returns the table and, per line and column, whether it's border.
fn parse_grid(source: &[ColLine<'_>]) -> Result<(Table, Vec<Vec<bool>>), Malformed> {
    let mut grid: Vec<Vec<char>> = source.iter().map(|l| l.chars.clone()).collect();
    // `find_head_body_sep`: at most one `+===+` line, not first or last.
    let mut head_sep = None;
    for (i, line) in grid.iter_mut().enumerate() {
        // `\+=[=+]+=\+ *$`.
        let is_sep = line.len() >= 5
            && line.starts_with(&['+', '='])
            && line.ends_with(&['=', '+'])
            && line.iter().all(|&c| c == '=' || c == '+');
        if is_sep {
            if head_sep.is_some() {
                return Err(Malformed);
            }
            head_sep = Some(i);
            line.iter_mut()
                .filter(|c| **c == '=')
                .for_each(|c| *c = '-');
        }
    }
    let bottom = grid.len() - 1;
    if head_sep == Some(0) || head_sep == Some(bottom) {
        return Err(Malformed);
    }
    let right = grid[0].len() - 1;
    let at = |r: usize, c: usize| grid[r].get(c).copied().unwrap_or(' ');

    let mut done = vec![-1_isize; grid[0].len()];
    let mut cells = Vec::new();
    let mut rowseps: Vec<usize> = vec![0];
    let mut colseps: Vec<usize> = vec![0];
    let mut corners = vec![(0, 0)];
    while !corners.is_empty() {
        let (top, left) = corners.remove(0);
        if top == bottom || left == right || top as isize <= done[left] {
            continue;
        }
        let Some((cell_bottom, cell_right, rs, cs)) = scan_cell(&at, bottom, right, top, left)
        else {
            continue;
        };
        rowseps.extend(rs);
        colseps.extend(cs);
        // `mark_done`: each text column is seen top to bottom, once.
        for seen in &mut done[left..cell_right] {
            if *seen != top as isize - 1 {
                return Err(Malformed);
            }
            *seen = cell_bottom as isize - 1;
        }
        cells.push((top, left, cell_bottom, cell_right));
        corners.push((top, cell_right));
        corners.push((cell_bottom, left));
        corners.sort_unstable();
    }
    if done[..right].iter().any(|&d| d != bottom as isize - 1) {
        return Err(Malformed);
    }

    // `structure_from_cells`.
    rowseps.sort_unstable();
    rowseps.dedup();
    colseps.sort_unstable();
    colseps.dedup();
    let row_of = |r: usize| rowseps.binary_search(&r).ok();
    let col_of = |c: usize| colseps.binary_search(&c).ok();
    let columns: Vec<usize> = colseps.windows(2).map(|w| w[1] - w[0] - 1).collect();
    let mut rows: Vec<Vec<Option<Cell>>> = vec![vec![None; columns.len()]; rowseps.len() - 1];
    let mut remaining = (rowseps.len() - 1) * columns.len();
    let mut border = vec![vec![true; grid[0].len()]; grid.len()];
    for &(top, left, cell_bottom, cell_right) in &cells {
        let (Some(row), Some(col), Some(row_end), Some(col_end)) = (
            row_of(top),
            col_of(left),
            row_of(cell_bottom),
            col_of(cell_right),
        ) else {
            return Err(Malformed);
        };
        if rows[row][col].is_some() {
            return Err(Malformed);
        }
        let (more_rows, more_cols) = (row_end - row - 1, col_end - col - 1);
        remaining = remaining
            .checked_sub((more_rows + 1) * (more_cols + 1))
            .ok_or(Malformed)?;
        let text = block_2d(source, top + 1..cell_bottom, left + 1, cell_right);
        rows[row][col] = Some(Cell {
            more_rows,
            more_cols,
            line: top + 1,
            text,
        });
        for line in &mut border[top + 1..cell_bottom] {
            line[left + 1..cell_right]
                .iter_mut()
                .for_each(|b| *b = false);
        }
    }
    if remaining != 0 {
        return Err(Malformed);
    }
    let split = head_sep.map_or(0, |sep| row_of(sep).unwrap_or(0));
    let body = rows.split_off(split);
    Ok((
        Table {
            columns,
            head: rows,
            body,
        },
        border,
    ))
}

type Seps = (Vec<usize>, Vec<usize>);

/// `scan_cell` → `scan_right` → `scan_down` → `scan_left` → `scan_up`:
/// the cell's bottom and right edges, and the row and column separators
/// noticed on the way.
fn scan_cell(
    at: &impl Fn(usize, usize) -> char,
    bottom: usize,
    right: usize,
    top: usize,
    left: usize,
) -> Option<(usize, usize, Vec<usize>, Vec<usize>)> {
    let mut colseps = Vec::new();
    for i in left + 1..=right {
        match at(top, i) {
            '+' => {
                colseps.push(i);
                if let Some((cell_bottom, (rs, cs))) = scan_down(at, bottom, top, left, i) {
                    colseps.extend(cs);
                    return Some((cell_bottom, i, rs, colseps));
                }
            }
            '-' => {}
            _ => return None,
        }
    }
    None
}

fn scan_down(
    at: &impl Fn(usize, usize) -> char,
    bottom: usize,
    top: usize,
    left: usize,
    right: usize,
) -> Option<(usize, Seps)> {
    let mut rowseps = Vec::new();
    for i in top + 1..=bottom {
        match at(i, right) {
            '+' => {
                rowseps.push(i);
                if let Some((rs, cs)) = scan_left(at, top, left, i, right) {
                    rowseps.extend(rs);
                    return Some((i, (rowseps, cs)));
                }
            }
            '|' => {}
            _ => return None,
        }
    }
    None
}

fn scan_left(
    at: &impl Fn(usize, usize) -> char,
    top: usize,
    left: usize,
    bottom: usize,
    right: usize,
) -> Option<Seps> {
    let mut colseps = Vec::new();
    for i in (left + 1..right).rev() {
        match at(bottom, i) {
            '+' => colseps.push(i),
            '-' => {}
            _ => return None,
        }
    }
    if at(bottom, left) != '+' {
        return None;
    }
    // `scan_up`.
    let mut rowseps = Vec::new();
    for i in (top + 1..bottom).rev() {
        match at(i, left) {
            '+' => rowseps.push(i),
            '|' => {}
            _ => return None,
        }
    }
    Some((rowseps, colseps))
}

/// docutils' `SimpleTableParser.span_pat` `-[ -]*$`.
fn span_line(line: &[char]) -> bool {
    line.first() == Some(&'-') && line.iter().all(|&c| c == '-' || c == ' ')
}

/// docutils' `SimpleTableParser`: columns from the top border, rows
/// accumulated until text appears in the first column again.
fn parse_simple(source: &[ColLine<'_>]) -> Result<Table, Malformed> {
    let mut block: Vec<Vec<char>> = source.iter().map(|l| l.chars.clone()).collect();
    let last = block.len() - 1;
    for i in [0, last] {
        block[i]
            .iter_mut()
            .filter(|c| **c == '=')
            .for_each(|c| *c = '-');
    }
    let mut head_sep = None;
    for (i, line) in block.iter_mut().enumerate() {
        if simple_border(line) {
            if head_sep.is_some() {
                return Err(Malformed);
            }
            head_sep = Some(i);
            line.iter_mut()
                .filter(|c| **c == '=')
                .for_each(|c| *c = '-');
        }
    }
    if head_sep == Some(0) || head_sep == Some(last) {
        return Err(Malformed);
    }

    let mut parser = Simple {
        source,
        block: &block,
        columns: Vec::new(),
        border_end: 0,
        rows: Vec::new(),
    };
    parser.columns = parser.parse_columns(&block[0])?;
    parser.border_end = parser.columns[parser.columns.len() - 1].1;
    let (first_start, first_end) = parser.columns[0];
    let mut start = 1;
    let mut text_found = false;
    for (offset, line) in block.iter().enumerate().skip(1) {
        if span_line(line) {
            parser.parse_row(start..offset, Some(offset))?;
            start = offset + 1;
            text_found = false;
        } else if line
            .get(first_start..first_end.min(line.len()))
            .is_some_and(|cols| cols.iter().any(|c| !c.is_whitespace()))
        {
            if text_found && offset != start {
                parser.parse_row(start..offset, None)?;
            }
            start = offset;
            text_found = true;
        } else if !text_found {
            start = offset + 1;
        }
    }

    let columns = parser.columns.iter().map(|(s, e)| e - s).collect();
    let mut rows = parser.rows;
    let first_body = head_sep
        .and_then(|sep| rows.iter().position(|row| row[0].line > sep))
        .unwrap_or(0);
    let body = rows.split_off(first_body);
    let wrap = |rows: Vec<Vec<Cell>>| {
        rows.into_iter()
            .map(|r| r.into_iter().map(Some).collect())
            .collect()
    };
    Ok(Table {
        columns,
        head: wrap(rows),
        body: wrap(body),
    })
}

struct Simple<'b, 'a> {
    source: &'b [ColLine<'a>],
    block: &'b [Vec<char>],
    columns: Vec<(usize, usize)>,
    border_end: usize,
    rows: Vec<Vec<Cell>>,
}

impl Simple<'_, '_> {
    /// `parse_columns`: runs of `-` in a border or span line.
    fn parse_columns(&self, line: &[char]) -> Result<Vec<(usize, usize)>, Malformed> {
        let mut cols = Vec::new();
        let mut end = 0;
        while let Some(begin) = (end..line.len()).find(|&k| line[k] == '-') {
            end = (begin..line.len())
                .find(|&k| line[k] == ' ')
                .unwrap_or(line.len());
            cols.push((begin, end));
        }
        if let Some(&(_, main_end)) = self.columns.last() {
            let last = cols.last_mut().ok_or(Malformed)?;
            if last.1 != self.border_end {
                return Err(Malformed);
            }
            last.1 = main_end;
        }
        Ok(cols)
    }

    /// `parse_row`: the rows `lines` under the current columns, or under
    /// the span line at `span`.
    fn parse_row(&mut self, lines: Range<usize>, span: Option<usize>) -> Result<(), Malformed> {
        if lines.is_empty() && span.is_none() {
            return Ok(());
        }
        let mut columns = match span {
            Some(k) => self.parse_columns(&self.block[k])?,
            None => self.columns.clone(),
        };
        self.check_columns(lines.clone(), &mut columns)?;
        // `init_row`.
        let mut cells = Vec::new();
        let mut i = 0;
        for &(start, end) in &columns {
            if self.columns.get(i).map(|c| c.0) != Some(start) {
                return Err(Malformed);
            }
            let mut more_cols = 0;
            while self.columns.get(i).ok_or(Malformed)?.1 != end {
                i += 1;
                more_cols += 1;
            }
            let text = block_2d(self.source, lines.clone(), start, end);
            cells.push(Cell {
                more_rows: 0,
                more_cols,
                line: lines.start,
                text,
            });
            i += 1;
        }
        self.rows.push(cells);
        Ok(())
    }

    /// `check_columns`: nothing but whitespace in column margins; text may
    /// overflow the last column, which then widens.
    fn check_columns(
        &mut self,
        lines: Range<usize>,
        columns: &mut [(usize, usize)],
    ) -> Result<(), Malformed> {
        let last = columns.len() - 1;
        let blank = |cols: &[char]| cols.iter().all(|c| c.is_whitespace());
        for i in 0..columns.len() {
            let (start, end) = columns[i];
            let next_start = columns.get(i + 1).map_or(usize::MAX, |c| c.0);
            for line in &self.block[lines.clone()] {
                let tail = &line[end.min(line.len())..];
                if i == last && !blank(tail) {
                    let text = &line[start.min(line.len())..];
                    let text_len =
                        text.len() - text.iter().rev().take_while(|c| c.is_whitespace()).count();
                    let new_end = start + text_len;
                    let main = self.columns.len() - 1;
                    columns[i] = (start, self.columns[main].1.max(new_end));
                    if new_end > self.columns[main].1 {
                        self.columns[main].1 = new_end;
                    }
                } else if !blank(&line[end.min(line.len())..next_start.min(line.len())]) {
                    return Err(Malformed);
                }
            }
        }
        Ok(())
    }
}
