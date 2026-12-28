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
//! rST's own `code` directive also has a use here, for code that has a
//! language or that a literal block can't hold (see [`code_directive`]).
//!
//! Neither form can be confused with anything else docutils parses: the
//! comment's first line is `omega:...` with single colons (not a directive),
//! and the role is declared once at the top of the document.

use omega_core::link_key;

use crate::text::{is_blank_char, is_line_special};

/// Formats whose opaque constructs have carriers, as the name Ω uses.
///
/// `math` is not a format: it carries a [`Kind::Math`](omega_core::Kind::Math)
/// whose source the native `:math:` role or `.. math::` directive can't hold
/// (a backquote inside a role, a blank line inside a directive). Its kind is
/// `INLINE` or `DISPLAY` and its raw text is the LaTeX source.
pub(crate) const FORMATS: &[&str] = &["md", "adoc", "math", "nest"];

/// `nest` is not a format either: it carries inline markup that nests
/// (code in strong, a link in emphasis), which rST can't write natively. Its
/// kind is `INLINE` and its raw text is the construct in a small HTML-like
/// notation: `<em>`, `<strong>`, `<code>`, `<a href="…">`, `<math>` or
/// `<math display>`, and `<md kind="…">` or `<rst kind="…">` around an opaque
/// node's source, with `&amp;`,
/// `&lt;`, `&gt;` and `&quot;` for the four characters the notation uses.
/// A reader who knows only rST sees `` :omega-nest:`INLINE <strong>…</strong>` ``
/// and can tell what it says.
///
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

/// The first words of the marker over a locked block's verbatim text.
const LOCKED_MARKER: &str = ".. omega:locked ";

/// The first words of the marker over another format's block that a view
/// shows (README, "AsciiDoc in a view"): the format and the kind follow.
const SHOWN_MARKER: &str = ".. omega:shown ";

/// The marker over a verbatim block: how to get the bytes of a locked or
/// shown text back from the lines the block shows (README, "Locked blocks in
/// rST").
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Marker {
    pub(crate) format: &'static str,
    kind: String,
    crlf: bool,
    esc: bool,
    lead: String,
    tail: String,
}

/// The lines (unindented) of the marker and the literal block that show
/// `raw`, the text of a locked block. `None` if `raw` is blank lines alone,
/// which no literal block can hold.
pub(crate) fn encode_locked(format: &str, raw: &str) -> Option<Vec<String>> {
    encode_verbatim(format!("{LOCKED_MARKER}{format}"), "\n", raw)
}

/// The same for an opaque block that the view shows. Its marker says nothing
/// of the end where the text has no final line ending.
pub(crate) fn encode_shown(format: &str, kind: &str, raw: &str) -> Option<Vec<String>> {
    let marker = format!("{SHOWN_MARKER}{format} {}", encode_kind(kind));
    encode_verbatim(marker, "", raw)
}

/// A marker beginning with `marker`, and the literal block that shows `raw`;
/// `usual` is the tail the marker doesn't mention.
fn encode_verbatim(mut marker: String, usual: &str, raw: &str) -> Option<Vec<String>> {
    let count = |of: &str| raw.matches(of).count();
    let pairs = count("\r\n");
    let crlf = pairs > 0 && pairs == count("\r") && pairs == count("\n");
    let text = if crlf {
        raw.replace("\r\n", "\n")
    } else {
        raw.to_owned()
    };
    let first = text.find(|c| !is_blank_char(c))?;
    let (lead, rest) = text.split_at(text[..first].rfind('\n').map_or(0, |at| at + 1));
    let (head, tail) = rest.split_at(rest.trim_end_matches(is_blank_char).len());
    let esc = head.chars().any(is_line_special);
    if crlf {
        marker.push_str(" crlf");
    }
    if esc {
        marker.push_str(" esc");
    }
    if !lead.is_empty() {
        marker.push_str(" lead=");
        marker.push_str(&encode_tail(lead));
    }
    if tail != usual {
        marker.push_str(" tail=");
        marker.push_str(&encode_tail(tail));
    }
    let mut lines = vec![marker, String::new(), "::".to_owned(), String::new()];
    lines.extend(head.split('\n').map(|line| {
        let line = if esc {
            escape_block(line)
        } else {
            line.to_owned()
        };
        if line.is_empty() {
            line
        } else {
            format!("   {line}")
        }
    }));
    Some(lines)
}

