//! Projecting an Ω tree as rST, in the default spelling (stage 0 has no
//! styles).
//!
//! The spelling:
//!
//! - **Sections** get underline-only adornments by *nesting depth*, in this
//!   order: `=` `-` `~` `^` `"` `'` `` ` `` `:` `.` `_` `*` `+` `#`; deeper
//!   than 13 levels use the same characters with an overline. Depth, not
//!   the tree's `level`, because docutils numbers levels by first
//!   appearance: depth always gives a valid, gap-free sequence. A section
//!   whose level is not its depth plus one is preceded by a comment
//!   `.. omega:level N`, which the reader applies to the title after it.
//! - **Paragraphs** are plain text with `*emphasis*`, `**strong**` and
//!   ` ``code`` `; soft line breaks stay line breaks.
//! - **Code blocks** are literal blocks: `::` ends the preceding paragraph
//!   (`text::`, or `text ::` when the text doesn't end in a colon) or stands
//!   alone; the content is indented 4 spaces. A literal block can't hold a
//!   language, indentation that all its lines share, tabs, or blank lines at
//!   the ends, so such code is a `.. code::` directive instead (see
//!   [`crate::carrier`]).
//! - **Lists** use `- ` and `1.` (honoring `start` and `enumtype`); items
//!   are separated by blank lines only if some item has several blocks.
//! - **Block quotes** are indented 4 spaces, and so are definitions, with a
//!   blank line between the items of a definition list. Comments hold what
//!   rST's list can't (README, "Definition lists").
//! - **Transitions** are `----`, between the blocks of a document or section;
//!   inside a list item or quote, which can't hold one, a paragraph `\----`.
//! - **Links** are anonymous embedded URIs, `` `text <url>`__ ``, or the bare
//!   address when the text is the address and it's safe to write bare.
//! - **Text** is escaped so that docutils reads it back as the same text:
//!   markup characters are backslash-escaped only where they could start or
//!   end markup, a line that could start a block construct gets a leading
//!   backslash, and markup next to a letter is separated with `\ `, as is text
//!   that would give interpreted text before it a suffix role (`:name:`).
//! - **Separators:** where two blocks would merge (a block quote after a
//!   list, two block quotes, two lists of one kind) an empty comment `..`
//!   goes between them, as rST writers do; Ω reads it as nothing. So does one
//!   between the role declarations and a quote that begins the document.
//! - **Images** that are a paragraph are `.. image::`, or `.. figure::` where
//!   the text is shown as the caption. One in a line of text is `|its text|`,
//!   with the definition in a list at the start (README, "Images").
//! - **Opaque nodes** of rST are written as their raw text, other formats'
//!   as carriers (see [`crate::carrier`]).
//!
//! Nested inline markup (code in strong, a link in emphasis, an image in a
//! link, math in emphasis) travels as an `omega-nest` role, see
//! [`crate::carrier`]; markup holding a hard break is flattened to the outer
//! construct's plain text.
//!
//! A code span that no inline literal can hold (a backquote or a space at its
//! edge, a space at the edge of one of its lines, a tab, code made of
//! backquotes alone) also travels as an `omega-nest` role, as `<code>`. A
//! trailing backslash and a backslash before a backquote are fine in a
//! literal (observed, docutils 0.23).
//!
//! Known mismatches (valid rST, different meaning when read back): hard
//! breaks become soft ones; a code block language that can't be a directive
//! argument is dropped.

use omega_core::{
    Among, Embed, Kind, NodeId, Project, Tree, collapsed, forced_gap, link_key, loose_by_default,
    markdown_loose, rst_loose, spacing_shows,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::block::admonition;
use crate::block::list::{describe_enumerator, enumerator_text};
use crate::carrier;
use crate::explicit::simplename_len;
use crate::image::{self, Picture, Place};
use crate::names;
use crate::text::dedented;

/// The rST projector.
#[derive(Debug, Default, Clone, Copy)]
pub struct RstProjector;

impl Project for RstProjector {
    fn format(&self) -> &'static str {
        "rst"
    }

    fn project(&self, tree: &Tree, source: &str) -> String {
        write(tree, source, Source::Markdown, tree.substitutions())
    }

    fn project_own(&self, tree: &Tree, source: &str) -> String {
        write(tree, source, Source::Rst, tree.substitutions())
    }

    fn project_into(&self, tree: &Tree, source: &str, substitutions: &[String]) -> String {
        write(tree, source, Source::Markdown, substitutions)
    }

    fn declarations<'t>(&self, projected: &'t str) -> (Vec<String>, &'t str) {
        let mut found = Vec::new();
        let mut rest = projected;
        while let Some((line, after)) = rest.split_once('\n') {
            if !carrier::is_role_declaration(line) || line != line.trim() {
                break;
            }
            found.push(line.to_owned());
            rest = after;
        }
        if !found.is_empty() {
            rest = rest.strip_prefix('\n').unwrap_or(rest);
        }
        if let Some((images, after)) = declared_images(rest) {
            found.extend(images);
            rest = after;
        }
        if found.is_empty() {
            return (found, projected);
        }
        // The empty comment that keeps a quote out of the declarations goes
        // with them.
        let quote = rest.strip_prefix("..\n\n").filter(|q| q.starts_with(' '));
        (found, quote.unwrap_or(rest))
    }

    fn in_place(&self, blocks: &str, replaced: &str) -> Vec<String> {
        let mut out = Vec::new();
        // A literal block whose `::` stays in the paragraph before it.
        if let Some(indented) = blocks.strip_prefix("::\n\n") {
            out.push(indented.to_owned());
        }
        // A paragraph that introduced a literal block goes on doing so: its
        // own colon gains a second one, and any other ending gains ` ::`,
        // which reads as nothing.
        if replaced.trim_end().ends_with("::") {
            let text = blocks.trim_end_matches(['\n', '\r']);
            if text.ends_with(':') && !text.ends_with("::") {
                out.push(format!("{text}:\n"));
            }
            out.push(format!("{text} ::\n"));
        }
        // An image's directive keeps the lines that say what they said.
        out.extend(image::respelled(replaced, blocks));
        // A link that named a target goes on doing so.
        let named = named_links(replaced);
        if !named.is_empty() {
            let kept: Vec<String> = out
                .iter()
                .map(String::as_str)
                .chain([blocks])
                .filter_map(|text| naming(text, &named))
                .collect();
            out.splice(0..0, kept);
        }
        out
    }
}

/// The format of the text a tree was read from, which says how to read the
/// spacing of its lists.
#[derive(Debug, Clone, Copy)]
enum Source {
    Markdown,
    Rst,
}

/// The images that `text` begins with a list of, each with the list's first
/// line before it, and what follows the list.
fn declared_images(text: &str) -> Option<(Vec<String>, &str)> {
    if !text.starts_with(image::LIST) {
        return None;
    }
    let cst = crate::parse(text);
    let raw = |node: &crate::SyntaxNode| -> String {
        let at = node.text_range();
        dedented(text, at.start().into(), at.end().into(), None)
    };
    let listed = image::listed(&cst.children().next()?, &raw);
    let end = usize::from(listed.last()?.text_range().end());
    let mut out = Vec::new();
    let mut entry = String::new();
    for node in listed {
        entry.push_str(&raw(&node));
        if node.kind() == crate::SyntaxKind::COMMENT {
            entry.push('\n');
        } else {
            out.push(format!("{}\n\n{}", image::LIST, std::mem::take(&mut entry)));
        }
    }
    let rest = &text[end..];
    let rest = rest
        .strip_prefix('\n')
        .or_else(|| rest.strip_prefix("\r\n"));
    Some((out, rest.unwrap_or(&text[end..])))
}

fn write(tree: &Tree, source: &str, from: Source, substitutions: &[String]) -> String {
    let mut projector = Projector {
        tree,
        source,
        from,
        roles: Vec::new(),
        uses_math_role: false,
        uses_nest_role: false,
        carried: Vec::new(),
        names: tree.link_names(),
        commented: Vec::new(),
        substitutions: Vec::new(),
        definitions: Vec::new(),
        images: Vec::new(),
        in_line: None,
    };
    projector.know_substitutions(substitutions);
    projector.commented = tree
        .preorder()
        .into_iter()
        .filter(|&id| tree.node(id).kind == Kind::LinkDefinition)
        .filter(|&id| projector.target(id).is_none())
        .filter_map(|id| projector.attr(id, "name").map(link_key))
        .collect();
    let children = tree.node(tree.root()).children.clone();
    let mut lines = projector.blocks(
        &children,
        Ctx {
            titles: true,
            depth: 0,
        },
    );
    let mut head = Vec::new();
    for format in &projector.roles {
        head.push(carrier::role_declaration(format));
    }
    if projector.uses_math_role {
        head.push(carrier::role_declaration("math"));
    }
    if projector.uses_nest_role {
        head.push(carrier::role_declaration("nest"));
    }
    if !projector.images.is_empty() {
        if !head.is_empty() {
            head.push(String::new());
        }
        head.extend([image::LIST.to_owned(), String::new()]);
        head.append(&mut projector.images);
    }
    if !head.is_empty() {
        head.push(String::new());
        // Indented lines right after a directive are its content, so a
        // quote there needs an empty comment before it.
        if lines.first().is_some_and(|l| l.starts_with(' ')) {
            head.extend(["..".to_owned(), String::new()]);
        }
        head.append(&mut lines);
        lines = head;
    }
    if lines.is_empty() {
        return String::new();
    }
    lines.join("\n") + "\n"
}

