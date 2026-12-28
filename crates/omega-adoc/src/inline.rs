//! Inline structure: a paragraph's or title's text read into Ω's inline
//! kinds through the parser's inline tree (README, "AsciiDoc (proposed)",
//! "The semantic tree, stage 0"; `tasks/closed/261221-adoc-inline-structure.md`).
//!
//! The parser reads a **seed**: the text's lines without their indentation
//! and trailing whitespace, joined by `\n`, with a map from each seed line back
//! to the source. The seed is a whole document to the parser, so its spans are
//! honest (the parser's spans for an indented paragraph inside a document are
//! not), and the map puts them back in the file.
//!
//! What Ω reads: strong, emphasis, code spans whose content is text, links
//! with a literal target and no attributes, hard breaks, and the reader's
//! text (replacements and character references decoded). Every other
//! construct is an inline opaque of its own kind, holding exactly its source.
//! When the seed doesn't read as one plain paragraph, or the parser's nodes
//! leave a gap that isn't an escaping backslash, [`read`] returns `None` and
//! the caller keeps the whole text as one `INLINE` opaque.

use std::ops::Range;

use asciidoc_parser::blocks::{Block, FindBlocks, IsBlock};
use asciidoc_parser::inlines::{
    CharRef, InlineNode, RawForm, RawOrigin, Ref, RefVariant, StyleVariant, Styled,
};
use asciidoc_parser::{HasSpan, Parser};

use crate::pass::Line;

/// Attribute entries that change how a document's inline text reads. A
/// document that sets any of them anywhere is read with no inline structure.
/// (`experimental` is not among them: the UI macros it enables are opaque
/// either way, as macros the parser leaves as text.)
pub(crate) const INLINE_ATTRIBUTES: [&str; 4] = [
    "compat-mode",
    "hardbreaks",
    "hardbreaks-option",
    "hide-uri-scheme",
];

/// Whether `source` holds an attribute entry (`:name:`, `:name!:`, `:!name:`)
/// for one of [`INLINE_ATTRIBUTES`].
pub(crate) fn sets_inline_attribute(source: &str) -> bool {
    source.lines().any(|line| {
        let Some(rest) = line.strip_prefix(':') else {
            return false;
        };
        let rest = rest.strip_prefix('!').unwrap_or(rest);
        let Some((name, _)) = rest.split_once(':') else {
            return false;
        };
        let name = name.strip_suffix('!').unwrap_or(name);
        INLINE_ATTRIBUTES.contains(&name)
    })
}

/// The text the parser reads, and where each of its lines is in the source.
#[derive(Debug)]
pub(crate) struct Seed {
    pub(crate) text: String,
    /// `(seed offset, source offset)` of each line's start.
    map: Vec<(usize, usize)>,
}

impl Seed {
    /// The part of `range` on each of `lines`, without indentation and
    /// trailing whitespace, joined by `\n`.
    pub(crate) fn new(source: &str, lines: &[Line], range: Range<usize>) -> Self {
        let mut text = String::new();
        let mut map = Vec::new();
        for line in lines
            .iter()
            .filter(|l| l.end > range.start && l.start < range.end)
        {
            let from = line.start.max(range.start);
            let to = line.content_end.min(range.end).max(from);
            let part = &source[from..to];
            let trimmed = part.trim_start_matches([' ', '\t']);
            let start = from + (part.len() - trimmed.len());
            let trimmed = trimmed.trim_end_matches([' ', '\t', '\r']);
            if !map.is_empty() {
                text.push('\n');
            }
            map.push((text.len(), start));
            text.push_str(trimmed);
        }
        Seed { text, map }
    }

    /// The source offset of seed offset `at`.
    pub(crate) fn to_source(&self, at: usize) -> usize {
        let i = self
            .map
            .partition_point(|&(s, _)| s <= at)
            .saturating_sub(1);
        let (seed, source) = self.map[i];
        source + (at - seed)
    }
}

