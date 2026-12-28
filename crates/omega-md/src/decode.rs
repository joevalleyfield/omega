//! Decoding Markdown values for the semantic tree: decoded text, code
//! contents, link targets, list starts, and CommonMark+Ω carriers.
//!
//! Text follows the shared conventions on `omega_core::Kind`: `Text` nodes are
//! maximal runs between other inline nodes, escapes and entities are
//! resolved, soft line breaks are `\n`, each line loses its indentation and
//! trailing whitespace, and the value is trimmed at the start and end of its
//! paragraph or title.

use std::ops::Range;

use panache_parser::syntax::SyntaxKind as Md;

use crate::SyntaxNode;

type Token = panache_parser::syntax::SyntaxToken;

pub(crate) fn token_span(token: &Token) -> Range<usize> {
    let range = token.text_range();
    usize::from(range.start())..usize::from(range.end())
}

/// Container prefixes that don't belong to a construct's own text: block
/// quote markers and list-item indentation on continuation lines.
pub(crate) fn is_prefix(kind: Md) -> bool {
    matches!(kind, Md::LINE_PREFIX | Md::BLOCK_QUOTE_MARKER)
}

/// Resolve CommonMark entity and numeric character references in `text`
/// (`&amp;`, `&#65;`, `&#x41;`). Anything that isn't a complete reference is
/// kept as written.
pub(crate) fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest[1..].find(';').map(|e| e + 2).filter(|&e| e <= 34) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let reference = &rest[..end];
        let decoded = if let Some(number) = reference.strip_prefix("&#") {
            let number = &number[..number.len() - 1];
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) if (1..=6).contains(&hex.len()) => u32::from_str_radix(hex, 16).ok(),
                None if (1..=7).contains(&number.len()) => number.parse().ok(),
                _ => None,
            };
            code.map(|c| {
                // CommonMark: invalid code points and NUL become U+FFFD.
                char::from_u32(c)
                    .filter(|&c| c != '\0')
                    .unwrap_or('\u{FFFD}')
                    .to_string()
            })
        } else {
            panache_parser::entities::ENTITIES
                .iter()
                .find(|e| e.entity == reference)
                .map(|e| e.characters.to_owned())
        };
        match decoded {
            Some(characters) => {
                out.push_str(&characters);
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

/// One piece of an inline container's content.
pub(crate) enum Piece {
    /// A run of text: its value so far (escapes and entities resolved, line
    /// handling not yet applied), its span, and where in the value a space or
    /// tab came from a character reference, which line handling keeps.
    Text(String, Range<usize>, Vec<usize>),
    /// A child node to map on its own.
    Node(SyntaxNode),
    /// A hard line break token.
    HardBreak(Range<usize>),
}

/// The content of an inline container, as maximal text runs, child nodes
/// and hard breaks. `transparent` decides which child nodes are looked
/// through (their tokens join the runs).
pub(crate) fn pieces(container: &SyntaxNode, transparent: &dyn Fn(Md) -> bool) -> Vec<Piece> {
    let mut out = Vec::new();
    collect(container, transparent, &|_| None, &mut out);
    out
}

/// [`pieces`] as CommonMark and GFM read it: `{…}` after a link is text to
/// them, though the parser takes it for the link's attributes in any flavor.
/// The same goes for an image.
pub(crate) fn pieces_with_literal_attributes(
    container: &SyntaxNode,
    transparent: &dyn Fn(Md) -> bool,
) -> Vec<Piece> {
    let mut out = Vec::new();
    let literal = |node: &SyntaxNode| link_attributes(node).or(image_attributes(node));
    collect(container, transparent, &literal, &mut out);
    out
}

/// The `{…}` the parser took for an image's attributes.
pub(crate) fn image_attributes(node: &SyntaxNode) -> Option<SyntaxNode> {
    (node.kind() == Md::IMAGE_LINK)
        .then(|| node.children().find(|c| c.kind() == Md::ATTRIBUTE))
        .flatten()
}

/// The `{…}` the parser took for a link's attributes.
pub(crate) fn link_attributes(node: &SyntaxNode) -> Option<SyntaxNode> {
    (node.kind() == Md::LINK)
        .then(|| node.children().find(|c| c.kind() == Md::ATTRIBUTE))
        .flatten()
}

/// Add `text`, read from `span`, to the run at the end of `out`.
fn push_run(out: &mut Vec<Piece>, text: &str, span: Range<usize>, kept: &[usize]) {
    match out.last_mut() {
        Some(Piece::Text(value, run, protected)) => {
            protected.extend(kept.iter().map(|at| at + value.len()));
            value.push_str(text);
            run.end = span.end;
        }
        _ => out.push(Piece::Text(text.to_owned(), span, kept.to_vec())),
    }
}

/// [`decode_entities`], and where in the result a reference gave a space or a
/// tab.
fn decode_keeping(text: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(text.len());
    let mut kept = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find(';').map(|e| e + 2).filter(|&e| e <= 34);
        let decoded = end.map(|end| decode_entities(&rest[..end]));
        match (end, decoded) {
            (Some(end), Some(decoded)) if decoded != rest[..end] => {
                if matches!(decoded.as_str(), " " | "\t") {
                    kept.push(out.len());
                }
                out.push_str(&decoded);
                rest = &rest[end..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    (out, kept)
}

fn collect(
    node: &SyntaxNode,
    transparent: &dyn Fn(Md) -> bool,
    literal_attributes: &dyn Fn(&SyntaxNode) -> Option<SyntaxNode>,
    out: &mut Vec<Piece>,
) {
    for element in node.children_with_tokens() {
        if let Some(child) = element.as_node() {
            if transparent(child.kind()) {
                collect(child, transparent, literal_attributes, out);
            } else {
                out.push(Piece::Node(child.clone()));
                if let Some(attributes) = literal_attributes(child) {
                    let range = attributes.text_range();
                    push_run(
                        out,
                        &unescape(&attributes.text().to_string()),
                        usize::from(range.start())..usize::from(range.end()),
                        &[],
                    );
                }
            }
            continue;
        }
        let Some(token) = element.as_token() else {
            continue;
        };
        let (text, kept) = match token.kind() {
            // Delimiters are syntax, not text.
            Md::EMPHASIS_MARKER | Md::STRONG_MARKER => continue,
            Md::HARD_LINE_BREAK => {
                out.push(Piece::HardBreak(token_span(token)));
                continue;
            }
            kind if is_prefix(kind) => (String::new(), Vec::new()),
            Md::NEWLINE => ("\n".to_owned(), Vec::new()),
            Md::ESCAPED_CHAR => (token.text().chars().skip(1).collect(), Vec::new()),
            _ => decode_keeping(token.text()),
        };
        push_run(out, &text, token_span(token), &kept);
    }
}

/// Apply the line conventions to one text run: each line after a break loses
/// its leading whitespace, each line before a break its trailing whitespace;
/// the run's first line is trimmed at the start only if `first`, its last
/// line at the end only if `last`. The whitespace at the positions in `kept`
/// was written as a character reference: it is text, and trimming stops
/// there.
pub(crate) fn normalize(value: &str, first: bool, last: bool, kept: &[usize]) -> String {
    let lines: Vec<&str> = value.split('\n').collect();
    let n = lines.len();
    let mut out = String::with_capacity(value.len());
    let mut at = 0;
    for (i, line) in lines.iter().enumerate() {
        let blank = |(k, c): (usize, char)| matches!(c, ' ' | '\t') && !kept.contains(&(at + k));
        let mut start = 0;
        if i > 0 || first {
            start = line
                .char_indices()
                .find(|&c| !blank(c))
                .map_or(line.len(), |(k, _)| k);
        }
        let mut end = line.len();
        if i + 1 < n || last {
            end = line
                .char_indices()
                .rev()
                .find(|&c| !blank(c))
                .map_or(0, |(k, c)| k + c.len_utf8());
        }
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&line[start..end.max(start)]);
        at += line.len() + 1;
    }
    out
}

/// An inline code span's value, per CommonMark: each line after the first
/// loses its container prefix and its leading spaces and tabs (a paragraph's
/// lines are read without them), line endings become spaces, and one space is
/// stripped from each end if both ends have one and the content isn't all
/// spaces.
pub(crate) fn inline_code_value(code: &SyntaxNode) -> String {
    let mut value = String::new();
    // After a line ending, until the line's first character that isn't blank.
    let mut line_start = false;
    for token in code
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
    {
        match token.kind() {
            Md::INLINE_CODE_MARKER => {}
            kind if is_prefix(kind) => {}
            Md::NEWLINE => {
                value.push(' ');
                line_start = true;
            }
            _ => {
                let mut chars = token.text().chars().peekable();
                while let Some(c) = chars.next() {
                    match c {
                        '\r' | '\n' => {
                            if c == '\r' && chars.peek() == Some(&'\n') {
                                chars.next();
                            }
                            value.push(' ');
                            line_start = true;
                        }
                        ' ' | '\t' if line_start => {}
                        _ => {
                            line_start = false;
                            value.push(c);
                        }
                    }
                }
            }
        }
    }
    if value.len() >= 2 && value.starts_with(' ') && value.ends_with(' ') && value.trim() != "" {
        value = value[1..value.len() - 1].to_owned();
    }
    value
}

/// A code block's value (every line ending in `\n`) and language.
pub(crate) fn code_block_value(block: &SyntaxNode) -> (String, Option<String>) {
    let fenced = block.children().any(|c| c.kind() == Md::CODE_FENCE_OPEN);
    let language = block
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == Md::CODE_LANGUAGE)
        .map(|t| t.text().to_owned());
    let Some(content) = block.children().find(|c| c.kind() == Md::CODE_CONTENT) else {
        return (String::new(), language);
    };
    let value = if fenced {
        fenced_value(block, &content)
    } else {
        indented_value(block, &content)
    };
    (value, language)
}

/// A fenced block's content: each line without its container prefix, and
/// without as many columns of white space as the opening fence is indented by.
fn fenced_value(block: &SyntaxNode, content: &SyntaxNode) -> String {
    let strip: usize = block
        .children_with_tokens()
        .take_while(|e| e.as_node().is_none_or(|n| n.kind() != Md::CODE_FENCE_OPEN))
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == Md::WHITESPACE)
        .map(|t| t.text().len())
        .sum();
    let mut value = String::new();
    let mut line = String::new();
    let finish = |line: &mut String, value: &mut String| {
        let drop = line
            .char_indices()
            .scan(0, |col, (i, c)| {
                if *col >= strip || !matches!(c, ' ' | '\t') {
                    None
                } else {
                    *col = if c == '\t' { strip } else { *col + 1 };
                    Some(i + c.len_utf8())
                }
            })
            .last()
            .unwrap_or(0);
        value.push_str(&line[drop..]);
        value.push('\n');
        line.clear();
    };
    for token in content
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
    {
        match token.kind() {
            kind if is_prefix(kind) => {}
            Md::NEWLINE => finish(&mut line, &mut value),
            _ => line.push_str(token.text()),
        }
    }
    if !line.is_empty() {
        finish(&mut line, &mut value);
    }
    value
}

/// A position in a source line: the bytes walked and the column they reach,
/// with a tab stop every four columns.
#[derive(Clone, Copy, Default)]
struct LinePos {
    at: usize,
    column: usize,
}

impl LinePos {
    fn advance(&mut self, byte: u8) {
        self.column = if byte == b'\t' {
            (self.column / 4 + 1) * 4
        } else {
            self.column + 1
        };
        self.at += 1;
    }

    /// This position after the spaces and tabs that follow it.
    fn past_blanks(mut self, line: &[u8]) -> Self {
        while let Some(&byte @ (b' ' | b'\t')) = line.get(self.at) {
            self.advance(byte);
        }
        self
    }
}

/// A container that takes columns or a marker off its lines.
enum Indenting {
    Quote,
    /// A list item: where its marker is in the document, the marker's length,
    /// and how many columns in its content starts, counted from the quote
    /// around it (or the start of the line), as its marker's line shows.
    Item {
        marker: usize,
        length: usize,
        column: usize,
    },
}

/// The block quotes and list items around `block`, outermost first, with each
/// item's content column read from its marker line. (Other containers that indent their
/// blocks, such as footnote definitions, are opaque, so no code block inside
/// one is read.)
fn indenting_containers(block: &SyntaxNode) -> Vec<Indenting> {
    let mut nodes: Vec<SyntaxNode> = block.ancestors().skip(1).collect();
    nodes.reverse();
    let mut containers = Vec::new();
    for node in nodes {
        match node.kind() {
            Md::BLOCK_QUOTE => containers.push(Indenting::Quote),
            Md::LIST_ITEM => {
                let Some(marker) = node
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == Md::LIST_MARKER)
                else {
                    continue;
                };
                let (before, line) = line_around(&marker);
                let at = token_span(&marker).start;
                let start = at - before;
                let length = marker.text().len();
                containers.push(Indenting::Item {
                    marker: at,
                    length,
                    column: 0,
                });
                let last = containers.len() - 1;
                let bytes = line.as_bytes();
                let quote = walk_prefix(&containers[..last], bytes, start).quote;
                // The content starts past the marker and the one to four
                // columns after it. With more than that, or nothing, it
                // starts one column on.
                let mut end = LinePos::default();
                while end.at < before + length {
                    end.advance(bytes[end.at]);
                }
                let text = end.past_blanks(bytes);
                let blank = matches!(bytes.get(text.at), None | Some(b'\n' | b'\r'));
                let spaces = text.column - end.column;
                let content = if blank || !(1..=4).contains(&spaces) {
                    end.column + 1
                } else {
                    text.column
                };
                if let Indenting::Item { column, .. } = &mut containers[last] {
                    *column = content.saturating_sub(quote);
                }
            }
            _ => {}
        }
    }
    containers
}

/// The bytes of `token`'s line that come before it, and the whole line.
fn line_around(token: &Token) -> (usize, String) {
    let mut before = Vec::new();
    let mut previous = token.prev_token();
    while let Some(t) = previous {
        if let Some(newline) = t.text().rfind('\n') {
            before.push(t.text()[newline + 1..].to_owned());
            break;
        }
        before.push(t.text().to_owned());
        previous = t.prev_token();
    }
    let mut line: String = before.into_iter().rev().collect();
    let at = line.len();
    let mut next = Some(token.clone());
    while let Some(t) = next {
        line.push_str(t.text());
        if t.text().contains('\n') {
            break;
        }
        next = t.next_token();
    }
    (at, line)
}

/// What the containers around a block take off one of its lines.
struct LinePrefix {
    /// The position after the last marker on the line.
    walked: LinePos,
    /// The column the content of the innermost quote on the line starts at,
    /// or 0.
    quote: usize,
    /// The column the innermost container's content starts at, which can be
    /// further along than `walked`, or fall inside a tab.
    content: usize,
}

/// Walk the prefixes that `containers` put on the line starting at byte
/// `start` of the document. A list item's column is counted from the quote
/// around it and already includes the items in between, so each item replaces
/// what the one outside it said.
fn walk_prefix(containers: &[Indenting], line: &[u8], start: usize) -> LinePrefix {
    let mut at = LinePrefix {
        walked: LinePos::default(),
        quote: 0,
        content: 0,
    };
    for container in containers {
        match *container {
            Indenting::Quote => {
                let mut next = at.walked.past_blanks(line);
                if line.get(next.at) != Some(&b'>') {
                    continue;
                }
                next.advance(b'>');
                at.walked = next;
                // One column of following white space belongs to the marker.
                let space = matches!(line.get(next.at), Some(b' ' | b'\t'));
                at.quote = next.column + usize::from(space);
                at.content = at.quote;
            }
            Indenting::Item {
                marker,
                length,
                column,
            } => {
                // On the marker's own line the walk goes past the marker.
                if marker >= start && marker + length <= start + line.len() {
                    while at.walked.at < marker + length - start {
                        at.walked.advance(line[at.walked.at]);
                    }
                }
                at.content = at.quote + column;
            }
        }
    }
    at
}

/// Indented code: each line without the prefixes and columns of the containers
/// around the block and four columns more. A tab that crosses that column
/// leaves spaces for the rest of its width. The lines are read from the
/// source, since the columns depend on everything before them.
fn indented_value(block: &SyntaxNode, content: &SyntaxNode) -> String {
    let Some(first) = content.first_token() else {
        return String::new();
    };
    let (before, mut text) = line_around(&first);
    let mut start = token_span(&first).start - before;
    text.truncate(before);
    text.push_str(&content.text().to_string());

    let containers = indenting_containers(block);
    let mut value = String::new();
    for line in text.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let body = body.strip_suffix('\r').unwrap_or(body);
        let prefix = walk_prefix(&containers, body.as_bytes(), start);
        let (mut walked, code) = (prefix.walked, prefix.content + 4);
        while walked.column < code {
            match body.as_bytes().get(walked.at) {
                Some(&byte @ (b' ' | b'\t')) => walked.advance(byte),
                _ => break,
            }
        }
        // The list marker's line can leave the walk past the code's column
        // only by a tab, whose remaining columns are the code's.
        for _ in code..walked.column {
            value.push(' ');
        }
        value.push_str(&body[walked.at..]);
        value.push('\n');
        start += line.len();
    }
    value
}

