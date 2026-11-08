//! rST+Ω carriers: how rST spells constructs of another format.
//!
//! A *block carrier* is a comment; an *inline carrier* is an
//! interpreted-text role the document declares. Both name the source format
//! and the construct's kind, and hold its raw text exactly.
//!
//! ```rst
//! .. role:: omega-md
//!
//! .. omega:md:HTML_BLOCK
//!    <div class="note">
//!      kept as written
//!    </div>
//!
//! A paragraph with :omega-md:`HTML_INLINE <span\sclass="x">` in it.
//! ```
//!
//! The README (Ω flavors) has the full specification; the rules in short:
//!
//! - **Block:** `.. omega:FORMAT:KIND` then the raw lines, each indented by
//!   three spaces. The raw text is `lines.join("\n")` plus a *tail* of blank
//!   characters that the comment can't hold (docutils ends a comment at its
//!   last non-blank line): the tail is `\n` unless a `tail=` flag says
//!   otherwise (`tail=-` for none). Flag `esc` means `\` and the characters docutils would
//!   treat as line breaks are written as `\\` and `\u{HEX}`.
//! - **Inline:** `` :omega-FORMAT:`KIND RAW` `` on one line, RAW escaped with
//!   `\\`, `` \` ``, `\n`, `\r`, `\s` (a space) and `\u{HEX}`.
//!
//! Neither form can be confused with anything else docutils parses: the
//! comment's first line is `omega:...` with single colons (not a directive),
//! and the role is declared once at the top of the document.

use crate::text::{is_blank_char, is_line_special};

/// Formats whose opaque constructs have carriers, as the name Ω uses.
///
/// `math` is not a format: it carries a [`Kind::Math`](omega_core::Kind::Math)
/// whose source the native `:math:` role or `.. math::` directive can't hold
/// (a backquote inside a role, a blank line inside a directive). Its kind is
/// `INLINE` or `DISPLAY` and its raw text is the LaTeX source.
pub(crate) const FORMATS: &[&str] = &["md", "math"];

/// A decoded carrier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Carried {
    pub(crate) format: &'static str,
    pub(crate) kind: String,
    pub(crate) raw: String,
}

pub(crate) fn role_name(format: &str) -> String {
    format!("omega-{format}")
}

/// The directive that declares the inline role; a node of this exact shape
/// isn't content and doesn't appear in the semantic tree.
pub(crate) fn role_declaration(format: &str) -> String {
    format!(".. role:: {}", role_name(format))
}

pub(crate) fn is_role_declaration(text: &str) -> bool {
    let text = text.trim();
    FORMATS.iter().any(|f| text == role_declaration(f))
}

fn encode_kind(kind: &str) -> String {
    let mut out = String::new();
    for b in kind.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode_kind(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok().filter(|k| !k.is_empty())
}

fn format_name(format: &str) -> Option<&'static str> {
    FORMATS.iter().copied().find(|f| *f == format)
}

fn hex_escape(c: char) -> String {
    format!("\\u{{{:x}}}", u32::from(c))
}

/// Read the `{HEX}` after a `\u`.
fn read_hex(chars: &mut std::str::Chars<'_>) -> Option<char> {
    if chars.next()? != '{' {
        return None;
    }
    let mut hex = String::new();
    loop {
        match chars.next()? {
            '}' => break,
            h => hex.push(h),
        }
    }
    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)
}

/// `esc` mode for block lines: `\\`, and `\u{HEX}` for line-special
/// characters.
fn escape_block(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\\' {
            out.push_str("\\\\");
        } else if is_line_special(c) {
            out.push_str(&hex_escape(c));
        } else {
            out.push(c);
        }
    }
    out
}

fn unescape(text: &str, inline: bool) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            '\\' => out.push('\\'),
            '`' if inline => out.push('`'),
            'n' if inline => out.push('\n'),
            'r' if inline => out.push('\r'),
            's' if inline => out.push(' '),
            'u' => out.push(read_hex(&mut chars)?),
            _ => return None,
        }
    }
    Some(out)
}