/// The links of `text` written `` `t <u>`_ ``, which name a target.
fn links(text: &str, suffix: &str) -> Vec<(std::ops::Range<usize>, String)> {
    crate::parse(text)
        .descendants()
        .filter(|n| n.kind() == crate::SyntaxKind::EMBEDDED_TARGET)
        .filter_map(|target| {
            let link = target.parent()?;
            let range = link.text_range();
            let range = usize::from(range.start())..usize::from(range.end());
            let raw = &text[range.clone()];
            let ends = raw.strip_suffix(suffix)?.ends_with('`');
            let name = &raw[1..raw.rfind('<')?];
            ends.then(|| (range, reference_name(name)))
        })
        .collect()
}

fn named_links(text: &str) -> Vec<String> {
    links(text, "_").into_iter().map(|(_, name)| name).collect()
}

/// `text` with `_` for `__` on each link whose text is one of `named`, if
/// there is one.
fn naming(text: &str, named: &[String]) -> Option<String> {
    let mut out = text.to_owned();
    let mut found = false;
    for (range, name) in links(text, "__").into_iter().rev() {
        if named.contains(&name) {
            out.remove(range.end - 1);
            found = true;
        }
    }
    found.then_some(out)
}

/// A name as docutils compares them: case and runs of white space aside.
fn reference_name(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Whether `raw` holds `name` between `before` and `after`, as written there
/// or wrapped.
fn holds(raw: &str, name: &str, before: &str, after: &str) -> bool {
    let raw = reference_name(raw);
    let wanted = format!("{before}{name}{after}");
    raw.match_indices(&wanted).any(|(at, _)| {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let joined_before = before.is_empty() && raw[..at].ends_with(word);
        !joined_before && !raw[at + wanted.len()..].starts_with(word)
    })
}

/// Another format's block: shown verbatim if it is locked text or one its own
/// format shows (`omega_core::shown_in_views`), else, or when it is blank
/// lines alone, in the ordinary block carrier.
fn foreign_lines(format: &str, kind: &str, raw: &str) -> Vec<String> {
    let shown = if format == "md" && kind == "LOCKED" {
        carrier::encode_locked(format, raw)
    } else if omega_core::shown_in_views(format, kind, raw) {
        carrier::encode_shown(format, kind, raw)
    } else {
        None
    };
    shown.unwrap_or_else(|| carrier::encode_block(format, kind, raw))
}

/// Underline characters by depth.
const ADORNMENTS: [char; 13] = [
    '=', '-', '~', '^', '"', '\'', '`', ':', '.', '_', '*', '+', '#',
];

/// What may precede an inline start-string, besides whitespace.
const START_OK: &str = "'\"([{<-/:";
/// What may precede a bare URI or address, besides whitespace.
const BARE_START_OK: &str = "\"([<";
/// What may follow an inline end-string, besides whitespace.
const CLOSE_OK: &str = "-.,:;!?\\/'\")]}>";

#[derive(Clone, Copy)]
struct Ctx {
    /// Whether sections can appear here (only in the document and sections).
    titles: bool,
    /// Section nesting depth, for adornments.
    depth: usize,
}

/// How a paragraph can introduce a literal block that follows it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tail {
    /// Its text ends in one colon: append `:`.
    Colon,
    /// Append ` ::`.
    Space,
    /// Neither works; `::` stands alone.
    Alone,
}

/// The previous block, for deciding separators.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Prev {
    Paragraph(Tail),
    Quote,
    Bullet,
    Ordered,
    Definitions,
    LinkDefinition,
    Break,
    Other,
}

/// An inline piece before assembly.
enum Piece {
    Text(String),
    /// Markup, already spelled. A URI or address written without delimiters
    /// carries the delimited spelling to use where the bare one wouldn't be
    /// recognized (docutils wants whitespace or an opening bracket before it).
    Markup(String, Option<String>),
}

struct Projector<'a> {
    tree: &'a Tree,
    source: &'a str,
    from: Source,
    /// The other formats whose opaque text was carried inline, each of whose
    /// roles the document declares.
    roles: Vec<&'static str>,
    /// Some math was carried inline, so the document declares `omega-math`.
    uses_math_role: bool,
    /// Nested inline markup was carried, so the document declares `omega-nest`.
    uses_nest_role: bool,
    /// The nodes of the paragraph in hand that were written as a `nest`
    /// carrier. The carrier escapes their line ends, so they are not line
    /// ends of the rST text, which the hard-breaks comment counts.
    carried: Vec<NodeId>,
    /// The names the document defines for links.
    names: Vec<String>,
    /// The keys of those that only a comment can define, which docutils
    /// doesn't read.
    commented: Vec<String>,
    /// The names of substitutions there are, with the images that Ω reads some
    /// of them as, the ones written here included.
    substitutions: Vec<(String, Option<Picture>)>,
    /// The definitions of `substitutions`, to read a part of the text by.
    definitions: Vec<String>,
    /// The lines of the list of definitions that this text begins with.
    images: Vec<String>,
    /// The paragraph that has to be a line of text, even if it is only an
    /// image: one with a checkbox before it.
    in_line: Option<NodeId>,
}

/// Whether `:math:` can hold `source` so that it reads back as the same text:
/// one line, with no backquote, no space at either edge and no trailing
/// backslash (which would escape the closing quote).
fn role_holds(source: &str) -> bool {
    !source.is_empty()
        && !source.contains(['`', '\n', '\r'])
        && source == source.trim()
        && !source.ends_with('\\')
}

/// Whether `.. math::` can hold `source` so that it reads back as the same
/// text: lines with no blank line between them, none beginning with `:` as
/// the first (an option), none with trailing space, tabs or a carriage
/// return, and one with no indentation (the reader removes what they share).
fn directive_holds(source: &str) -> bool {
    let lines: Vec<&str> = source.split('\n').collect();
    !source.trim().is_empty()
        && lines
            .iter()
            .all(|l| !l.trim().is_empty() && *l == l.trim_end() && !l.contains(['\t', '\r']))
        && !lines[0].trim_start().starts_with(':')
        && lines.iter().any(|l| !l.starts_with(' '))
}

fn is_inline(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Text
            | Kind::HardBreak
            | Kind::Emphasis
            | Kind::Strong
            | Kind::InlineCode
            | Kind::Link
            | Kind::Image
    )
}

/// The marker of each item of the list `id`, as the default spelling writes
/// it: `-`, or the enumerator with its point.
pub(crate) fn list_markers(tree: &Tree, id: NodeId) -> Vec<String> {
    let node = tree.node(id);
    let ordered = node.kind == Kind::OrderedList;
    let attr = |key: &str| node.attrs.get(key).map(String::as_str);
    let start: u64 = attr("start").and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut enumtype = attr("enumtype").map(str::to_owned);
    if ordered && !numbering_reads_back(start, enumtype.as_deref(), node.children.len()) {
        // rST would read it as another kind of list; arabic always works.
        enumtype = None;
    }
    (0..node.children.len())
        .map(|n| {
            if ordered {
                let ordinal = start + n as u64;
                let text = enumerator_text(enumtype.as_deref(), ordinal)
                    .or_else(|| enumerator_text(None, ordinal))
                    .unwrap_or_else(|| ordinal.to_string());
                format!("{text}.")
            } else {
                "-".to_owned()
            }
        })
        .collect()
}

/// The column of an item's content in the default spelling, from the column
/// of its list: the marker, a space.
pub(crate) fn item_columns(tree: &Tree, id: NodeId, list_column: usize) -> Vec<usize> {
    list_markers(tree, id)
        .iter()
        .map(|marker| list_column + marker.chars().count() + 1)
        .collect()
}

/// The indentation of a block quote's content in the default spelling.
pub(crate) const QUOTE_INDENT: usize = 4;

/// The indentation of a definition in the default spelling.
pub(crate) const DEFINITION_INDENT: usize = 4;

/// The indentation of what an admonition holds in the default spelling.
pub(crate) const ADMONITION_INDENT: usize = 3;

/// Whether a list of `count` items numbered from `start` in the kind
/// `enumtype` names reads back as that kind: past `z` and past 4999
/// there are no letters or numerals, and a first `c` or `x` is read as
/// a letter, not a Roman numeral.
fn numbering_reads_back(start: u64, enumtype: Option<&str>, count: usize) -> bool {
    let Some(kind) = enumtype else {
        return true;
    };
    let last = start + count.saturating_sub(1) as u64;
    let (Some(first), Some(_)) = (
        enumerator_text(enumtype, start),
        enumerator_text(enumtype, last),
    ) else {
        return false;
    };
    describe_enumerator(&format!("{first}.")) == Some((Some(kind_name(kind)), start))
}

/// The width of each column of `rows`, as docutils counts columns.
fn column_widths(rows: &[Vec<String>]) -> Vec<usize> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let width = |at: usize| {
        let cells = rows.iter().filter_map(|row| row.get(at));
        cells.map(|cell| columns_of(cell)).max().unwrap_or(0)
    };
    (0..columns).map(|at| width(at).max(1)).collect()
}

fn columns_of(text: &str) -> usize {
    text.chars().map(|c| c.width().unwrap_or(1)).sum()
}

/// The cells of a row padded to `widths` with `between` between them.
fn padded(row: &[String], widths: &[usize], between: &str) -> String {
    let cells: Vec<String> = widths
        .iter()
        .enumerate()
        .map(|(at, &width)| {
            let cell = row.get(at).map_or("", String::as_str);
            format!(
                "{cell}{}",
                " ".repeat(width.saturating_sub(columns_of(cell)))
            )
        })
        .collect();
    cells.join(between)
}

/// A simple table. A row with nothing in its first column would go on with the
/// row before it, so an empty cell there is a backslash, which says nothing.
fn simple_table(rows: &[Vec<String>]) -> Vec<String> {
    let mut rows = rows.to_vec();
    for first in rows.iter_mut().filter_map(|row| row.first_mut()) {
        if first.is_empty() {
            first.push('\\');
        }
    }
    let widths = column_widths(&rows);
    let border: Vec<String> = widths.iter().map(|&width| "=".repeat(width)).collect();
    let border = border.join("  ");
    let mut out = vec![border.clone()];
    for (n, row) in rows.iter().enumerate() {
        out.push(padded(row, &widths, "  ").trim_end().to_owned());
        if n == 0 {
            out.push(border.clone());
        }
    }
    out.push(border);
    out
}