/// A fenced block's info string, where it says more than the language: the
/// whole string, as written, without the blanks around it. In Pandoc
/// `{.python}` says only what `python` does.
pub(crate) fn extra_info(block: &SyntaxNode) -> Option<String> {
    let info = block.descendants().find(|c| c.kind() == Md::CODE_INFO)?;
    let info = info.text().to_string();
    let info = info.trim_matches([' ', '\t', '\r', '\n']);
    let language = code_block_value(block).1;
    let plain = language.as_deref().is_some_and(|language| {
        info == language
            || info
                .strip_prefix('{')
                .and_then(|i| i.strip_suffix('}'))
                .is_some_and(|i| i.trim().strip_prefix('.') == Some(language))
    });
    (!info.is_empty() && !plain).then(|| info.to_owned())
}

/// What an attribute comment holds before and after the attributes.
const ATTRIBUTES_OPEN: &str = "<!-- omega:attributes ";
const ATTRIBUTES_CLOSE: &str = " -->";

/// The comment that holds a link's attributes where the flavor has no syntax
/// for them. `>` can't close the comment early.
pub(crate) fn encode_attribute_comment(attributes: &str) -> String {
    let escaped = attributes.replace('&', "&amp;").replace('>', "&gt;");
    format!("{ATTRIBUTES_OPEN}{escaped}{ATTRIBUTES_CLOSE}")
}

