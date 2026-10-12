//! Inline markup, following docutils 0.23's `Inliner` (`parsers/rst/states.py`):
//! emphasis, strong, inline literals, interpreted text with roles, hyperlink
//! references (phrase, simple, anonymous, with embedded URIs or aliases),
//! inline internal targets, substitution references, footnote and citation
//! references, standalone URIs and email addresses, and `PROBLEMATIC`
//! start-strings with no end-string.
//!
//! docutils works on the text element's lines joined with `\n`, with each
//! escaping backslash turned into NUL (`escape2null`, one character for
//! one). The port does the same on a `Vec<char>` that remembers each
//! character's byte offset, so every match maps straight back to the source.
//! Regular expressions are replaced by hand-written matchers that try
//! alternatives in the same order and with the same greed as Python's
//! backtracking engine, because docutils' results depend on that order.

mod chars;

use std::ops::Range;

use crate::SyntaxKind::{self, *};
use crate::tree::{Child, Node};

/// Parse the inline markup of a text element whose text is `segments`
/// (absolute byte offset, text) joined with `\n`. Returns the inline nodes,
/// in order, with absolute byte ranges.
pub(crate) fn parse(segments: &[(usize, &str)]) -> Vec<Child> {
    let text = Text::new(segments);
    let mut out = Vec::new();
    let mut lo = 0;
    let mut pending = 0;
    while let Some(found) = text.search_initial(lo) {
        let (next, node) = text.construct(found, lo);
        if let Some(node) = node {
            text.implicit(pending, node.start, &mut out);
            pending = node.end;
            out.push(node.child);
        }
        lo = next;
    }
    text.implicit(pending, text.chars.len(), &mut out);
    out
}

/// A text element's text as docutils' inliner sees it.
struct Text {
    /// Characters, with escaping backslashes as NUL.
    chars: Vec<char>,
    /// Byte range of each character in the source (the `\n` between
    /// segments has an empty range at the end of the previous segment).
    spans: Vec<Range<usize>>,
}

/// A recognized construct, as a text-index range plus its CST child.
struct Found {
    start: usize,
    end: usize,
    child: Child,
}

/// What the initial search found at a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Initial {
    /// A start-string: `**`, `*`, ` `` `, `` _` `` or `|`, at `at`.
    Start { at: usize, len: usize },
    /// `refname_` or `refname__`: name `at..name_end`, ending at `end`.
    Reference {
        at: usize,
        name_end: usize,
        end: usize,
    },
    /// `[label]_`, ending at `end`; `citation` if the label is a citation
    /// label.
    Footnote {
        at: usize,
        end: usize,
        citation: bool,
    },
    /// A backquote at `quote`, with a `:role:` prefix starting at `at` if
    /// `at < quote`.
    Backquote { at: usize, quote: usize },
}

