//! Bullet, enumerated, field and option lists, following docutils 0.23
//! (`Body.bullet`, `list_item`, `enumerator`, `parse_enumerator`,
//! `is_enumerated_list_item`, `make_enumerator`, `field_marker`, `field`,
//! `option_marker`, `option_list_item`, and the `BulletList`,
//! `EnumeratedList`, `FieldList` and `OptionList` states).
//!
//! A list is its first item plus every following item the list's state
//! accepts, with blank lines allowed between items; anything else ends it.

use std::ops::Range;

use super::{Parser, Row, parse_rows, span, trim_blank_end};
use crate::SyntaxKind::{self, *};
use crate::tree::{Child, Node};
use crate::{BLANKS, advance};

/// Whether `body` matches one of docutils' list patterns (bullet,
/// enumerator, field marker, option marker), valid item or not. This is
/// what ends a definition list.
pub(super) fn starts_list_pattern(row: &Row<'_>) -> bool {
    let body = row.body;
    bullet(body).is_some()
        || enumerator(body).is_some()
        || field_marker(body).is_some()
        || option_marker(body, row.body_col).is_some()
}

/// What a list accepts as its next item.
enum State {
    Bullet(char),
    Enumerated {
        format: Format,
        /// The list's sequence (`#` lists are arabic).
        sequence: Sequence,
        last: u64,
        auto: bool,
    },
    Field,
    Option,
}

impl Parser<'_, '_> {
    /// A list starting at row `i`, if one does: the next unconsumed row.
    pub(super) fn list(&mut self, i: usize) -> Option<usize> {
        let body = self.rows[i].body;
        let (kind, mut state) = if let Some((c, _)) = bullet(body) {
            (BULLET_LIST, State::Bullet(c))
        } else if let Some(found) = enumerator(body) {
            let sequence = found.sequence(None);
            let ordinal = found.ordinal(sequence)?;
            self.valid_enumerator(i, ordinal, sequence, found.format)
                .then_some(())?;
            (
                ENUMERATED_LIST,
                State::Enumerated {
                    format: found.format,
                    sequence: if sequence == Sequence::Auto {
                        Sequence::Arabic
                    } else {
                        sequence
                    },
                    last: ordinal,
                    auto: sequence == Sequence::Auto,
                },
            )
        } else if field_marker(body).is_some() {
            (FIELD_LIST, State::Field)
        } else if option_marker(body, self.rows[i].body_col).is_some() {
            (OPTION_LIST, State::Option)
        } else {
            return None;
        };

        let (first, mut end) = self.list_item(i, &mut state, true)?;
        let mut items = vec![first];
        loop {
            // Item extents already include blank lines, so `end` is the
            // next non-blank row.
            let j = end;
            if self.rows.get(j).is_none_or(|r| r.indent > 0) {
                break;
            }
            match self.list_item(j, &mut state, false) {
                Some((item, next)) => {
                    items.push(item);
                    end = next;
                }
                None => break,
            }
        }
        let range = items[0].range.start..items[items.len() - 1].range.end;
        self.out.push(Child::Node(Node {
            kind,
            range,
            children: items.into_iter().map(Child::Node).collect(),
        }));
        Some(trim_blank_end(self.rows, i..end))
    }

    /// The item at row `j` if `state` accepts it (the first item was
    /// already checked against its own pattern). Returns the item and the
    /// end (exclusive, untrimmed) of its rows.
    fn list_item(&self, j: usize, state: &mut State, first: bool) -> Option<(Node, usize)> {
        let row = self.rows[j];
        match state {
            State::Bullet(c) => {
                let (found, end) = bullet(row.body).filter(|(found, _)| found == c)?;
                Some(self.marked_item(j, BULLET, found.len_utf8(), end))
            }
            State::Enumerated {
                format,
                sequence,
                last,
                auto,
            } => {
                let found = enumerator(row.body)?;
                let seq = found.sequence(Some(*sequence));
                let ordinal = found.ordinal(seq)?;
                if !first {
                    let continues = seq == Sequence::Auto
                        || (seq == *sequence && !*auto && Some(ordinal) == last.checked_add(1));
                    if found.format != *format
                        || !continues
                        || !self.valid_enumerator(j, ordinal, seq, found.format)
                    {
                        return None;
                    }
                }
                if seq == Sequence::Auto {
                    *auto = true;
                }
                *last = ordinal;
                Some(self.marked_item(j, ENUMERATOR, found.marker_len, found.end))
            }
            State::Field => {
                let (close, end) = field_marker(row.body)?;
                Some(self.field(j, close, end))
            }
            State::Option => {
                let (options, end) = option_marker(row.body, row.body_col)?;
                self.option_item(j, &options, end)
            }
        }
    }