/// The attributes an [`encode_attribute_comment`] holds.
pub(crate) fn decode_attribute_comment(text: &str) -> Option<String> {
    let inner = text
        .strip_prefix(ATTRIBUTES_OPEN)?
        .strip_suffix(ATTRIBUTES_CLOSE)?;
    let attributes = inner.replace("&gt;", ">").replace("&amp;", "&");
    (attributes.starts_with('{') && attributes.ends_with('}')).then_some(attributes)
}

/// What the comment right after an image says that the flavor has no syntax for
/// (README, "Images").
const IMAGE: &str = "<!-- omega:image ";

pub(crate) fn image_comment(said: &[(&str, &str)]) -> String {
    let mut out = String::from(IMAGE);
    for (key, value) in said {
        let value = value.replace('&', "&amp;").replace('>', "&gt;");
        let value = value.replace('"', "&quot;").replace("--", "-&#45;");
        out.push_str(&format!("{key}=\"{value}\" "));
    }
    out + "-->"
}

/// What an [`image_comment`] says: some of [`omega_core::IMAGE_DETAILS`], or a
/// title, each once.
pub(crate) fn decode_image_comment(text: &str) -> Option<Vec<(String, String)>> {
    let mut rest = text.strip_prefix(IMAGE)?.strip_suffix("-->")?;
    let mut out: Vec<(String, String)> = Vec::new();
    while !rest.is_empty() {
        let (key, after) = rest.split_once("=\"")?;
        let (value, after) = after.split_once('"')?;
        let known = key == "title" || omega_core::IMAGE_DETAILS.contains(&key);
        if !known || out.iter().any(|(k, _)| k == key) {
            return None;
        }
        out.push((key.to_owned(), decode_entities(value)));
        rest = after.strip_prefix(' ')?;
    }
    (!out.is_empty()).then_some(out)
}