impl Text {
    fn new(segments: &[(usize, &str)]) -> Self {
        let mut chars = Vec::new();
        let mut spans = Vec::new();
        for (n, (at, text)) in segments.iter().enumerate() {
            if n > 0 {
                let end = spans.last().map_or(*at, |s: &Range<usize>| s.end);
                chars.push('\n');
                spans.push(end..end);
            }
            for (offset, c) in text.char_indices() {
                chars.push(c);
                spans.push(at + offset..at + offset + c.len_utf8());
            }
        }
        // `escape2null`: each backslash becomes NUL; the character after it
        // is kept and never itself an escape.
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '\\' {
                chars[i] = '\0';
                i += 2;
            } else {
                i += 1;
            }
        }
        Self { chars, spans }
    }

    fn get(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn is(&self, i: usize, c: char) -> bool {
        self.get(i) == Some(c)
    }

    fn starts(&self, i: usize, s: &str) -> bool {
        s.chars().enumerate().all(|(k, c)| self.is(i + k, c))
    }

    /// Byte range of text indices `range`.
    fn bytes(&self, range: Range<usize>) -> Range<usize> {
        self.spans[range.start].start..self.spans[range.end - 1].end
    }

    fn marker(&self, range: Range<usize>) -> Child {
        Child::Token(INLINE_MARKER, self.bytes(range))
    }

    fn node(&self, kind: SyntaxKind, range: Range<usize>, children: Vec<Child>) -> Found {
        Found {
            start: range.start,
            end: range.end,
            child: Child::Node(Node {
                kind,
                range: self.bytes(range),
                children,
            }),
        }
    }

    /// docutils' `start_string_prefix`: at the start of the text being
    /// scanned (`lo`), or after whitespace, an opener or a delimiter.
    fn prefix_ok(&self, at: usize, lo: usize) -> bool {
        at == lo
            || self.get(at - 1).is_some_and(|c| {
                is_space(c)
                    || chars::in_table(c, chars::OPENERS)
                    || chars::in_table(c, chars::DELIMITERS)
            })
    }

    /// docutils' `end_string_suffix`: at the end, or before whitespace,
    /// NUL, a closing delimiter, a delimiter or a closer.
    fn suffix_ok(&self, at: usize, hi: usize) -> bool {
        at == hi
            || self.get(at).is_some_and(|c| {
                is_space(c)
                    || c == '\0'
                    || chars::in_table(c, chars::CLOSING_DELIMITERS)
                    || chars::in_table(c, chars::DELIMITERS)
                    || chars::in_table(c, chars::CLOSERS)
            })
    }

    /// `(?!\s)` at `at`.
    fn no_space_at(&self, at: usize) -> bool {
        self.get(at).is_none_or(|c| !is_space(c))
    }

    /// Ends of a docutils "simple name" starting at `at`, longest first
    /// (the order Python's backtracking tries them).
    fn simplename_ends(&self, at: usize) -> Vec<usize> {
        let word = |i: usize| self.get(i).is_some_and(|c| c != '_' && is_word(c));
        let mut ends = Vec::new();
        let mut i = at;
        if !word(i) {
            return ends;
        }
        loop {
            while word(i) {
                i += 1;
                ends.push(i);
            }
            let separator = self
                .get(i)
                .is_some_and(|c| matches!(c, '-' | '.' | '_' | '+' | ':'));
            if separator && word(i + 1) {
                i += 1;
            } else {
                break;
            }
        }
        ends.reverse();
        ends
    }

    /// docutils' `patterns.initial`, searched from `lo`.
    fn search_initial(&self, lo: usize) -> Option<Initial> {
        (lo..self.chars.len()).find_map(|at| self.initial_at(at, lo))
    }

    fn initial_at(&self, at: usize, lo: usize) -> Option<Initial> {
        if !self.prefix_ok(at, lo) {
            return None;
        }
        let hi = self.chars.len();
        // Simple start-strings, each followed by a non-space.
        let starts: [(&str, Option<char>); 5] = [
            ("**", None),
            ("*", Some('*')),
            ("``", None),
            ("_`", None),
            ("|", Some('|')),
        ];
        for (s, not_next) in starts {
            let len = s.chars().count();
            if self.starts(at, s)
                && not_next.is_none_or(|c| !self.is(at + len, c))
                && self.no_space_at(at + len)
            {
                return Some(Initial::Start { at, len });
            }
        }
        // Whole constructs: `name_`, `name__`, `[label]_`.
        for name_end in self.simplename_ends(at) {
            for refend in ["__", "_"] {
                let end = name_end + refend.len();
                if self.starts(name_end, refend) && self.suffix_ok(end, hi) {
                    return Some(Initial::Reference { at, name_end, end });
                }
            }
        }
        if self.is(at, '[')
            && let Some(close) = (at + 1..hi).find(|&k| self.is(k, ']'))
        {
            let label: String = self.chars[at + 1..close].iter().collect();
            let footnote = (!label.is_empty() && label.bytes().all(|b| b.is_ascii_digit()))
                || label == "*"
                || label
                    .strip_prefix('#')
                    .is_some_and(|name| name.is_empty() || self.is_simplename(at + 2, close));
            let citation = !footnote && self.is_simplename(at + 1, close);
            let end = close + 2;
            if (footnote || citation) && self.is(close + 1, '_') && self.suffix_ok(end, hi) {
                return Some(Initial::Footnote { at, end, citation });
            }
        }
        // Interpreted text or a phrase reference, with an optional
        // `:role:` prefix.
        let backquote = |quote: usize| {
            self.is(quote, '`') && !self.is(quote + 1, '`') && self.no_space_at(quote + 1)
        };
        if self.is(at, ':') {
            for name_end in self.simplename_ends(at + 1) {
                if self.is(name_end, ':') && backquote(name_end + 1) {
                    return Some(Initial::Backquote {
                        at,
                        quote: name_end + 1,
                    });
                }
            }
        }
        backquote(at).then_some(Initial::Backquote { at, quote: at })
    }

    fn is_simplename(&self, from: usize, to: usize) -> bool {
        self.simplename_ends(from).contains(&to)
    }

    /// docutils `quoted_start`: the start-string `at..end` sits between a
    /// matching pair of opener and closer (or ends the text).
    fn quoted_start(&self, at: usize, end: usize, lo: usize) -> bool {
        if at == lo {
            return false;
        }
        let Some(post) = self.get(end) else {
            return true;
        };
        let pre = self.chars[at - 1];
        chars::MATCHING_PAIRS.contains(&(pre, post))
    }

    /// Handle what the initial search found. Returns where scanning resumes
    /// and the construct, if any.
    fn construct(&self, found: Initial, lo: usize) -> (usize, Option<Found>) {
        match found {
            Initial::Start { at, len } => self.inline_obj(at, len, lo),
            Initial::Reference { at, name_end, end } => {
                let node = self.node(REFERENCE, at..end, vec![self.marker(name_end..end)]);
                (end, Some(node))
            }
            Initial::Footnote { at, end, citation } => {
                let kind = if citation {
                    CITATION_REFERENCE
                } else {
                    FOOTNOTE_REFERENCE
                };
                let children = vec![self.marker(at..at + 1), self.marker(end - 2..end)];
                (end, Some(self.node(kind, at..end, children)))
            }
            Initial::Backquote { at, quote } => self.interpreted_or_phrase_ref(at, quote, lo),
        }
    }

    /// docutils `inline_obj` for emphasis, strong, literals, inline targets
    /// and substitution references.
    fn inline_obj(&self, at: usize, len: usize, lo: usize) -> (usize, Option<Found>) {
        let start: String = self.chars[at..at + len].iter().collect();
        let open = at + len;
        if self.quoted_start(at, open, lo) {
            return (open, None);
        }
        let (kind, ends, escape_blocks): (SyntaxKind, &[&str], bool) = match start.as_str() {
            "**" => (STRONG, &["**"], true),
            "*" => (EMPHASIS, &["*"], true),
            "``" => (INLINE_LITERAL, &["``"], false),
            "_`" => (INLINE_TARGET, &["`"], true),
            _ => (SUBSTITUTION_REFERENCE, &["|__", "|_", "|"], true),
        };
        let hi = self.chars.len();
        // The end pattern is searched in the text after the start-string, so
        // its look-behind sees nothing at that first position.
        let end = (open..hi).find_map(|q| {
            let before_ok = q == open
                || self
                    .get(q - 1)
                    .is_some_and(|c| !is_space(c) && !(escape_blocks && c == '\0'));
            if !before_ok {
                return None;
            }
            ends.iter().find_map(|e| {
                let stop = q + e.chars().count();
                (self.starts(q, e) && self.suffix_ok(stop, hi)).then_some((q, stop))
            })
        });
        match end {
            Some((q, stop)) if q > open => {
                if kind == SUBSTITUTION_REFERENCE && stop > q + 1 {
                    // `|name|_` or `|name|__`: a reference around the
                    // substitution reference.
                    let inner = self.node(
                        SUBSTITUTION_REFERENCE,
                        at..q + 1,
                        vec![self.marker(at..open), self.marker(q..q + 1)],
                    );
                    let outer = self.node(
                        REFERENCE,
                        at..stop,
                        vec![inner.child, self.marker(q + 1..stop)],
                    );
                    return (stop, Some(outer));
                }
                let children = vec![self.marker(at..open), self.marker(q..stop)];
                (stop, Some(self.node(kind, at..stop, children)))
            }
            _ => (open, Some(self.problematic(at..open))),
        }
    }

    fn problematic(&self, range: Range<usize>) -> Found {
        self.node(PROBLEMATIC, range, Vec::new())
    }

    /// docutils `interpreted_or_phrase_ref`: the backquote at `quote`, with
    /// a role prefix from `at` if `at < quote`.
    fn interpreted_or_phrase_ref(
        &self,
        at: usize,
        quote: usize,
        lo: usize,
    ) -> (usize, Option<Found>) {
        let prefix_role = at < quote;
        let open = quote + 1;
        if !prefix_role && self.quoted_start(at, open, lo) {
            return (open, None);
        }
        let hi = self.chars.len();
        let Some((close, suffix_role, refend, stop)) =
            (open..hi).find_map(|q| self.interpreted_end(q, open, hi))
        else {
            return (open, Some(self.problematic(quote..open)));
        };
        if close == open {
            return (open, Some(self.problematic(quote..open)));
        }
        if suffix_role.is_some() && prefix_role {
            return (stop, Some(self.problematic(at..stop)));
        }
        if let Some(refend) = refend {
            if prefix_role || suffix_role.is_some() {
                return (stop, Some(self.problematic(at..stop)));
            }
            return (stop, Some(self.phrase_ref(quote, close, refend, stop)));
        }
        let mut children = Vec::new();
        if prefix_role {
            children.push(Child::Token(ROLE, self.bytes(at..quote)));
        }
        children.push(self.marker(quote..open));
        children.push(self.marker(close..close + 1));
        if let Some(role) = suffix_role {
            children.push(Child::Token(ROLE, self.bytes(role)));
        }
        (stop, Some(self.node(INTERPRETED_TEXT, at..stop, children)))
    }

    /// docutils' `interpreted_or_phrase_ref` end pattern at `q`: the closing
    /// backquote, an optional `:role:` suffix, an optional `_`/`__`, then
    /// the end-string suffix. Returns (backquote, role, refend, end).
    #[allow(clippy::type_complexity)]
    fn interpreted_end(
        &self,
        q: usize,
        open: usize,
        hi: usize,
    ) -> Option<(usize, Option<Range<usize>>, Option<Range<usize>>, usize)> {
        if !self.is(q, '`') {
            return None;
        }
        // `(?<!(?<!\x00)[\s\x00])`, seeing nothing before `open`.
        if q > open {
            let c = self.chars[q - 1];
            let escaped = q - 1 > open && self.chars[q - 2] == '\0';
            if (is_space(c) || c == '\0') && !escaped {
                return None;
            }
        }
        let after = q + 1;
        let mut roles: Vec<Option<Range<usize>>> = Vec::new();
        if self.is(after, ':') {
            for name_end in self.simplename_ends(after + 1) {
                if self.is(name_end, ':') {
                    roles.push(Some(after..name_end + 1));
                }
            }
        }
        roles.push(None);
        for role in roles {
            let from = role.as_ref().map_or(after, |r| r.end);
            for refend in ["__", "_", ""] {
                let stop = from + refend.len();
                if self.starts(from, refend) && self.suffix_ok(stop, hi) {
                    let refend = (!refend.is_empty()).then_some(from..stop);
                    return Some((q, role, refend, stop));
                }
            }
        }
        None
    }

    /// docutils `phrase_ref`: `` `text <target>`_ `` and friends.
    fn phrase_ref(&self, quote: usize, close: usize, refend: Range<usize>, stop: usize) -> Found {
        let mut children = vec![self.marker(quote..quote + 1)];
        if let Some(open) = self.embedded_link(quote + 1, close) {
            children.push(
                self.node(
                    EMBEDDED_TARGET,
                    open..close,
                    vec![self.marker(open..open + 1), self.marker(close - 1..close)],
                )
                .child,
            );
        }
        children.push(self.marker(close..close + 1));
        children.push(self.marker(refend));
        self.node(REFERENCE, quote..stop, children)
    }

    /// docutils' `embedded_link` pattern on the reference text
    /// `from..to`: `(?:[ \n]+|^)<(?!\s)(([^<>]|\x00[<>])+)(?<![\s\x00])>$`.
    /// Returns where the `<` is.
    fn embedded_link(&self, from: usize, to: usize) -> Option<usize> {
        if to < from + 3 || !self.is(to - 1, '>') {
            return None;
        }
        let before_close = self.chars[to - 2];
        if is_space(before_close) || before_close == '\0' {
            return None;
        }
        // Inside, every `<` or `>` must be escaped, so the opening `<` is
        // the last unescaped one.
        let escaped = |k: usize| k > from && self.chars[k - 1] == '\0';
        let mut k = to - 2;
        loop {
            match self.chars[k] {
                '<' if !escaped(k) => break,
                '>' if !escaped(k) => return None,
                _ => {}
            }
            if k == from {
                return None;
            }
            k -= 1;
        }
        let starts_ok = k == from || matches!(self.chars[k - 1], ' ' | '\n');
        (starts_ok && k + 1 < to - 1 && !is_space(self.chars[k + 1])).then_some(k)
    }

    /// docutils `implicit_inline` on `lo..hi`: standalone URIs and email
    /// addresses, searched with `lo` and `hi` as start and end of text, and
    /// recursively on the text before and after each one found.
    fn implicit(&self, lo: usize, hi: usize, out: &mut Vec<Child>) {
        if lo >= hi {
            return;
        }
        let found = (lo..hi).find_map(|at| {
            if !self.prefix_ok(at, lo) {
                return None;
            }
            self.uri_at(at, hi).map(|(end, ok)| (at, end, ok))
        });
        let Some((at, end, registered)) = found else {
            return;
        };
        if registered {
            self.implicit(lo, at, out);
            out.push(self.node(REFERENCE, at..end, Vec::new()).child);
        }
        // Deviation from docutils (see `tasks/closed/261012-rst-inline-markup.md`):
        // an unregistered scheme leaves only its own match as text; docutils
        // abandons the whole rest of the text.
        self.implicit(end, hi, out);
    }

    /// docutils' `patterns.uri` at `at` (absolute URI, else email), ending
    /// before `hi`. Returns the end and whether the scheme is registered.
    fn uri_at(&self, at: usize, hi: usize) -> Option<(usize, bool)> {
        self.absolute_uri(at, hi)
            .or_else(|| self.email(at, hi).map(|end| (end, true)))
    }

    /// `uri_end`: the character before `end` is `urilast`, or it's `uric`
    /// and followed by `>` (inside `..hi`).
    fn uri_end_ok(&self, end: usize, hi: usize) -> bool {
        let Some(c) = end.checked_sub(1).and_then(|k| self.get(k)) else {
            return false;
        };
        is_urilast(c) || (is_uric(c) && end < hi && self.is(end, '>'))
    }

    /// Ends of `<lead>` + `uric*` + `uri_end` starting at `from`, longest first.
    fn uric_run_ends(&self, from: usize, hi: usize) -> Vec<usize> {
        let mut run = from;
        while run < hi && self.get(run).is_some_and(is_uric) {
            run += 1;
        }
        (from + 1..=run)
            .rev()
            .filter(|&e| self.uri_end_ok(e, hi))
            .collect()
    }

    fn absolute_uri(&self, at: usize, hi: usize) -> Option<(usize, bool)> {
        if !self.get(at).is_some_and(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        let mut colon = at + 1;
        while colon < hi
            && self
                .get(colon)
                .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
        {
            colon += 1;
        }
        if colon >= hi || !self.is(colon, ':') {
            return None;
        }
        let scheme: String = self.chars[at..colon]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        let registered = chars::URI_SCHEMES.binary_search(&scheme.as_str()).is_ok();
        // Optional query (`?`) and fragment (`#`) parts, each `uric*`
        // ending in `uri_end`; longest first, then absent.
        let part = |from: usize, mark: char| -> Vec<Option<usize>> {
            let mut out: Vec<Option<usize>> = Vec::new();
            if from < hi && self.is(from, mark) {
                out.extend(self.uric_run_ends(from + 1, hi).into_iter().map(Some));
            }
            out.push(None);
            out
        };
        for hier in self.uric_run_ends(colon + 1, hi) {
            for query in part(hier, '?') {
                let after_query = query.unwrap_or(hier);
                for fragment in part(after_query, '#') {
                    let end = fragment.unwrap_or(after_query);
                    if self.suffix_ok(end, hi) {
                        return Some((end, registered));
                    }
                }
            }
        }
        None
    }

    /// docutils' email pattern at `at`:
    /// `emailc+(\.emailc+)*(?<!\x00)@emailc+(\.emailc*)*uri_end`.
    fn email(&self, at: usize, hi: usize) -> Option<usize> {
        let emailc = |i: usize| i < hi && self.get(i).is_some_and(is_emailc);
        if !emailc(at) {
            return None;
        }
        // The name: `emailc+(\.emailc+)*`, followed by `@`.
        let mut i = at;
        loop {
            while emailc(i) {
                i += 1;
            }
            if self.is(i, '.') && emailc(i + 1) {
                i += 1;
            } else {
                break;
            }
        }
        if !self.is(i, '@') || self.chars[i - 1] == '\0' {
            return None;
        }
        // The host: `emailc+(\.emailc*)*`, then one `uri_end` character.
        let host = i + 1;
        if !emailc(host) {
            return None;
        }
        let mut run = host;
        while run < hi && (emailc(run) || self.is(run, '.')) {
            run += 1;
        }
        // `uri_end` may be one more `uric` character before a `>`.
        let longest = if run < hi && self.get(run).is_some_and(is_uric) {
            run + 1
        } else {
            run
        };
        (host + 2..=longest).rev().find(|&end| {
            let host_ok = (host..end - 1).all(|k| emailc(k) || self.is(k, '.'));
            host_ok && self.uri_end_ok(end, hi) && self.suffix_ok(end, hi)
        })
    }
}

/// Python's `\s`.
fn is_space(c: char) -> bool {
    chars::in_table(c, chars::WHITESPACE)
}

/// Python's `\w`.
fn is_word(c: char) -> bool {
    chars::in_table(c, chars::WORD)
}

/// docutils' `uric`.
fn is_uric(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_.!~*'()[];/:@&=+$,%\0".contains(c)
}

/// docutils' `urilast`.
fn is_urilast(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_~*/=+".contains(c)
}

/// docutils' `emailc`.
fn is_emailc(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_!~*'{|}/#?^`&=+$%\0".contains(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inline constructs of `text` as (kind, text) pairs.
    fn found(text: &str) -> Vec<(SyntaxKind, String)> {
        parse(&[(0, text)])
            .into_iter()
            .map(|c| match c {
                Child::Node(n) => (n.kind, text[n.range].to_owned()),
                Child::Token(k, r) => (k, text[r].to_owned()),
            })
            .collect()
    }

    fn one(kind: SyntaxKind, text: &str) -> Vec<(SyntaxKind, String)> {
        vec![(kind, text.to_owned())]
    }

    #[test]
    fn basic_constructs() {
        assert_eq!(found("*a*"), one(EMPHASIS, "*a*"));
        assert_eq!(found("**a**"), one(STRONG, "**a**"));
        assert_eq!(found("``a``"), one(INLINE_LITERAL, "``a``"));
        assert_eq!(found("`a`"), one(INTERPRETED_TEXT, "`a`"));
        assert_eq!(found(":r:`a`"), one(INTERPRETED_TEXT, ":r:`a`"));
        assert_eq!(found("`a`:r:"), one(INTERPRETED_TEXT, "`a`:r:"));
        assert_eq!(found("`a`_"), one(REFERENCE, "`a`_"));
        assert_eq!(found("a_"), one(REFERENCE, "a_"));
        assert_eq!(found("a__"), one(REFERENCE, "a__"));
        assert_eq!(found("_`a`"), one(INLINE_TARGET, "_`a`"));
        assert_eq!(found("|a|"), one(SUBSTITUTION_REFERENCE, "|a|"));
        assert_eq!(found("|a|_"), one(REFERENCE, "|a|_"));
        assert_eq!(found("[1]_"), one(FOOTNOTE_REFERENCE, "[1]_"));
        assert_eq!(found("[#a]_"), one(FOOTNOTE_REFERENCE, "[#a]_"));
        assert_eq!(found("[C1]_"), one(CITATION_REFERENCE, "[C1]_"));
        assert_eq!(found("see http://a.com."), one(REFERENCE, "http://a.com"));
        assert_eq!(found("mail a@b.org now"), one(REFERENCE, "a@b.org"));
    }

    #[test]
    fn recognition_rules() {
        assert_eq!(found("a*b*"), []);
        assert_eq!(found("*a *"), one(PROBLEMATIC, "*"));
        assert_eq!(found("'*'"), []);
        assert_eq!(found("\\*a*"), []);
        assert_eq!(found("(*a*)"), one(EMPHASIS, "*a*"));
        assert_eq!(found("``a\\``"), one(INLINE_LITERAL, "``a\\``"));
        assert_eq!(found(":a:`b`:c:"), one(PROBLEMATIC, ":a:`b`:c:"));
    }

    #[test]
    fn deviation_unregistered_scheme_does_not_hide_later_uris() {
        assert_eq!(
            found("note:this and http://a.com"),
            one(REFERENCE, "http://a.com")
        );
    }
}