    /// A `LIST_ITEM`: the marker token (`marker_len` bytes), then the body,
    /// which starts at byte `from`.
    fn marked_item(
        &self,
        j: usize,
        marker: SyntaxKind,
        marker_len: usize,
        from: usize,
    ) -> (Node, usize) {
        let row = self.rows[j];
        let known = from < row.body.len();
        let (rows, end) = self.item_rows(j, from, known);
        let mut children = vec![Child::Token(marker, row.at(0..marker_len))];
        children.extend(parse_rows(&rows, false));
        let last = trim_blank_end(self.rows, j..end);
        let node = Node {
            kind: LIST_ITEM,
            range: span(&self.rows[j..last]),
            children,
        };
        (node, end)
    }

    /// docutils `is_enumerated_list_item`: the ordinal is valid and the next
    /// line is missing, blank, indented, or starts with the next enumerator
    /// (or `#`) in the same format.
    fn valid_enumerator(&self, j: usize, ordinal: u64, sequence: Sequence, format: Format) -> bool {
        let Some(next) = self.rows.get(j + 1) else {
            return true;
        };
        if next.is_blank() || next.indent > 0 {
            return true;
        }
        let Some(following) = ordinal.checked_add(1).and_then(|o| sequence.render(o)) else {
            return false;
        };
        [following.as_str(), "#"]
            .iter()
            .any(|text| next.body.starts_with(&format!("{} ", format.wrap(text))))
    }

    /// A `FIELD`: `FIELD_NAME` (`:name:`, closing colon at byte `close`),
    /// then `FIELD_BODY` from byte `from`.
    fn field(&self, j: usize, close: usize, from: usize) -> (Node, usize) {
        let row = self.rows[j];
        let name = Node {
            kind: FIELD_NAME,
            range: row.start..row.body_at + close + 1,
            children: super::with_inline(
                vec![
                    Child::Token(FIELD_MARKER, row.at(0..1)),
                    Child::Token(FIELD_MARKER, row.at(close..close + 1)),
                ],
                &[(row.body_at + 1, &row.body[1..close])],
            ),
        };
        let (rows, end) = self.item_rows(j, from, false);
        let body = body_node(FIELD_BODY, &rows);
        let last = trim_blank_end(self.rows, j..end);
        let node = Node {
            kind: FIELD,
            range: span(&self.rows[j..last]),
            children: vec![Child::Node(name), Child::Node(body)],
        };
        (node, end)
    }

    /// An `OPTION_LIST_ITEM`, unless there's no description (docutils then
    /// treats the line as text).
    fn option_item(&self, j: usize, options: &[OptionSpan], from: usize) -> Option<(Node, usize)> {
        let row = self.rows[j];
        let (rows, end) = self.item_rows(j, from, false);
        rows.iter().any(|r| !r.is_blank()).then_some(())?;
        let mut group = Vec::new();
        for (n, option) in options.iter().enumerate() {
            // The first option takes the line's leading whitespace.
            let start = |at: usize| if n == 0 { row.start } else { row.body_at + at };
            if n > 0 {
                let comma = option.range.start - 2;
                group.push(Child::Token(OPTION_SEPARATOR, row.at(comma..comma + 1)));
            }
            let mut parts = vec![Child::Node(Node {
                kind: OPTION_STRING,
                range: start(option.string.start)..row.body_at + option.string.end,
                children: Vec::new(),
            })];
            if let Some(argument) = &option.argument {
                if let Some(equals) = option.equals {
                    parts.push(Child::Token(
                        OPTION_ARGUMENT_DELIMITER,
                        row.at(equals..equals + 1),
                    ));
                }
                parts.push(Child::Node(Node {
                    kind: OPTION_ARGUMENT,
                    range: row.at(argument.clone()),
                    children: Vec::new(),
                }));
            }
            group.push(Child::Node(Node {
                kind: OPTION,
                range: start(option.range.start)..row.body_at + option.range.end,
                children: parts,
            }));
        }
        let options_end = options[options.len() - 1].range.end;
        let group = Node {
            kind: OPTION_GROUP,
            range: row.start..row.body_at + options_end,
            children: group,
        };
        let description = body_node(DESCRIPTION, &rows);
        let last = trim_blank_end(self.rows, j..end);
        let node = Node {
            kind: OPTION_LIST_ITEM,
            range: span(&self.rows[j..last]),
            children: vec![Child::Node(group), Child::Node(description)],
        };
        Some((node, end))
    }
}