fn grid_table(rows: &[Vec<String>]) -> Vec<String> {
    let widths = column_widths(rows);
    let rule = |mark: &str| {
        let runs: Vec<String> = widths.iter().map(|&width| mark.repeat(width + 2)).collect();
        format!("+{}+", runs.join("+"))
    };
    let mut out = vec![rule("-")];
    for (n, row) in rows.iter().enumerate() {
        out.push(format!("| {} |", padded(row, &widths, " | ")));
        out.push(rule(if n == 0 { "=" } else { "-" }));
    }
    out
}

fn indent(lines: Vec<String>, by: usize) -> Vec<String> {
    let pad = " ".repeat(by);
    lines
        .into_iter()
        .map(|l| if l.is_empty() { l } else { format!("{pad}{l}") })
        .collect()
}

impl Projector<'_> {
    fn attr(&self, id: NodeId, key: &str) -> Option<&str> {
        self.tree.node(id).attrs.get(key).map(String::as_str)
    }

    /// Whether `id` is a block quote written as indentation; an empty one
    /// is a carrier, which begins with its own `..`.
    fn is_indented_quote(&self, id: NodeId) -> bool {
        let node = self.tree.node(id);
        node.kind == Kind::BlockQuote && !node.children.is_empty()
    }

    /// A sequence of blocks, separated by blank lines.
    fn blocks(&mut self, ids: &[NodeId], ctx: Ctx) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut prev: Option<Prev> = None;
        let mut i = 0;
        while i < ids.len() {
            let id = ids[i];
            let kind = self.tree.node(id).kind.clone();
            if kind == Kind::CodeBlock {
                i += 1;
                let value = self.attr(id, "value").unwrap_or("").to_owned();
                let language = self.attr(id, "language").map(str::to_owned);
                // The info string, or a language the directive can't name,
                // goes in a comment before the block.
                let info = self
                    .attr(id, "info")
                    .filter(|info| omega_core::info_names(info, language.as_deref()));
                let blank = value.trim().is_empty();
                let unnamed = language.as_deref().is_some_and(|l| {
                    if blank {
                        !carrier::fence_holds(l)
                    } else {
                        !carrier::is_argument(l)
                    }
                });
                let comment = info
                    .or(language.as_deref().filter(|_| unnamed))
                    .map(|info| carrier::code_info_comment(info, language.is_some()));
                if let Some(comment) = &comment {
                    if !out.is_empty() {
                        out.push(String::new());
                    }
                    out.push(comment.clone());
                    // The block follows the comment, not the paragraph.
                    prev = Some(Prev::Other);
                }
                if value.trim().is_empty() {
                    // A literal block can't be empty, and docutils shows no
                    // code in a directive that has none: the block carrier
                    // holds the Markdown fence.
                    if !out.is_empty() {
                        out.push(String::new());
                    }
                    out.extend(carrier::blank_code(&value, language.as_deref()));
                    prev = Some(Prev::Other);
                    continue;
                }
                // A literal block has no place for a language, and its reader
                // removes the indentation its lines share, expands tabs and
                // drops blank lines at the ends, so code with any of those
                // takes a directive.
                if let Some(lines) = carrier::code_directive(&value, language.as_deref()) {
                    if !out.is_empty() {
                        out.push(String::new());
                    }
                    out.extend(lines);
                    prev = Some(Prev::Other);
                    continue;
                }
                let code = code_lines(&value);
                let marker = match prev {
                    Some(Prev::Paragraph(Tail::Colon)) => Some(":"),
                    Some(Prev::Paragraph(Tail::Space)) => Some(" ::"),
                    _ => None,
                };
                if let (Some(marker), Some(last)) = (marker, out.last_mut()) {
                    last.push_str(marker);
                } else {
                    if !out.is_empty() {
                        out.push(String::new());
                    }
                    out.push("::".to_owned());
                }
                out.push(String::new());
                out.extend(code);
                prev = Some(Prev::Other);
                continue;
            }
            // Stray inline nodes among blocks form a paragraph.
            let (lines, class) = if is_inline(&kind) {
                let start = i;
                while i + 1 < ids.len() && is_inline(&self.tree.node(ids[i + 1]).kind) {
                    i += 1;
                }
                self.paragraph(&ids[start..=i])
            } else {
                self.block(id, ctx)
            };
            i += 1;
            if lines.is_empty() {
                continue;
            }
            // Authors write targets as one block.
            let run = class == Prev::LinkDefinition && prev == Some(class);
            if !out.is_empty() && !run {
                out.push(String::new());
                let merges = match (prev, class) {
                    (Some(Prev::Paragraph(_) | Prev::Break), Prev::Quote) => false,
                    (Some(_), Prev::Quote) => true,
                    (Some(Prev::Bullet), Prev::Bullet)
                    | (Some(Prev::Ordered), Prev::Ordered)
                    | (Some(Prev::Definitions), Prev::Definitions) => true,
                    _ => false,
                };
                if merges {
                    out.push("..".to_owned());
                    out.push(String::new());
                }
            }
            out.extend(lines);
            prev = Some(class);
        }
        out
    }

    fn block(&mut self, id: NodeId, ctx: Ctx) -> (Vec<String>, Prev) {
        let node = self.tree.node(id);
        let children = node.children.clone();
        match &node.kind {
            Kind::Paragraph => match self.image_block(id) {
                Some(lines) => (lines, Prev::Other),
                None => self.paragraph(&children),
            },
            Kind::Section { .. } => self.section(id, ctx),
            Kind::BlockQuote => {
                let mut lines = self.blocks(
                    &children,
                    Ctx {
                        titles: false,
                        depth: 0,
                    },
                );
                if lines.is_empty() {
                    // Indentation is the only spelling of a quote, and an
                    // empty one is no indentation: the block carrier.
                    return (carrier::empty_quote(), Prev::Other);
                }
                // Without a separator, a quote's first block quote would
                // merge into it.
                if children.first().is_some_and(|&c| self.is_indented_quote(c)) {
                    lines.splice(0..0, ["..".to_owned(), String::new()]);
                }
                (indent(lines, QUOTE_INDENT), Prev::Quote)
            }
            Kind::BulletList => (self.list(id), Prev::Bullet),
            Kind::OrderedList => (self.list(id), Prev::Ordered),
            Kind::DefinitionList => (self.definition_list(id), Prev::Definitions),
            Kind::Admonition => (self.admonition(id), Prev::Other),
            Kind::Table => (self.table(id), Prev::Other),
            // A transition is only valid between a document's or a section's
            // blocks; elsewhere it's written as a paragraph of dashes.
            Kind::ThematicBreak if ctx.titles => (vec!["----".to_owned()], Prev::Break),
            Kind::ThematicBreak => (vec!["\\----".to_owned()], Prev::Paragraph(Tail::Alone)),
            Kind::Opaque { format, kind } => {
                let raw = self.tree.raw(id, self.source).into_owned();
                let lines = if *format == "rst" {
                    if raw.is_empty() {
                        Vec::new()
                    } else {
                        raw.split('\n').map(str::to_owned).collect()
                    }
                } else {
                    foreign_lines(format, kind, &raw)
                };
                (lines, Prev::Other)
            }
            // A locked block is shown, as a literal block under a marker. One
            // of rST's own is only written when a tree is projected: viewing
            // an rST document as rST gives its source.
            Kind::Locked { format } => {
                let raw = self.tree.raw(id, self.source).into_owned();
                let lines = if *format == "rst" {
                    raw.trim_end_matches('\n')
                        .split('\n')
                        .map(str::to_owned)
                        .collect()
                } else {
                    foreign_lines(format, "LOCKED", &raw)
                };
                (lines, Prev::Other)
            }
            Kind::LinkDefinition => (self.link_definition(id), Prev::LinkDefinition),
            Kind::Math => (self.math_block(id), Prev::Other),
            // A list item or other container met outside its parent, or a
            // document: render its blocks.
            _ => (
                self.blocks(
                    &children,
                    Ctx {
                        titles: false,
                        depth: 0,
                    },
                ),
                Prev::Other,
            ),
        }
    }

    fn section(&mut self, id: NodeId, ctx: Ctx) -> (Vec<String>, Prev) {
        let children = self.tree.node(id).children.clone();
        let title = children
            .iter()
            .copied()
            .find(|&c| self.tree.node(c).kind == Kind::Title);
        let body: Vec<NodeId> = children
            .iter()
            .copied()
            .filter(|&c| self.tree.node(c).kind != Kind::Title)
            .collect();
        let title_children = title.map_or_else(Vec::new, |t| self.tree.node(t).children.clone());
        if !ctx.titles {
            // rST has sections only in the document and in sections.
            let (mut lines, class) = self.paragraph(&title_children);
            let rest = self.blocks(
                &body,
                Ctx {
                    titles: false,
                    depth: 0,
                },
            );
            if !rest.is_empty() {
                lines.push(String::new());
                lines.extend(rest);
            }
            return (lines, class);
        }
        let text = self.title_line(&title_children);
        // docutils counts a column for a zero-width space, which `width`
        // doesn't; an adornment that is too long is fine.
        let width = text.width().max(text.chars().count()).max(4);
        let depth = ctx.depth.min(25);
        let adornment = ADORNMENTS[depth % ADORNMENTS.len()];
        let rule: String = std::iter::repeat_n(adornment, width).collect();
        let mut lines = Vec::new();
        // The adornment fixes only the depth; a section whose level is
        // anything else says so in a comment (see `carrier::level_comment`).
        if let Kind::Section { level } = self.tree.node(id).kind
            && level != ctx.depth + 1
        {
            lines.push(carrier::level_comment(level));
            lines.push(String::new());
        }
        // The title is one line; where it had several, the comment says
        // which of its spaces were line ends.
        let mut offset = 0;
        let (mut soft, mut hard) = (Vec::new(), Vec::new());
        for slot in carrier::break_slots(self.tree, &title_children) {
            if self.tree.node(slot).kind == Kind::HardBreak {
                hard.push(offset);
                offset += 1;
                continue;
            }
            let value = self.attr(slot, "value").unwrap_or("");
            for (at, c) in value.chars().enumerate() {
                if c == '\n' {
                    soft.push(offset + at);
                }
            }
            offset += value.chars().count();
        }
        if !soft.is_empty() || !hard.is_empty() {
            lines.push(carrier::breaks_comment(&soft, &hard));
            lines.push(String::new());
        }
        if depth >= ADORNMENTS.len() {
            lines.push(rule.clone());
        }
        lines.push(text);
        lines.push(rule);
        let rest = self.blocks(
            &body,
            Ctx {
                titles: true,
                depth: ctx.depth + 1,
            },
        );
        if !rest.is_empty() {
            lines.push(String::new());
            lines.extend(rest);
        }
        (lines, Prev::Other)
    }

    fn list(&mut self, id: NodeId) -> Vec<String> {
        let items = self.tree.node(id).children.clone();
        let markers = list_markers(self.tree, id);
        // Where any item has a checkbox, a comment before the list says so.
        let tasks = items.iter().any(|&item| self.attr(item, "task").is_some());
        let mut rendered: Vec<(String, Vec<String>)> = Vec::new();
        for (&item, marker) in items.iter().zip(markers) {
            let children = self.tree.node(item).children.clone();
            if tasks {
                self.in_line = children.first().copied();
            }
            let mut lines = self.blocks(
                &children,
                Ctx {
                    titles: false,
                    depth: 0,
                },
            );
            // The first line sits on the marker's line, where leading
            // indentation would be lost: a block quote starts after an
            // empty comment instead.
            if children.first().is_some_and(|&c| self.is_indented_quote(c)) {
                lines.splice(0..0, ["..".to_owned(), String::new()]);
            }
            if tasks {
                self.write_task(item, &children, &mut lines);
            }
            rendered.push((marker, lines));
        }
        // docutils takes an enumerated item for a paragraph when the next
        // line is a bare marker (an empty item), so such a list has blank
        // lines between its items.
        // Blank lines between items say that the list is loose, except where
        // rST needs one anyway (README, "A list's spacing across views").
        let default = loose_by_default(self.tree, id);
        let loose = match self.from {
            _ if self.source.is_empty() => default,
            Source::Markdown => markdown_loose(self.tree, self.source, id),
            Source::Rst => rst_loose(self.tree, self.source, id),
        };
        let forced: Vec<bool> = (1..rendered.len())
            .map(|n| forced_gap(self.tree, id, n))
            .collect();
        let mut out = Vec::new();
        // With no other gap to say it, a comment does, where the list isn't
        // what a reader of the view would take it for.
        if forced.iter().all(|&f| f) && loose != default && spacing_shows(self.tree, id) {
            let comment = if loose {
                carrier::LOOSE_COMMENT
            } else {
                carrier::TIGHT_COMMENT
            };
            out.extend([comment.to_owned(), String::new()]);
        }
        if tasks {
            out.extend([carrier::TASKS_COMMENT.to_owned(), String::new()]);
        }
        for (n, (marker, lines)) in rendered.into_iter().enumerate() {
            if n > 0 && (loose || forced[n - 1]) {
                out.push(String::new());
            }
            let width = marker.chars().count() + 1;
            let mut lines = lines.into_iter();
            match lines.next() {
                Some(first) => out.push(format!("{marker} {first}")),
                None => out.push(marker),
            }
            out.extend(indent(lines.collect(), width));
        }
        out
    }

    /// A definition list. rST has one term and one definition to an item, so
    /// comments say the rest (README, "Definition lists").
    fn definition_list(&mut self, id: NodeId) -> Vec<String> {
        let mut out = Vec::new();
        for item in self.tree.node(id).children.clone() {
            // Each term's line, its classifiers on it.
            let mut lines: Vec<String> = Vec::new();
            let mut definitions = Vec::new();
            for part in self.tree.node(item).children.clone() {
                let children = self.tree.node(part).children.clone();
                match self.tree.node(part).kind {
                    Kind::Classifier if !lines.is_empty() => {
                        let line = self.term_line(&children);
                        let last = lines.last_mut().expect("a term before it");
                        last.push_str(" : ");
                        last.push_str(&line);
                    }
                    Kind::Term | Kind::Classifier => lines.push(self.term_line(&children)),
                    _ => definitions.push(children),
                }
            }
            let mut body = self.definition_body(&definitions);
            let last = lines.len().saturating_sub(1);
            for (n, line) in lines.into_iter().enumerate() {
                if !out.is_empty() {
                    out.push(String::new());
                }
                out.push(line);
                let body = if n < last {
                    vec![carrier::SAME_AS_NEXT.to_owned()]
                } else {
                    std::mem::take(&mut body)
                };
                out.extend(indent(body, DEFINITION_INDENT));
            }
        }
        out
    }

    /// An admonition, its blocks under the directive (README, "Admonitions").
    fn admonition(&mut self, id: NodeId) -> Vec<String> {
        let children = self.tree.node(id).children.clone();
        let titled = |c: &NodeId| self.tree.node(*c).kind == Kind::AdmonitionTitle;
        let (title, blocks) = match children.split_first() {
            Some((first, rest)) if titled(first) => (Some(*first), rest),
            _ => (None, &children[..]),
        };
        let kind = self.attr(id, "kind").map(str::to_owned);
        let mut out = Vec::new();
        if let Some(title) = title {
            let title = self.tree.node(title).children.clone();
            let line = self.title_line(&title);
            out.push(format!(".. {}:: {line}", admonition::GENERAL));
            if let Some(kind) = kind {
                out.push(format!("   :class: {kind}"));
            }
        } else {
            out.push(format!(
                ".. {}::",
                kind.as_deref().unwrap_or(admonition::GENERAL)
            ));
        }
        out.push(String::new());
        // A quote's indentation would be the directive's.
        if blocks.first().is_some_and(|&c| self.is_indented_quote(c)) {
            out.extend(["   ..".to_owned(), String::new()]);
        }
        let ctx = Ctx {
            titles: false,
            depth: 0,
        };
        let blocks = self.blocks(blocks, ctx);
        out.extend(indent(blocks, ADMONITION_INDENT));
        out
    }

    /// The body of an item: its definitions' blocks, with a comment before
    /// each one after the first.
    fn definition_body(&mut self, definitions: &[Vec<NodeId>]) -> Vec<String> {
        if definitions.is_empty() {
            return vec![carrier::NO_DEFINITION.to_owned()];
        }
        let mut out: Vec<String> = Vec::new();
        for (n, children) in definitions.iter().enumerate() {
            let blocks = self.blocks(
                children,
                Ctx {
                    titles: false,
                    depth: 0,
                },
            );
            if n > 0 || (blocks.is_empty() && definitions.len() > 1) {
                if !out.is_empty() {
                    out.push(String::new());
                }
                out.push(carrier::DEFINITION.to_owned());
            }
            if blocks.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push(String::new());
            }
            // A quote's indentation would be the definition's, or the
            // comment's before it.
            if children.first().is_some_and(|&c| self.is_indented_quote(c)) {
                out.extend(["..".to_owned(), String::new()]);
            }
            out.extend(blocks);
        }
        if out.is_empty() {
            out.push("..".to_owned());
        }
        out
    }

    /// A term or a classifier: one line, with no ` : ` in it that docutils
    /// would split it at.
    fn term_line(&mut self, children: &[NodeId]) -> String {
        let mut line = self.title_line(children);
        for colon in crate::block::classifier_colons(&line).into_iter().rev() {
            line.insert(colon, '\\');
        }
        line
    }

    /// A table: a simple one if that reads back as the table, else a grid, with
    /// a comment for the alignment (README, "Tables").
    fn table(&mut self, id: NodeId) -> Vec<String> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        for row in self.tree.node(id).children.clone() {
            let mut cells = Vec::new();
            for cell in self.tree.node(row).children.clone() {
                let children = self.tree.node(cell).children.clone();
                cells.push(if children.is_empty() {
                    String::new()
                } else {
                    self.paragraph(&children).0.join(" ")
                });
            }
            rows.push(cells);
        }
        let align = self.attr(id, "align").map(carrier::align_comment);
        let with_align = |table: Vec<String>| -> Vec<String> {
            let comment = align.iter().flat_map(|line| [line.clone(), String::new()]);
            comment.chain(table).collect()
        };
        let simple = with_align(simple_table(&rows));
        if rows.first().is_some_and(|row| row.len() > 1) && self.reads_back(id, &simple) {
            return simple;
        }
        with_align(grid_table(&rows))
    }

    /// Whether `lines` are read as the block `id` and nothing else.
    fn reads_back(&self, id: NodeId, lines: &[String]) -> bool {
        let text = lines.join("\n") + "\n";
        let names = [&self.names[..], &self.definitions[..]].concat();
        let embedder = &crate::Rst;
        let tree = Among { embedder, names }.embed(&text);
        matches!(tree.node(tree.root()).children[..], [only]
            if tree.semantic_subtree(&text, only) == self.tree.semantic_subtree(self.source, id))
    }

    /// In a list under a [`carrier::TASKS_COMMENT`], writes `item`'s checkbox
    /// before its text, or escapes text that would be read as one.
    fn write_task(&self, item: NodeId, children: &[NodeId], lines: &mut Vec<String>) {
        let paragraph = children
            .first()
            .is_some_and(|&c| self.tree.node(c).kind == Kind::Paragraph);
        // The paragraph's first line of text: after its own comment, if any.
        let first = if lines.first().is_some_and(|l| l.starts_with(".. omega:")) {
            2
        } else {
            0
        };
        let line = lines.get_mut(first).filter(|_| paragraph);
        match (self.attr(item, "task"), line) {
            (Some(state), line) => {
                let checkbox = if state == "done" { "[x]" } else { "[ ]" };
                match line {
                    Some(line) => *line = format!("{checkbox} {line}"),
                    // No text to stand before: `\\ ` is a paragraph of nothing.
                    None => {
                        lines.splice(0..0, [format!("{checkbox} \\ "), String::new()]);
                    }
                }
            }
            (None, Some(line)) if carrier::task_box(line).is_some() => line.insert(0, '\\'),
            _ => {}
        }
    }

    // Inline content.

    /// A paragraph's lines, and how it can introduce a literal block.
    fn paragraph(&mut self, children: &[NodeId]) -> (Vec<String>, Prev) {
        self.carried.clear();
        let pieces = self.pieces(children);
        let tail = tail_of(&pieces);
        let text = assemble(&pieces);
        let text = text.trim_matches([' ', '\n']);
        if text.is_empty() {
            return (vec!["\\ ".to_owned()], Prev::Paragraph(Tail::Alone));
        }
        let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
        // `::` at the end would make the next block literal.
        let last = lines.last_mut().expect("at least one line");
        if last.ends_with("::") {
            last.pop();
            last.push_str("\\:");
        }
        // `::` after an escaped colon isn't a literal marker.
        let tail = if tail == Tail::Colon {
            let line = lines.last().expect("at least one line");
            let body = line.strip_suffix(':').unwrap_or(line);
            if (body.len() - body.trim_end_matches('\\').len()) % 2 == 1 {
                Tail::Alone
            } else {
                tail
            }
        } else {
            tail
        };
        // Which line ends were hard breaks. rST has no such thing inside a
        // paragraph, so a comment before it says so (README, "Hard line
        // breaks in rST"). It names them by their number among the line
        // ends, which holds only if the lines are the ones the nodes give.
        if let Some((ends, hard)) = self.line_ends(children)
            && !hard.is_empty()
            && ends == lines.len() - 1
        {
            lines.splice(0..0, [carrier::hard_breaks_comment(&hard), String::new()]);
        }
        (lines, Prev::Paragraph(tail))
    }

    /// How many line ends the text of `ids` has, and which of them (from 0,
    /// in document order) are hard breaks. `None` if something holds a line
    /// end that is not text, which the count does not follow.
    fn line_ends(&self, ids: &[NodeId]) -> Option<(usize, Vec<usize>)> {
        let mut ends = 0;
        let mut hard = Vec::new();
        let mut stack: Vec<NodeId> = ids.iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            let node = self.tree.node(id);
            if self.carried.contains(&id) {
                // Its line ends are escaped in the carrier; a hard break
                // inside it has no line end to number.
                if self.plain_has_hard_break(id) {
                    return None;
                }
                continue;
            }
            match &node.kind {
                Kind::HardBreak => {
                    hard.push(ends);
                    ends += 1;
                }
                Kind::Text => ends += self.attr(id, "value").unwrap_or("").matches('\n').count(),
                // Code, math and opaque inlines are not text runs, so the
                // reader does not count line ends in them. If the projection
                // writes one as a physical line end, the caller's check of
                // the count against the lines finds it.
                Kind::InlineCode | Kind::Math | Kind::Opaque { .. } => {}
                _ => stack.extend(node.children.iter().rev()),
            }
        }
        Some((ends, hard))
    }

    /// A section title: one line, line breaks inside markup included.
    fn title_line(&mut self, children: &[NodeId]) -> String {
        let one_line = |text: &mut String| *text = text.replace('\n', " ");
        let mut pieces = self.pieces(children);
        for piece in &mut pieces {
            match piece {
                Piece::Text(text) => one_line(text),
                Piece::Markup(markup, delimited) => {
                    one_line(markup);
                    delimited.iter_mut().for_each(one_line);
                }
            }
        }
        let text = assemble(&pieces);
        let text = text.trim();
        if text.is_empty() {
            return "\\ ".to_owned();
        }
        text.to_owned()
    }

    /// A math node as a block: a `.. math::` directive when it can hold the
    /// source, otherwise a block carrier.
    fn math_block(&self, id: NodeId) -> Vec<String> {
        let source = self.attr(id, "source").unwrap_or("");
        if directive_holds(source) {
            let mut lines = vec![".. math::".to_owned(), String::new()];
            lines.extend(source.split('\n').map(|l| format!("   {l}")));
            lines
        } else {
            carrier::encode_block("math", "DISPLAY", source)
        }
    }

    fn pieces(&mut self, ids: &[NodeId]) -> Vec<Piece> {
        let mut out: Vec<Piece> = Vec::new();
        for (at, &id) in ids.iter().enumerate() {
            match self.tree.node(id).kind.clone() {
                Kind::Text => {
                    let value = self.attr(id, "value").unwrap_or("").to_owned();
                    // docutils expands a tab wherever it is, so each tab
                    // rides the carrier (README, "Tab in text, in rST"), and
                    // so does a space at an edge of a line.
                    let starts = out.is_empty()
                        || matches!(out.last(), Some(Piece::Text(t)) if t.ends_with('\n'));
                    let ends = ids
                        .get(at + 1)
                        .is_none_or(|&next| self.tree.node(next).kind == Kind::HardBreak);
                    let carried = |this: &mut Self, out: &mut Vec<Piece>, frag| {
                        this.uses_nest_role = true;
                        let raw = carrier::encode_nest(&[frag]);
                        out.push(Piece::Markup(
                            carrier::encode_inline("nest", "INLINE", &raw),
                            None,
                        ));
                    };
                    let last = value.len().saturating_sub(1);
                    let mut from = 0;
                    for (i, c) in value.char_indices() {
                        let edge = c == ' '
                            && ((if i == 0 {
                                starts
                            } else {
                                value[..i].ends_with('\n')
                            }) || (if i == last {
                                ends
                            } else {
                                value[i + 1..].starts_with('\n')
                            }));
                        let frag = match c {
                            '\t' => carrier::Frag::Tab,
                            ' ' if edge => carrier::Frag::Space,
                            _ => continue,
                        };
                        push_text(&mut out, &value[from..i]);
                        carried(self, &mut out, frag);
                        from = i + 1;
                    }
                    push_text(&mut out, &value[from..]);
                }
                Kind::HardBreak => push_text(&mut out, "\n"),
                Kind::Emphasis => self.wrapped(&mut out, id, "*"),
                Kind::Strong => self.wrapped(&mut out, id, "**"),
                Kind::InlineCode => {
                    let value = self.attr(id, "value").unwrap_or("").to_owned();
                    if spellable_literal(&value) {
                        out.push(Piece::Markup(format!("``{value}``"), None));
                    } else {
                        // Code that no inline literal can hold (a backquote
                        // at its edge, a space at the edge of a line, a
                        // backslash at its end) is not text: the carrier.
                        self.uses_nest_role = true;
                        let raw = carrier::encode_nest(&[carrier::Frag::Code(value)]);
                        out.push(Piece::Markup(
                            carrier::encode_inline("nest", "INLINE", &raw),
                            None,
                        ));
                    }
                }
                Kind::Image => self.image(&mut out, id, None),
                Kind::Link => self.link(&mut out, id),
                Kind::Opaque { format, kind } => {
                    let raw = self.tree.raw(id, self.source).into_owned();
                    if format == "rst" {
                        out.push(Piece::Markup(raw, None));
                    } else {
                        if !self.roles.contains(&format) {
                            self.roles.push(format);
                        }
                        out.push(Piece::Markup(
                            carrier::encode_inline(format, &kind, &raw),
                            None,
                        ));
                    }
                }
                Kind::Math => {
                    let source = self.attr(id, "source").unwrap_or("").to_owned();
                    let display = self.attr(id, "display").is_some();
                    if !display && role_holds(&source) {
                        out.push(Piece::Markup(format!(":math:`{source}`"), None));
                    } else {
                        // A displayed equation among inline content, or a
                        // source the role can't hold.
                        self.uses_math_role = true;
                        let kind = if display { "DISPLAY" } else { "INLINE" };
                        out.push(Piece::Markup(
                            carrier::encode_inline("math", kind, &source),
                            None,
                        ));
                    }
                }
                // Blocks among inline content have no place; skip them.
                _ => {}
            }
        }
        out
    }

    /// Whether a hard break is somewhere inside `id`.
    fn plain_has_hard_break(&self, id: NodeId) -> bool {
        let node = self.tree.node(id);
        node.kind == Kind::HardBreak || node.children.iter().any(|&c| self.plain_has_hard_break(c))
    }

    /// The plain text of an inline node and everything inside it.
    fn plain(&self, id: NodeId) -> String {
        let node = self.tree.node(id);
        match &node.kind {
            Kind::Text | Kind::InlineCode => self.attr(id, "value").unwrap_or("").to_owned(),
            Kind::Math => self.attr(id, "source").unwrap_or("").to_owned(),
            Kind::HardBreak => "\n".to_owned(),
            Kind::Image => self.attr(id, "alt").unwrap_or("").to_owned(),
            Kind::Opaque { .. } => self.tree.raw(id, self.source).into_owned(),
            _ => node.children.iter().map(|&c| self.plain(c)).collect(),
        }
    }

    /// The markup of `id` as a `nest` carrier, if something is nested inside
    /// it and everything inside is something the carrier can hold; `false`
    /// leaves `out` alone.
    fn nested(&mut self, out: &mut Vec<Piece>, id: NodeId) -> bool {
        let Some(frag) = self.fragment(id) else {
            return false;
        };
        let inner = match &frag {
            carrier::Frag::Em(k)
            | carrier::Frag::Strong(k)
            | carrier::Frag::Link(_, _, _, k)
            | carrier::Frag::Named(_, k) => k,
            _ => return false,
        };
        // A link with no destination (`[a]()`) has no rST spelling at all
        // (docutils reports an embedded `<>` as an error), so it travels in
        // the carrier even when it holds only text.
        let no_destination = matches!(&frag, carrier::Frag::Link(target, ..) if target.is_empty());
        // rST's own hyperlink has no title, so a titled link travels too.
        let titled = matches!(&frag, carrier::Frag::Link(_, Some(_), _, _));
        // Nor attributes.
        let attributed = matches!(&frag, carrier::Frag::Link(_, _, Some(_), _));
        // rST markup can't begin or end with whitespace, so emphasis with a
        // space at an edge of its text goes the same way (README, "Space at
        // the inner edge of emphasis in rST").
        let edge_space = matches!(&frag, carrier::Frag::Em(_) | carrier::Frag::Strong(_)) && {
            let plain = self.plain(id);
            plain.starts_with([' ', '\n']) || plain.ends_with([' ', '\n'])
        };
        // docutils expands a tab inside the markup as well (README, "Tab in
        // text, in rST").
        let tab = self.plain(id).contains('\t');
        if !no_destination
            && !titled
            && !attributed
            && !edge_space
            && !tab
            && inner
                .iter()
                .all(|f| matches!(f, carrier::Frag::Text(_) | carrier::Frag::Break))
        {
            return false;
        }
        self.carry(out, id, frag);
        true
    }

    /// Write `id`, which is `frag`, as a `nest` carrier.
    fn carry(&mut self, out: &mut Vec<Piece>, id: NodeId, frag: carrier::Frag) {
        self.uses_nest_role = true;
        let raw = carrier::encode_nest(&[frag]);
        self.carried.push(id);
        out.push(Piece::Markup(
            carrier::encode_inline("nest", "INLINE", &raw),
            None,
        ));
    }

    fn fragment(&self, id: NodeId) -> Option<carrier::Frag> {
        use carrier::Frag;
        let node = self.tree.node(id);
        let kids = |this: &Self| -> Option<Vec<Frag>> {
            node.children.iter().map(|&c| this.fragment(c)).collect()
        };
        Some(match node.kind {
            Kind::Text => Frag::Text(self.attr(id, "value")?.to_owned()),
            Kind::HardBreak => Frag::Break,
            Kind::InlineCode => Frag::Code(self.attr(id, "value")?.to_owned()),
            Kind::Emphasis => Frag::Em(kids(self)?),
            Kind::Strong => Frag::Strong(kids(self)?),
            Kind::Link if node.attrs.contains_key("reference") => {
                Frag::Named(self.attr(id, "reference")?.to_owned(), kids(self)?)
            }
            Kind::Link => {
                let target = self.attr(id, "target")?.trim();
                let title = self.attr(id, "title").map(str::to_owned);
                let attributes = self.attr(id, "attributes").map(str::to_owned);
                Frag::Link(target.to_owned(), title, attributes, kids(self)?)
            }
            Kind::Image => {
                let leads =
                    node.attrs.contains_key("target") || node.attrs.contains_key("reference");
                Frag::Image(leads.then(|| {
                    let attrs = node.attrs.iter();
                    attrs.map(|(k, v)| (k.clone(), v.clone())).collect()
                })?)
            }
            Kind::Math => Frag::Math {
                source: self.attr(id, "source")?.to_owned(),
                display: self.attr(id, "display").is_some(),
            },
            Kind::Opaque { format, ref kind } => Frag::Opaque {
                format,
                kind: kind.clone(),
                raw: self.tree.raw(id, self.source).into_owned(),
            },
            _ => return None,
        })
    }

    /// `*em*` or `**strong**`. rST can't nest markup, so what's inside is
    /// flattened to text unless it is a carrier (see [`Self::nested`]); whitespace at the edges moves outside.
    fn wrapped(&mut self, out: &mut Vec<Piece>, id: NodeId, mark: &str) {
        if self.nested(out, id) {
            return;
        }
        let plain = normalize_lines(&self.plain(id));
        let core = plain.trim_matches([' ', '\n']);
        if core.is_empty() {
            push_text(out, &plain);
            return;
        }
        let lead = &plain[..plain.len() - plain.trim_start_matches([' ', '\n']).len()];
        let trail = &plain[plain.trim_end_matches([' ', '\n']).len()..];
        push_text(out, lead);
        let escaped: String = core
            .chars()
            .flat_map(|c| match c {
                '\\' | '*' => vec!['\\', c],
                _ => vec![c],
            })
            .collect();
        out.push(Piece::Markup(format!("{mark}{escaped}{mark}"), None));
        push_text(out, trail);
    }

    /// Whether something in the document names the link that says `text`, so
    /// that it has to name a target: a reference to it, and nothing else that
    /// is a target of the same name (README, "A link's name").
    fn is_named(&self, text: &str) -> bool {
        let name = reference_name(text);
        if name.is_empty() {
            return false;
        }
        let simple = simplename_len(&name) == Some(name.len());
        let mut referenced = false;
        let mut links = Vec::new();
        for id in self.tree.preorder() {
            let node = self.tree.node(id);
            match &node.kind {
                Kind::Opaque { format, .. } if *format == "rst" => {
                    let raw = self.tree.raw(id, self.source);
                    // An explicit or inline target of the name.
                    if holds(&raw, &name, ".. _", ":")
                        || holds(&raw, &name, ".. _`", "`:")
                        || holds(&raw, &name, "_`", "`")
                    {
                        return false;
                    }
                    referenced |=
                        holds(&raw, &name, "`", "`_") || (simple && holds(&raw, &name, "", "_"));
                }
                Kind::Title if reference_name(&self.plain(id)) == name => return false,
                Kind::LinkDefinition
                    if self
                        .attr(id, "name")
                        .is_some_and(|n| reference_name(n) == name) =>
                {
                    return false;
                }
                Kind::Link if node.attrs.contains_key("reference") => {}
                Kind::Link if reference_name(&normalize_lines(&self.plain(id))) == name => {
                    links.push(node.attrs.get("target"));
                }
                _ => {}
            }
        }
        // Two links of one name and two addresses would be an error.
        referenced && links.windows(2).all(|w| w[0] == w[1])
    }

    /// A link by name whose text is only text: a reference, with the name
    /// beside the text where they differ. A carrier where docutils wouldn't
    /// resolve it, or Ω wouldn't read it back.
    fn named_link(&mut self, out: &mut Vec<Piece>, id: NodeId, name: &str) {
        let text = normalize_lines(&self.plain(id));
        let text = text.trim_matches([' ', '\n']).to_owned();
        let same = collapsed(&text) == name;
        let link = if same {
            format!("`{}`_", phrase(&text))
        } else {
            let gap = if text.is_empty() { "\\ " } else { " " };
            let ends = if self.is_named(&text) { ">`_" } else { ">`__" };
            format!(
                "`{}{gap}<{}_{ends}",
                phrase(&text),
                phrase(name).replace('>', "\\>")
            )
        };
        // In a view of a part, what the name leads to can be elsewhere.
        let mut names = self.names.clone();
        if names.iter().all(|n| link_key(n) != link_key(name)) {
            names.push(name.to_owned());
        }
        let embedder = &crate::Rst;
        let tree = Among { embedder, names }.embed(&link);
        let reads = match tree.node(tree.root()).children[..] {
            [only] => match tree.node(only).children[..] {
                [read] => {
                    tree.semantic_subtree(&link, read)
                        == self.tree.semantic_subtree(self.source, id)
                }
                _ => false,
            },
            _ => false,
        };
        if !reads || self.commented.contains(&link_key(name)) {
            if let Some(frag) = self.fragment(id) {
                self.carry(out, id, frag);
            }
            return;
        }
        if same && text == name && simplename_len(name) == Some(name.len()) {
            out.push(Piece::Markup(format!("{name}_"), Some(link)));
        } else {
            out.push(Piece::Markup(link, None));
        }
    }

    /// The hyperlink target that the definition `id` is, if one can say it.
    fn target(&self, id: NodeId) -> Option<String> {
        let (name, target) = (self.attr(id, "name")?, self.attr(id, "target")?);
        let mut address = String::new();
        for c in target.chars() {
            match c {
                '\\' => address.push_str("\\\\"),
                c if c.is_whitespace() => address.push_str("\\ "),
                c => address.push(c),
            }
        }
        if let Some(rest) = address.strip_suffix('_') {
            address = format!("{rest}\\_");
        }
        let wanted = names::Target {
            name: Some(name.to_owned()),
            leads: names::Leads::To(target.to_owned()),
        };
        [
            format!(".. _{name}: {address}"),
            format!(".. _`{}`: {address}", phrase(name)),
        ]
        .into_iter()
        .find(|line| {
            let blocks = crate::parse(line);
            let mut kinds = blocks.children().map(|block| block.kind());
            kinds.next() == Some(crate::SyntaxKind::TARGET)
                && kinds.next().is_none()
                && names::target(line).as_ref() == Some(&wanted)
        })
    }

    /// A definition of a link's name: a target, under a comment for a title.
    fn link_definition(&self, id: NodeId) -> Vec<String> {
        let title = self.attr(id, "title");
        match self.target(id) {
            Some(line) => title
                .map(carrier::link_title_comment)
                .into_iter()
                .chain([line])
                .collect(),
            None => {
                let attr = |key| self.attr(id, key).unwrap_or_default();
                let (name, target) = (attr("name"), attr("target"));
                vec![carrier::link_definition_comment(name, target, title)]
            }
        }
    }

    /// Take in the substitutions of the document, and those among the blocks to
    /// be written.
    fn know_substitutions(&mut self, document: &[String]) {
        let mut texts: Vec<String> = document.to_vec();
        for id in self.tree.preorder() {
            if let Kind::Opaque {
                format: "rst",
                kind,
            } = &self.tree.node(id).kind
            {
                let raw = self.tree.raw(id, self.source);
                if kind == "SUBSTITUTION_DEFINITION" {
                    texts.push(raw.into_owned());
                } else if raw.contains(".. |") {
                    let within = raw.match_indices(".. |").filter_map(|(at, _)| {
                        let (name, _) = image::defined(&raw[at..])?;
                        Some(format!(".. |{name}|"))
                    });
                    texts.extend(within);
                }
            }
        }
        for text in texts {
            let read = image::definition(&text);
            let name = match &read {
                Some((name, _)) => name.clone(),
                None => match image::defined(&text) {
                    Some((name, _)) => name,
                    None => continue,
                },
            };
            let picture = read.map(|(_, picture)| picture);
            match self.substitutions.iter_mut().find(|(n, _)| *n == name) {
                // Two that differ are an error to docutils.
                Some((_, had)) if *had != picture => *had = None,
                Some(_) => {}
                None => {
                    self.substitutions.push((name, picture));
                    self.definitions.push(text);
                }
            }
        }
    }

    /// The paragraph `id` as a directive, if it is only an image, and one that a
    /// directive can say.
    fn image_block(&mut self, id: NodeId) -> Option<Vec<String>> {
        let image = self.tree.sole_image(id)?;
        if self.in_line == Some(id) {
            return None;
        }
        let only = self.tree.node(id).children[0];
        let picture = Picture::of(self.tree, image, (only != image).then_some(only))?;
        let address = self.address_of(&picture);
        let places = if picture.attrs.contains_key("caption") {
            &[Place::Figure, Place::Block][..]
        } else {
            &[Place::Block]
        };
        // An alignment that only an image in a line of text has.
        let align = picture.attrs.get("align");
        if align.is_some_and(|value| ["top", "middle", "bottom"].contains(&value.as_str())) {
            return None;
        }
        places
            .iter()
            .find_map(|&place| picture.lines(place, "", address.as_deref()))
    }

    fn address_of(&self, picture: &Picture) -> Option<String> {
        let name = picture.attrs.get("reference")?;
        self.tree.address_of(name)
    }

    /// The image `id` in a line of text, `link` being the link that shows it and
    /// nothing else: a reference to a substitution. A carrier where no
    /// definition says it.
    fn image(&mut self, out: &mut Vec<Piece>, id: NodeId, link: Option<NodeId>) {
        let picture = Picture::of(self.tree, id, link);
        if let Some(name) = picture.and_then(|picture| self.substitution(&picture)) {
            out.push(Piece::Markup(format!("|{name}|"), None));
            return;
        }
        let whole = link.unwrap_or(id);
        if let Some(frag) = self.fragment(whole) {
            self.carry(out, whole, frag);
        }
    }

    /// The name of a substitution that is `picture`: one that is there, or a new
    /// one in the list.
    fn substitution(&mut self, picture: &Picture) -> Option<String> {
        let same = |(_, had): &&(String, Option<Picture>)| had.as_ref() == Some(picture);
        if let Some((name, _)) = self.substitutions.iter().find(same) {
            return Some(name.clone());
        }
        let address = self.address_of(picture);
        let names = picture.names(address.as_deref());
        let first = names.first()?.clone();
        // docutils also finds a name whatever its letter case.
        let taken = |name: &String| {
            let mut all = self.substitutions.iter();
            all.any(|(n, _)| n.to_lowercase() == name.to_lowercase())
        };
        let numbered = (2..).map(|n| format!("{first} {n}"));
        let name = names
            .into_iter()
            .chain(numbered)
            .find(|name| !taken(name))?;
        let lines = picture.lines(Place::Definition, &name, address.as_deref())?;
        self.definitions.push(lines.join("\n"));
        self.images.extend(lines);
        self.substitutions
            .push((name.clone(), Some(picture.clone())));
        Some(name)
    }

    fn link(&mut self, out: &mut Vec<Piece>, id: NodeId) {
        if let [only] = self.tree.node(id).children[..]
            && self.tree.node(only).kind == Kind::Image
        {
            self.image(out, only, Some(id));
            return;
        }
        if self.nested(out, id) {
            return;
        }
        if let Some(name) = self.attr(id, "reference").map(str::to_owned) {
            self.named_link(out, id, &name);
            return;
        }
        let target = self.attr(id, "target").unwrap_or("").trim().to_owned();
        let text = normalize_lines(&self.plain(id));
        let text = text.trim_matches([' ', '\n']).to_owned();
        if target.is_empty() || target.contains(['\n', '\r']) {
            push_text(out, &text);
            return;
        }
        let bare = if text == target {
            Some(target.as_str())
        } else {
            target.strip_prefix("mailto:").filter(|a| *a == text)
        };
        let mut link = String::from("`");
        link.push_str(&phrase(&text));
        // `<uri>` alone shows the address; an escaped space before it is a
        // text that reads as empty.
        link.push_str(if text.is_empty() { "\\ " } else { " " });
        link.push('<');
        for c in target.chars() {
            match c {
                '\\' | '<' | '>' => {
                    link.push('\\');
                    link.push(c);
                }
                c if c.is_whitespace() => link.push_str("\\ "),
                c => link.push(c),
            }
        }
        if link.ends_with('_') && !link.ends_with("\\_") {
            link.pop();
            link.push_str("\\_");
        }
        link.push_str(if self.is_named(&text) { ">`_" } else { ">`__" });
        match bare {
            Some(address)
                if (safe_uri(address) || safe_email(address)) && !holds_reference(address) =>
            {
                out.push(Piece::Markup(address.to_owned(), Some(link)));
            }
            _ => out.push(Piece::Markup(link, None)),
        }
    }
}