/// The marker a comment's text is, if it is one whole and well-formed line.
/// Locked text is Markdown, and shown text is AsciiDoc: no other format has
/// these forms.
pub(crate) fn decode_marker(text: &str) -> Option<Marker> {
    let text = text.trim_end();
    let (mut words, format, tail) = match text.strip_prefix(LOCKED_MARKER) {
        Some(rest) => (rest.split(' '), "md", "\n"),
        None => (text.strip_prefix(SHOWN_MARKER)?.split(' '), "adoc", ""),
    };
    let format = format_name(words.next()?).filter(|&f| f == format)?;
    let kind = if format == "md" {
        "LOCKED".to_owned()
    } else {
        decode_kind(words.next()?)?
    };
    let mut marker = Marker {
        format,
        kind,
        crlf: false,
        esc: false,
        lead: String::new(),
        tail: tail.to_owned(),
    };
    for word in words {
        match word {
            "crlf" => marker.crlf = true,
            "esc" => marker.esc = true,
            _ => {
                if let Some(codes) = word.strip_prefix("lead=") {
                    marker.lead = decode_tail(codes)?;
                } else {
                    marker.tail = decode_tail(word.strip_prefix("tail=")?)?;
                }
            }
        }
    }
    Some(marker)
}

impl Marker {
    /// The locked text, from the lines of the literal block with the
    /// indentation that put them under the marker removed.
    pub(crate) fn restore(&self, shown: &[&str]) -> Option<Carried> {
        let mut head = shown.join("\n");
        if self.esc {
            head = unescape(&head, false)?;
        }
        // Blank characters at the end are the tail's to say.
        let head = head.trim_end_matches(is_blank_char);
        let mut raw = format!("{}{head}{}", self.lead, self.tail);
        if self.crlf {
            raw = raw.replace('\n', "\r\n");
        }
        Some(Carried {
            format: self.format,
            kind: self.kind.clone(),
            raw,
        })
    }
}

/// The head of the directive that holds code which a literal block can't
/// (README, "Code with shared indentation in rST" and "Tabs and blank lines
/// at the ends of code in rST"). docutils removes the indentation that a
/// directive's option lines and content share, so the option keeps the
/// content's own. The class says the spelling is Ω's.
const CODE_HEAD: &str = ".. code::";
const CODE_CLASS: &str = "omega-code";
/// The classes that record how many tab characters the content holds, and
/// how many blank lines the code has at each end, which docutils drops.
const TABS_CLASS: &str = "omega-tabs-";
const TRAIL_CLASS: &str = "omega-trail-";
const BEFORE_CLASS: &str = "omega-blank-before-";
const AFTER_CLASS: &str = "omega-blank-after-";
/// The most blank lines at one end that a class records, so that a count
/// typed by hand can't ask for unbounded text.
const MAX_BLANK_ENDS: usize = 1000;
/// How far in the directive's options and content are. With tabs it is a
/// whole tab stop, so that at the top level docutils shows them as tab stops
/// counted from the code's first column do.
const CODE_INDENT: usize = 3;
const TABBED_INDENT: usize = 8;

/// Whether every line of `code` that isn't blank begins with a space.
/// Indentation that begins with a tab isn't counted: the tab itself is what
/// the directive then has to keep.
fn shares_indentation(code: &str) -> bool {
    code.split('\n')
        .all(|l| l.trim().is_empty() || l.starts_with(' '))
}

/// Whether `language` can be the argument of a `code` directive (README, "A
/// code block's language in rST"). `math` can't, since a Markdown fence of
/// that language reads as math.
pub(crate) fn is_argument(language: &str) -> bool {
    language.starts_with(|c: char| c.is_ascii_alphanumeric())
        && language != "math"
        && language
            .chars()
            .all(|c| !is_blank_char(c) && c != '`' && !is_line_special(c))
}

/// The lines (unindented) of the directive that holds `code`, or `None` if
/// the rST view writes it as a literal block (or, with nothing but
/// whitespace, not as one at all: see [`blank_code`]). It takes the directive
/// where there is a language to be its argument, or where a literal block
/// would lose shared indentation, tabs, whitespace at the end of a line or
/// blank lines at an end of the code. Each line keeps its
/// whitespace, which docutils strips before it reads anything, so the classes
/// count it. Form feeds and vertical tabs are written as spaces, and the other
/// characters docutils ends a line at are dropped from the end of a line;
/// they are lost.
pub(crate) fn code_directive(code: &str, language: Option<&str>) -> Option<Vec<String>> {
    let language = language.filter(|l| is_argument(l));
    let body = code.strip_suffix('\n').unwrap_or(code);
    let content: Vec<String> = body
        .split('\n')
        .map(|line| {
            let line = line.replace(['\u{0b}', '\u{0c}'], " ");
            let kept = line.trim_end_matches(is_blank_char).len();
            let (head, tail) = line.split_at(kept);
            let tail: String = tail.chars().filter(|&c| !is_line_special(c)).collect();
            format!("{head}{tail}")
        })
        .collect();
    let blank = |l: &String| l.trim_matches(is_blank_char).is_empty();
    let before = content.iter().position(|l| !blank(l))?;
    let end = content.iter().rposition(|l| !blank(l))? + 1;
    let after = content.len() - end;
    let content = &content[before..end];
    let tabs: usize = content.iter().map(|l| l.matches('\t').count()).sum();
    let trail: usize = content
        .iter()
        .map(|l| l.chars().rev().take_while(|&c| is_blank_char(c)).count())
        .sum();
    let ends: Vec<(&str, usize)> = [(BEFORE_CLASS, before), (AFTER_CLASS, after)]
        .into_iter()
        .filter(|&(_, n)| (1..=MAX_BLANK_ENDS).contains(&n))
        .collect();
    let classes = tabs > 0 || trail > 0 || !ends.is_empty() || shares_indentation(code);
    if !classes && language.is_none() {
        return None;
    }
    let pad = " ".repeat(if tabs > 0 { TABBED_INDENT } else { CODE_INDENT });
    let mut option = format!("{pad}:class: {CODE_CLASS}");
    for (class, n) in [(TABS_CLASS, tabs), (TRAIL_CLASS, trail)]
        .into_iter()
        .chain(ends)
    {
        if n > 0 {
            option.push_str(&format!(" {class}{n}"));
        }
    }
    let mut lines = vec![match language {
        Some(language) => format!("{CODE_HEAD} {language}"),
        None => CODE_HEAD.to_owned(),
    }];
    if classes {
        lines.push(option);
    }
    lines.push(String::new());
    lines.extend(content.iter().map(|line| {
        if line.is_empty() {
            String::new()
        } else {
            format!("{pad}{line}")
        }
    }));
    Some(lines)
}