fn encode_tail(tail: &str) -> String {
    if tail.is_empty() {
        return "-".to_owned();
    }
    tail.chars()
        .map(|c| match c {
            '\n' => "n".to_owned(),
            ' ' => "s".to_owned(),
            '\t' => "t".to_owned(),
            c => hex_escape(c)[1..].to_owned(),
        })
        .collect()
}

fn decode_tail(code: &str) -> Option<String> {
    if code == "-" {
        return Some(String::new());
    }
    let mut out = String::new();
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match c {
            'n' => out.push('\n'),
            's' => out.push(' '),
            't' => out.push('\t'),
            'u' => out.push(read_hex(&mut chars)?),
            _ => return None,
        }
    }
    Some(out)
}

/// The lines (unindented, without line endings) of the block carrier for
/// `raw`.
pub(crate) fn encode_block(format: &str, kind: &str, raw: &str) -> Vec<String> {
    let head_len = raw.trim_end_matches(is_blank_char).len();
    let (head, tail) = raw.split_at(head_len);
    let esc = raw.chars().any(is_line_special);
    let mut header = format!(".. omega:{format}:{}", encode_kind(kind));
    if esc {
        header.push_str(" esc");
    }
    if tail != "\n" {
        header.push_str(" tail=");
        header.push_str(&encode_tail(tail));
    }
    let mut lines = vec![header];
    if !head.is_empty() {
        for line in head.split('\n') {
            let line = if esc {
                escape_block(line)
            } else {
                line.to_owned()
            };
            lines.push(if line.is_empty() {
                line
            } else {
                format!("   {line}")
            });
        }
    }
    lines
}

/// The comment that gives the title after it section level `level`, where
/// rST's own rule (the order in which adornment styles first appear) would
/// give another. It is an annotation on the next block, not a carrier of
/// content, so the reader consumes it.
pub(crate) fn level_comment(level: usize) -> String {
    format!(".. omega:level {level}")
}

/// The level a comment's text gives, if it is a [`level_comment`].
pub(crate) fn decode_level(text: &str) -> Option<usize> {
    let digits = text.trim().strip_prefix(".. omega:level ")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|&n| n >= 1)
}

/// Decode a block carrier from a comment's text, positioned (its first line
/// starts with `..`, later lines keep their relative indentation).
pub(crate) fn decode_block(text: &str) -> Option<Carried> {
    let mut lines = text.split('\n');
    let header = lines.next()?.strip_prefix(".. omega:")?;
    let mut words = header.split(' ');
    let (format, kind) = words.next()?.split_once(':')?;
    let format = format_name(format)?;
    let kind = decode_kind(kind)?;
    let (mut esc, mut tail) = (false, "\n".to_owned());
    for word in words {
        if word == "esc" {
            esc = true;
        } else {
            tail = decode_tail(word.strip_prefix("tail=")?)?;
        }
    }
    let mut body = Vec::new();
    for line in lines {
        if let Some(rest) = line.strip_prefix("   ") {
            body.push(rest);
        } else if line.trim().is_empty() {
            body.push("");
        } else {
            return None;
        }
    }
    let mut head = body.join("\n");
    if esc {
        head = unescape(&head, false)?;
    }
    Some(Carried {
        format,
        kind,
        raw: head + &tail,
    })
}

/// The inline carrier for `raw`, as it appears in a paragraph.
pub(crate) fn encode_inline(format: &str, kind: &str, raw: &str) -> String {
    let mut content = encode_kind(kind);
    if !raw.is_empty() {
        // The closing backquote can't follow whitespace, even an escaped
        // one written as a space.
        let last = raw.chars().last().unwrap_or(' ');
        let mut body = if last.is_whitespace() && last != '\n' && last != '\r' {
            let mut text = escape_inline(&raw[..raw.len() - last.len_utf8()]);
            text.push_str(&if last == ' ' {
                "\\s".to_owned()
            } else {
                hex_escape(last)
            });
            text
        } else {
            escape_inline(raw)
        };
        body.insert(0, ' ');
        content.push_str(&body);
    }
    format!(":{}:`{content}`", role_name(format))
}

