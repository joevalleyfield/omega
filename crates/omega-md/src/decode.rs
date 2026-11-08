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
    /// handling not yet applied) and its span.
    Text(String, Range<usize>),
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
    collect(container, transparent, &mut out);
    out
}

fn collect(node: &SyntaxNode, transparent: &dyn Fn(Md) -> bool, out: &mut Vec<Piece>) {
    for element in node.children_with_tokens() {
        if let Some(child) = element.as_node() {
            if transparent(child.kind()) {
                collect(child, transparent, out);
            } else {
                out.push(Piece::Node(child.clone()));
            }
            continue;
        }
        let Some(token) = element.as_token() else {
            continue;
        };
        let text = match token.kind() {
            // Delimiters are syntax, not text.
            Md::EMPHASIS_MARKER | Md::STRONG_MARKER => continue,
            Md::HARD_LINE_BREAK => {
                out.push(Piece::HardBreak(token_span(token)));
                continue;
            }
            kind if is_prefix(kind) => String::new(),
            Md::NEWLINE => "\n".to_owned(),
            Md::ESCAPED_CHAR => token.text().chars().skip(1).collect(),
            _ => decode_entities(token.text()),
        };
        let span = token_span(token);
        match out.last_mut() {
            Some(Piece::Text(value, run)) => {
                value.push_str(&text);
                run.end = span.end;
            }
            _ => out.push(Piece::Text(text, span)),
        }
    }
}

/// Apply the line conventions to one text run: each line after a break loses
/// its leading whitespace, each line before a break its trailing whitespace;
/// the run's first line is trimmed at the start only if `first`, its last
/// line at the end only if `last`.
pub(crate) fn normalize(value: &str, first: bool, last: bool) -> String {
    let lines: Vec<&str> = value.split('\n').collect();
    let n = lines.len();
    let mut out = String::with_capacity(value.len());
    for (i, line) in lines.iter().enumerate() {
        let mut line = *line;
        if i > 0 || first {
            line = line.trim_start_matches([' ', '\t']);
        }
        if i + 1 < n || last {
            line = line.trim_end_matches([' ', '\t']);
        }
        if i > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

/// An inline code span's value, per CommonMark: line endings become spaces,
/// and one space is stripped from each end if both ends have one and the
/// content isn't all spaces.
pub(crate) fn inline_code_value(code: &SyntaxNode) -> String {
    let mut value = String::new();
    for token in code
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
    {
        match token.kind() {
            Md::INLINE_CODE_MARKER => {}
            kind if is_prefix(kind) => {}
            Md::NEWLINE => value.push(' '),
            _ => value.push_str(token.text()),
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
    // How far the opening fence is indented: content lines lose up to that
    // many spaces. Indented code loses up to four columns.
    let strip = if fenced {
        block
            .children_with_tokens()
            .take_while(|e| e.as_node().is_none_or(|n| n.kind() != Md::CODE_FENCE_OPEN))
            .filter_map(|e| e.into_token())
            .filter(|t| t.kind() == Md::WHITESPACE)
            .map(|t| t.text().len())
            .sum()
    } else {
        4
    };
    let language = block
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == Md::CODE_LANGUAGE)
        .map(|t| t.text().to_owned());
    let mut value = String::new();
    if let Some(content) = block.children().find(|c| c.kind() == Md::CODE_CONTENT) {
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
    }
    (value, language)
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
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(char::is_ascii_punctuation) {
            out.push(chars.next().unwrap_or('\\'));
        } else {
            out.push(c);
        }
    }
    decode_entities(&out)
}

/// An inline link's target and title, or `None` for a reference-style link
/// (no destination written inline).
pub(crate) fn link_target(link: &SyntaxNode) -> Option<(String, Option<String>)> {
    let dest = link.children().find(|c| c.kind() == Md::LINK_DEST)?;
    let url = dest
        .children()
        .find(|c| c.kind() == Md::LINK_DEST_URL)
        .map(|u| {
            let text: String = u
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .filter(|t| t.kind() != Md::LINK_DEST_URL_MARKER)
                .map(|t| t.text().to_owned())
                .collect();
            unescape(&text)
        })
        .unwrap_or_default();
    let title = dest
        .children()
        .find(|c| c.kind() == Md::LINK_DEST_TITLE)
        .map(|t| {
            let text: String = t
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .filter(|t| t.kind() != Md::LINK_DEST_TITLE_MARKER)
                .map(|t| t.text().to_owned())
                .collect();
            unescape(&text)
        });
    Some((url, title))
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

/// The exact text of a construct without its container prefixes: what an
/// opaque node's `raw` attribute holds when that differs from its spans.
/// A block's lines also lose their common indentation (a list item's
/// indentation stays in some blocks' text). The first line counts from the
/// column the block starts at, which on a list marker's line is past the
/// marker. An inline construct's continuation lines lose their
/// indentation, as `Text` lines do.
pub(crate) fn raw_text(node: &SyntaxNode, inline: bool) -> String {
    let text: String = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !is_prefix(t.kind()))
        .map(|t| t.text().to_owned())
        .collect();
    let indent = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
    if inline {
        let mut lines = text.split('\n');
        let first = lines.next().unwrap_or("").to_owned();
        return lines.fold(first, |acc, l| format!("{acc}\n{}", &l[indent(l)..]));
    }
    let column = column(node);
    let common = text
        .split('\n')
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            if i == 0 {
                column + indent(l)
            } else {
                indent(l)
            }
        })
        .min()
        .unwrap_or(0);
    text.split('\n')
        .enumerate()
        .map(|(i, l)| {
            let strip = if i == 0 {
                common.saturating_sub(column)
            } else {
                common
            };
            &l[indent(l).min(strip)..]
        })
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
        // Not a format: math the flavor's own spellings couldn't hold.
        "math" => Some("math"),
        _ => None,
    }
}