/// The LaTeX source of a fenced code block whose info string is exactly
/// `math`: the fence is the carrier for a displayed equation (README, M7).
pub(crate) fn math_fence(block: &SyntaxNode) -> Option<String> {
    if block.kind() != Md::CODE_BLOCK {
        return None;
    }
    let info = block.descendants().find(|c| c.kind() == Md::CODE_INFO)?;
    if info.text().to_string().trim() != "math" {
        return None;
    }
    let (value, _) = code_block_value(block);
    // Every line of the value ends in `\n`; the last is the fence's.
    Some(value.strip_suffix('\n').unwrap_or(&value).to_owned())
}

/// Resolve backslash escapes (before ASCII punctuation) and entities, as in
/// link destinations and titles.
pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // Where the text after the last escape starts: an escaped `&` begins no
    // reference.
    let mut from = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let escaped = |&&(_, next): &&(usize, char)| next.is_ascii_punctuation();
        if c == '\\'
            && let Some(&(next, c)) = chars.peek().filter(escaped)
        {
            out.push_str(&decode_entities(&text[from..at]));
            out.push(c);
            chars.next();
            from = next + c.len_utf8();
        }
    }
    out.push_str(&decode_entities(&text[from..]));
    out
}

/// An inline link's target and title, or `None` for a reference-style link
/// (no destination written inline).
pub(crate) fn link_target(link: &SyntaxNode) -> Option<(String, Option<String>)> {
    let dest = link.children().find(|c| c.kind() == Md::LINK_DEST)?;
    let url = dest
        .children()
        .find(|c| c.kind() == Md::LINK_DEST_URL)
        .map(|u| link_part(&u, Md::LINK_DEST_URL_MARKER))
        .unwrap_or_default();
    let title = dest
        .children()
        .find(|c| c.kind() == Md::LINK_DEST_TITLE)
        .map(|t| link_part(&t, Md::LINK_DEST_TITLE_MARKER));
    Some((url, title))
}