fn escape_inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '`' => out.push_str("\\`"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if is_line_special(c) || (c.is_whitespace() && c != ' ' && c != '\t') => {
                out.push_str(&hex_escape(c));
            }
            c => out.push(c),
        }
    }
    out
}

/// Decode an inline carrier from its role name and the content between the
/// backquotes.
pub(crate) fn decode_inline(role: &str, content: &str) -> Option<Carried> {
    let format = FORMATS.iter().copied().find(|f| role_name(f) == role)?;
    let (kind, raw) = match content.split_once(' ') {
        Some((kind, raw)) => (kind, unescape(raw, true)?),
        None => (content, String::new()),
    };
    Some(Carried {
        format,
        kind: decode_kind(kind)?,
        raw,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NASTY: &[&str] = &[
        "",
        "x",
        "<div>\n</div>\n",
        "<div>\n</div>",
        "\n",
        "\n\n\nx\n\n\n",
        "a  \nb\t\n  \n\t",
        "   leading and trailing   ",
        "tab\there",
        "back\\slash \\n \\u{41} \\\\",
        "`ticks` ``more`` ```",
        ".. omega:md:X\n   .. omega:md:Y",
        "line\rbreak\u{0b}\u{0c}\u{1c}\u{85}\u{2028}\u{2029}\0end",
        "\r\n\r\n",
        "é 日本語 🙂\n",
        "trailing nbsp\u{a0}",
        ":omega-md:`X y`",
    ];

    #[test]
    fn block_carriers_round_trip_exactly() {
        for raw in NASTY {
            let lines = encode_block("md", "HTML_BLOCK", raw);
            let text = lines.join("\n");
            assert!(
                !text.chars().any(is_line_special),
                "special char left in {raw:?}: {text:?}"
            );
            let got = decode_block(&text).unwrap_or_else(|| panic!("no decode for {raw:?}"));
            assert_eq!(got.raw, *raw, "{text:?}");
            assert_eq!((got.format, got.kind.as_str()), ("md", "HTML_BLOCK"));
        }
    }

    #[test]
    fn the_common_block_carrier_is_plain() {
        assert_eq!(
            encode_block("md", "HTML_BLOCK", "<div>\n  x\n</div>\n"),
            [".. omega:md:HTML_BLOCK", "   <div>", "     x", "   </div>"]
        );
    }

    #[test]
    fn inline_carriers_round_trip_exactly() {
        for raw in NASTY {
            let text = encode_inline("md", "HTML_INLINE", raw);
            assert!(
                !text.contains('\n') && !text.chars().any(is_line_special),
                "{text:?}"
            );
            let content = text
                .strip_prefix(":omega-md:`")
                .and_then(|t| t.strip_suffix('`'))
                .unwrap();
            let got = decode_inline("omega-md", content).unwrap();
            assert_eq!(got.raw, *raw, "{text:?}");
        }
    }

    #[test]
    fn kinds_with_odd_characters_are_percent_encoded() {
        let lines = encode_block("md", "A b:c%", "x\n");
        assert_eq!(lines[0], ".. omega:md:A%20b%3Ac%25");
        assert_eq!(decode_block(&lines.join("\n")).unwrap().kind, "A b:c%");
    }

    #[test]
    fn a_raw_text_without_a_final_newline_says_so() {
        assert_eq!(
            encode_block("md", "X", "a"),
            [".. omega:md:X tail=-", "   a"]
        );
        assert_eq!(
            encode_block("md", "X", "a\n\n"),
            [".. omega:md:X tail=nn", "   a"]
        );
    }

    #[test]
    fn ordinary_comments_are_not_carriers() {
        assert_eq!(decode_block(".. a comment"), None);
        assert_eq!(decode_block(".. omega:md:X\nnot indented"), None);
        assert_eq!(decode_block(".. omega:zz:X"), None);
    }
}