/// One inline unit of the reading, with its span in the seed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Piece {
    /// Text: its decoded value. Adjacent text pieces form one `Text` node.
    Text(String, Range<usize>),
    Strong(Vec<Piece>, Range<usize>),
    Emphasis(Vec<Piece>, Range<usize>),
    Code(String, Range<usize>),
    Link(String, Vec<Piece>, Range<usize>),
    Break(Range<usize>),
    Opaque(&'static str, Range<usize>),
}

impl Piece {
    pub(crate) fn span(&self) -> Range<usize> {
        match self {
            Piece::Text(_, s)
            | Piece::Strong(_, s)
            | Piece::Emphasis(_, s)
            | Piece::Code(_, s)
            | Piece::Link(_, _, s)
            | Piece::Break(s)
            | Piece::Opaque(_, s) => s.clone(),
        }
    }
}

/// The inline reading of `seed`, or `None` where Ω can't read it faithfully.
/// Text pieces are merged into runs, and their values follow the shared
/// conventions (README "The semantic tree, stage 0"; `omega_core::Kind`).
pub(crate) fn read(seed: &str) -> Option<Vec<Piece>> {
    // A `//` line inside a paragraph is a comment Asciidoctor drops, and the
    // parser keeps as text (git's `technical/build-systems.adoc`).
    if seed.split('\n').any(|line| line.starts_with("//")) {
        return None;
    }
    let pieces = std::panic::catch_unwind(|| {
        let doc = Parser::default().parse(seed);
        let blocks: Vec<&Block> = doc.child_blocks().collect();
        let [Block::Simple(block)] = blocks.as_slice() else {
            return None;
        };
        let span = block.span();
        if span.byte_offset() != 0
            || span.data().len() != seed.len()
            || block.title_source().is_some()
            || block.anchor().is_some()
            || block.attrlist().is_some()
            || block.declared_style().is_some()
        {
            return None;
        }
        let mut reader = Reader { seed };
        reader.nodes(block.content().inlines(), 0..seed.len())
    })
    .ok()??;
    let mut pieces = merge(pieces);
    breaks_through_line_ends(&mut pieces, seed);
    // A ` +` with no line after it breaks nothing: layout, not a hard break.
    while pieces.len() > 1 && matches!(pieces.last(), Some(Piece::Break(_))) {
        pieces.pop();
    }
    trim(&mut pieces, true, true);
    Some(pieces)
}

struct Reader<'s> {
    seed: &'s str,
}

fn span_of(node: &InlineNode) -> Range<usize> {
    let s = node.span();
    s.byte_offset()..s.byte_offset() + s.data().len()
}

/// `{name}`-like references in `text`: `{`, a word character, then anything
/// but whitespace and braces up to `}`. Ranges are relative to `text`.
fn references(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{'
            && let Some(rest) = text.get(i + 1..)
            && rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')
            && let Some(close) = rest.find(['}', '{', ' ', '\t', '\n'])
            && rest.as_bytes()[close] == b'}'
        {
            out.push(i..i + close + 2);
            i += close + 2;
        } else {
            i += 1;
        }
    }
    out
}

/// Inline macros the parser left as text (`name:target[…]`, such as
/// `kbd:[…]` without `experimental`, or an extension's `linkgit:git[1]`):
/// a name of letters, digits, `_` and `-` that no word character comes
/// before, `:`, a target with no whitespace or `[`, and `[…]` up to the first
/// `]`. Ranges are relative to `text`.
fn macros(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let starts = bytes[i].is_ascii_alphabetic()
            && (i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric()
                    || matches!(bytes[i - 1], b'_' | b'-' | b':')));
        if starts {
            let name = bytes[i..]
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                .count();
            let colon = i + name;
            if bytes.get(colon) == Some(&b':') {
                let target = bytes[colon + 1..]
                    .iter()
                    .take_while(|b| !b.is_ascii_whitespace() && **b != b'[')
                    .count();
                let open = colon + 1 + target;
                if bytes.get(open) == Some(&b'[')
                    && let Some(close) = text[open..].find(']')
                {
                    out.push(i..open + close + 1);
                    i = open + close + 1;
                    continue;
                }
            }
            i += name.max(1);
            continue;
        }
        i += 1;
    }
    out
}