/// A body node (`FIELD_BODY`, `DESCRIPTION`) over `rows`' blocks: from its
/// first non-blank row to its last, or empty where the body would start.
fn body_node(kind: SyntaxKind, rows: &[Row<'_>]) -> Node {
    let first = rows.iter().position(|r| !r.is_blank());
    let range = match first {
        Some(first) => {
            let last = trim_blank_end(rows, first..rows.len());
            span(&rows[first..last])
        }
        None => rows[0].start..rows[0].start,
    };
    Node {
        kind,
        range,
        children: parse_rows(rows, false),
    }
}

/// `[-+*•‣⁃]( +|$)`: the bullet and where the item's text starts.
fn bullet(body: &str) -> Option<(char, usize)> {
    let c = body.chars().next()?;
    if !matches!(c, '-' | '+' | '*' | '\u{2022}' | '\u{2023}' | '\u{2043}') {
        return None;
    }
    let end = spaces_or_end(body, c.len_utf8())?;
    Some((c, end))
}

/// After a marker ending at `at`: `( +|$)`, returning where the text starts.
fn spaces_or_end(body: &str, at: usize) -> Option<usize> {
    let rest = &body[at..];
    let spaces = rest.len() - rest.trim_start_matches(BLANKS).len();
    (rest.is_empty() || spaces > 0).then_some(at + spaces)
}

/// Enumerator formats: `(1)`, `1)`, `1.`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Parens,
    Rparen,
    Period,
}

impl Format {
    fn wrap(self, text: &str) -> String {
        match self {
            Self::Parens => format!("({text})"),
            Self::Rparen => format!("{text})"),
            Self::Period => format!("{text}."),
        }
    }
}

/// Enumerator sequences, in docutils' order, plus `#`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sequence {
    Arabic,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    Auto,
}

impl Sequence {
    const ORDER: [Self; 5] = [
        Self::Arabic,
        Self::LowerAlpha,
        Self::UpperAlpha,
        Self::LowerRoman,
        Self::UpperRoman,
    ];

    /// docutils' `sequenceregexps`.
    fn matches(self, text: &str) -> bool {
        let all = |f: fn(u8) -> bool| !text.is_empty() && text.bytes().all(f);
        match self {
            Self::Arabic => all(|b| b.is_ascii_digit()),
            Self::LowerAlpha => text.len() == 1 && all(|b| b.is_ascii_lowercase()),
            Self::UpperAlpha => text.len() == 1 && all(|b| b.is_ascii_uppercase()),
            Self::LowerRoman => all(|b| b"ivxlcdm".contains(&b)),
            Self::UpperRoman => all(|b| b"IVXLCDM".contains(&b)),
            Self::Auto => text == "#",
        }
    }

    /// The enumerator text for `ordinal` (docutils `make_enumerator`), or
    /// `None` when out of range.
    fn render(self, ordinal: u64) -> Option<String> {
        match self {
            Self::Auto => Some("#".to_owned()),
            Self::Arabic => Some(ordinal.to_string()),
            Self::LowerAlpha | Self::UpperAlpha => {
                let letter = u8::try_from(ordinal)
                    .ok()
                    .filter(|o| (1..=26).contains(o))?;
                let base = if self == Self::LowerAlpha { b'a' } else { b'A' };
                Some(char::from(base + letter - 1).to_string())
            }
            Self::LowerRoman => roman(ordinal).map(|r| r.to_lowercase()),
            Self::UpperRoman => roman(ordinal),
        }
    }
}

/// A matched enumerator.
struct Enumerator<'a> {
    format: Format,
    text: &'a str,
    /// Length of the enumerator with its punctuation.
    marker_len: usize,
    /// Where the item's text starts.
    end: usize,
}