/// A destination or title without its delimiters. Over several lines, the
/// container prefixes and the continuation lines' indentation are layout, as
/// they are in text.
fn link_part(node: &SyntaxNode, marker: Md) -> String {
    unescape(&link_text(node, &|kind| kind == marker))
}

fn link_text(node: &SyntaxNode, delimits: &dyn Fn(Md) -> bool) -> String {
    let text: String = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !delimits(t.kind()) && !is_prefix(t.kind()))
        .map(|t| t.text().to_owned())
        .collect();
    let mut lines = text.split('\n');
    let first = lines.next().unwrap_or_default().to_owned();
    lines.fold(first, |all, line| {
        format!("{all}\n{}", line.trim_start_matches([' ', '\t']))
    })
}

/// The address of a link's definition, or its title (`quoted`), without the
/// delimiters it may have.
pub(crate) fn definition_part(node: &SyntaxNode, quoted: bool) -> String {
    let text = link_text(node, &|_| false);
    let text = text.trim();
    let inner = |open: char, close: char| text.strip_prefix(open)?.strip_suffix(close);
    let bare = if quoted {
        inner('"', '"')
            .or_else(|| inner('\'', '\''))
            .or_else(|| inner('(', ')'))
    } else {
        inner('<', '>')
    };
    unescape(bare.unwrap_or(text))
}

/// The column `node` starts at on its first line, in bytes.
pub(crate) fn column(node: &SyntaxNode) -> usize {
    let start = node.text_range().start();
    let root = node.ancestors().last().unwrap_or_else(|| node.clone());
    let before = root.text().slice(..start).to_string();
    before.len() - before.rfind('\n').map_or(0, |i| i + 1)
}

/// A node's text without its container prefixes, line breaks and indentation
/// as written.
pub(crate) fn unprefixed_text(node: &SyntaxNode) -> String {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !is_prefix(t.kind()))
        .map(|t| t.text().to_owned())
        .collect()
}

/// For each line of [`unprefixed_text`], the source column at which what is
/// left of the line starts, in bytes: the bytes of the container prefixes
/// taken off it, and on the first line the node's own [`column`] too.
///
/// A line's indentation is counted from here. A block quote's `> ` is already
/// off the text, so its columns mustn't be taken off the text again; a list
/// item's indentation mostly stays in the text.
pub(crate) fn line_starts(node: &SyntaxNode) -> Vec<usize> {
    let mut starts = vec![column(node)];
    for token in node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
    {
        let at = starts.len() - 1;
        if is_prefix(token.kind()) {
            starts[at] += token.text().len();
        } else {
            starts.extend(token.text().matches('\n').map(|_| 0));
        }
    }
    starts
}

/// The exact text of a construct without its container prefixes: what an
/// opaque node's `raw` attribute holds when that differs from its spans.
/// A block's lines also lose their common indentation (a list item's
/// indentation stays in some blocks' text), measured in source columns
/// ([`line_starts`]). An inline construct's continuation lines lose their
/// indentation, as `Text` lines do.
pub(crate) fn raw_text(node: &SyntaxNode, inline: bool) -> String {
    let text = unprefixed_text(node);
    let indent = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
    if inline {
        let mut lines = text.split('\n');
        let first = lines.next().unwrap_or("").to_owned();
        return lines.fold(first, |acc, l| format!("{acc}\n{}", &l[indent(l)..]));
    }
    let starts = line_starts(node);
    let start = |i: usize| starts.get(i).copied().unwrap_or(0);
    let common = text
        .split('\n')
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| start(i) + indent(l))
        .min()
        .unwrap_or(0);
    text.split('\n')
        .enumerate()
        .map(|(i, l)| &l[indent(l).min(common.saturating_sub(start(i)))..])
        .collect::<Vec<_>>()
        .join("\n")
}

/// A CommonMark+Ω carrier, decoded: the source format, the opaque kind, and
/// the exact raw text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Carried {
    pub(crate) format: &'static str,
    pub(crate) kind: String,
    pub(crate) raw: String,
}

/// Formats a carrier can name. A carrier naming anything else isn't one.
fn known_format(name: &str) -> Option<&'static str> {
    match name {
        "rst" => Some("rst"),
        "adoc" => Some("adoc"),
        // Not a format: math the flavor's own spellings couldn't hold.
        "math" => Some("math"),
        _ => None,
    }
}