impl Reader<'_> {
    /// The pieces of `nodes`, which lie in `within` in order; the gaps
    /// between them may hold only escaping backslashes.
    fn nodes(&mut self, nodes: &[InlineNode], within: Range<usize>) -> Option<Vec<Piece>> {
        let mut out = Vec::new();
        let mut at = within.start;
        for node in nodes {
            let span = span_of(node);
            if span.start < at || span.end > within.end {
                return None;
            }
            if !self.seed[at..span.start].bytes().all(|b| b == b'\\') {
                return None;
            }
            at = span.end;
            out.extend(self.node(node, span)?);
        }
        if !self.seed[at..within.end].bytes().all(|b| b == b'\\') {
            return None;
        }
        Some(out)
    }

    fn node(&mut self, node: &InlineNode, span: Range<usize>) -> Option<Vec<Piece>> {
        Some(match node {
            InlineNode::Text { value, .. } => self.text(value, span)?,
            InlineNode::CharRef { value, .. } if !self.word_dash(value, &span) => {
                vec![Piece::Opaque("REPLACEMENT", span)]
            }
            InlineNode::CharRef { value, .. } => vec![match decode(value) {
                Some(text) => Piece::Text(text, span),
                None => Piece::Opaque("CHARACTER_REFERENCE", span),
            }],
            InlineNode::Raw { .. } => vec![Piece::Opaque("PASSTHROUGH", span)],
            InlineNode::Styled(styled) => vec![self.styled(styled, span)?],
            InlineNode::Ref(link) => vec![self.reference(link, span)?],
            InlineNode::LineBreak { .. } => vec![Piece::Break(span)],
            InlineNode::Image(_) => vec![Piece::Opaque("IMAGE", span)],
            InlineNode::Footnote(_) => vec![Piece::Opaque("FOOTNOTE", span)],
            InlineNode::Anchor(_) => vec![Piece::Opaque("ANCHOR", span)],
            InlineNode::Ui(_) => vec![Piece::Opaque("UI_MACRO", span)],
            InlineNode::IndexTerm(_) => vec![Piece::Opaque("INDEX_TERM", span)],
            InlineNode::Stem(_) => vec![Piece::Opaque("STEM", span)],
            // A callout belongs to verbatim text, which isn't read here; and
            // a kind the parser adds later isn't known to Ω.
            _ => return None,
        })
    }

    /// A text node: its value where it is the source as written, split
    /// around attribute references, each of which is opaque with the rest of
    /// its word in this node and any `[…]` right after it (a value can
    /// complete a URL or macro with the text it stands in: `{url}[text]`,
    /// `{base}/path`). A word doesn't go on into a neighboring node: the
    /// parser ends a text node only at markup, which a value can't join.
    fn text(&mut self, value: &str, span: Range<usize>) -> Option<Vec<Piece>> {
        let source = &self.seed[span.clone()];
        let bytes = source.as_bytes();
        // An escaped construct (`\{name}`, `\name:x[]`) is text as written.
        let escaped =
            |at: usize| span.start + at > 0 && self.seed.as_bytes()[span.start + at - 1] == b'\\';
        let mut opaque: Vec<(Range<usize>, &'static str)> = Vec::new();
        for r in references(source) {
            if escaped(r.start) {
                continue;
            }
            let mut start = r.start;
            while start > 0 && !bytes[start - 1].is_ascii_whitespace() {
                start -= 1;
            }
            let mut end = r.end;
            loop {
                while end < bytes.len() && !bytes[end].is_ascii_whitespace() && bytes[end] != b'[' {
                    end += 1;
                }
                if end < bytes.len() && bytes[end] == b'[' {
                    end += source[end..].find(']')? + 1;
                } else {
                    break;
                }
            }
            opaque.push((start..end, "ATTRIBUTE_REFERENCE"));
        }
        for m in macros(source) {
            if !escaped(m.start) {
                opaque.push((m, "MACRO"));
            }
        }
        if opaque.is_empty() {
            // Anything but the source as written is a change Ω can't name.
            return (value == source).then(|| vec![Piece::Text(value.to_owned(), span)]);
        }
        opaque.sort_by_key(|(r, _)| r.start);
        let mut merged: Vec<(Range<usize>, &'static str)> = Vec::new();
        for (r, kind) in opaque {
            match merged.last_mut() {
                Some((last, last_kind)) if r.start < last.end => {
                    last.end = last.end.max(r.end);
                    if kind == "ATTRIBUTE_REFERENCE" {
                        *last_kind = kind;
                    }
                }
                _ => merged.push((r, kind)),
            }
        }
        let mut out = Vec::new();
        let mut at = 0;
        for (r, kind) in merged {
            if r.start > at {
                out.push(Piece::Text(
                    source[at..r.start].to_owned(),
                    span.start + at..span.start + r.start,
                ));
            }
            out.push(Piece::Opaque(
                kind,
                span.start + r.start..span.start + r.end,
            ));
            at = r.end;
        }
        if at < source.len() {
            out.push(Piece::Text(
                source[at..].to_owned(),
                span.start + at..span.end,
            ));
        }
        Some(out)
    }

    fn styled(&mut self, styled: &Styled, span: Range<usize>) -> Option<Piece> {
        let plain = styled.id.is_none()
            && styled.roles.is_empty()
            && styled.attrs.attributes().next().is_none()
            && styled.passthrough.is_none();
        if !plain {
            return Some(Piece::Opaque("SPAN", span));
        }
        if !matches!(
            styled.variant,
            StyleVariant::Strong | StyleVariant::Emphasis | StyleVariant::Code
        ) {
            return Some(Piece::Opaque("SPAN", span));
        }
        if styled.variant == StyleVariant::Code && !references(&self.seed[span.clone()]).is_empty()
        {
            return Some(Piece::Opaque("ATTRIBUTE_REFERENCE", span));
        }
        let inner_range = self.inner(&styled.children, &span)?;
        match styled.variant {
            StyleVariant::Strong | StyleVariant::Emphasis => {
                let inner = merge(self.nodes(&styled.children, inner_range)?);
                if inner.is_empty() {
                    return None;
                }
                Some(if styled.variant == StyleVariant::Strong {
                    Piece::Strong(inner, span)
                } else {
                    Piece::Emphasis(inner, span)
                })
            }
            StyleVariant::Code => {
                // Gaps and order are checked as for any nodes.
                self.nodes(&styled.children, inner_range)?;
                let mut value = String::new();
                for child in &styled.children {
                    // A literal passthrough (`+x+`) inside is text: it is
                    // the literal-monospace idiom.
                    if let InlineNode::Raw {
                        value: raw,
                        form: RawForm::Escaped,
                        origin: RawOrigin::Passthrough(_),
                        ..
                    } = child
                    {
                        value.push_str(raw);
                        continue;
                    }
                    for piece in self.node(child, span_of(child))? {
                        match piece {
                            Piece::Text(text, _) => value.push_str(&text),
                            Piece::Opaque("ATTRIBUTE_REFERENCE", _) => {
                                return Some(Piece::Opaque("ATTRIBUTE_REFERENCE", span));
                            }
                            _ => return Some(Piece::Opaque("SPAN", span)),
                        }
                    }
                }
                // AsciiDoc's output shows a line ending here as a space, as
                // Markdown reads one in a code span.
                Some(Piece::Code(value.replace('\n', " "), span))
            }
            _ => Some(Piece::Opaque("SPAN", span)),
        }
    }

    /// Whether a replacement is one Ω takes from the parser: any but the
    /// em dash between words, which Asciidoctor makes of `--` only with a
    /// word character on both sides. The parser also makes it before a
    /// third `-` (`SIGNATURE-----`, where git's Asciidoctor HTML keeps the
    /// hyphens), so there it is opaque (`parser_dashes_before_a_hyphen`).
    fn word_dash(&self, value: &CharRef, span: &Range<usize>) -> bool {
        let CharRef::Replacement(s) = value else {
            return true;
        };
        if !s.starts_with('—') || &self.seed[span.clone()] != "--" {
            return true;
        }
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        word(self.seed[..span.start].chars().next_back())
            && word(self.seed[span.end..].chars().next())
    }

    /// The range a span's children cover, when the span's own bytes before
    /// and after them are delimiters (or escaping backslashes) and nothing
    /// else.
    fn inner(&self, children: &[InlineNode], span: &Range<usize>) -> Option<Range<usize>> {
        let first = span_of(children.first()?);
        let last = span_of(children.last()?);
        if first.start < span.start || last.end > span.end || first.start > last.end {
            return None;
        }
        let delimiters = |s: &str| s.chars().all(|c| matches!(c, '*' | '_' | '`' | '\\'));
        (delimiters(&self.seed[span.start..first.start])
            && delimiters(&self.seed[last.end..span.end]))
        .then_some(first.start..last.end)
    }

    fn reference(&mut self, link: &Ref, span: Range<usize>) -> Option<Piece> {
        if link.variant != RefVariant::Link {
            return Some(Piece::Opaque("XREF", span));
        }
        let source = &self.seed[span.clone()];
        if !references(source).is_empty() {
            return Some(Piece::Opaque("ATTRIBUTE_REFERENCE", span));
        }
        // `bare` is the role Asciidoctor gives a link shown by its address,
        // not one the author wrote.
        if link.roles.iter().any(|r| &**r != "bare")
            || link.window.is_some()
            || link.attrs.attributes().next().is_some()
        {
            return Some(Piece::Opaque("SPAN", span));
        }
        let mut children = Vec::new();
        for child in &link.children {
            let child_span = span_of(child);
            if child_span.start < span.start || child_span.end > span.end {
                return None;
            }
            children.extend(self.node(child, child_span)?);
        }
        let mut children = merge(children);
        trim(&mut children, true, true);
        let target = unescaped(&link.target);
        if children.is_empty() {
            // `link:x[]`: the target as written is the text.
            children.push(Piece::Text(target.clone(), span.clone()));
        }
        Some(Piece::Link(target, children, span))
    }
}

/// A link's address from the parser's `target`, which is the text of an HTML
/// attribute: its character references are decoded, once.
fn unescaped(target: &str) -> String {
    let mut out = String::with_capacity(target.len());
    let mut rest = target;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.find(';').map_or(1, |end| end + 1);
        match entity(&rest[..end]) {
            Some(c) => {
                out.push(c);
                rest = &rest[end..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The character a reference (`&amp;`, `&#8230;`, `&#x41;`) stands for: a
/// numeric one, or one of the five XML entities.
fn entity(reference: &str) -> Option<char> {
    let name = reference.strip_prefix('&')?.strip_suffix(';')?;
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => return None,
    })
}

/// A character reference's text: special characters and replacements as the
/// parser gives them, numeric references and the five XML entities decoded.
fn decode(value: &CharRef) -> Option<String> {
    match value {
        CharRef::Special(c) => Some(c.to_string()),
        CharRef::Replacement(s) => Some((*s).to_owned()),
        CharRef::Entity(reference) => entity(reference).map(String::from),
        _ => None,
    }
}

/// Adjacent text pieces as one, spanning both (and any escaping backslash
/// between them).
fn merge(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        if let (Some(Piece::Text(value, span)), Piece::Text(next, next_span)) =
            (out.last_mut(), &piece)
        {
            value.push_str(next);
            span.end = next_span.end;
            continue;
        }
        out.push(piece);
    }
    out
}

/// Text values by the shared conventions (the seed's lines carry no
/// indentation or trailing whitespace already): the first value trimmed at
/// its start and the last at its end when `start` and `end` say they begin
/// or end the text, and the text after a hard break trimmed at its start.
/// Empty text pieces go.
fn trim(pieces: &mut Vec<Piece>, start: bool, end: bool) {
    let count = pieces.len();
    let mut after_break = start;
    for (i, piece) in pieces.iter_mut().enumerate() {
        match piece {
            Piece::Text(value, _) => {
                if after_break {
                    *value = value.trim_start().to_owned();
                }
                if end && i + 1 == count {
                    *value = value.trim_end().to_owned();
                }
                after_break = false;
            }
            Piece::Break(_) => after_break = true,
            _ => after_break = false,
        }
    }
    pieces.retain(|p| !matches!(p, Piece::Text(v, _) if v.is_empty()));
}

/// A hard break's span through the line ending after it, as Markdown's
/// covers its line ending.
fn breaks_through_line_ends(pieces: &mut [Piece], seed: &str) {
    for i in 0..pieces.len() {
        if let Piece::Break(span) = &pieces[i]
            && seed.as_bytes().get(span.end) == Some(&b'\n')
        {
            let end = span.end + 1;
            if let Some(Piece::Text(_, next)) = pieces.get_mut(i + 1) {
                next.start = end.min(next.end);
            }
            if let Piece::Break(span) = &mut pieces[i] {
                span.end = end;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use omega_core::{Embed, Kind};

    use super::*;
    use crate::Adoc;

    /// The inline nodes of the source's first paragraph or title as
    /// `depth Kind attrs «source»` lines.
    fn inlines(source: &str) -> String {
        let tree = Adoc.embed(source);
        tree.check(source.len()).unwrap();
        let block = tree
            .preorder()
            .into_iter()
            .find(|&n| matches!(tree.node(n).kind, Kind::Paragraph | Kind::Title))
            .expect("a paragraph or title");
        let mut out = String::new();
        let mut stack: Vec<_> = tree
            .node(block)
            .children
            .iter()
            .rev()
            .map(|&c| (c, 0))
            .collect();
        while let Some((id, depth)) = stack.pop() {
            let node = tree.node(id);
            let kind = match &node.kind {
                Kind::Opaque { kind, .. } => format!("Opaque:{kind}"),
                other => format!("{other:?}"),
            };
            let attrs: String = node
                .attrs
                .iter()
                .map(|(k, v)| format!(" {k}={v:?}"))
                .collect();
            let text = &source[node.extent()];
            out.push_str(&format!("{}{kind}{attrs} «{text}»\n", "  ".repeat(depth)));
            stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
        }
        out
    }

    #[test]
    fn strong_emphasis_and_code_in_both_forms() {
        assert_eq!(
            inlines("a *b* **c**d _e_ __f__g *_h_ i* `j` ``k``l `+*m*+`\n"),
            "\
Text value=\"a \" «a »
Strong «*b*»
  Text value=\"b\" «b»
Text value=\" \" « »
Strong «**c**»
  Text value=\"c\" «c»
Text value=\"d \" «d »
Emphasis «_e_»
  Text value=\"e\" «e»
Text value=\" \" « »
Emphasis «__f__»
  Text value=\"f\" «f»
Text value=\"g \" «g »
Strong «*_h_ i*»
  Emphasis «_h_»
    Text value=\"h\" «h»
  Text value=\" i\" « i»
Text value=\" \" « »
InlineCode value=\"j\" «`j`»
Text value=\" \" « »
InlineCode value=\"k\" «``k``»
Text value=\"l \" «l »
InlineCode value=\"*m*\" «`+*m*+`»
"
        );
    }

    #[test]
    fn links_take_their_target_as_written() {
        assert_eq!(
            inlines(
                "https://a.org[A *b*] <https://c.org> link:d.html[] mailto:e@f.test[E] g@h.test\n"
            ),
            "\
Link target=\"https://a.org\" «https://a.org[A *b*]»
  Text value=\"A \" «A »
  Strong «*b*»
    Text value=\"b\" «b»
Text value=\" \" « »
Link target=\"https://c.org\" «<https://c.org>»
  Text value=\"https://c.org\" «https://c.org»
Text value=\" \" « »
Link target=\"d.html\" «link:d.html[]»
  Text value=\"d.html\" «d.html»
Text value=\" \" « »
Link target=\"mailto:e@f.test\" «mailto:e@f.test[E]»
  Text value=\"E\" «E»
Text value=\" \" « »
Link target=\"mailto:g@h.test\" «g@h.test»
  Text value=\"g@h.test\" «g@h.test»
"
        );
    }

    #[test]
    fn text_is_the_readers_text() {
        assert_eq!(
            inlines("it's a--b (C) x...y &amp; &#8212; &#x41; \\*not strong*\n"),
            "Text value=\"it’s a—\\u{200b}b © x…\\u{200b}y & — A *not strong*\" \
             «it's a--b (C) x...y &amp; &#8212; &#x41; \\*not strong*»\n"
        );
    }

    #[test]
    fn a_hard_break_covers_its_line_ending() {
        assert_eq!(
            inlines("a +\n  b\n"),
            "\
Text value=\"a\" «a»
HardBreak « +\n  »
Text value=\"b\" «b»
"
        );
    }

    #[test]
    fn hanging_and_indented_lines_get_true_spans() {
        // A list item's text over indented lines, where the parser's own
        // spans would each be the whole block.
        assert_eq!(
            inlines("* a _b_\n  c `d`\n\te\n"),
            "\
Text value=\"a \" «a »
Emphasis «_b_»
  Text value=\"b\" «b»
Text value=\"\\nc \" «\n  c »
InlineCode value=\"d\" «`d`»
Text value=\"\\ne\" «\n\te»
"
        );
    }

    #[test]
    fn what_omega_does_not_read_is_opaque_and_holds_its_source() {
        assert_eq!(
            inlines(
                "{a} x{b}y {url}[t s] https://{h}/p `c{d}` <<id,T>> xref:f.adoc[] +++p+++ \
                 #m# ^s^ ~t~ [.r]*u* https://v[w^] &hellip; image:i.png[] footnote:[n] \
                 [[anc]] ((term)) stem:[x] kbd:[Ctrl] (linkgit:git[1]) \\{e}\n"
            ),
            "\
Opaque:ATTRIBUTE_REFERENCE «{a}»
Text value=\" \" « »
Opaque:ATTRIBUTE_REFERENCE «x{b}y»
Text value=\" \" « »
Opaque:ATTRIBUTE_REFERENCE «{url}[t s]»
Text value=\" \" « »
Opaque:ATTRIBUTE_REFERENCE «https://{h}/p»
Text value=\" \" « »
Opaque:ATTRIBUTE_REFERENCE «`c{d}`»
Text value=\" \" « »
Opaque:XREF «<<id,T>>»
Text value=\" \" « »
Opaque:XREF «xref:f.adoc[]»
Text value=\" \" « »
Opaque:PASSTHROUGH «+++p+++»
Text value=\" \" « »
Opaque:SPAN «#m#»
Text value=\" \" « »
Opaque:SPAN «^s^»
Text value=\" \" « »
Opaque:SPAN «~t~»
Text value=\" \" « »
Opaque:SPAN «[.r]*u*»
Text value=\" \" « »
Opaque:SPAN «https://v[w^]»
Text value=\" \" « »
Opaque:CHARACTER_REFERENCE «&hellip;»
Text value=\" \" « »
Image target=\"i.png\" «image:i.png[]»
Text value=\" \" « »
Opaque:FOOTNOTE «footnote:[n]»
Text value=\" \" « »
Opaque:ANCHOR «[[anc]]»
Text value=\" \" « »
Opaque:INDEX_TERM «((term))»
Text value=\" \" « »
Opaque:STEM «stem:[x]»
Text value=\" \" « »
Opaque:MACRO «kbd:[Ctrl]»
Text value=\" (\" « (»
Opaque:MACRO «linkgit:git[1]»
Text value=\") {e}\" «) \\{e}»
"
        );
    }

    /// A canary: the parser makes an em dash of `--` before a third `-`,
    /// where Asciidoctor keeps the hyphens. When the parser is fixed this
    /// fails, and the `REPLACEMENT` guard in `word_dash` can go.
    #[test]
    fn parser_dashes_before_a_hyphen() {
        assert_eq!(
            inlines("a--b and E--- x\n"),
            "\
Text value=\"a—\\u{200b}b and E\" «a--b and E»
Opaque:REPLACEMENT «--»
Text value=\"- x\" «- x»
"
        );
    }

    #[test]
    fn titles_are_read_too() {
        assert_eq!(
            inlines("== The `x` *option*\n"),
            "\
Text value=\"The \" «The »
InlineCode value=\"x\" «`x`»
Text value=\" \" « »
Strong «*option*»
  Text value=\"option\" «option»
"
        );
    }

    #[test]
    fn a_seed_that_is_no_plain_paragraph_is_not_read() {
        // The text as a document of its own would be a list, a title or an
        // admonition, so the parser's reading of it isn't this paragraph's.
        assert_eq!(read("* a *b*"), None);
        assert_eq!(read("NOTE: *b*"), None);
        assert_eq!(read(".T\na *b*"), None);
        assert_eq!(read("[.r]\na *b*"), None);
        // A comment line inside, which Asciidoctor drops.
        assert_eq!(read("a *b*\n// c\nd"), None);
        assert!(read("a *b*").is_some());
    }

    #[test]
    fn seeds_map_back_to_the_source() {
        let source = "x * a\n    b  \n\tc\n";
        let lines = crate::pass::lines(source, 0);
        let seed = Seed::new(source, &lines, 4..source.len());
        assert_eq!(seed.text, "a\nb\nc");
        let at: Vec<usize> = (0..=seed.text.len()).map(|i| seed.to_source(i)).collect();
        assert_eq!(at, [4, 5, 10, 11, 15, 16]);
    }

    #[test]
    fn inline_attributes_are_found_in_entries_only() {
        assert!(sets_inline_attribute("= T\n:compat-mode:\n"));
        assert!(sets_inline_attribute(":hide-uri-scheme!:\n"));
        assert!(!sets_inline_attribute(":experimental:\n"));
        assert!(sets_inline_attribute(":!hardbreaks-option:\n"));
        assert!(!sets_inline_attribute("a :compat-mode: b\n"));
        assert!(!sets_inline_attribute(":toc:\n"));
    }

    #[test]
    fn a_links_address_is_decoded_from_the_parsers_html() {
        for (address, target) in [
            ("https://x.test/a?b=1&c=2", "https://x.test/a?b=1&c=2"),
            ("https://x.test/a?b=1&amp;c=2", "https://x.test/a?b=1&c=2"),
            ("link:x&#8230;y", "x\u{2026}y"),
        ] {
            let read = inlines(&format!("{address}[T]\n"));
            assert!(
                read.starts_with(&format!("Link target={target:?}")),
                "{read}"
            );
        }
        assert_eq!(unescaped("a&b;&amp;amp;&"), "a&b;&amp;&");
    }

    #[test]
    fn a_break_with_no_line_after_it_and_a_line_ending_in_code_are_layout() {
        assert_eq!(inlines("one +\n"), "Text value=\"one\" «one»\n");
        assert!(inlines("one +\ntwo\n").contains("HardBreak"));
        assert_eq!(inlines("`a\nb`\n"), "InlineCode value=\"a b\" «`a\nb`»\n");
    }
}