impl Enumerator<'_> {
    /// docutils `parse_enumerator`: `#`; else the expected sequence if it
    /// matches; else (without one) `i`/`I` as Roman; else the first
    /// matching sequence in order.
    fn sequence(&self, expected: Option<Sequence>) -> Sequence {
        if self.text == "#" {
            return Sequence::Auto;
        }
        match expected {
            Some(expected) if expected.matches(self.text) => return expected,
            Some(_) => {}
            None if self.text == "i" => return Sequence::LowerRoman,
            None if self.text == "I" => return Sequence::UpperRoman,
            None => {}
        }
        Sequence::ORDER
            .into_iter()
            .find(|s| s.matches(self.text))
            .unwrap_or(Sequence::Arabic)
    }

    /// The ordinal under `sequence`, or `None` if invalid (a malformed
    /// Roman numeral).
    fn ordinal(&self, sequence: Sequence) -> Option<u64> {
        let first = self.text.bytes().next()?;
        match sequence {
            Sequence::Auto => Some(1),
            Sequence::Arabic => self.text.parse().ok(),
            Sequence::LowerAlpha => Some(u64::from(first - b'a' + 1)),
            Sequence::UpperAlpha => Some(u64::from(first - b'A' + 1)),
            Sequence::LowerRoman | Sequence::UpperRoman => from_roman(self.text),
        }
    }
}

/// docutils' enumerator pattern `(\(enum\)|enum\)|enum\.)( +|$)`.
fn enumerator(body: &str) -> Option<Enumerator<'_>> {
    let (format, inner) = match body.strip_prefix('(') {
        Some(rest) => (Format::Parens, rest),
        None => (Format::Period, body),
    };
    let close = inner.find([')', '.'])?;
    let format = match (format, &inner[close..close + 1]) {
        (Format::Parens, ")") => Format::Parens,
        (Format::Parens, _) => return None,
        (_, ")") => Format::Rparen,
        _ => Format::Period,
    };
    let text = &inner[..close];
    if text != "#" && !Sequence::ORDER.iter().any(|s| s.matches(text)) {
        return None;
    }
    let marker_len = body.len() - inner.len() + close + 1;
    let end = spaces_or_end(body, marker_len)?;
    Some(Enumerator {
        format,
        text,
        marker_len,
        end,
    })
}

/// The kind and ordinal of a list's first enumerator, given the marker as
/// written (`iv.`, `(a)`, `#.`): docutils' `enumtype` name (`None` for
/// arabic, which Ω leaves implicit) and the number it stands for.
pub(crate) fn describe_enumerator(marker: &str) -> Option<(Option<&'static str>, u64)> {
    let found = enumerator(marker)?;
    let sequence = found.sequence(None);
    let ordinal = found.ordinal(sequence)?;
    let name = match sequence {
        Sequence::Arabic | Sequence::Auto => None,
        Sequence::LowerAlpha => Some("loweralpha"),
        Sequence::UpperAlpha => Some("upperalpha"),
        Sequence::LowerRoman => Some("lowerroman"),
        Sequence::UpperRoman => Some("upperroman"),
    };
    Some((name, ordinal))
}

/// The enumerator text (without punctuation) for `ordinal` in the list kind
/// `enumtype` names, or `None` when it has no spelling there (past `z`).
pub(crate) fn enumerator_text(enumtype: Option<&str>, ordinal: u64) -> Option<String> {
    let sequence = match enumtype {
        Some("loweralpha") => Sequence::LowerAlpha,
        Some("upperalpha") => Sequence::UpperAlpha,
        Some("lowerroman") => Sequence::LowerRoman,
        Some("upperroman") => Sequence::UpperRoman,
        _ => Sequence::Arabic,
    };
    sequence.render(ordinal)
}

const ROMAN: [(u64, &str); 13] = [
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];

/// Canonical uppercase Roman numeral for 1..=4999, as docutils'
/// `RomanNumeral` writes them (thousands as repeated `M`).
fn roman(mut n: u64) -> Option<String> {
    if !(1..=4999).contains(&n) {
        return None;
    }
    let mut out = String::new();
    for (value, digits) in ROMAN {
        while n >= value {
            out.push_str(digits);
            n -= value;
        }
    }
    Some(out)
}

/// docutils `RomanNumeral.from_string`: a well-formed numeral, all upper or
/// all lower case. Well-formed means it's the canonical spelling of its
/// value.
fn from_roman(text: &str) -> Option<u64> {
    let upper = text.to_ascii_uppercase();
    if text != upper && text != text.to_ascii_lowercase() {
        return None;
    }
    let mut value = 0;
    let mut rest = upper.as_str();
    for (n, digits) in ROMAN {
        while let Some(after) = rest.strip_prefix(digits) {
            value += n;
            rest = after;
        }
    }
    (rest.is_empty() && roman(value).as_deref() == Some(upper.as_str())).then_some(value)
}