/// The code, every line ending in `\n`, and language in `raw`: a directive's
/// text as an opaque node would keep it. `None`, so that the directive stays opaque,
/// unless [`code_directive`] would write exactly this text for that code. So a
/// directive read as code comes back from another format as it was written.
pub(crate) fn decode_code_directive(raw: &str) -> Option<(String, Option<String>)> {
    let lines: Vec<&str> = raw.split('\n').collect();
    let argument = lines.first()?.strip_prefix(CODE_HEAD)?;
    let language = match argument {
        "" => None,
        _ => Some(argument.strip_prefix(' ')?),
    };
    // Without an option line the blank line follows the head.
    let second = lines.get(1)?;
    let (option, start, pad) = if second.is_empty() {
        ("", 2, " ".repeat(CODE_INDENT))
    } else {
        let width = second.len() - second.trim_start_matches(' ').len();
        (*second, 3, " ".repeat(width))
    };
    // The blank lines at an end that a class counts; other faults in the
    // option line show when the code is written again.
    let ends = |class: &str| {
        option
            .split(' ')
            .find_map(|word| word.strip_prefix(class))
            .and_then(|n| n.parse().ok())
            .filter(|&n| n <= MAX_BLANK_ENDS)
            .unwrap_or(0)
    };
    let mut code = "\n".repeat(ends(BEFORE_CLASS));
    for line in lines.get(start..)? {
        if !line.is_empty() {
            code.push_str(line.strip_prefix(&pad)?);
        }
        code.push('\n');
    }
    code.push_str(&"\n".repeat(ends(AFTER_CLASS)));
    (code_directive(&code, language)? == lines).then(|| (code, language.map(str::to_owned)))
}

/// The kind of the block carrier that holds code made of whitespace alone.
const BLANK_CODE_KIND: &str = "CODE_BLOCK";

/// The Markdown fence for whitespace-only `code`, as the Markdown view writes
/// it. A language that couldn't be an info string on a backtick fence isn't
/// written.
fn blank_code_fence(code: &str, language: Option<&str>) -> String {
    let language = language.filter(|l| fence_holds(l)).unwrap_or("");
    let mut out = format!("```{language}\n");
    if !code.is_empty() {
        out.push_str(code.strip_suffix('\n').unwrap_or(code));
        out.push('\n');
    }
    out.push_str("```\n");
    out
}

/// Whether `language` can be written on the fence [`blank_code`] holds.
pub(crate) fn fence_holds(language: &str) -> bool {
    !language.is_empty()
        && language
            .chars()
            .all(|c| !is_blank_char(c) && c != '`' && !is_line_special(c))
}

/// The lines (unindented) of the block carrier that holds `code`, which is
/// whitespace alone (README, "Code made of whitespace alone in rST"). It
/// holds the Markdown fence, since docutils can't show code that has no
/// visible text and a directive or a literal block can't hold it.
pub(crate) fn blank_code(code: &str, language: Option<&str>) -> Vec<String> {
    encode_block("md", BLANK_CODE_KIND, &blank_code_fence(code, language))
}

/// The code and language that a carrier of the md kind `CODE_BLOCK` holds, if
/// `raw` is, character for character, what [`blank_code`] writes for
/// whitespace-only code. Any other text stays an opaque carried node.
pub(crate) fn decode_blank_code(raw: &str) -> Option<(String, Option<String>)> {
    let lines: Vec<&str> = raw.strip_suffix('\n')?.split('\n').collect();
    let language = lines.first()?.strip_prefix("```")?;
    let body = lines.get(1..lines.len().checked_sub(1)?)?;
    let code = body.iter().map(|l| format!("{l}\n")).collect::<String>();
    let language = (!language.is_empty()).then_some(language);
    (code.trim_matches(is_blank_char).is_empty() && blank_code_fence(&code, language) == raw)
        .then(|| (code, language.map(str::to_owned)))
}