/// Decode a block carrier from an HTML block's text (container prefixes
/// already removed; see `project.rs` for the syntax). `starts` is the
/// block's [`line_starts`]. A list item's indentation stays in an HTML
/// block's text, so every later line loses its spaces up to the source column
/// of the header's `<!--`, which is the container's. A block quote's `> ` is
/// already gone, and counts toward that column. On a list marker's line
/// (`- <!-- omega:...`), the block starts after the marker, at the item's
/// content column.
pub(crate) fn decode_carrier(text: &str, starts: &[usize]) -> Option<Carried> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let text = text.strip_suffix('\r').unwrap_or(text);
    let start = |i: usize| starts.get(i).copied().unwrap_or(0);
    let header_indent = text.len() - text.trim_start_matches(' ').len();
    let indent = start(0) + header_indent;
    // A header that ends in a carriage return is in a CRLF line, and the
    // carrier is written in that document's dialect: every line break of the
    // carried text took the document's ending, so each line gives its
    // carriage return back (the carried text has the line breaks it had
    // before it was written; README, "Line endings").
    let crlf = text.split('\n').next().is_some_and(|h| h.ends_with('\r'));
    let lines: Vec<&str> = text
        .split('\n')
        .enumerate()
        .map(|(i, l)| {
            let l = if crlf {
                l.strip_suffix('\r').unwrap_or(l)
            } else {
                l
            };
            let spaces = l.len() - l.trim_start_matches(' ').len();
            &l[spaces.min(indent.saturating_sub(start(i)))..]
        })
        .collect();
    let (header, rest) = lines.split_first()?;
    let (last, body) = rest.split_last()?;
    if *last != "-->" {
        return None;
    }
    let header = header.strip_prefix("<!-- ")?;
    let (encoded, header) = match header.strip_prefix("omega64:") {
        Some(rest) => (true, rest),
        None => (false, header.strip_prefix("omega:")?),
    };
    let (format, kind) = header.split_once(' ')?;
    let format = known_format(format)?;
    if kind.is_empty() || kind.contains(char::is_whitespace) {
        return None;
    }
    // The body is the lines between the header and `-->`, joined; the line
    // break before `-->` is the carrier's, not the raw text's.
    let body = body.join("\n");
    let raw = if encoded {
        let compact: String = body.split_whitespace().collect();
        String::from_utf8(crate::base64::decode(&compact)?).ok()?
    } else {
        body
    };
    Some(Carried {
        format,
        kind: kind.to_owned(),
        raw,
    })
}

/// What a shown block's label ends in when its text has CRLF line endings.
pub(crate) const SHOWN_CRLF: &str = ":crlf";

/// Decode a shown block: a fenced code block labeled `omega:FORMAT:KIND`,
/// whose content is the raw text (see `project.rs`).
pub(crate) fn decode_shown(block: &SyntaxNode) -> Option<Carried> {
    if block.kind() != Md::CODE_BLOCK {
        return None;
    }
    let info = block.descendants().find(|c| c.kind() == Md::CODE_INFO)?;
    let info = info.text().to_string();
    let label = info.trim().strip_prefix("omega:")?;
    let (label, crlf) = match label.strip_suffix(SHOWN_CRLF) {
        Some(label) => (label, true),
        None => (label, false),
    };
    let (format, kind) = label.split_once(':')?;
    let format = known_format(format).filter(|f| *f != "math")?;
    if kind.is_empty() || kind.contains(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        return None;
    }
    let (value, _) = code_block_value(block);
    // Every line of the value ends in `\n`; the last is the fence's.
    let raw = value.strip_suffix('\n').unwrap_or(&value);
    Some(Carried {
        format,
        kind: kind.to_owned(),
        raw: if crlf {
            raw.replace('\n', "\r\n")
        } else {
            raw.to_owned()
        },
    })
}

/// Decode an inline carrier: a link whose target is `omega:FORMAT:KIND`
/// (text: the raw text, escaped as Markdown text) or `omega64:FORMAT:KIND`
/// (text: the raw text in base64).
pub(crate) fn decode_link_carrier(target: &str, text: &str) -> Option<Carried> {
    let (encoded, rest) = match target.strip_prefix("omega64:") {
        Some(rest) => (true, rest),
        None => (false, target.strip_prefix("omega:")?),
    };
    let (format, kind) = rest.split_once(':')?;
    // Not a format either: a code span's value that holds a line ending.
    let format = match (format, kind) {
        ("code", "INLINE") => "code",
        _ => known_format(format)?,
    };
    if kind.is_empty() || kind.contains(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        return None;
    }
    let raw = if encoded {
        String::from_utf8(crate::base64::decode(text)?).ok()?
    } else {
        text.to_owned()
    };
    Some(Carried {
        format,
        kind: kind.to_owned(),
        raw,
    })
}

/// An Ω-native annotation on the block after it (a CommonMark+Ω carrier):
/// `<!-- omega:level N -->` gives a heading a depth past six;
/// `<!-- omega:enumtype KIND -->` gives an ordered list alphabetic or Roman
/// numbering; `<!-- omega:definitions -->` makes a bullet list a definition
/// list (README, "Definition lists"); `<!-- omega:table -->` makes a paragraph
/// that GFM reads as a table one (README, "Tables"); `<!-- omega:admonition -->`,
/// with a kind or without, makes a quote an admonition (README,
/// "Admonitions"); `<!-- omega:headings -->`
/// stands before the definitions that lead to headings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Annotation {
    Level(usize),
    Enumtype(&'static str),
    Definitions,
    Table,
    Admonition(Option<&'static str>),
    Headings,
}

pub(crate) const TABLE: &str = "<!-- omega:table -->";

/// What stands before the definitions a view adds for links that go by a
/// heading's words (README, "Links to a heading").
pub(crate) const HEADINGS: &str = "<!-- omega:headings -->";

/// What stands before a quote that is an admonition of `kind`.
pub(crate) fn admonition_mark(kind: Option<&str>) -> String {
    match kind {
        Some(kind) => format!("<!-- omega:admonition {kind} -->"),
        None => "<!-- omega:admonition -->".to_owned(),
    }
}

/// The marker of the GitHub alert that is, or is nearest to, an admonition of
/// `kind`.
pub(crate) fn alert(kind: Option<&str>) -> &'static str {
    match kind {
        Some("tip" | "hint") => "[!TIP]",
        Some("important") => "[!IMPORTANT]",
        Some("warning" | "attention") => "[!WARNING]",
        Some("caution" | "danger" | "error") => "[!CAUTION]",
        _ => "[!NOTE]",
    }
}