/// docutils' field-marker pattern
/// `:(?![: ])([^:\\]|\\.|:(?!([ `]|$)))*(?<! ):( +|$)`: the closing colon's
/// offset and where the body starts.
pub(crate) fn field_marker(body: &str) -> Option<(usize, usize)> {
    let name = body.strip_prefix(':')?;
    if name.starts_with([':', ' ', '\t']) || name.is_empty() {
        return None;
    }
    // The name runs greedily; it can only stop at a `:` it can't contain
    // (one followed by a space, a backquote or the end), and that `:` must
    // close it.
    let bytes = body.as_bytes();
    let mut p = 1;
    while p < bytes.len() {
        match bytes[p] {
            b'\\' if p + 1 < bytes.len() => {
                p += 1 + body[p + 1..].chars().next().map_or(1, char::len_utf8);
            }
            b'\\' => return None,
            b':' if matches!(bytes.get(p + 1), None | Some(b' ' | b'\t' | b'`')) => break,
            _ => p += 1,
        }
    }
    let closes = bytes.get(p) == Some(&b':') && !matches!(bytes[p - 1], b' ' | b'\t');
    if !closes {
        return None;
    }
    let end = spaces_or_end(body, p + 1)?;
    Some((p, end))
}

/// One option in an option marker, as byte ranges of the line's body.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OptionSpan {
    range: Range<usize>,
    string: Range<usize>,
    argument: Option<Range<usize>>,
    /// The `=` before the argument, if that's its delimiter.
    equals: Option<usize>,
}

/// docutils' option-marker pattern `option(, option)*(  +| ?$)`, matched
/// with the same priorities as Python's backtracking regex (greedy
/// repetition, alternatives in order), so the description starts where
/// docutils says it does. Returns the options and where the description
/// starts.
///
/// `col` is the absolute column of `body`, which decides how wide a tab
/// after the options is.
fn option_marker(body: &str, col: usize) -> Option<(Vec<OptionSpan>, usize)> {
    let mut failed = vec![false; body.len() + 1];
    options_from(body, col, 0, &mut failed)
}

/// Options from `pos` to the end of the marker. A position that failed once
/// fails always (what follows doesn't depend on what came before), so
/// `failed` keeps the search linear.
fn options_from(
    body: &str,
    col: usize,
    pos: usize,
    failed: &mut [bool],
) -> Option<(Vec<OptionSpan>, usize)> {
    let b = body.as_bytes();
    let blank = |p: usize| matches!(b.get(p), Some(b' ' | b'\t'));
    // The width of the blank run at `p`, tabs expanded.
    let gap = |p: usize| {
        let run = body[p..].len() - body[p..].trim_start_matches(BLANKS).len();
        (
            run,
            advance(advance(col, &body[..p]), &body[p..p + run]) - advance(col, &body[..p]),
        )
    };
    if failed[pos] {
        return None;
    }
    for option in option_candidates(b, pos) {
        let end = option.range.end;
        if b.get(end) == Some(&b',')
            && blank(end + 1)
            && gap(end + 1).1 == 1
            && let Some((mut rest, stop)) = options_from(body, col, end + 2, failed)
        {
            rest.insert(0, option);
            return Some((rest, stop));
        }
        let (run, width) = gap(end);
        let terminal = if width >= 2 {
            Some(end + run)
        } else {
            (end == b.len()).then_some(end)
        };
        if let Some(stop) = terminal {
            return Some((vec![option], stop));
        }
    }
    failed[pos] = true;
    None
}

/// Every way one option can match at `pos`, best first: `shortopt` then
/// `longopt`, each with its argument before without.
fn option_candidates(b: &[u8], pos: usize) -> Vec<OptionSpan> {
    let alnum = |p: usize| b.get(p).is_some_and(u8::is_ascii_alphanumeric);
    let mut out = Vec::new();
    let with =
        |out: &mut Vec<OptionSpan>, string: Range<usize>, delimiter: usize, arg_at: usize| {
            for end in optarg_ends(b, arg_at) {
                out.push(OptionSpan {
                    range: string.start..end,
                    string: string.clone(),
                    argument: Some(arg_at..end),
                    equals: (b[delimiter] == b'=' && delimiter < arg_at).then_some(delimiter),
                });
            }
        };
    let bare = |string: Range<usize>| OptionSpan {
        range: string.clone(),
        string,
        argument: None,
        equals: None,
    };
    // shortopt: (-|\+)alphanum( ?optarg)?
    if matches!(b.get(pos), Some(b'-' | b'+')) && alnum(pos + 1) {
        let p = pos + 2;
        if b.get(p) == Some(&b' ') {
            with(&mut out, pos..p, p, p + 1);
        }
        with(&mut out, pos..p, p, p);
        out.push(bare(pos..p));
    }
    // longopt: (--|/)optname([ =]optarg)?
    let name_at = if b[pos..].starts_with(b"--") {
        Some(pos + 2)
    } else if b.get(pos) == Some(&b'/') {
        Some(pos + 1)
    } else {
        None
    };
    if let Some(q) = name_at.filter(|&q| alnum(q)) {
        for e in alnumplus_ends(b, q + 1) {
            if matches!(b.get(e), Some(b' ' | b'=')) {
                with(&mut out, pos..e, e, e + 1);
            }
            out.push(bare(pos..e));
        }
    }
    out
}