/// `text` as it stands between backquotes.
fn phrase(text: &str) -> String {
    names::quote(text)
}

/// Lines of a literal block, indented.
fn code_lines(value: &str) -> Vec<String> {
    let value = value.strip_suffix('\n').unwrap_or(value);
    value
        .split('\n')
        .map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else {
                format!("    {l}")
            }
        })
        .collect()
}

fn push_text(out: &mut Vec<Piece>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(Piece::Text(last)) = out.last_mut() {
        last.push_str(text);
    } else {
        out.push(Piece::Text(text.to_owned()));
    }
}

/// `text` with each line's indentation and trailing whitespace dropped, and
/// empty lines removed: what an rST paragraph can hold.
fn normalize_lines(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len() - 1;
    let mut out = String::new();
    for (n, line) in lines.iter().enumerate() {
        let mut line = *line;
        if n > 0 {
            line = line.trim_start_matches([' ', '\t']);
        }
        if n < last {
            line = line.trim_end_matches([' ', '\t']);
        }
        if n > 0 && n < last && line.is_empty() {
            continue;
        }
        if n > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

fn tail_of(pieces: &[Piece]) -> Tail {
    match pieces.last() {
        Some(Piece::Markup(..)) => Tail::Space,
        Some(Piece::Text(text)) => {
            let text = text.trim_end_matches(' ');
            if text.ends_with("::") || text.is_empty() || text.ends_with('\n') {
                Tail::Alone
            } else if text.ends_with(':') {
                // `a::` reads as `a:`, but ` ::` reads as nothing.
                if text.trim_end_matches(':').ends_with(char::is_whitespace) {
                    Tail::Alone
                } else {
                    Tail::Colon
                }
            } else {
                Tail::Space
            }
        }
        None => Tail::Alone,
    }
}

/// Whether ``` ``value`` ``` reads back as `value`. docutils ends a literal
/// at the first `` `` `` that follows non-blank text and is followed by
/// whitespace, punctuation or the end; the closing one has to be it.
fn spellable_literal(value: &str) -> bool {
    if value.is_empty()
        // Backquotes alone make a line of four or more of them, which is a
        // transition when it stands by itself.
        || value.chars().all(|c| c == '`')
        || value.contains('\t')
        || value.chars().any(crate::text::is_line_special)
        || !value.split('\n').all(|line| {
            !line.is_empty()
                && !line.starts_with(char::is_whitespace)
                && !line.ends_with(char::is_whitespace)
        })
    {
        return false;
    }
    let text = format!("{value}``");
    let bytes = text.as_bytes();
    // The search starts right after the opening ``: even an empty literal
    // ends there (and docutils then rejects the opening one).
    let first = (0..text.len() - 1).find(|&i| {
        bytes[i..].starts_with(b"``")
            && (i == 0 || !bytes[i - 1].is_ascii_whitespace())
            && text[i + 2..]
                .chars()
                .next()
                .is_none_or(|c| c.is_whitespace() || CLOSE_OK.contains(c))
    });
    first == Some(value.len())
}

/// Whether an address holds what docutils reads as a reference (`name_`)
/// before it looks for bare addresses: an underscore that no word follows.
fn holds_reference(address: &str) -> bool {
    address.match_indices('_').any(|(at, _)| {
        !address[at..]
            .trim_start_matches('_')
            .starts_with(|c: char| c.is_ascii_alphanumeric())
    })
}

/// A URI docutils recognizes bare, and ends unambiguously.
fn safe_uri(text: &str) -> bool {
    let Some((scheme, rest)) = text.split_once("://") else {
        return false;
    };
    matches!(scheme, "http" | "https" | "ftp")
        && !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._~/%?#&=+@:-".contains(c))
        && text.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '/')
}

fn safe_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    let word = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c))
    };
    word(local)
        && word(domain)
        && domain.contains('.')
        && !domain.starts_with('.')
        && text.ends_with(|c: char| c.is_ascii_alphanumeric())
}