/// The kind that the alert with the marker `marker` is.
pub(crate) fn alert_kind(marker: &str) -> Option<&'static str> {
    ["note", "tip", "important", "warning", "caution"]
        .into_iter()
        .find(|kind| alert(Some(kind)) == marker)
}

/// The comments inside a definition list: what starts another definition in a
/// marked bullet list, what says in Pandoc's syntax that there is none, and
/// what stands between terms and before a classifier on a line, with the text
/// before it that belongs to it.
pub(crate) const DEFINITIONS: &str = "<!-- omega:definitions -->";
pub(crate) const DEFINITION: &str = "<!-- omega:definition -->";
pub(crate) const NO_DEFINITION: &str = "<!-- omega:no-definition -->";
pub(crate) const TERM: (&str, &str) = (", ", "<!-- omega:term -->");
pub(crate) const CLASSIFIER: (&str, &str) = (" : ", "<!-- omega:classifier -->");

pub(crate) fn decode_annotation(comment: &str) -> Option<Annotation> {
    if comment.trim() == DEFINITIONS {
        return Some(Annotation::Definitions);
    }
    if comment.trim() == TABLE {
        return Some(Annotation::Table);
    }
    if comment.trim() == HEADINGS {
        return Some(Annotation::Headings);
    }
    if comment.trim() == admonition_mark(None) {
        return Some(Annotation::Admonition(None));
    }
    let body = comment
        .trim()
        .strip_prefix("<!-- omega:")?
        .strip_suffix(" -->")?;
    let (name, value) = body.split_once(' ')?;
    match name {
        "level" => value.parse().ok().filter(|&n| n > 6).map(Annotation::Level),
        "enumtype" => ENUMTYPES
            .iter()
            .find(|&&t| t == value)
            .map(|&t| Annotation::Enumtype(t)),
        "admonition" => omega_core::ADMONITIONS
            .into_iter()
            .find(|&kind| kind == value)
            .map(|kind| Annotation::Admonition(Some(kind))),
        _ => None,
    }
}

/// The non-decimal enumerator kinds an ordered list can have.
pub(crate) const ENUMTYPES: [&str; 4] = ["loweralpha", "upperalpha", "lowerroman", "upperroman"];

/// What an ordered list's first marker says: the `enumtype` (`None` for
/// decimal and for Pandoc's `#`) and the number it starts at.
pub(crate) type Numbering = (Option<&'static str>, u64);

const ROMAN: [(u64, &str); 13] = [
    (1000, "m"),
    (900, "cm"),
    (500, "d"),
    (400, "cd"),
    (100, "c"),
    (90, "xc"),
    (50, "l"),
    (40, "xl"),
    (10, "x"),
    (9, "ix"),
    (5, "v"),
    (4, "iv"),
    (1, "i"),
];

/// A list marker as the numbering it gives (`None`: a bullet, or a marker
/// Ω does not read as numbering). Pandoc's rules (`fancy_lists`): the
/// delimiter and parentheses are spelling; `#` is an unnumbered ordered
/// list; a lone `i` or `I` is Roman and any other lone letter, `v` and `c`
/// included, is a letter; two or more letters are Roman if they spell a
/// numeral and otherwise no list marker.
pub(crate) fn list_numbering(marker: &str) -> Option<Numbering> {
    let body = marker.strip_prefix('(').unwrap_or(marker);
    let body = body.strip_suffix(['.', ')'])?;
    if body == "#" {
        return Some((None, 1));
    }
    if !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit()) {
        return Some((None, body.parse().unwrap_or(u64::MAX)));
    }
    let upper = body.bytes().all(|b| b.is_ascii_uppercase());
    if !upper && !body.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    let kinds = if upper {
        ("upperalpha", "upperroman")
    } else {
        ("loweralpha", "lowerroman")
    };
    let lower = body.to_ascii_lowercase();
    let mut chars = lower.bytes();
    if let (Some(letter), None) = (chars.next(), chars.next()) {
        return Some(if letter == b'i' {
            (Some(kinds.1), 1)
        } else {
            (Some(kinds.0), u64::from(letter - b'a' + 1))
        });
    }
    let n = roman_value(&lower)?;
    Some((Some(kinds.1), n))
}

/// The value of a canonical lowercase Roman numeral.
fn roman_value(text: &str) -> Option<u64> {
    let mut rest = text;
    let mut n = 0;
    for (value, digits) in ROMAN {
        while let Some(tail) = rest.strip_prefix(digits) {
            n += value;
            rest = tail;
        }
    }
    (rest.is_empty() && n < 5000 && enumerator(Some("lowerroman"), n).as_deref() == Some(text))
        .then_some(n)
}