/// Ends of `[a-zA-Z0-9_-]*` from `p`, longest first.
fn alnumplus_ends(b: &[u8], p: usize) -> Vec<usize> {
    let run = b[p.min(b.len())..]
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        .count();
    (p..=p + run).rev().collect()
}

/// Ends of `optarg` (`[a-zA-Z][a-zA-Z0-9_-]*` or `<[^<>]+>`) from `p`,
/// longest first.
fn optarg_ends(b: &[u8], p: usize) -> Vec<usize> {
    match b.get(p) {
        Some(c) if c.is_ascii_alphabetic() => alnumplus_ends(b, p + 1),
        Some(b'<') => {
            let inner = b[p + 1..]
                .iter()
                .take_while(|&&c| c != b'<' && c != b'>')
                .count();
            if inner > 0 && b.get(p + 1 + inner) == Some(&b'>') {
                vec![p + inner + 2]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roman_numerals() {
        assert_eq!(from_roman("iv"), Some(4));
        assert_eq!(from_roman("MMMMCMXCIX"), Some(4999));
        assert_eq!(from_roman("iiii"), None);
        assert_eq!(from_roman("Ii"), None);
        assert_eq!(from_roman("MMMMM"), None);
        assert_eq!(roman(1994).as_deref(), Some("MCMXCIV"));
        assert_eq!(roman(5000), None);
    }

    #[test]
    fn enumerators() {
        let e = |s| enumerator(s).map(|e| (e.format, e.text, e.marker_len, e.end));
        assert_eq!(e("1. a"), Some((Format::Period, "1", 2, 3)));
        assert_eq!(e("(iv) a"), Some((Format::Parens, "iv", 4, 5)));
        assert_eq!(e("#)"), Some((Format::Rparen, "#", 2, 2)));
        assert_eq!(e("1.a"), None);
        assert_eq!(e("aa. x"), None);
        assert_eq!(e("(1. x"), None);
    }

    #[test]
    fn field_markers() {
        assert_eq!(field_marker(":a: b"), Some((2, 4)));
        assert_eq!(field_marker(":a:b: c"), Some((4, 6)));
        assert_eq!(field_marker(":a\\: b: c"), Some((6, 8)));
        assert_eq!(field_marker(":a:"), Some((2, 3)));
        assert_eq!(field_marker(": a: b"), None);
        assert_eq!(field_marker(":a : b"), None);
        assert_eq!(field_marker(":a:b"), None);
        assert_eq!(field_marker(":a:`b`: c"), None);
    }

    #[test]
    fn option_markers() {
        let ends = |s| option_marker(s, 0).map(|(o, end)| (o.len(), end));
        assert_eq!(ends("-a  one"), Some((1, 4)));
        assert_eq!(ends("-a"), Some((1, 2)));
        // `one` is the argument; with no description the line is text.
        assert_eq!(ends("-a one"), Some((1, 6)));
        assert_eq!(ends("-f FILE  read"), Some((1, 9)));
        assert_eq!(ends("-f FILE read"), None);
        assert_eq!(ends("-a, --all  x"), Some((2, 11)));
        assert_eq!(ends("--file=F  x"), Some((1, 10)));
        assert_eq!(ends("-f 1  x"), None);
        let (options, _) = option_marker("--file=FILE  x", 0).unwrap();
        assert_eq!(options[0].string, 0..6);
        assert_eq!(options[0].equals, Some(6));
        assert_eq!(options[0].argument, Some(7..11));
        let (options, _) = option_marker("-fFILE  x", 0).unwrap();
        assert_eq!(
            (options[0].string.clone(), options[0].argument.clone()),
            (0..2, Some(2..6))
        );
    }
}