/// Join pieces into text, escaping `Text` and separating markup from
/// adjoining text where rST requires whitespace or punctuation.
fn assemble(pieces: &[Piece]) -> String {
    let mut out = String::new();
    let mut after_markup = false;
    let mut after_bare = false;
    for (i, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Text(text) => {
                let text = normalize_text(text, out.is_empty() || out.ends_with('\n'));
                if text.is_empty() {
                    continue;
                }
                let chars: Vec<char> = text.chars().collect();
                let prev = if out.is_empty() || out.ends_with('\n') {
                    None
                } else {
                    out.chars().last()
                };
                let next_after = match pieces.get(i + 1) {
                    Some(Piece::Markup(..)) => Some('\u{1}'),
                    _ => None,
                };
                let escaped = escape_text(&chars, prev, next_after);
                let next_is_markup = matches!(pieces.get(i + 1), Some(Piece::Markup(..)));
                let escaped = guard_line_starts(
                    &escaped,
                    out.is_empty() || out.ends_with('\n'),
                    out.is_empty(),
                );
                let may_follow = |c: char| {
                    c.is_whitespace()
                        || if after_bare {
                            bare_may_end_before(&escaped, next_is_markup)
                        } else {
                            CLOSE_OK.contains(c)
                        }
                };
                if after_markup
                    && (starts_role_suffix(&out, &escaped)
                        || !escaped.chars().next().is_none_or(may_follow))
                {
                    out.push_str("\\ ");
                }
                out.push_str(&escaped);
                after_markup = false;
            }
            Piece::Markup(markup, delimited) => {
                // A bare address needs whitespace or an opening bracket
                // before it; elsewhere it's written with delimiters.
                let bare = delimited.is_some()
                    && out
                        .chars()
                        .last()
                        .is_none_or(|c| c.is_whitespace() || BARE_START_OK.contains(c));
                let markup = match delimited {
                    Some(delimited) if !bare => delimited,
                    _ => markup,
                };
                let first = markup.chars().next();
                if after_markup
                    && first.is_some_and(|c| {
                        !(c.is_whitespace() || (!after_bare && CLOSE_OK.contains(c)))
                    })
                {
                    out.push_str("\\ ");
                }
                if let Some(c) = out.chars().last()
                    && (!(c.is_whitespace() || START_OK.contains(c)) || quoted(c, markup))
                {
                    out.push_str("\\ ");
                }
                out.push_str(markup);
                after_markup = true;
                // A name with its `_` ends as other markup does.
                after_bare = bare && !markup.ends_with('_');
            }
        }
    }
    out
}