/// The kind of the block carrier that holds a block quote with nothing in it.
const EMPTY_QUOTE_KIND: &str = "BLOCK_QUOTE";

/// What the Markdown view writes for a block quote with nothing in it.
const EMPTY_QUOTE_RAW: &str = ">\n";

/// The lines (unindented) of the block carrier that holds an empty block
/// quote (README, "An empty block quote in rST"). A quote is indentation in
/// rST, and docutils shows no quote where nothing is indented, so the
/// carrier holds the Markdown the quote is written as.
pub(crate) fn empty_quote() -> Vec<String> {
    encode_block("md", EMPTY_QUOTE_KIND, EMPTY_QUOTE_RAW)
}

/// Whether a carrier of the md kind `BLOCK_QUOTE` holds an empty block
/// quote: its text is, character for character, what [`empty_quote`]
/// writes. Any other text stays an opaque carried node.
pub(crate) fn is_empty_quote(raw: &str) -> bool {
    raw == EMPTY_QUOTE_RAW
}

/// The comment before a code block that gives it the info string its
/// Markdown fence had, where rST's code directive can't hold that (README,
/// "Text that has to be in the meaning").
const CODE_INFO: &str = ".. omega:code-info ";

/// The same for a block that has no language.
const CODE_ATTRIBUTES: &str = ".. omega:code-attributes ";

/// The comment for a code block with `info` (or, where the directive can't
/// name it, `language` alone); `named` says whether the info string names a
/// language.
pub(crate) fn code_info_comment(info: &str, named: bool) -> String {
    let head = if named { CODE_INFO } else { CODE_ATTRIBUTES };
    let mut out = String::from(head);
    for c in info.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            // docutils would expand a tab or end the line.
            c if c == '\t' || is_line_special(c) => out.push_str(&hex_escape(c)),
            c => out.push(c),
        }
    }
    out
}