/// The enumerator text, without punctuation, for `n` in the list kind
/// `enumtype` names (`None`: past `z` or 4999, or not a kind).
pub(crate) fn enumerator(enumtype: Option<&str>, n: u64) -> Option<String> {
    let roman = |n: u64| {
        if !(1..5000).contains(&n) {
            return None;
        }
        let mut n = n;
        let mut out = String::new();
        for (value, digits) in ROMAN {
            while n >= value {
                out.push_str(digits);
                n -= value;
            }
        }
        Some(out)
    };
    let alpha = |n: u64| {
        (1..=26)
            .contains(&n)
            .then(|| char::from(b'a' + (n - 1) as u8).to_string())
    };
    match enumtype? {
        "loweralpha" => alpha(n),
        "upperalpha" => alpha(n).map(|s| s.to_uppercase()),
        "lowerroman" => roman(n),
        "upperroman" => roman(n).map(|s| s.to_uppercase()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entities() {
        assert_eq!(decode_entities("a &amp; b"), "a & b");
        assert_eq!(decode_entities("&#65;&#x42;&#X43;"), "ABC");
        assert_eq!(decode_entities("&copy; &nope; & &;"), "© &nope; & &;");
        assert_eq!(decode_entities("&#0;"), "\u{FFFD}");
    }

    #[test]
    fn lines() {
        assert_eq!(normalize("  a  \n   b  ", true, true, &[]), "a\nb");
        assert_eq!(normalize("a ", true, false, &[]), "a ");
        assert_eq!(normalize(" b", false, true, &[]), " b");
    }

    #[test]
    fn carriers() {
        assert_eq!(
            decode_carrier("<!-- omega:rst DIRECTIVE\n.. note:: x\n-->", &[0]),
            Some(Carried {
                format: "rst",
                kind: "DIRECTIVE".into(),
                raw: ".. note:: x".into()
            })
        );
        // Indented by a list item; base64 wrapped across lines.
        assert_eq!(
            decode_carrier("  <!-- omega:rst X\n    a\n\n  b\n\n  -->\n", &[0]).map(|c| c.raw),
            Some("  a\n\nb\n".into())
        );
        // On a list marker's line: the block starts at the content column.
        assert_eq!(
            decode_carrier("<!-- omega:rst X\n  | a\n    b\n  -->\n", &[2]).map(|c| c.raw),
            Some("| a\n  b".into())
        );
        assert_eq!(
            decode_carrier("<!-- omega64:rst X\nYW\nJj\n-->", &[0]).map(|c| c.raw),
            Some("abc".into())
        );
        assert_eq!(
            decode_link_carrier("omega:rst:INTERPRETED_TEXT", ":r:`x`"),
            Some(Carried {
                format: "rst",
                kind: "INTERPRETED_TEXT".into(),
                raw: ":r:`x`".into()
            })
        );
        assert_eq!(decode_link_carrier("omega:rst:bad kind", "x"), None);
        assert_eq!(decode_link_carrier("http://x", "x"), None);
        assert_eq!(decode_carrier("<!-- just a comment -->", &[0]), None);
        assert_eq!(decode_carrier("<!-- omega:tex X y -->", &[0]), None);
        assert_eq!(
            decode_annotation("<!-- omega:level 7 -->\n"),
            Some(Annotation::Level(7))
        );
        assert_eq!(decode_annotation("<!-- omega:level 3 -->"), None);
        assert_eq!(
            decode_annotation("<!-- omega:enumtype upperroman -->"),
            Some(Annotation::Enumtype("upperroman"))
        );
        assert_eq!(decode_annotation("<!-- omega:enumtype greek -->"), None);
    }

    #[test]
    fn list_markers_are_numbered_as_pandoc_numbers_them() {
        let n = |m: &str| list_numbering(m);
        assert_eq!(n("1."), Some((None, 1)));
        assert_eq!(n("(7)"), Some((None, 7)));
        assert_eq!(n("#."), Some((None, 1)));
        assert_eq!(n("a."), Some((Some("loweralpha"), 1)));
        assert_eq!(n("(c)"), Some((Some("loweralpha"), 3)));
        assert_eq!(n("A)"), Some((Some("upperalpha"), 1)));
        // A lone `i` is Roman and every other lone letter is a letter.
        assert_eq!(n("i."), Some((Some("lowerroman"), 1)));
        assert_eq!(n("I)"), Some((Some("upperroman"), 1)));
        assert_eq!(n("v."), Some((Some("loweralpha"), 22)));
        assert_eq!(n("C."), Some((Some("upperalpha"), 3)));
        assert_eq!(n("iv)"), Some((Some("lowerroman"), 4)));
        assert_eq!(n("(XIV)"), Some((Some("upperroman"), 14)));
        // Not numerals, not mixed case, not markers.
        for text in ["ab.", "iiii.", "iI.", "-", "*", "+", "(@)", "a", "."] {
            assert_eq!(n(text), None, "{text}");
        }
    }

    #[test]
    fn enumerators_read_back_as_their_number() {
        for kind in ENUMTYPES {
            for k in 1..=4999 {
                let Some(text) = enumerator(Some(kind), k) else {
                    continue;
                };
                let (named, value) = list_numbering(&format!("{text}.")).unwrap();
                // Only a lone letter changes kind: `i` reads as Roman and
                // `v`, `x` and the rest as letters.
                if text.len() > 1 || text.eq_ignore_ascii_case("i") == kind.ends_with("roman") {
                    assert_eq!((named, value), (Some(kind), k), "{kind} {k}");
                }
            }
        }
    }
}