/// Whether `text`, written right after `out`, would be read as the suffix
/// role of the interpreted text that `out` ends in (`` `x`:name: ``): after a
/// prefix role docutils reports two roles, and after none it takes the name
/// for the text's role.
fn starts_role_suffix(out: &str, text: &str) -> bool {
    // An inline literal ends in two backquotes and takes no role.
    if !out.ends_with('`') || out.ends_with("``") {
        return false;
    }
    let Some(rest) = text.strip_prefix(':') else {
        return false;
    };
    // A name may itself hold colons, so any of them can close the role.
    simplename_len(rest).is_some_and(|n| rest[..n].contains(':') || rest[n..].starts_with(':'))
}

/// Whether markup that follows the opening character `before` starts with
/// its closing counterpart: docutils doesn't read `'*'` or `(**)` as markup.
fn quoted(before: char, markup: &str) -> bool {
    let closing = match before {
        '\'' => '\'',
        '"' => '"',
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        _ => return false,
    };
    markup.trim_start_matches(['*', '`']).starts_with(closing)
}

/// Whether a bare URI or address can be followed directly by `text`, which
/// is not blank-led: docutils ends a bare address at its last letter, digit
/// or `/`, so sentence punctuation after it is left alone, provided the
/// punctuation is itself followed by whitespace or the end.
fn bare_may_end_before(text: &str, next_is_markup: bool) -> bool {
    let mut chars = text.chars();
    let (first, second) = (chars.next(), chars.next());
    first.is_some_and(|c| ".,;!?)".contains(c))
        && match second {
            Some(c) => c.is_whitespace(),
            None => !next_is_markup,
        }
}