/// What a [`code_info_comment`] gives the code block after it, whose own
/// language is `language`: the block's language and its `info`. `None` if the
/// comment is no such comment or no longer describes the block, when it stays
/// an ordinary comment.
pub(crate) fn decode_code_info(
    text: &str,
    language: Option<&str>,
) -> Option<(Option<String>, Option<String>)> {
    let text = text.trim_end();
    if let Some(info) = text.strip_prefix(CODE_ATTRIBUTES) {
        let info = unescape(info, true)?;
        return (language.is_none() && info.starts_with('{')).then_some((None, Some(info)));
    }
    let info = unescape(text.strip_prefix(CODE_INFO)?, true)?;
    let language = match language {
        Some(language) => language.to_owned(),
        None => {
            // With no argument the block's language is the first word, one
            // an argument can't name.
            let first = info.split([' ', '\t']).next().unwrap_or("");
            if first.is_empty() || is_argument(first) {
                return None;
            }
            first.to_owned()
        }
    };
    if !omega_core::info_names(&info, Some(&language)) {
        return None;
    }
    let extra = (info != language).then_some(info);
    Some((Some(language), extra))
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

/// The comment that gives the title after it the line breaks its text had
/// in Markdown, as the positions (counted in characters over the title's
/// text and code values and one for each hard break, in document order) of
/// the spaces that were line ends; a hard break's position is followed by
/// `h`. An rST title is one line, so the title shows a space, and this
/// annotation, which the reader consumes like [`level_comment`], restores the
/// break (README, "Heading over several lines in rST").
pub(crate) fn breaks_comment(soft: &[usize], hard: &[usize]) -> String {
    let mut all: Vec<(usize, bool)> = soft.iter().map(|&p| (p, false)).collect();
    all.extend(hard.iter().map(|&p| (p, true)));
    all.sort_unstable();
    let list: Vec<String> = all
        .iter()
        .map(|&(p, h)| format!("{p}{}", if h { "h" } else { "" }))
        .collect();
    format!(".. omega:title-breaks {}", list.join(" "))
}

/// The soft and the hard positions a comment's text gives, if it is a
/// [`breaks_comment`].
pub(crate) fn decode_breaks(text: &str) -> Option<(Vec<usize>, Vec<usize>)> {
    let rest = text.trim().strip_prefix(".. omega:title-breaks ")?;
    let (mut soft, mut hard) = (Vec::new(), Vec::new());
    for word in rest.split(' ') {
        let (digits, is_hard) = match word.strip_suffix('h') {
            Some(digits) => (digits, true),
            None => (word, false),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n = digits.parse().ok()?;
        if is_hard {
            hard.push(n);
        } else {
            soft.push(n);
        }
    }
    Some((soft, hard))
}

/// The comment that gives the paragraph after it the hard line breaks its
/// text had in Markdown, as the numbers (from 0) of its line ends that were
/// hard. An rST paragraph has only plain line ends, so the paragraph shows
/// them as such, and this annotation, which the reader consumes like
/// [`level_comment`], restores the breaks (README, "Hard line breaks in
/// rST").
pub(crate) fn hard_breaks_comment(ends: &[usize]) -> String {
    let list: Vec<String> = ends.iter().map(ToString::to_string).collect();
    format!(".. omega:hard-breaks {}", list.join(" "))
}

/// The comment before a list that says its items' leading `[ ]` and `[x]`
/// are checkboxes (README, "Task items"). Without it they are text, as
/// docutils reads them.
pub(crate) const TASKS_COMMENT: &str = ".. omega:tasks";

/// The comments that say how the list after them is spaced, where its blank
/// lines can't (README, "A list's spacing across views").
pub(crate) const TIGHT_COMMENT: &str = ".. omega:tight";
pub(crate) const LOOSE_COMMENT: &str = ".. omega:loose";

/// The comment before a table that gives its columns the alignments `align`
/// names, which docutils has no place for (README, "Tables").
pub(crate) fn align_comment(align: &str) -> String {
    format!(".. omega:align {align}")
}

/// The alignments an [`align_comment`] names, as the table's `align`.
pub(crate) fn decode_align(text: &str) -> Option<&str> {
    let align = text.trim().strip_prefix(".. omega:align ")?;
    let known = |word: &str| matches!(word, "left" | "center" | "right" | "none");
    (align.split(' ').all(known) && align.split(' ').any(|word| word != "none")).then_some(align)
}

/// The comment before a hyperlink target that gives the links by its name a
/// title, which docutils has no place for (README, "Named links").
const LINK_TITLE: &str = ".. omega:link-title ";

/// The comment that is a definition no target can be: one with no address, say.
const LINK_DEFINITION: &str = ".. omega:link-definition ";

fn comment_value(text: &str) -> String {
    let last = text.chars().count().saturating_sub(1);
    let mut out = String::new();
    for (n, c) in text.chars().enumerate() {
        match c {
            '\\' => out.push_str("\\\\"),
            // docutils would expand a tab, end the line, or drop the space.
            c if matches!(c, '\t' | '\n')
                || is_line_special(c)
                || (is_blank_char(c) && (n == 0 || n == last)) =>
            {
                out.push_str(&hex_escape(c));
            }
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn link_title_comment(title: &str) -> String {
    format!("{LINK_TITLE}{}", comment_value(title))
        .trim_end()
        .to_owned()
}

pub(crate) fn decode_link_title(text: &str) -> Option<String> {
    let text = text.trim_end();
    if text == LINK_TITLE.trim_end() {
        return Some(String::new());
    }
    unescape(text.strip_prefix(LINK_TITLE)?, false)
}

pub(crate) fn link_definition_comment(name: &str, target: &str, title: Option<&str>) -> String {
    let mut out = String::from(LINK_DEFINITION);
    for (key, value) in [
        ("name", Some(name)),
        ("href", Some(target)),
        ("title", title),
    ] {
        if let Some(value) = value {
            let gap = if key == "name" { "" } else { " " };
            out.push_str(&format!(
                "{gap}{key}=\"{}\"",
                comment_value(&escape_markup(value))
            ));
        }
    }
    out
}

/// The name, address and title of a [`link_definition_comment`].
pub(crate) fn decode_link_definition(text: &str) -> Option<(String, String, Option<String>)> {
    let mut rest = text.trim_end().strip_prefix(LINK_DEFINITION)?;
    let mut value = |key: &str| -> Option<String> {
        let inner = rest.trim_start().strip_prefix(key)?.strip_prefix("=\"")?;
        let (value, after) = inner.split_once('"')?;
        rest = after;
        unescape_markup(&unescape(value, false)?)
    };
    let (name, target) = (value("name")?, value("href")?);
    let title = value("title");
    (rest.is_empty() && !name.trim().is_empty()).then_some((name, target, title))
}

/// The comment before an image's directive, or its definition in a list of
/// them, that says what the directive has no option for (README, "Images").
const IMAGE: &str = ".. omega:image ";

pub(crate) fn image_comment(said: &[(&str, &str)]) -> String {
    let said: Vec<String> = said
        .iter()
        .map(|(key, value)| format!("{key}=\"{}\"", comment_value(&escape_markup(value))))
        .collect();
    format!("{IMAGE}{}", said.join(" "))
}

/// What an [`image_comment`] says.
pub(crate) fn decode_image(text: &str) -> Option<Vec<(String, String)>> {
    let mut rest = text.trim_end().strip_prefix(IMAGE)?;
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (key, after) = rest.split_once("=\"")?;
        let (value, after) = after.split_once('"')?;
        const KEYS: [&str; 6] = [
            "title",
            "description",
            "attributes",
            "caption",
            "reference",
            "address",
        ];
        if !KEYS.contains(&key) {
            return None;
        }
        out.push((key.to_owned(), unescape_markup(&unescape(value, false)?)?));
        rest = after.strip_prefix(' ').unwrap_or(after);
    }
    (!out.is_empty()).then_some(out)
}

/// The comments in the body of a definition list's item that say what rST's
/// one term and one definition can't (README, "Definition lists"): the term
/// shares the next item's definition, the terms have none, and a further
/// definition starts here.
pub(crate) const SAME_AS_NEXT: &str = ".. omega:same-as-next";
pub(crate) const NO_DEFINITION: &str = ".. omega:no-definition";
pub(crate) const DEFINITION: &str = ".. omega:definition";

/// The checkbox `line` begins with, if it begins with one and has more on the
/// line: whether it is ticked, and how many bytes the box and the space after
/// it take.
pub(crate) fn task_box(line: &str) -> Option<(bool, usize)> {
    let done = match line.get(..3)? {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let rest = line[3..].split(['\n', '\r']).next().unwrap_or("");
    let text = rest.trim_start_matches([' ', '\t']);
    (!text.is_empty() && text.len() < rest.len()).then(|| (done, 3 + rest.len() - text.len()))
}

/// The line ends a comment's text gives, if it is a [`hard_breaks_comment`].
pub(crate) fn decode_hard_breaks(text: &str) -> Option<Vec<usize>> {
    let rest = text.trim().strip_prefix(".. omega:hard-breaks ")?;
    let mut out = Vec::new();
    for word in rest.split(' ') {
        if word.is_empty() || !word.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out.push(word.parse().ok()?);
    }
    Some(out)
}

/// The nodes of a title whose text can hold a line break, in document
/// order: text and inline code, and a hard break (one character wide).
pub(crate) fn break_slots(
    tree: &omega_core::Tree,
    children: &[omega_core::NodeId],
) -> Vec<omega_core::NodeId> {
    let mut out = Vec::new();
    let mut stack: Vec<omega_core::NodeId> = children.iter().rev().copied().collect();
    while let Some(id) = stack.pop() {
        let node = tree.node(id);
        if matches!(
            node.kind,
            omega_core::Kind::Text | omega_core::Kind::InlineCode | omega_core::Kind::HardBreak
        ) {
            out.push(id);
        }
        stack.extend(node.children.iter().rev().copied());
    }
    out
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

/// A piece of nested inline markup, as the `nest` carrier holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Frag {
    Text(String),
    /// A hard line break, written `<br/>`. Text and raw source escape `<`,
    /// so no other piece can spell it.
    Break,
    /// A tab character, written `<tab/>` (docutils expands a tab in rST text,
    /// so a tab among text has no other spelling).
    Tab,
    /// A space at an edge of a line, written `<sp/>` (rST reads one there
    /// as layout).
    Space,
    Code(String),
    Em(Vec<Frag>),
    Strong(Vec<Frag>),
    /// A link: its destination, its title and attributes if it has them,
    /// what it shows.
    Link(String, Option<String>, Option<String>, Vec<Frag>),
    /// A link by name: the name, and what it shows.
    Named(String, Vec<Frag>),
    Math {
        source: String,
        display: bool,
    },
    /// An image: the attributes of its node.
    Image(Vec<(String, String)>),
    /// An opaque node: its format, its front end's name for it, its source.
    Opaque {
        format: &'static str,
        kind: String,
        raw: String,
    },
}

impl Frag {
    /// The names of the links by name in it.
    pub(crate) fn names(&self) -> Vec<&str> {
        let (mut out, kids): (Vec<&str>, &[Self]) = match self {
            Self::Named(name, kids) => (vec![name], kids),
            Self::Em(kids) | Self::Strong(kids) | Self::Link(.., kids) => (Vec::new(), kids),
            Self::Image(attrs) => {
                let by = attrs.iter().filter(|(key, _)| key == "reference");
                return by.map(|(_, name)| name.as_str()).collect();
            }
            _ => return Vec::new(),
        };
        out.extend(kids.iter().flat_map(Self::names));
        out
    }
}

/// The formats whose opaque nodes the `nest` notation holds.
const OPAQUE_FORMATS: &[&str] = &["md", "rst", "adoc"];

fn escape_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn unescape_markup(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (entity, c) = [
            ("&amp;", '&'),
            ("&lt;", '<'),
            ("&gt;", '>'),
            ("&quot;", '"'),
        ]
        .into_iter()
        .find(|(e, _)| rest.starts_with(e))?;
        out.push(c);
        rest = &rest[entity.len()..];
    }
    out.push_str(rest);
    Some(out)
}

/// The notation for `frags`, the raw text of a `nest` carrier.
pub(crate) fn encode_nest(frags: &[Frag]) -> String {
    let mut out = String::new();
    for frag in frags {
        match frag {
            Frag::Text(t) => out.push_str(&escape_markup(t)),
            Frag::Break => out.push_str("<br/>"),
            Frag::Tab => out.push_str("<tab/>"),
            Frag::Space => out.push_str("<sp/>"),
            Frag::Code(t) => out.push_str(&format!("<code>{}</code>", escape_markup(t))),
            Frag::Em(k) => out.push_str(&format!("<em>{}</em>", encode_nest(k))),
            Frag::Strong(k) => out.push_str(&format!("<strong>{}</strong>", encode_nest(k))),
            Frag::Link(target, title, attributes, k) => {
                out.push_str(&format!("<a href=\"{}\"", escape_markup(target)));
                for (name, value) in [("title", title), ("attributes", attributes)] {
                    if let Some(value) = value {
                        out.push_str(&format!(" {name}=\"{}\"", escape_markup(value)));
                    }
                }
                out.push_str(&format!(">{}</a>", encode_nest(k)));
            }
            Frag::Named(name, k) => out.push_str(&format!(
                "<a name=\"{}\">{}</a>",
                escape_markup(name),
                encode_nest(k)
            )),
            Frag::Math { source, display } => out.push_str(&format!(
                "<math{}>{}</math>",
                if *display { " display" } else { "" },
                escape_markup(source)
            )),
            Frag::Image(attrs) => {
                out.push_str("<img");
                for (key, value) in attrs {
                    let key = if key == "target" { "src" } else { key };
                    out.push_str(&format!(" {key}=\"{}\"", escape_markup(value)));
                }
                out.push_str("/>");
            }
            Frag::Opaque { format, kind, raw } => out.push_str(&format!(
                "<{format} kind=\"{}\">{}</{format}>",
                escape_markup(kind),
                escape_markup(raw)
            )),
        }
    }
    out
}

/// `raw`, a `nest` carrier, with its links by the name `old` going by `new`
/// (and saying it, where the name was all they said).
pub(crate) fn rename_nested(raw: &str, old: &str, new: &str) -> Option<String> {
    fn rename(frags: &mut [Frag], old: &str, new: &str) {
        for frag in frags {
            match frag {
                Frag::Named(name, kids) if link_key(name) == link_key(old) => {
                    new.clone_into(name);
                    if let [Frag::Text(text)] = kids.as_mut_slice()
                        && link_key(text) == link_key(old)
                    {
                        new.clone_into(text);
                    }
                }
                Frag::Em(kids) | Frag::Strong(kids) | Frag::Link(.., kids) => {
                    rename(kids, old, new);
                }
                _ => {}
            }
        }
    }
    let content = raw.strip_prefix(":omega-nest:`")?.strip_suffix('`')?;
    let carried = decode_inline("omega-nest", content)?;
    let mut frags = decode_nest(&carried.raw)?;
    rename(&mut frags, old, new);
    Some(encode_inline("nest", &carried.kind, &encode_nest(&frags)))
}

/// A leading `<math>` element, and what follows it.
fn decode_math(rest: &str) -> Option<(Frag, &str)> {
    let (after, display) = match rest.strip_prefix("<math>") {
        Some(after) => (after, false),
        None => (rest.strip_prefix("<math display>")?, true),
    };
    let (source, rest) = after.split_once("</math>")?;
    let source = unescape_markup(source)?;
    Some((Frag::Math { source, display }, rest))
}

/// A leading opaque element, and what follows it.
fn decode_opaque(rest: &str) -> Option<(Frag, &str)> {
    OPAQUE_FORMATS.iter().find_map(|&format| {
        let after = rest.strip_prefix(&format!("<{format} kind=\""))?;
        let (kind, after) = after.split_once("\">")?;
        let (raw, rest) = after.split_once(&format!("</{format}>"))?;
        let frag = Frag::Opaque {
            format,
            kind: unescape_markup(kind)?,
            raw: unescape_markup(raw)?,
        };
        Some((frag, rest))
    })
}

/// A leading `<img …/>`, and what follows it.
fn decode_img(rest: &str) -> Option<(Frag, &str)> {
    let mut rest = rest.strip_prefix("<img")?;
    let mut attrs = Vec::new();
    while let Some(after) = rest.strip_prefix(' ') {
        let (key, after) = after.split_once("=\"")?;
        let (value, after) = after.split_once('"')?;
        let key = if key == "src" { "target" } else { key };
        let known = ["target", "reference", "alt", "title"].contains(&key)
            || omega_core::IMAGE_DETAILS.contains(&key);
        if !known {
            return None;
        }
        attrs.push((key.to_owned(), unescape_markup(value)?));
        rest = after;
    }
    let leads = |(key, _): &&(String, String)| key == "target" || key == "reference";
    (attrs.iter().filter(leads).count() == 1)
        .then_some((Frag::Image(attrs), rest.strip_prefix("/>")?))
}

/// The inline markup in the raw text of a `nest` carrier; `None` if it is
/// not well formed.
pub(crate) fn decode_nest(raw: &str) -> Option<Vec<Frag>> {
    enum Open {
        Em,
        Strong,
        Link(String, Option<String>, Option<String>),
        Named(String),
    }
    let mut stack: Vec<(Option<Open>, Vec<Frag>)> = vec![(None, Vec::new())];
    let mut rest = raw;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            stack.last_mut()?.1.push(Frag::Text(unescape_markup(rest)?));
            break;
        };
        if at > 0 {
            stack
                .last_mut()?
                .1
                .push(Frag::Text(unescape_markup(&rest[..at])?));
        }
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("<code>") {
            let end = after.find("</code>")?;
            let code = unescape_markup(&after[..end])?;
            stack.last_mut()?.1.push(Frag::Code(code));
            rest = &after[end + "</code>".len()..];
        } else if let Some(after) = rest.strip_prefix("<br/>") {
            stack.last_mut()?.1.push(Frag::Break);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("<tab/>") {
            stack.last_mut()?.1.push(Frag::Tab);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("<sp/>") {
            stack.last_mut()?.1.push(Frag::Space);
            rest = after;
        } else if let Some((frag, after)) = decode_math(rest)
            .or_else(|| decode_opaque(rest))
            .or_else(|| decode_img(rest))
        {
            stack.last_mut()?.1.push(frag);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("<em>") {
            stack.push((Some(Open::Em), Vec::new()));
            rest = after;
        } else if let Some(after) = rest.strip_prefix("<strong>") {
            stack.push((Some(Open::Strong), Vec::new()));
            rest = after;
        } else if let Some(after) = rest.strip_prefix("<a name=\"") {
            let (name, after) = after.split_once("\">")?;
            stack.push((Some(Open::Named(unescape_markup(name)?)), Vec::new()));
            rest = after;
        } else if let Some(after) = rest.strip_prefix("<a href=\"") {
            let end = after.find('"')?;
            let target = unescape_markup(&after[..end])?;
            let mut after = &after[end + 1..];
            let mut attribute = |name: &str| -> Option<Option<String>> {
                let Some(value) = after.strip_prefix(&format!(" {name}=\"")) else {
                    return Some(None);
                };
                let end = value.find('"')?;
                after = &value[end + 1..];
                unescape_markup(&value[..end]).map(Some)
            };
            let title = attribute("title")?;
            let attributes = attribute("attributes")?;
            let after = after.strip_prefix('>')?;
            stack.push((Some(Open::Link(target, title, attributes)), Vec::new()));
            rest = after;
        } else {
            let (closer, is): (&str, fn(&Open) -> bool) = [
                ("</em>", (|o| matches!(o, Open::Em)) as fn(&Open) -> bool),
                ("</strong>", |o| matches!(o, Open::Strong)),
                ("</a>", |o| matches!(o, Open::Link(..) | Open::Named(..))),
            ]
            .into_iter()
            .find(|(c, _)| rest.starts_with(c))?;
            let (open, kids) = stack.pop()?;
            let open = open.filter(is)?;
            let frag = match open {
                Open::Em => Frag::Em(kids),
                Open::Strong => Frag::Strong(kids),
                Open::Link(target, title, attributes) => {
                    Frag::Link(target, title, attributes, kids)
                }
                Open::Named(name) => Frag::Named(name, kids),
            };
            stack.last_mut()?.1.push(frag);
            rest = &rest[closer.len()..];
        }
    }
    match <[_; 1]>::try_from(stack).ok()? {
        [(None, frags)] => Some(frags),
        _ => None,
    }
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
    fn nested_markup_round_trips_through_its_notation() {
        let frags = vec![
            Frag::Strong(vec![
                Frag::Text("a <b> & \"c\"\n".into()),
                Frag::Code("x`y".into()),
                Frag::Em(vec![Frag::Link(
                    "http://a/?b=1&c=\"2\"".into(),
                    Some("a \"title\" <&>".into()),
                    Some("{.a k=\"<v>\"}".into()),
                    vec![Frag::Code("l".into())],
                )]),
            ]),
            Frag::Text(" tail".into()),
            Frag::Break,
            Frag::Tab,
            Frag::Space,
            Frag::Text("a\tb".into()),
            Frag::Math {
                source: "a<b </math>".into(),
                display: false,
            },
            Frag::Math {
                source: "x".into(),
                display: true,
            },
            Frag::Opaque {
                format: "md",
                kind: "IMAGE_LINK".into(),
                raw: "![\"a\" </md>](u&v)".into(),
            },
            Frag::Opaque {
                format: "rst",
                kind: "INTERPRETED_TEXT".into(),
                raw: ":ref:`x`".into(),
            },
        ];
        let raw = encode_nest(&frags);
        assert_eq!(decode_nest(&raw), Some(frags));
        let text = encode_inline("nest", "INLINE", &raw);
        let content = text
            .strip_prefix(":omega-nest:`")
            .and_then(|t| t.strip_suffix('`'))
            .unwrap();
        let carried = decode_inline("omega-nest", content).unwrap();
        assert_eq!(carried.raw, raw);
    }

    #[test]
    fn malformed_notation_is_refused() {
        for bad in [
            "<em>x",
            "x</em>",
            "<em>x</strong>",
            "<code>x",
            "a & b",
            "<b>x</b>",
            "<a href=\"u>x</a>",
            "<math>x",
            "<md kind=\"K\">x</rst>",
            "<html kind=\"K\">x</html>",
        ] {
            assert_eq!(decode_nest(bad), None, "{bad}");
        }
    }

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