/// Decode a block carrier from an HTML block's text (container prefixes
/// already removed; see `project.rs` for the syntax). `column` is where the
/// block starts on its first line. A list item's indentation stays in an
/// HTML block's text, so the header's column (`column` plus the header
/// line's own indentation) is the container's, and every later line loses
/// up to that much first. On a list marker's line (`- <!-- omega:...`), the
/// block starts after the marker, at the item's content column.
pub(crate) fn decode_carrier(text: &str, column: usize) -> Option<Carried> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let text = text.strip_suffix('\r').unwrap_or(text);
    let header_indent = text.len() - text.trim_start_matches(' ').len();
    let indent = column + header_indent;
    let lines: Vec<&str> = text
        .split('\n')
        .enumerate()
        .map(|(i, l)| {
            let spaces = l.len() - l.trim_start_matches(' ').len();
            let strip = if i == 0 { header_indent } else { indent };
            &l[spaces.min(strip)..]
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

/// Decode an inline carrier: a link whose target is `omega:FORMAT:KIND`
/// (text: the raw text, escaped as Markdown text) or `omega64:FORMAT:KIND`
/// (text: the raw text in base64).
pub(crate) fn decode_link_carrier(target: &str, text: &str) -> Option<Carried> {
    let (encoded, rest) = match target.strip_prefix("omega64:") {
        Some(rest) => (true, rest),
        None => (false, target.strip_prefix("omega:")?),
    };
    let (format, kind) = rest.split_once(':')?;
    let format = known_format(format)?;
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
/// numbering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Annotation {
    Level(usize),
    Enumtype(&'static str),
}

pub(crate) fn decode_annotation(comment: &str) -> Option<Annotation> {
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
        _ => None,
    }
}

/// The non-decimal enumerator kinds an ordered list can have.
pub(crate) const ENUMTYPES: [&str; 4] = ["loweralpha", "upperalpha", "lowerroman", "upperroman"];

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
        assert_eq!(normalize("  a  \n   b  ", true, true), "a\nb");
        assert_eq!(normalize("a ", true, false), "a ");
        assert_eq!(normalize(" b", false, true), " b");
    }

    #[test]
    fn carriers() {
        assert_eq!(
            decode_carrier("<!-- omega:rst DIRECTIVE\n.. note:: x\n-->", 0),
            Some(Carried {
                format: "rst",
                kind: "DIRECTIVE".into(),
                raw: ".. note:: x".into()
            })
        );
        // Indented by a list item; base64 wrapped across lines.
        assert_eq!(
            decode_carrier("  <!-- omega:rst X\n    a\n\n  b\n\n  -->\n", 0).map(|c| c.raw),
            Some("  a\n\nb\n".into())
        );
        // On a list marker's line: the block starts at the content column.
        assert_eq!(
            decode_carrier("<!-- omega:rst X\n  | a\n    b\n  -->\n", 2).map(|c| c.raw),
            Some("| a\n  b".into())
        );
        assert_eq!(
            decode_carrier("<!-- omega64:rst X\nYW\nJj\n-->", 0).map(|c| c.raw),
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
        assert_eq!(decode_carrier("<!-- just a comment -->", 0), None);
        assert_eq!(decode_carrier("<!-- omega:tex X y -->", 0), None);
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
}