/// A text run as rST can hold it: see [`normalize_lines`]; the run's first
/// line is at a line start if `at_line_start`.
fn normalize_text(text: &str, at_line_start: bool) -> String {
    let mut text = normalize_lines(text);
    if at_line_start {
        text = text.trim_start_matches([' ', '\t']).to_owned();
    }
    text
}

/// Prefix a backslash to each line of `text` that begins at a line start of
/// the output and would otherwise start a construct. `at_line_start` is
/// whether the text begins a line of the output; `first` whether it begins
/// the paragraph, whose first line has the full set of hazards.
fn guard_line_starts(text: &str, at_line_start: bool, first: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        // Only a text that begins a line of the output can start a construct:
        // the first segment only when nothing precedes it on its line.
        let begins_line = n > 0 || at_line_start;
        if begins_line {
            let hazard = if n == 0 && first {
                first_line_hazard(line)
            } else {
                continuation_hazard(line)
            };
            if hazard {
                // A line of backslashes is a hazard whose first backslash a
                // prefix would pair up with; an escaped space does it.
                out.push_str(if line.starts_with('\\') { "\\ " } else { "\\" });
            }
        }
        out.push_str(line);
    }
    out
}

fn is_blank_edge(c: Option<char>) -> bool {
    c.is_none_or(char::is_whitespace)
}

/// Backslash-escape what could start or end markup, or be taken for a link.
fn escape_text(chars: &[char], prev: Option<char>, next_after: Option<char>) -> String {
    let mut out = String::with_capacity(chars.len());
    for (k, &c) in chars.iter().enumerate() {
        let before = if k == 0 { prev } else { Some(chars[k - 1]) };
        let after = chars.get(k + 1).copied().or(next_after);
        let escape = match c {
            '\\' => true,
            // At the end of the text a start-string still starts (nothing
            // follows to forbid it), so only a following blank keeps these
            // literal.
            '*' | '`' | '|' => !(is_blank_edge(before) && after.is_some_and(char::is_whitespace)),
            '_' => {
                before.is_some_and(|b| !b.is_whitespace())
                    && !after.is_some_and(char::is_alphanumeric)
            }
            ':' => {
                before.is_some_and(char::is_alphanumeric)
                    && after.is_some_and(|a| !a.is_whitespace())
            }
            '@' => {
                before.is_some_and(|b| !b.is_whitespace())
                    && after.is_some_and(|a| !a.is_whitespace())
            }
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn is_adornment_char(c: char) -> bool {
    c.is_ascii_punctuation()
}

/// A line of one repeated punctuation character.
fn all_same_punctuation(line: &str) -> bool {
    let mut chars = line.chars();
    match chars.next() {
        Some(first) => is_adornment_char(first) && chars.all(|c| c == first),
        None => false,
    }
}

fn continuation_hazard(line: &str) -> bool {
    // A line of one punctuation character under a line of text is a title
    // underline, however short.
    line.starts_with(char::is_whitespace) || all_same_punctuation(line)
}

/// Whether `line`, as the first line of a block, would start something
/// other than a paragraph.
fn first_line_hazard(line: &str) -> bool {
    let mut chars = line.chars();
    let Some(c0) = chars.next() else {
        return false;
    };
    let c1 = chars.next();
    let c2 = chars.next();
    let blank = |c: Option<char>| c.is_none_or(char::is_whitespace);
    (matches!(c0, '-' | '+' | '*' | '\u{2022}' | '\u{2023}' | '\u{2043}') && blank(c1))
        || enumerator_like(line)
        || c0 == ':'
        || (matches!(c0, '-' | '+' | '/') && c1.is_some_and(|c| c.is_alphanumeric() || c == '-'))
        || line.starts_with("..")
        || (line.starts_with("__") && blank(c2))
        || line.starts_with(">>>")
        || (c0 == '|' && blank(c1))
        || matches!(c0, '+' | '=')
        || (all_same_punctuation(line) && line.chars().count() >= 2)
        || line.starts_with(char::is_whitespace)
}

/// docutils' enumerator pattern: `(1)`, `1)`, `a.`, `iv.`, `#.`, followed by
/// a space or the end.
fn enumerator_like(line: &str) -> bool {
    let (parens, body) = match line.strip_prefix('(') {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let Some(end) = body.find([')', '.']) else {
        return false;
    };
    if parens && !body[end..].starts_with(')') {
        return false;
    }
    let token = &body[..end];
    let after = &body[end + 1..];
    let numeral = |chars: &str| {
        !chars.is_empty()
            && (chars.chars().all(|c| "ivxlcdm".contains(c))
                || chars.chars().all(|c| "IVXLCDM".contains(c)))
    };
    let valid = token == "#"
        || (!token.is_empty() && token.chars().all(|c| c.is_ascii_digit()))
        || (token.chars().count() == 1 && token.chars().all(|c| c.is_ascii_alphabetic()))
        || numeral(token);
    valid && after.chars().next().is_none_or(char::is_whitespace)
}

/// The `enumtype` value as the static name `describe_enumerator` returns.
fn kind_name(kind: &str) -> &'static str {
    match kind {
        "loweralpha" => "loweralpha",
        "upperalpha" => "upperalpha",
        "lowerroman" => "lowerroman",
        _ => "upperroman",
    }
}
