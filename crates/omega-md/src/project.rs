//! Projecting Ω into CommonMark, in a default spelling, with CommonMark+Ω
//! carriers for what CommonMark can't express.
//!
//! Default spelling:
//! - **Blocks:** ATX headings; blank lines between blocks; `-` bullets and `1.`
//!   enumerators (alternating with `*` and `1)` when two lists of a kind are
//!   adjacent, so they don't merge); `> ` block quotes; fenced code with
//!   backticks; `---` breaks.
//! - **Inlines:** `*emphasis*`, `**strong**`, `` `code` ``, `[text](target)`
//!   or `<autolink>`, `\` hard breaks.
//! - Lists are tight when every item is a single paragraph.
//! - Text is escaped so it reads back as the same values, flavor markup
//!   included (a GFM emoji's `:`, a Pandoc citation's `@`, and what Pandoc
//!   would take for a list or definition marker).
//! - A paragraph or title that the default spelling would get misread is
//!   spelled another way (`respell`).
//!
//! - **Math:** [`CommonMark`] reads no math, so it carries a `Math` node (see
//!   below). [`Pandoc`] writes `$…$` and `$$…$$`, which Pandoc and GFM read
//!   as math, and carries only the source those delimiters cannot hold (a
//!   `$`, a blank line, space at an edge) the way [`CommonMark`] does.
//!
//! **CommonMark+Ω carriers** (all valid CommonMark):
//! - **Block:** an HTML comment whose first line names the format and kind and
//!   whose body is the raw text:
//!
//!   ```text
//!   <!-- omega:rst DIRECTIVE
//!   .. note:: raw text, exactly
//!   -->
//!   ```
//!
//!   The body is everything between the header line and the `-->` line,
//!   minus the line break before `-->` (so a raw text ending in a line break
//!   has an empty last body line). Inside a container, every line carries
//!   the container's indentation or prefix, which decoding removes. If the
//!   raw text contains `-->` or a lone CR, the body is base64 (wrapped at
//!   76 columns) and the comment opens with `omega64:` instead.
//! - **Shown block:** an AsciiDoc block that AsciiDoc shows its reader is a
//!   fenced code block of its text, labeled `omega:adoc:KIND`, so that a
//!   rendered view shows it too (`omega_core::shown_in_views`).
//! - **Inline:** a link to `omega:FORMAT:KIND` whose text is the raw text,
//!   escaped as Markdown text, so a Markdown reader still sees it:
//!   `[:ref:\`x\`](omega:rst:INTERPRETED_TEXT)`. If the raw text has a line
//!   break with white space or nothing on a side of it, the target is `omega64:FORMAT:KIND` and the text is base64. (An
//!   inline HTML comment would be invisible, but one at the start of a line
//!   would open an HTML block.)
//! - **Code:** a code span whose value holds a line ending, which a code span
//!   reads as a space (an rST literal wrapped over lines), is an inline
//!   carrier with the format `code` and the kind `INLINE`, base64 since it
//!   has a line break: `[YQpi](omega64:code:INLINE)`.
//! - **Math:** inline, a link with the format `math` and the kind `INLINE`;
//!   the raw text is the LaTeX source (`[x\^2](omega:math:INLINE)`). A
//!   displayed equation is a fenced block labeled `math`, with a fence longer
//!   than any run of backticks in the source; the comment form with the kind
//!   `DISPLAY` is kept for a source that holds a lone CR.
//! - **Annotations** (Ω-native, on the block right after them):
//!   `<!-- omega:level N -->` before an `######` heading gives it level
//!   N > 6; `<!-- omega:enumtype KIND -->` before an ordered list gives it
//!   alphabetic or Roman numbering (`loweralpha`, `upperalpha`,
//!   `lowerroman`, `upperroman`). The Pandoc view writes such a list with its
//!   own markers (`c.`, `iv)`) where they read back as the same list.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use omega_core::{
    Among, Embed, Kind, NodeId, Project, Tree, collapsed, link_key, markdown_loose, rst_loose,
};

use crate::{Flavor, Panache, base64};
use crate::{decode, math_layout};

/// The CommonMark projector.
#[derive(Debug, Default, Clone, Copy)]
pub struct CommonMark;

/// The markers of an ordered list in Pandoc's own letters or Roman
/// numerals, or `None` when they would not read back as that list: a lone
/// `i` starts a Roman list and any other lone letter a lettered one, a
/// capital with a period needs two spaces after it, and numbers have no
/// spelling past `z` or 4999.
fn native_markers(
    kind: &str,
    start: u64,
    count: usize,
    delimiter: &str,
) -> Option<impl Fn(usize) -> String> {
    let spell = |i: usize| decode::enumerator(Some(kind), start.checked_add(i as u64)?);
    let first = format!("{}{delimiter}", spell(0)?);
    spell(count.saturating_sub(1))?;
    let (named, _) = decode::list_numbering(&first)?;
    if named != Some(kind) || decode::list_numbering(&first)?.1 != start {
        return None;
    }
    let capital_period = kind.starts_with("upper") && delimiter == ".";
    let (kind, delimiter) = (kind.to_owned(), delimiter.to_owned());
    Some(move |i: usize| {
        let text = decode::enumerator(Some(&kind), start + i as u64).unwrap_or_default();
        let gap = if capital_period { " " } else { "" };
        format!("{text}{delimiter}{gap}")
    })
}

/// The projector for the flavors that read `$…$` and `$$…$$` as math (Pandoc
/// and GFM). Everything else is spelled as [`CommonMark`] spells it.
#[derive(Debug, Default, Clone, Copy)]
pub struct Pandoc;

/// The format of the text a tree was read from, which says how to read the
/// spacing of its lists.
#[derive(Debug, Clone, Copy)]
enum Source {
    Markdown,
    Rst,
}

fn write(tree: &Tree, source: &str, from: Source, dollars: bool, gfm: bool) -> String {
    let writer = Writer::new(tree, source, from, dollars, gfm);
    let mut lines = writer.blocks(&tree.node(tree.root()).children);
    let headings = writer.headings();
    if !headings.is_empty() {
        lines.extend([String::new(), decode::HEADINGS.to_owned(), String::new()]);
        lines.extend(headings);
        return lines.join("\n") + "\n";
    }
    let mut out = lines.join("\n");
    if !out.is_empty() && !ends_in_unterminated_text(tree, source) {
        out.push('\n');
    }
    out
}

/// Whether the document's last block, in whatever container, is Markdown
/// text restored from another format's view (a locked part, an HTML block, a
/// table) that had no final line ending: it gets none, since a line ending
/// written there would be read as part of the block.
fn ends_in_unterminated_text(tree: &Tree, source: &str) -> bool {
    let mut last = tree.root();
    while matches!(
        tree.node(last).kind,
        Kind::Document
            | Kind::Section { .. }
            | Kind::BlockQuote
            | Kind::BulletList
            | Kind::OrderedList
            | Kind::ListItem
            | Kind::DefinitionList
            | Kind::DefinitionItem
            | Kind::Definition
            | Kind::Admonition
    ) {
        match tree.node(last).children.last() {
            Some(&child) => last = child,
            None => return false,
        }
    }
    matches!(tree.node(last).kind, Kind::Opaque { format: "md", .. })
        && !tree.raw(last, source).ends_with('\n')
}

impl Project for CommonMark {
    fn format(&self) -> &'static str {
        "md"
    }

    fn project(&self, tree: &Tree, source: &str) -> String {
        write(tree, source, Source::Rst, false, false)
    }

    fn project_own(&self, tree: &Tree, source: &str) -> String {
        write(tree, source, Source::Markdown, false, false)
    }
}

impl Project for Pandoc {
    fn format(&self) -> &'static str {
        "md"
    }

    fn project(&self, tree: &Tree, source: &str) -> String {
        write(tree, source, Source::Rst, true, false)
    }

    fn project_own(&self, tree: &Tree, source: &str) -> String {
        write(tree, source, Source::Markdown, true, false)
    }
}

/// The projector for GFM, which reads math too. A displayed equation keeps to
/// what GitHub's renderer holds in one piece (see [`display_body`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Gfm;

impl Project for Gfm {
    fn format(&self) -> &'static str {
        "md"
    }

    fn project(&self, tree: &Tree, source: &str) -> String {
        write(tree, source, Source::Rst, true, true)
    }

    fn project_own(&self, tree: &Tree, source: &str) -> String {
        write(tree, source, Source::Markdown, true, true)
    }
}

/// One row of a tree's meaning.
type Row = (usize, Kind, std::collections::BTreeMap<String, String>);

struct Writer<'t> {
    tree: &'t Tree,
    source: &'t str,
    from: Source,
    /// Write math with `$` delimiters, and escape a literal `$`.
    dollars: bool,
    /// Hold a displayed equation to GFM's rules, not Pandoc's.
    gfm: bool,
    /// How the paragraph or title being written is spelled.
    spelling: RefCell<Spelling>,
    /// How many emphasis and strong nodes hold what is being written.
    depth: Cell<usize>,
    /// The delimiters of the outermost of those, if they were chosen.
    mask: Cell<Option<u8>>,
    /// How many list items hold what is being written.
    items: Cell<usize>,
    /// Whether the inline content being written is a paragraph's.
    paragraph: Cell<bool>,
    /// How deep in nested inline content the writer is.
    nesting: Cell<usize>,
    /// Whether the node being written is right after an emphasis or strong.
    follower: Cell<bool>,
    /// Whether what is being written is a link's text, where no flavor links
    /// a bare address again.
    linked: Cell<bool>,
    /// The block on a list marker's line. A term there could be read with the
    /// marker as a term of a definition list before it.
    opener: Cell<Option<NodeId>>,
    /// Whether a definition list or an admonition may be written in Pandoc's
    /// own syntax.
    native: Cell<bool>,
    /// Whether what is being written is inside a block of the document or of a
    /// section.
    nested: Cell<bool>,
    /// Whether what is being written is a table cell's, where a line starts no
    /// block and a pipe ends the cell.
    in_cell: Cell<bool>,
    /// Whether the document has a table.
    tables: bool,
    /// Whether the link just written is a name in brackets and nothing more,
    /// which a bracket after it would change.
    shortcut: Cell<bool>,
    /// Whether what is being written is an image that is a whole paragraph, in
    /// Pandoc's Markdown.
    alone: Cell<bool>,
    /// The paragraph that a checkbox will stand before.
    boxed: Cell<Option<NodeId>>,
}

/// The choices of spelling that leave a document's meaning alone and are made
/// differently only where the default spelling is read otherwise.
#[derive(Debug, Default, Clone)]
struct Spelling {
    /// A continuation line that would open a block is indented four columns,
    /// where no block can start.
    indent: bool,
    /// For an outermost emphasis or strong: which depths of what it holds
    /// (bits 0 to 3, bit 0 being itself) are written with underscores, and
    /// whether ([`SWAP`]) one right after another takes the other delimiter.
    underscores: Vec<(NodeId, u8)>,
}

/// One change to a [`Spelling`].
#[derive(Clone, Copy)]
enum Choice {
    Indent,
    /// One pattern of underscores for every node that may need one.
    All(u8),
    Underscores(NodeId, u8),
}

/// The delimiter patterns tried for one, the likeliest first: underscores
/// for the inner one, for the outer one, then alternating, then the rest.
const MASKS: [u8; 15] = [2, 1, 10, 5, 4, 6, 3, 7, 8, 9, 11, 12, 13, 14, 15];

/// The bit of a pattern that tells apart two nodes side by side.
const SWAP: u8 = 16;

impl<'t> Writer<'t> {
    fn new(tree: &'t Tree, source: &'t str, from: Source, dollars: bool, gfm: bool) -> Self {
        Self {
            tree,
            source,
            from,
            dollars,
            gfm,
            spelling: RefCell::default(),
            depth: Cell::new(0),
            mask: Cell::new(None),
            items: Cell::new(0),
            paragraph: Cell::new(false),
            nesting: Cell::new(0),
            follower: Cell::new(false),
            linked: Cell::new(false),
            opener: Cell::new(None),
            native: Cell::new(!gfm && dollars),
            nested: Cell::new(false),
            in_cell: Cell::new(false),
            shortcut: Cell::new(false),
            alone: Cell::new(false),
            boxed: Cell::new(None),
            tables: tree
                .preorder()
                .iter()
                .any(|&n| tree.node(n).kind == Kind::Table),
        }
    }

    /// Whether the flavor is Pandoc's, which has definition lists.
    fn pandoc(&self) -> bool {
        self.dollars && !self.gfm
    }

    fn attr(&self, id: NodeId, key: &str) -> Option<&str> {
        self.tree.node(id).attrs.get(key).map(String::as_str)
    }

    /// Whether `next` can follow `previous` in an item with no blank line
    /// between them and still be read as a block of its own.
    fn joins(&self, before: NodeId, next: NodeId) -> bool {
        let previous = &self.tree.node(before).kind;
        let id = next;
        let next = self.tree.node(id);
        if self.has_definitions(before) || next.kind == Kind::DefinitionList {
            return false;
        }
        if self.has(before, &Kind::Admonition) || next.kind == Kind::Admonition {
            return false;
        }
        // A line after a table can be one more row of it, and the parser takes
        // some that open with a container for something else.
        if self.has(before, &Kind::Table) || self.has(id, &Kind::Table) {
            return false;
        }
        // Ω's carriers of blocks and Markdown's own comments are HTML
        // comments, which may stand against what is before and after them.
        let comment = |id: NodeId| {
            matches!(&self.tree.node(id).kind, Kind::Opaque { format, .. }
                if *format != "md" || self.tree.raw(id, self.source).starts_with("<!--"))
        };
        // To Pandoc a comment right after text is part of the text, and Ω's
        // reader takes one after code in a list item for a paragraph where a
        // list came before the code.
        let shown = |id: NodeId| {
            matches!(&self.tree.node(id).kind, Kind::Opaque { format, kind }
                if omega_core::shown_in_views(format, kind, &self.tree.raw(id, self.source)))
        };
        if self.dollars && !self.gfm && comment(id) && !shown(id) {
            return comment(before) && !shown(before);
        }
        if comment(id) || (next.kind == Kind::Paragraph && comment(before)) {
            return true;
        }
        // Other Markdown text, such as an HTML block, may run on to the next
        // blank line.
        if matches!(previous, Kind::Opaque { .. }) {
            return false;
        }
        let listed = matches!(previous, Kind::BulletList | Kind::OrderedList);
        match next.kind {
            Kind::CodeBlock => true,
            Kind::Paragraph => *previous == Kind::CodeBlock,
            // Pandoc wants a blank line before a quote.
            Kind::BlockQuote => *previous != Kind::BlockQuote && !self.pandoc(),
            // An empty first item, or a number other than 1, doesn't begin a
            // list in the middle of a paragraph.
            Kind::BulletList | Kind::OrderedList => {
                !listed
                    && next
                        .children
                        .first()
                        .is_some_and(|&c| !self.tree.node(c).children.is_empty())
                    && next.attrs.get("start").is_none_or(|s| s == "1")
            }
            _ => false,
        }
    }

    /// Block children as lines, one blank line between blocks.
    fn blocks(&self, children: &[NodeId]) -> Vec<String> {
        self.blocks_spaced(children, false)
    }

    /// [`Writer::blocks`], for a tight list's item without the blank lines it
    /// can do without.
    fn blocks_spaced(&self, children: &[NodeId], tight: bool) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut previous: Option<&Kind> = None;
        let mut alternate = false;
        let mut before = None;
        for &child in children {
            let kind = &self.tree.node(child).kind;
            if *kind == Kind::Title {
                continue;
            }
            // Two adjacent lists of one kind would merge: alternate markers.
            // A marked bullet list is one that the next would join.
            let same_list = matches!(kind, Kind::BulletList | Kind::OrderedList)
                && (previous == Some(kind)
                    || (*kind == Kind::BulletList && previous == Some(&Kind::DefinitionList)));
            alternate = same_list && !alternate;
            // Authors write definitions as one block.
            let run = *kind == Kind::LinkDefinition && previous == Some(kind);
            if !out.is_empty() && !run && !(tight && before.is_some_and(|b| self.joins(b, child))) {
                out.push(String::new());
            }
            if *kind == Kind::DefinitionList && previous == Some(kind) && self.pandoc() {
                // Two of Pandoc's lists side by side would be one.
                out.extend([decode::DEFINITIONS.to_owned(), String::new()]);
            }
            let mut lines = self.block(child, alternate);
            if self.pandoc() && *kind == Kind::Paragraph && self.tables {
                escape_caption(&mut lines);
            }
            out.extend(lines);
            previous = Some(kind);
            before = Some(child);
        }
        out
    }

    fn block(&self, id: NodeId, alternate: bool) -> Vec<String> {
        let section = matches!(self.tree.node(id).kind, Kind::Section { .. });
        if self.nested.get() || section {
            return self.block_lines(id, alternate);
        }
        self.nested.set(true);
        let mut lines = self.block_lines(id, alternate);
        // Ω's reader takes some blocks for something else inside Pandoc's
        // definitions and divs inside other containers.
        let own = self.has_definitions(id) || self.has(id, &Kind::Admonition);
        if self.native.get() && own && !self.reads_back(id, &lines) {
            self.native.set(false);
            lines = self.block_lines(id, alternate);
            self.native.set(true);
        }
        self.nested.set(false);
        lines
    }

    fn has_definitions(&self, id: NodeId) -> bool {
        self.has(id, &Kind::DefinitionList)
    }

    /// Whether `id` is of the kind `kind` or holds a node that is.
    fn has(&self, id: NodeId, kind: &Kind) -> bool {
        let node = self.tree.node(id);
        node.kind == *kind || node.children.iter().any(|&c| self.has(c, kind))
    }

    /// Whether `lines` are read, as Pandoc Markdown, as the block `id`. They
    /// are read after another block, since a document's first lines can be a
    /// title block.
    fn reads_back(&self, id: NodeId, lines: &[String]) -> bool {
        let text = format!("x\n\n{}\n", lines.join("\n"));
        let tree = self.read(Flavor::Pandoc, &text);
        matches!(tree.node(tree.root()).children[..], [_, only]
            if tree.semantic_subtree(&text, only) == self.tree.semantic_subtree(self.source, id))
    }

    fn block_lines(&self, id: NodeId, alternate: bool) -> Vec<String> {
        let node = self.tree.node(id);
        match &node.kind {
            Kind::Section { level } => self.section(id, *level),
            Kind::Paragraph => self.respell(id, || self.paragraph_lines(id), |l| l.join("\n")),
            Kind::BlockQuote => {
                let lines: Vec<String> = self
                    .blocks(&node.children)
                    .into_iter()
                    .map(|l| {
                        if l.is_empty() {
                            ">".to_owned()
                        } else {
                            format!("> {l}")
                        }
                    })
                    .collect();
                // A quote with nothing in it is still a quote.
                if lines.is_empty() {
                    vec![">".to_owned()]
                } else {
                    lines
                }
            }
            Kind::BulletList => self.list(id, |_| if alternate { "*" } else { "-" }.to_owned()),
            Kind::OrderedList => {
                let start: u64 = self
                    .attr(id, "start")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1);
                let delimiter = if alternate { ")" } else { "." };
                let kind = self.attr(id, "enumtype");
                let count = self.tree.node(id).children.len();
                // Pandoc numbers in letters and Roman numerals as written
                // when every marker reads back as the list's own numbering;
                // otherwise, and in the flavors without such lists, the
                // numbering travels in an annotation over decimal markers.
                if let Some(kind) = kind
                    && self.dollars
                    && !self.gfm
                    && let Some(marker) = native_markers(kind, start, count, delimiter)
                {
                    return self.list(id, marker);
                }
                let mut out = Vec::new();
                if let Some(kind) = kind {
                    // A blank line after it, so it reads as its own block.
                    out.push(format!("<!-- omega:enumtype {kind} -->"));
                    out.push(String::new());
                }
                out.extend(self.list(id, |i| format!("{}{delimiter}", start + i as u64)));
                out
            }
            Kind::DefinitionList => self
                .native_definitions(id)
                .unwrap_or_else(|| self.marked_list(id)),
            Kind::Admonition => self.admonition(id),
            Kind::Table if self.dollars => self.pipe_table(id),
            Kind::Table => {
                // CommonMark has no tables: GFM's, under a comment that says so.
                let gfm = Writer::new(self.tree, self.source, self.from, true, true);
                let mut out = vec![decode::TABLE.to_owned(), String::new()];
                out.extend(gfm.pipe_table(id));
                out
            }
            Kind::ListItem => self.blocks(&node.children),
            Kind::CodeBlock => self.code_block(id),
            Kind::ThematicBreak => vec!["---".to_owned()],
            Kind::LinkDefinition => self.link_definition(id),
            Kind::Math => self.math_block(id),
            Kind::Opaque { format, kind } => self.opaque_block(id, format, kind),
            // Until a view has its own verbatim block for it, a locked
            // block's text travels like any other opaque block's.
            Kind::Locked { format } => self.opaque_block(id, format, "LOCKED"),
            // Inline kinds shouldn't appear as blocks; keep their text.
            _ => self.inline(id).lines().map(str::to_owned).collect(),
        }
    }

    fn section(&self, id: NodeId, level: usize) -> Vec<String> {
        let node = self.tree.node(id);
        let title = node
            .children
            .iter()
            .find(|&&c| self.tree.node(c).kind == Kind::Title)
            .map(|&t| {
                let render = || {
                    let text = self.inlines(&self.tree.node(t).children);
                    text.split('\n').map(str::to_owned).collect()
                };
                // Read back as a heading of the same form as the one written.
                let document = |lines: &[String]| {
                    if lines.len() > 1 && level <= 2 {
                        format!("{}\n===\n", lines.join("\n"))
                    } else {
                        format!("# {}\n", self.keep_hashes(lines.join(" ")))
                    }
                };
                self.respell(t, render, document).join("\n")
            })
            .unwrap_or_default();
        let mut out = Vec::new();
        if title.contains('\n') && level <= 2 {
            // A multi-line title fits only a setext heading.
            let width = title.lines().map(str::len).max().unwrap_or(1).max(3);
            out.extend(title.lines().map(str::to_owned));
            out.push(if level == 1 { "=" } else { "-" }.repeat(width));
        } else {
            let title = self.keep_hashes(title.replace('\n', " "));
            if level > 6 {
                out.push(format!("<!-- omega:level {level} -->"));
            }
            let marks = "#".repeat(level.min(6));
            out.push(if title.is_empty() {
                marks
            } else {
                format!("{marks} {title}")
            });
        }
        let body = self.blocks(&node.children);
        if !body.is_empty() {
            out.push(String::new());
            out.extend(body);
        }
        out
    }

    fn paragraph_lines(&self, id: NodeId) -> Vec<String> {
        let was = self.paragraph.replace(true);
        let children = &self.tree.node(id).children;
        // To Pandoc an image alone is a figure, which shows its text, unless
        // something follows it: a space that doesn't break, as its manual says.
        let alone = matches!(children[..], [only] if self.tree.node(only).kind == Kind::Image)
            && self.pandoc()
            && self.boxed.get() != Some(id);
        self.alone.set(alone);
        let mut text = self.inlines(children);
        if self.alone.replace(false)
            && text.ends_with([')', ']', '}'])
            && self.attr(children[0], "alt").is_some()
            && self.attr(children[0], "caption").is_none()
        {
            text.push_str("\\ ");
        }
        self.paragraph.set(was);
        let indent = self.spelling.borrow().indent;
        text.lines()
            .enumerate()
            .map(|(i, line)| {
                if indent && i > 0 && opens_in_paragraph(line) {
                    format!("    {line}")
                } else if indent && i == 0 && line.starts_with("<") && opens_in_paragraph(line) {
                    // One space ends an HTML construct Pandoc reads as a
                    // block (a comment) when it starts the line; four would
                    // make code.
                    format!(" {line}")
                } else {
                    line.to_owned()
                }
            })
            .collect()
    }

    /// The lines of a paragraph or title (`id`), in the default spelling if
    /// that is read back as `id` means. Where it can be misread (emphasis in
    /// or against emphasis, a line that looks like the start of a block) it is
    /// read, with `document` making a Markdown text of the lines, and other
    /// spellings are tried one change at a time. One is kept if it brings back
    /// everything, or more from one end of the block and no less from the
    /// other.
    fn respell(
        &self,
        id: NodeId,
        render: impl Fn() -> Vec<String>,
        document: impl Fn(&[String]) -> String,
    ) -> Vec<String> {
        let outer = self.spelling.take();
        let mut lines = render();
        let crowded = self.crowded(id);
        if !crowded.is_empty() || lines.iter().any(|l| opens_in_paragraph(l)) {
            let mut want = self.tree.semantic_subtree(self.source, id);
            // A term is read here as the paragraph that its line would be.
            if matches!(want[0].1, Kind::Term | Kind::Classifier) {
                want[0].1 = Kind::Paragraph;
            }
            let mut best = self.agreement(&want, &document(&lines));
            let mut kept = Spelling::default();
            let patterns = || MASKS.into_iter().chain(MASKS.map(|m| m | SWAP));
            let all = patterns().filter(|_| !crowded.is_empty()).map(Choice::All);
            let each = crowded
                .iter()
                .flat_map(|&n| patterns().map(move |m| Choice::Underscores(n, m)));
            // Each choice costs a reading of the block, so a long block with
            // much that stays misread gets fewer.
            let bytes: usize = lines.iter().map(String::len).sum();
            let tries = 64 + 1_000_000 / (bytes + 1);
            for choice in [Choice::Indent]
                .into_iter()
                .chain(all)
                .chain(each)
                .take(tries)
            {
                if best.0 == want.len() {
                    break;
                }
                let mut trial = kept.clone();
                match choice {
                    Choice::Indent => trial.indent = true,
                    Choice::All(mask) => {
                        trial.underscores = crowded.iter().map(|&n| (n, mask)).collect();
                    }
                    Choice::Underscores(node, mask) => {
                        trial.underscores.retain(|&(n, _)| n != node);
                        trial.underscores.push((node, mask));
                    }
                }
                *self.spelling.borrow_mut() = trial.clone();
                let spelled = render();
                if spelled == lines {
                    continue;
                }
                let found = self.agreement(&want, &document(&spelled));
                let whole = found.0 == want.len();
                if whole || (found != best && found.0 >= best.0 && found.1 >= best.1) {
                    (best, kept, lines) = (found, trial, spelled);
                }
            }
        }
        *self.spelling.borrow_mut() = outer;
        lines
    }

    /// `text`, a part of the view, as Ω reads it there.
    fn read(&self, flavor: Flavor, text: &str) -> Tree {
        let mut names = self.tree.link_names();
        for id in self.tree.preorder() {
            names.extend(self.attr(id, "reference").map(str::to_owned));
        }
        let embedder = &Panache::new(flavor);
        Among { embedder, names }.embed(text)
    }

    /// How much of `want` the Markdown text `document` reads back as: how many
    /// rows agree from the start and from the end, both `want.len()` if all do.
    fn agreement(&self, want: &[Row], document: &str) -> (usize, usize) {
        let tree = self.read(self.flavor(), document);
        // The block itself: a title is inside its section, and a cell in the
        // first row of its table.
        let mut at = tree.root();
        loop {
            let [only] = tree.node(at).children[..] else {
                return (0, 0);
            };
            at = only;
            if tree.node(at).kind == Kind::Table {
                at = tree.node(tree.node(at).children[0]).children[0];
            }
            if !matches!(tree.node(at).kind, Kind::Section { .. }) {
                break;
            }
        }
        let got = tree.semantic_subtree(document, at);
        if got == want {
            return (want.len(), want.len());
        }
        let start = want.iter().zip(&got).take_while(|(a, b)| a == b).count();
        let end = want
            .iter()
            .rev()
            .zip(got.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        (start.min(want.len() - 1), end.min(want.len() - 1))
    }

    /// The emphasis and strong nodes under `id`, outside any other, whose
    /// delimiters can run into another's: those that hold one, and those right
    /// after one.
    fn crowded(&self, id: NodeId) -> Vec<NodeId> {
        let emphasis = |n: NodeId| matches!(self.tree.node(n).kind, Kind::Emphasis | Kind::Strong);
        let mut out: Vec<NodeId> = Vec::new();
        let mut stack = vec![(id, None)];
        while let Some((n, holder)) = stack.pop() {
            let children = &self.tree.node(n).children;
            if holder.is_none() {
                let after = children
                    .windows(2)
                    .filter(|w| emphasis(w[0]) && emphasis(w[1]));
                out.extend(after.map(|w| w[1]));
            }
            let holder: Option<NodeId> = match holder {
                Some(outer) if emphasis(n) => {
                    if !out.contains(&outer) {
                        out.push(outer);
                    }
                    holder
                }
                None if emphasis(n) => Some(n),
                _ => holder,
            };
            stack.extend(children.iter().rev().map(|&c| (c, holder)));
        }
        out
    }

    /// An ATX heading's text with its final `#` escaped where the run of them
    /// would be read as a closing sequence, which is not part of the heading.
    /// CommonMark and GFM want a space before the run; Pandoc does not.
    fn keep_hashes(&self, mut title: String) -> String {
        let before = title.trim_end_matches('#');
        let mut run = title.len() - before.len();
        // A backslash before the run escapes its first `#`.
        let escaped = (before.len() - before.trim_end_matches('\\').len()) % 2 == 1;
        if escaped {
            run = run.saturating_sub(1);
        }
        let pandoc = self.dollars && !self.gfm;
        let spaced = !escaped && (before.is_empty() || before.ends_with([' ', '\t']));
        if run > 0 && (pandoc || spaced) {
            title.insert(title.len() - 1, '\\');
        }
        title
    }

    fn list(&self, id: NodeId, marker: impl Fn(usize) -> String) -> Vec<String> {
        let items = &self.tree.node(id).children;
        // What the source says (README, "A list's spacing across views").
        let tight = !match self.from {
            Source::Rst => rst_loose(self.tree, self.source, id),
            Source::Markdown => markdown_loose(self.tree, self.source, id),
        };
        let mut out = Vec::new();
        for (i, &item) in items.iter().enumerate() {
            if i > 0 && !tight {
                out.push(String::new());
            }
            let marker = marker(i);
            let indent = " ".repeat(marker.len() + 1);
            let children = &self.tree.node(item).children;
            // An item's first block starts on the marker's line, a block
            // carrier included (CommonMark starts an HTML block there).
            self.items.set(self.items.get() + 1);
            self.opener.set(children.first().copied());
            if self.attr(item, "task").is_some() {
                self.boxed.set(children.first().copied());
            }
            let mut lines = self.blocks_spaced(children, tight);
            self.items.set(self.items.get() - 1);
            if let Some(state) = self.attr(item, "task") {
                let checkbox = if state == "done" { "[x]" } else { "[ ]" };
                match lines.first_mut() {
                    // Text that begins with a space has its separator.
                    Some(first) if first.starts_with([' ', '\t']) => first.insert_str(0, checkbox),
                    Some(first) => *first = format!("{checkbox} {first}"),
                    None => lines.push(checkbox.to_owned()),
                }
            }
            if lines.is_empty() {
                out.push(marker.trim_end().to_owned());
                continue;
            }
            for (k, line) in lines.into_iter().enumerate() {
                out.push(if k == 0 {
                    format!("{marker} {line}")
                } else if line.is_empty() {
                    line
                } else {
                    format!("{indent}{line}")
                });
            }
        }
        out
    }

    /// The terms of a definition list's item on their lines, with their
    /// classifiers, and the blocks of each definition.
    fn definition_item(&self, item: NodeId) -> (Vec<String>, Vec<Vec<String>>) {
        let mut terms: Vec<String> = Vec::new();
        let mut definitions = Vec::new();
        for &part in &self.tree.node(item).children {
            match self.tree.node(part).kind {
                Kind::Term | Kind::Classifier => {
                    let render = || {
                        let was = self.paragraph.replace(true);
                        let text = self.inlines(&self.tree.node(part).children);
                        self.paragraph.set(was);
                        vec![text.replace('\n', " ")]
                    };
                    let line = self.respell(part, render, |l| l.join("\n")).join(" ");
                    match terms.last_mut() {
                        Some(term) if self.tree.node(part).kind == Kind::Classifier => {
                            term.push_str(decode::CLASSIFIER.0);
                            term.push_str(decode::CLASSIFIER.1);
                            term.push_str(&line);
                        }
                        _ => terms.push(line),
                    }
                }
                _ => definitions.push(self.blocks(&self.tree.node(part).children)),
            }
        }
        (terms, definitions)
    }

    /// A definition list in Pandoc's syntax, if the flavor has it and Ω's
    /// reader reads it back as the same list (README, "Definition lists").
    fn native_definitions(&self, id: NodeId) -> Option<Vec<String>> {
        if !self.native.get() || self.opener.get() == Some(id) {
            return None;
        }
        let lines = self.pandoc_list(id);
        self.reads_back(id, &lines).then_some(lines)
    }

    fn pandoc_list(&self, id: NodeId) -> Vec<String> {
        let mut out = Vec::new();
        for &item in &self.tree.node(id).children {
            let (terms, definitions) = self.definition_item(item);
            if !out.is_empty() {
                out.push(String::new());
            }
            out.push(terms.join(&[decode::TERM.0, decode::TERM.1].concat()));
            if definitions.is_empty() {
                out.push(format!(":   {}", decode::NO_DEFINITION));
            }
            // Pandoc runs the paragraphs of a tight definition together.
            let loose = self.tree.node(item).children.iter().any(|&part| {
                let node = self.tree.node(part);
                let paragraphs = node
                    .children
                    .iter()
                    .filter(|&&c| self.tree.node(c).kind == Kind::Paragraph);
                node.kind == Kind::Definition && paragraphs.count() > 1
            });
            for (n, blocks) in definitions.into_iter().enumerate() {
                if n > 0 || loose {
                    out.push(String::new());
                }
                if blocks.is_empty() {
                    out.push(":".to_owned());
                }
                out.extend(blocks.into_iter().enumerate().map(|(k, line)| {
                    if k == 0 {
                        format!(":   {line}")
                    } else if line.is_empty() {
                        line
                    } else {
                        format!("    {line}")
                    }
                }));
            }
        }
        out
    }

    /// A pipe table (README, "Tables").
    fn pipe_table(&self, id: NodeId) -> Vec<String> {
        let rows = &self.tree.node(id).children;
        let mut out: Vec<String> = Vec::new();
        for (n, &row) in rows.iter().enumerate() {
            let cells = &self.tree.node(row).children;
            let mut line = String::from("|");
            for &cell in cells {
                let text = self.cell(cell);
                line.push_str(&if text.is_empty() {
                    "  |".to_owned()
                } else {
                    format!(" {text} |")
                });
            }
            out.push(line);
            if n == 0 {
                let align = self.attr(id, "align").unwrap_or_default();
                let mut align = align.split(' ');
                let mut rule = String::from("|");
                for _ in cells {
                    rule.push_str(match align.next() {
                        Some("left") => ":--|",
                        Some("center") => ":-:|",
                        Some("right") => "--:|",
                        _ => "---|",
                    });
                }
                out.push(rule);
            }
        }
        out
    }

    /// A table cell's content, on one line, with the pipes in it escaped.
    fn cell(&self, id: NodeId) -> String {
        let was = self.in_cell.replace(true);
        let render = || {
            vec![
                self.inlines(&self.tree.node(id).children)
                    .replace('\n', " "),
            ]
        };
        let document = |lines: &[String]| format!("| {} |\n|---|\n| x |\n", lines.join(" "));
        let text = self.respell(id, render, document).join(" ");
        self.in_cell.set(was);
        text
    }

    /// `text`, spelled as Markdown, with a backslash before each pipe that has
    /// none, in a table cell.
    fn pipes(&self, text: String) -> String {
        if !self.in_cell.get() || !text.contains('|') {
            return text;
        }
        let mut out = String::with_capacity(text.len() + 4);
        let mut slashes = 0_usize;
        for c in text.chars() {
            if c == '|' && slashes.is_multiple_of(2) {
                out.push('\\');
            }
            slashes = if c == '\\' { slashes + 1 } else { 0 };
            out.push(c);
        }
        out
    }

    /// An admonition: Pandoc's div, GitHub's alert, or a quote under an
    /// `omega:admonition` comment (README, "Admonitions").
    fn admonition(&self, id: NodeId) -> Vec<String> {
        let children = &self.tree.node(id).children;
        let title = |c: &&NodeId| self.tree.node(**c).kind == Kind::AdmonitionTitle;
        let title = children.first().filter(title).copied();
        let blocks = &children[usize::from(title.is_some())..];
        let kind = self.attr(id, "kind");
        // GitHub shows an alert only where nothing holds it.
        let top = self.tree.parent(id).is_none_or(|p| {
            matches!(
                self.tree.node(p).kind,
                Kind::Document | Kind::Section { .. }
            )
        });
        let name = kind.map(omega_core::admonition_name);
        if self.native.get() {
            let body = self.blocks(blocks);
            let mut out = vec!["::: title".to_owned()];
            out.push(match title {
                Some(title) => self.admonition_title(title, false),
                None => name.unwrap_or_default(),
            });
            out.extend([":::".to_owned(), String::new()]);
            out.extend(body);
            // The fences of what a div holds are shorter than its own.
            let colons = |line: &String| line.len() - line.trim_start_matches(':').len();
            let fence = ":".repeat(out.iter().map(colons).max().unwrap_or(0).max(3) + 1);
            out.insert(0, format!("{fence} {}", kind.unwrap_or("admonition")));
            out.push(fence);
            return out;
        }
        let mut quoted = Vec::new();
        let alert = decode::alert(kind);
        let own = title.is_none() && decode::alert_kind(alert) == kind;
        if self.gfm && top {
            quoted.push(alert.to_owned());
        }
        if !(self.gfm && top && own) {
            quoted.push(match title {
                Some(title) => self.admonition_title(title, true),
                None => format!("**{}**", name.unwrap_or_default()),
            });
            quoted.push(String::new());
        } else if !matches!(
            blocks.first().map(|&c| &self.tree.node(c).kind),
            Some(Kind::Paragraph)
        ) {
            quoted.push(String::new());
        }
        let marked = !(self.gfm && top && own);
        quoted.extend(self.blocks(blocks));
        let quoted = quoted.into_iter().map(|line| match line.is_empty() {
            true => ">".to_owned(),
            false => format!("> {line}"),
        });
        if marked {
            [decode::admonition_mark(kind), String::new()]
                .into_iter()
                .chain(quoted)
                .collect()
        } else {
            quoted.collect()
        }
    }

    /// The title `id` on its line, all of it bold or as it is. It is spelled as
    /// the paragraph it is in the view.
    fn admonition_title(&self, id: NodeId, bold: bool) -> String {
        let node = self.tree.node(id);
        let mut tree = Tree::new(self.source.len());
        tree.set_heading_names(self.tree.link_names());
        let paragraph = tree.push(tree.root(), Kind::Paragraph, node.spans.clone());
        let holder = if bold {
            tree.push(paragraph, Kind::Strong, node.spans.clone())
        } else {
            paragraph
        };
        let mut stack: Vec<_> = node.children.iter().rev().map(|&c| (c, holder)).collect();
        while let Some((from, parent)) = stack.pop() {
            let node = self.tree.node(from);
            let new = tree.push(parent, node.kind.clone(), node.spans.clone());
            for (key, value) in &node.attrs {
                tree.set_attr(new, key, value.clone());
            }
            stack.extend(node.children.iter().rev().map(|&c| (c, new)));
        }
        let writer = Writer::new(&tree, self.source, self.from, self.dollars, self.gfm);
        let render = || {
            writer.paragraph.set(true);
            let text = writer.inlines(&writer.tree.node(paragraph).children);
            vec![text.replace('\n', " ")]
        };
        writer
            .respell(paragraph, render, |lines| lines.join("\n"))
            .join(" ")
    }

    /// The bullet list that stands for a definition list in CommonMark and
    /// GFM, and in Pandoc where its own syntax won't do, under an `omega:definitions` comment: each item its terms, a hard
    /// break between them, then its definitions' blocks.
    fn marked_list(&self, id: NodeId) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for &item in &self.tree.node(id).children {
            self.items.set(self.items.get() + 1);
            let (terms, definitions) = self.definition_item(item);
            self.items.set(self.items.get() - 1);
            let terms = terms.join("\\\n");
            let mut lines: Vec<String> = terms.split('\n').map(str::to_owned).collect();
            for (n, blocks) in definitions.into_iter().enumerate() {
                if n > 0 || blocks.is_empty() {
                    lines.extend([String::new(), decode::DEFINITION.to_owned()]);
                }
                if !blocks.is_empty() {
                    lines.push(String::new());
                    lines.extend(blocks);
                }
            }
            if !out.is_empty() {
                out.push(String::new());
            }
            out.extend(lines.into_iter().enumerate().map(|(k, line)| {
                if k == 0 {
                    format!("- {line}")
                } else if line.is_empty() {
                    line
                } else {
                    format!("  {line}")
                }
            }));
        }
        out.splice(0..0, [decode::DEFINITIONS.to_owned(), String::new()]);
        out
    }

    fn code_block(&self, id: NodeId) -> Vec<String> {
        let value = self.attr(id, "value").unwrap_or("");
        let language = self.attr(id, "language");
        let info = self
            .attr(id, "info")
            .filter(|info| omega_core::info_names(info, language))
            .or(language)
            .unwrap_or("");
        // A backtick fence's info string can't hold a backtick.
        let mark = if info.contains('`') { '~' } else { '`' };
        let longest = longest_run(value, mark);
        let fence = mark.to_string().repeat(longest.max(2) + 1);
        let mut out = vec![format!("{fence}{info}")];
        out.extend(
            value
                .strip_suffix('\n')
                .unwrap_or(value)
                .split('\n')
                .map(str::to_owned),
        );
        if value.is_empty() {
            out.pop();
        }
        out.push(fence);
        out
    }

    fn opaque_block(&self, id: NodeId, format: &str, kind: &str) -> Vec<String> {
        let raw = self.tree.raw(id, self.source);
        if format == "md" {
            // A `\r` before the final `\n` stays on its line, so writing the
            // line back restores a CRLF ending.
            let raw = raw.strip_suffix('\n').unwrap_or(&raw);
            return raw.split('\n').map(str::to_owned).collect();
        }
        omega_core::shown_in_views(format, kind, &raw)
            .then(|| shown_block(format, kind, &raw))
            .flatten()
            .unwrap_or_else(|| block_carrier(format, kind, &raw))
    }

    /// Text as Markdown: escaped, and where the flavor has markup of its
    /// own, `$` where it would open math, `:` where it would open a GFM emoji
    /// or a bare address that GFM links, and `@` where it would open a Pandoc
    /// citation.
    fn text(&self, value: &str, at_line_start: bool) -> String {
        let mut out = escape(value, at_line_start);
        if self.dollars {
            out = out.replace('$', "\\$");
            out = if self.gfm {
                let out = escape_where(&out, ':', opens_emoji);
                if self.linked.get() {
                    out
                } else {
                    escape_where(&out, ':', opens_address)
                }
            } else {
                escape_where(&out, '@', opens_citation)
            };
        }
        self.pipes(out)
    }

    /// Inline children as text (may contain line breaks). Text is escaped one
    /// node at a time, so what two neighbours would spell together is handled
    /// here.
    fn inlines(&self, children: &[NodeId]) -> String {
        self.nesting.set(self.nesting.get() + 1);
        // Only a paragraph's own text starts its lines.
        let lists = self.dollars && !self.gfm && self.paragraph.get() && self.nesting.get() == 1;
        let mut out = String::new();
        // Where the latest node other than text started, if it is the latest
        // node written.
        let mut markup: Option<usize> = None;
        let mut shortcut = false;
        for (i, &child) in children.iter().enumerate() {
            let at_line_start = out.is_empty() || out.ends_with('\n');
            if self.tree.node(child).kind == Kind::Text {
                let value = self.attr(child, "value").unwrap_or("");
                let mut text = self.text(value, at_line_start && !self.in_cell.get());
                if text.is_empty() {
                    continue;
                }
                // A space or tab at an edge of a line or of emphasis would be
                // read as layout: a character reference is text.
                if !self.linked.get() {
                    let ends = children
                        .get(i + 1)
                        .is_none_or(|&next| self.tree.node(next).kind == Kind::HardBreak);
                    text = reference_edges(&text, at_line_start, ends);
                }
                if lists {
                    let start = LineStart {
                        text: at_line_start,
                        first: out.is_empty(),
                        in_item: self.items.get() > 0,
                        followed: i + 1 < children.len(),
                    };
                    text = escape_markers(&text, start);
                }
                if let Some(start) = markup.take()
                    // The parser takes `[a]{…}` for text where it has no
                    // spans.
                    && (self.would_join(&out, start, &text)
                        || (shortcut && text.starts_with('{')))
                {
                    out.push('\\');
                }
                out.push_str(&text);
                continue;
            }
            self.follower.set(
                i > 0 && {
                    let before = &self.tree.node(children[i - 1]).kind;
                    matches!(before, Kind::Emphasis | Kind::Strong)
                },
            );
            let piece = if self.tree.node(child).kind == Kind::Math {
                // A closing `$` followed by a digit doesn't close.
                let digit_next = children.get(i + 1).is_some_and(|&n| {
                    self.attr(n, "value")
                        .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
                });
                self.math_inline(child, digit_next)
            } else {
                self.inline(child)
            };
            // A name in brackets before a bracket would be a link's text.
            let after_shortcut = std::mem::replace(&mut shortcut, self.shortcut.take());
            if after_shortcut && markup.is_some() && piece.starts_with('[') {
                out.push_str("[]");
            }
            // Text ending in `!` before a bracket would spell an image.
            if markup.is_none() && piece.starts_with('[') && out.ends_with('!') {
                out.insert(out.len() - 1, '\\');
            }
            markup = Some(out.len());
            out.push_str(&piece);
        }
        self.nesting.set(self.nesting.get() - 1);
        out
    }

    /// Emphasis or strong, in the delimiters chosen for the nest it is in.
    fn emphasis(&self, id: NodeId) -> String {
        let node = self.tree.node(id);
        let strong = node.kind == Kind::Strong;
        let depth = self.depth.get();
        let outer = self.mask.get();
        let follower = self.follower.take();
        if depth == 0 {
            let spelling = self.spelling.borrow();
            let chosen = spelling.underscores.iter().find(|&&(n, _)| n == id);
            self.mask.set(chosen.map(|&(_, mask)| mask));
        }
        self.depth.set(depth + 1);
        let width = if strong { 2 } else { 1 };
        let out = match (self.mask.get(), &node.children[..]) {
            (Some(mask), children) => {
                let swap = follower && mask & SWAP != 0;
                let mark = if (mask >> (depth % 4) & 1 == 1) != swap {
                    "_"
                } else {
                    "*"
                };
                let mark = mark.repeat(width);
                format!("{mark}{}{mark}", self.inlines(children))
            }
            // Emphasis that holds only emphasis would print `**…**`, which
            // reads as strong; the inner one takes underscores (`*_a_*`).
            (None, &[only]) if !strong && self.tree.node(only).kind == Kind::Emphasis => {
                format!("*_{}_*", self.inlines(&self.tree.node(only).children))
            }
            (None, children) => {
                let mark = "*".repeat(width);
                format!("{mark}{}{mark}", self.inlines(children))
            }
        };
        self.depth.set(depth);
        self.mask.set(outer);
        out
    }

    /// Whether `text`, written right after the markup that starts at byte
    /// `start` of `out`, would be read as part of it.
    fn would_join(&self, out: &str, start: usize, text: &str) -> bool {
        let line_start = start == 0 || out[..start].ends_with('\n');
        match text.chars().next() {
            // `[a](…` is a link, and `[a]:` at a line's start a definition.
            Some('(') => out.ends_with(']'),
            // A label holding a bracket makes no definition.
            Some(':') => {
                let label = out[start..]
                    .strip_prefix('[')
                    .and_then(|l| l.strip_suffix(']'));
                line_start && label.is_some_and(|l| !l.contains('['))
            }
            // Pandoc reads attributes after a link, a span or a code span.
            Some('{') => self.dollars && !self.gfm && out.ends_with([']', ')', '`', '>']),
            _ => false,
        }
    }

    fn inline(&self, id: NodeId) -> String {
        let node = self.tree.node(id);
        match &node.kind {
            Kind::Text => self.text(self.attr(id, "value").unwrap_or(""), false),
            Kind::Math => self.math_inline(id, false),
            Kind::Emphasis | Kind::Strong => self.emphasis(id),
            Kind::InlineCode => {
                let value = self.attr(id, "value").unwrap_or("");
                // A code span reads each line ending in it as a space, so a
                // value with one (an rST literal wrapped over lines) is
                // carried.
                // GFM takes the backslash off every `\|` in a cell, so a code
                // that has one is carried there too.
                let gfm_cell = self.in_cell.get() && self.gfm;
                if value.contains(['\n', '\r']) || (gfm_cell && value.contains("\\|")) {
                    self.carried("code", "INLINE", value)
                } else if gfm_cell {
                    code_span(&value.replace('|', "\\|"))
                } else {
                    code_span(value)
                }
            }
            Kind::HardBreak => "\\\n".to_owned(),
            Kind::Link => self.link(id),
            Kind::Image => self.image(id),
            Kind::Opaque { format, kind } => {
                let raw = self.tree.raw(id, self.source);
                if *format == "md" {
                    raw.into_owned()
                } else {
                    self.carried(format, kind, &raw)
                }
            }
            _ => self.inlines(&node.children),
        }
    }

    /// Inline math: `$…$` or `$$…$$` when the flavor reads it and the source
    /// survives the delimiters, otherwise the carrier.
    fn math_inline(&self, id: NodeId, digit_next: bool) -> String {
        let source = self.attr(id, "source").unwrap_or("");
        let display = self.attr(id, "display").is_some();
        let gfm_cell = self.in_cell.get() && self.gfm;
        if self.dollars
            && !digit_next
            && dollar_inline_holds(source)
            && !(gfm_cell && source.contains("\\|"))
        {
            let mark = if display { "$$" } else { "$" };
            let source = if gfm_cell {
                source.replace('|', "\\|")
            } else {
                source.to_owned()
            };
            return format!("{mark}{source}{mark}");
        }
        self.carried("math", if display { "DISPLAY" } else { "INLINE" }, source)
    }

    /// An inline carrier, which in a table cell is one line.
    fn carried(&self, format: &str, kind: &str, raw: &str) -> String {
        if self.in_cell.get() && raw.contains('\n') {
            encoded_carrier(format, kind, raw)
        } else {
            inline_carrier(format, kind, raw)
        }
    }

    /// A math node among blocks: a displayed equation in its own paragraph.
    fn math_block(&self, id: NodeId) -> Vec<String> {
        let source = self.attr(id, "source").unwrap_or("");
        if self.attr(id, "display").is_none() {
            return self
                .math_inline(id, false)
                .lines()
                .map(str::to_owned)
                .collect();
        }
        if self.dollars
            && let Some((mut body, on_opener)) = display_body(source, self.gfm)
        {
            let mut out = Vec::new();
            if on_opener {
                // The first line shares the `$$` line, so nothing before it
                // can open a block.
                out.push(format!("$$ {}", body.remove(0)));
            } else {
                out.push("$$".to_owned());
            }
            out.extend(body);
            out.push("$$".to_owned());
            return out;
        }
        math_fence(source).unwrap_or_else(|| block_carrier("math", "DISPLAY", source))
    }

    /// A link by name: the name in brackets where that is the link's text too,
    /// else the text and the name.
    fn named_link(&self, id: NodeId, name: &str) -> String {
        let mut text = self.link_text(id);
        let label = self.label(name);
        // CommonMark collapses these in a label, and no other space.
        let collapse = |text: &str| {
            let words = text
                .split([' ', '\t', '\n'])
                .filter(|word| !word.is_empty());
            words.collect::<Vec<_>>().join(" ")
        };
        let mut same = collapse(&text) == label;
        // A label needs fewer escapes than text; without them the text may do
        // for one.
        if let ([only], false) = (&self.tree.node(id).children[..], same)
            && self.tree.node(*only).kind == Kind::Text
        {
            let bare = self.label(self.attr(*only, "value").unwrap_or_default());
            if collapse(&bare) == label && self.is_link(id, &format!("[{bare}]")) {
                (text, same) = (bare, true);
            }
        }
        // `[x]` at the start of an item is a checkbox.
        let short = same && !matches!(name, "x" | "X");
        self.shortcut.set(short);
        match (short, same) {
            (true, _) => format!("[{text}]"),
            (_, true) => format!("[{text}][]"),
            _ => format!("[{text}][{label}]"),
        }
    }

    /// Whether `text` is read as the link `id`.
    fn is_link(&self, id: NodeId, text: &str) -> bool {
        let tree = self.read(self.flavor(), text);
        let only = |n: NodeId| match tree.node(n).children[..] {
            [child] => Some(child),
            _ => None,
        };
        only(tree.root()).and_then(only).is_some_and(|link| {
            tree.semantic_subtree(text, link) == self.tree.semantic_subtree(self.source, id)
        })
    }

    fn flavor(&self) -> Flavor {
        match (self.dollars, self.gfm) {
            (_, true) => Flavor::Gfm,
            (true, false) => Flavor::Pandoc,
            (false, false) => Flavor::CommonMark,
        }
    }

    /// A name as the label of a link or a definition. Labels are compared as
    /// they are written, so this escapes only what has to be: the label then
    /// agrees with the ones an author wrote, in text that Ω keeps as it is.
    fn label(&self, name: &str) -> String {
        let ticks = name.matches('`').count() % 2 == 1;
        let mut label = String::with_capacity(name.len());
        for (at, c) in name.char_indices() {
            match c {
                // The parser ends a link's label at an escaped bracket, and a
                // pipe is another in a table's cell than in a definition.
                '[' => label.push_str("&#91;"),
                ']' => label.push_str("&#93;"),
                '|' if self.tables => label.push_str("&#124;"),
                _ => {
                    let escaped = matches!(c, '\\' | '<')
                        || (c == '`' && ticks)
                        || (c == '$' && self.dollars)
                        || (c == '&' && opens_reference("", &name[at + 1..]));
                    if escaped {
                        label.push('\\');
                    }
                    label.push(c);
                }
            }
        }
        no_note(&mut label);
        label
    }

    /// What the link `id` shows, to stand in brackets.
    fn link_text(&self, id: NodeId) -> String {
        let linked = self.linked.replace(true);
        let mut text = self.inlines(&self.tree.node(id).children);
        self.linked.set(linked);
        no_note(&mut text);
        text
    }

    /// The definitions, one a line, that lead the links by a heading's words
    /// to it. A flavor's readers make a heading's anchor of its text.
    fn headings(&self) -> Vec<String> {
        let linked = self.tree.linked_headings();
        if linked.is_empty() {
            return Vec::new();
        }
        let anchors = anchors(self.tree, self.source, self.pandoc());
        linked
            .iter()
            .filter_map(|name| {
                let key = link_key(name);
                let (_, anchor) = anchors.iter().find(|(words, _)| link_key(words) == key)?;
                Some(format!("[{}]: #{anchor}", self.label(name)))
            })
            .collect()
    }

    fn link_definition(&self, id: NodeId) -> Vec<String> {
        let attr = |key| self.attr(id, key).unwrap_or_default();
        // The parser ends a definition at an escaped `<` or `>`.
        let target = destination(attr("target"))
            .replace("\\<", "&lt;")
            .replace("\\>", "&gt;");
        let mut out = format!("[{}]: {target}", self.label(attr("name")));
        if let Some(title) = self.attr(id, "title") {
            // Not every flavor's reader takes a title of several lines.
            out.push(' ');
            out.push_str(&quoted_title(title).replace('\n', "&#10;"));
        }
        vec![out]
    }

    /// An image: its text, and its address or the name of a definition. A comment
    /// right after it says what the flavor has no syntax for.
    fn image(&self, id: NodeId) -> String {
        let alone = self.alone.get();
        let attr = |key| self.attr(id, key);
        let linked = self.linked.replace(true);
        let mut text = self.text(attr("alt").unwrap_or_default(), false);
        self.linked.set(linked);
        no_note(&mut text);
        let mut short = false;
        let leads = match attr("reference") {
            Some(name) => {
                let label = self.label(name);
                // The name alone, where that is the text too.
                short = attr("alt") == Some(name) && self.is_image(id, &format!("![{label}]"));
                if short {
                    text.clone_from(&label);
                    String::new()
                } else {
                    format!("[{label}]")
                }
            }
            None => {
                let mut leads = self.pipes(destination(attr("target").unwrap_or_default()));
                if let Some(title) = attr("title") {
                    leads.push(' ');
                    leads.push_str(&self.pipes(quoted_title(title)));
                }
                format!("({leads})")
            }
        };
        let mut said: Vec<(&str, &str)> = Vec::new();
        if attr("reference").is_some() {
            said.extend(attr("title").map(|title| ("title", title)));
        }
        for key in omega_core::IMAGE_DETAILS {
            let Some(value) = attr(key) else {
                continue;
            };
            match key {
                // Its text with the markup it was written with, if that is
                // still what the text says.
                "description" => {
                    let marked = self.pipes(value.to_owned());
                    if self.is_image(id, &format!("![{marked}]{leads}")) {
                        text = marked;
                    } else {
                        said.push((key, value));
                    }
                }
                "attributes" if self.pandoc() && attr("reference").is_none() => {}
                "caption" if alone && said.is_empty() => {}
                _ => said.push((key, value)),
            }
        }
        let mut out = format!("![{text}]{leads}");
        if let Some(attributes) = attr("attributes")
            && said.iter().all(|(key, _)| *key != "attributes")
        {
            out.push_str(attributes);
        }
        if said.is_empty() {
            self.shortcut.set(short);
        } else {
            out.push_str(&self.pipes(decode::image_comment(&said)));
        }
        out
    }

    /// Whether `text` is read as an image with the text that the image `id` has.
    fn is_image(&self, id: NodeId, text: &str) -> bool {
        let tree = self.read(self.flavor(), text);
        let image = tree
            .preorder()
            .into_iter()
            .nth(2)
            .map(|n| tree.node(n))
            .filter(|node| node.kind == Kind::Image);
        // Pandoc's reader takes one with markup for a figure if it is alone.
        let image = match image {
            Some(node) => node.attrs.clone(),
            None if self.pandoc() => {
                let tree = self.read(self.flavor(), &format!("x {text}"));
                let mut nodes = tree.preorder().into_iter().map(|n| tree.node(n));
                match nodes.find(|node| node.kind == Kind::Image) {
                    Some(node) => node.attrs.clone(),
                    None => return false,
                }
            }
            None => return false,
        };
        let same = |key: &str| image.get(key).map(String::as_str) == self.attr(id, key);
        ["alt", "description", "reference"].into_iter().all(same)
    }

    fn link(&self, id: NodeId) -> String {
        let node = self.tree.node(id);
        if let Some(name) = self.attr(id, "reference") {
            return self.named_link(id, name);
        }
        let target = self.attr(id, "target").unwrap_or("");
        let title = self.attr(id, "title");
        let text = match node.children.as_slice() {
            [only] if self.tree.node(*only).kind == Kind::Text => self.attr(*only, "value"),
            _ => None,
        };
        // CommonMark autolinks are only for absolute URIs (with a scheme)
        // and email addresses.
        let attributes = self.attr(id, "attributes");
        let autolink = title.is_none()
            && !(self.in_cell.get() && target.contains('|'))
            && attributes.is_none()
            && !target
                .contains(|c: char| c.is_whitespace() || c.is_control() || c == '<' || c == '>')
            && text.is_some_and(|t| {
                (t == target && has_scheme(t))
                    || (format!("mailto:{t}") == target && !t.contains(':'))
            });
        if autolink {
            return format!("<{}>", text.unwrap_or(target));
        }
        let mut out = format!("[{}](", self.link_text(id));
        out.push_str(&self.pipes(destination(target)));
        if let Some(title) = title {
            out.push(' ');
            out.push_str(&self.pipes(quoted_title(title)));
        }
        out.push(')');
        if let Some(attributes) = attributes {
            // Pandoc alone has a syntax for them.
            if self.pandoc() {
                out.push_str(attributes);
            } else {
                out.push_str(&decode::encode_attribute_comment(attributes));
            }
        }
        out
    }
}

/// The words of each heading of `tree`, and the anchor its reader gives it:
/// Pandoc's own rule, or GitHub's, which renderers of the other flavors
/// mostly follow.
fn anchors(tree: &Tree, source: &str, pandoc: bool) -> Vec<(String, String)> {
    let mut anchors = Anchors::new(pandoc);
    let titles = tree.preorder().into_iter();
    titles
        .filter(|&n| tree.node(n).kind == Kind::Title)
        .map(|title| {
            let own = anchors.next(&title_text(tree, source, title, pandoc));
            (tree.title_words(title).unwrap_or_default(), own)
        })
        .collect()
}

/// The text of the title `title` that its anchor is made of.
pub(crate) fn title_text(tree: &Tree, source: &str, title: NodeId, pandoc: bool) -> String {
    let mut text = String::new();
    let mut stack = vec![title];
    while let Some(id) = stack.pop() {
        let node = tree.node(id);
        match (&node.kind, node.attrs.get("value")) {
            // Pandoc makes these one mark, which an anchor leaves out.
            (Kind::Text, Some(value)) if pandoc => {
                text.push_str(&value.replace("--", "").replace("...", ""));
            }
            (_, Some(value)) => text.push_str(value),
            (Kind::Opaque { format: "md", kind }, _) => match kind.as_str() {
                "INLINE_HTML" => {}
                "IMAGE_LINK" if pandoc => text.push_str(image_text(&tree.raw(id, source))),
                "IMAGE_LINK" | "FOOTNOTE_REFERENCE" if !pandoc => {}
                _ => text.push_str(&tree.raw(id, source)),
            },
            (Kind::Opaque { .. }, _) => text.push_str(&tree.raw(id, source)),
            (Kind::Image, _) if pandoc => {
                let said = node.attrs.get("description").or(node.attrs.get("alt"));
                text.push_str(said.map_or("", String::as_str));
            }
            (Kind::HardBreak, _) => text.push(' '),
            _ => {}
        }
        stack.extend(node.children.iter().rev());
    }
    text
}

/// What the image `raw` says in place of itself, markup included.
fn image_text(raw: &str) -> &str {
    let text = raw.strip_prefix("![").unwrap_or(raw);
    let mut depth = 1;
    for (at, c) in text.char_indices() {
        depth = match c {
            '[' => depth + 1,
            ']' => depth - 1,
            _ => depth,
        };
        if depth == 0 {
            return &text[..at];
        }
    }
    text
}

/// The anchors of a document's headings, in order: a repeated one is numbered.
pub(crate) struct Anchors {
    pandoc: bool,
    taken: HashSet<String>,
    /// The number each repeated one has reached.
    last: HashMap<String, usize>,
}

impl Anchors {
    pub(crate) fn new(pandoc: bool) -> Self {
        Self {
            pandoc,
            taken: HashSet::new(),
            last: HashMap::new(),
        }
    }

    /// The anchor of the next heading, which says `text`.
    pub(crate) fn next(&mut self, text: &str) -> String {
        let base = anchor(text, self.pandoc);
        let mut own = base.clone();
        while !self.taken.insert(own.clone()) {
            let n = self.last.entry(base.clone()).or_default();
            *n += 1;
            own = format!("{base}-{n}");
        }
        own
    }

    /// The next heading says its own, `id`.
    pub(crate) fn given(&mut self, id: &str) {
        self.taken.insert(id.to_owned());
    }
}

fn is_mark(c: char) -> bool {
    use unicode_general_category::GeneralCategory as Category;
    matches!(
        unicode_general_category::get_general_category(c),
        Category::NonspacingMark | Category::SpacingMark | Category::EnclosingMark
    )
}

fn anchor(text: &str, pandoc: bool) -> String {
    let kept = |c: &char| {
        let word = if c.is_ascii() {
            c.is_ascii_alphanumeric()
        } else {
            // Pandoc leaves out the marks that Hindi's vowels, say, are.
            c.is_alphanumeric() && !is_mark(*c) || !pandoc && is_mark(*c)
        };
        word || matches!(c, '_' | '-') || (pandoc && *c == '.')
    };
    if pandoc {
        let text: String = text
            .chars()
            .filter(|c| c.is_whitespace() || kept(c))
            .collect();
        let text = collapsed(&text).to_lowercase().replace(' ', "-");
        let text = text.trim_start_matches(|c: char| !c.is_alphabetic());
        return if text.is_empty() { "section" } else { text }.to_owned();
    }
    let text = text.to_lowercase();
    text.chars()
        .filter(|c| c.is_whitespace() || kept(c))
        .map(|c| if c.is_whitespace() { '-' } else { c })
        .collect()
}

/// [`Embed::rename_links`]: the links, and the heading's line in the list that
/// says where they lead.
pub(crate) fn rename_links(
    flavor: Flavor,
    tree: &Tree,
    source: &str,
    old: &str,
    new: &str,
) -> Vec<(Range<usize>, String)> {
    let old = link_key(old);
    let (dollars, gfm) = (flavor != Flavor::CommonMark, flavor == Flavor::Gfm);
    let mut edits = Vec::new();
    // The links, each written as a view writes it.
    let mut renamed = tree.clone();
    for id in tree.preorder() {
        let node = tree.node(id);
        let by = node.attrs.get("reference");
        if node.kind != Kind::Link || by.is_none_or(|name| link_key(name) != old) {
            continue;
        }
        renamed.set_attr(id, "reference", new);
        if let [only] = node.children[..]
            && tree.node(only).kind == Kind::Text
            && tree
                .node(only)
                .attrs
                .get("value")
                .is_some_and(|v| link_key(v) == old)
        {
            renamed.set_attr(only, "value", new);
        }
        edits.push((id, node.extent()));
    }
    let writer = Writer::new(&renamed, source, Source::Markdown, dollars, gfm);
    let in_cell = |id: NodeId| {
        std::iter::successors(tree.parent(id), |&p| tree.parent(p))
            .any(|p| tree.node(p).kind == Kind::TableCell)
    };
    let mut edits: Vec<(Range<usize>, String)> = edits
        .into_iter()
        .map(|(id, at)| {
            writer.in_cell.set(in_cell(id));
            let mut text = writer.link(id);
            // A bracket after a name alone would join it.
            if writer.shortcut.get() && source[at.end..].starts_with(['[', '(', ':', '{']) {
                text.push_str("[]");
            }
            (at, text)
        })
        .collect();
    let cst = crate::parse(source, flavor);
    edits.extend(
        crate::embed::listed_headings(&cst)
            .into_iter()
            .filter_map(|(name, at)| {
                (link_key(&name) == old).then(|| {
                    let anchor = anchor(new, writer.pandoc());
                    (at, format!("[{}]: #{anchor}", writer.label(new)))
                })
            }),
    );
    edits
}

/// The label a view in `flavor` writes for the link name `name`, in a document
/// that has `tables` or not.
pub(crate) fn label(name: &str, flavor: Flavor, tables: bool) -> String {
    let tree = Tree::new(0);
    let (dollars, gfm) = (flavor != Flavor::CommonMark, flavor == Flavor::Gfm);
    let mut writer = Writer::new(&tree, "", Source::Markdown, dollars, gfm);
    writer.tables = tables;
    writer.label(name)
}

/// Escape the start of what is to stand in brackets, where `[^a]` would be a
/// footnote and `[@a]` a citation (to the parser in any flavor).
fn no_note(text: &mut String) {
    if text.starts_with(['^', '@']) {
        text.insert(0, '\\');
    }
}

fn quoted_title(title: &str) -> String {
    let title = title.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", escape_where(&title, '&', opens_reference))
}

/// Whether `&` before `after` could begin a character reference.
fn opens_reference(_before: &str, after: &str) -> bool {
    after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '#')
}

/// Whether `uri` starts with a scheme CommonMark accepts in an autolink:
/// a letter, then 1–31 letters, digits, `+`, `.` or `-`, then `:`.
fn has_scheme(uri: &str) -> bool {
    uri.split_once(':').is_some_and(|(scheme, _)| {
        (2..=32).contains(&scheme.len())
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    })
}

/// `text` with the space or tab at each end of a line written as a character
/// reference. `starts` and `ends` say whether its first and last lines begin
/// and end one.
fn reference_edges(text: &str, starts: bool, ends: bool) -> String {
    let reference = |c: char| if c == ' ' { "&#32;" } else { "&#9;" };
    let last = text.matches('\n').count();
    let lines: Vec<String> = text
        .split('\n')
        .enumerate()
        .map(|(n, line)| {
            let mut line = line.to_owned();
            if (n < last || ends)
                && let Some(c) = line.chars().last().filter(|&c| c == ' ' || c == '\t')
            {
                line.pop();
                line.push_str(reference(c));
            }
            if (n > 0 || starts)
                && let Some(c) = line.chars().next().filter(|&c| c == ' ' || c == '\t')
            {
                line.replace_range(..1, reference(c));
            }
            line
        })
        .collect();
    lines.join("\n")
}

/// The longest run of `c` in `text`.
fn longest_run(text: &str, c: char) -> usize {
    text.split(|x| x != c).map(str::len).max().unwrap_or(0)
}

/// A code span that reads back as `value`, which holds no line ending. Its
/// delimiter is longer than any run of backquotes in it.
fn code_span(value: &str) -> String {
    let fence = "`".repeat(longest_run(value, '`') + 1);
    let pad = value.starts_with('`')
        || value.ends_with('`')
        || (value.starts_with(' ') && value.ends_with(' ') && value.trim() != "");
    if pad {
        format!("{fence} {value} {fence}")
    } else {
        format!("{fence}{value}{fence}")
    }
}

/// Whether `line`, in a paragraph, looks like the start of a block.
fn opens_in_paragraph(line: &str) -> bool {
    let text = line.trim_start_matches(' ');
    line.len() - text.len() < 4 && (opens_block(text) || text.starts_with(['|', ':']))
}

/// Where a text node stands, for [`escape_markers`].
#[derive(Clone, Copy)]
struct LineStart {
    /// The text starts a line,
    text: bool,
    /// and that line is the paragraph's first.
    first: bool,
    in_item: bool,
    /// Other markup follows the text, so its last line goes on.
    followed: bool,
}

/// Escaped text with a backslash in each marker that Pandoc would take for the
/// start of a list or a definition at the start of a line. A line after the
/// paragraph's first starts a list only in a list item.
fn escape_markers(text: &str, start: LineStart) -> String {
    let last = text.matches('\n').count();
    let lines: Vec<String> = text
        .split('\n')
        .enumerate()
        .map(|(i, line)| {
            let mut out = line.to_owned();
            if i > 0 || start.text {
                let list = (i == 0 && start.first) || start.in_item;
                // A stand-in for what follows on the line.
                let rest = if i == last && start.followed { "x" } else { "" };
                if let Some(at) = pandoc_marker(&format!("{line}{rest}"), list) {
                    out.insert(at, '\\');
                }
            }
            out
        })
        .collect();
    lines.join("\n")
}

/// Where a backslash stops `line` from starting with a Pandoc marker: `:` of a
/// definition, `:::` of a div, and (if `list`) the markers of a fancy or an example list, such
/// as `a)`, `iv.`, `(1)` or `(@)`. The decimal and `#` forms without a leading
/// parenthesis are escaped by [`escape`] already.
fn pandoc_marker(line: &str, list: bool) -> Option<usize> {
    let ends = |rest: &str| rest.is_empty() || rest.starts_with([' ', '\t']);
    if let Some(rest) = line.strip_prefix(':') {
        return (ends(rest) || rest.starts_with("::")).then_some(0);
    }
    if !list {
        return None;
    }
    let example = |name: &str| {
        name.strip_prefix('@').is_some_and(|label| {
            label
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
        })
    };
    let letter =
        |name: &str| name.len() == 1 && name.starts_with(|c: char| c.is_ascii_alphabetic());
    if let Some(inner) = line.strip_prefix('(') {
        let (name, rest) = inner.split_once(')')?;
        let digits = !name.is_empty() && name.chars().all(|c| c.is_ascii_digit());
        let marker = digits || name == "#" || letter(name) || roman(name) || example(name);
        return (marker && ends(rest)).then_some(0);
    }
    let at = line.find(['.', ')'])?;
    let (name, rest) = line.split_at(at);
    let (delimiter, rest) = rest.split_at(1);
    // A capital and a period are an initial unless two spaces follow.
    let initial = delimiter == "." && name.len() == 1 && name.starts_with(char::is_uppercase);
    let spaced = !initial || rest.is_empty() || rest.starts_with("  ");
    ((letter(name) || roman(name) || example(name)) && ends(rest) && spaced).then_some(at)
}

/// Whether `name` is a Roman numeral as Pandoc reads one: in one case, with
/// any number of `m`, `c`, `x` and `i` in their places.
fn roman(name: &str) -> bool {
    if name.chars().any(char::is_lowercase) && name.chars().any(char::is_uppercase) {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    let mut rest = lower.as_str();
    for (numeral, repeats) in [
        ("m", true),
        ("cm", false),
        ("d", false),
        ("cd", false),
        ("c", true),
        ("xc", false),
        ("l", false),
        ("xl", false),
        ("x", true),
        ("ix", false),
        ("v", false),
        ("iv", false),
        ("i", true),
    ] {
        while let Some(after) = rest.strip_prefix(numeral) {
            rest = after;
            if !repeats {
                break;
            }
        }
    }
    !lower.is_empty() && rest.is_empty()
}

/// A link destination: bare if it's simple, else in angle brackets.
fn destination(target: &str) -> String {
    let balanced = target.chars().try_fold(0i32, |depth, c| match c {
        '(' => Some(depth + 1),
        ')' if depth > 0 => Some(depth - 1),
        ')' => None,
        _ => Some(depth),
    }) == Some(0);
    let simple = !target.is_empty()
        && balanced
        // The parser takes a quotation mark for the start of a title.
        && !target.contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '"'));
    let escaped: String = target
        .chars()
        .flat_map(|c| {
            let escape = matches!(c, '\\' | '<' | '>') || (simple && matches!(c, '(' | ')'));
            escape.then_some('\\').into_iter().chain([c])
        })
        .collect();
    let escaped = escape_where(&escaped, '&', opens_reference);
    if simple {
        escaped
    } else {
        format!("<{escaped}>")
    }
}

/// Escape text so CommonMark reads it back as the same value. Characters
/// that open inline markup are always escaped; characters that would start
/// a block are escaped at the start of a line.
pub(crate) fn escape(value: &str, at_line_start: bool) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    let chars: Vec<char> = value.chars().collect();
    let mut line_start = at_line_start;
    for (i, &c) in chars.iter().enumerate() {
        let next = chars.get(i + 1).copied();
        if line_start {
            if matches!(c, '#' | '>' | '-' | '+' | '=' | '~' | '|') {
                out.push('\\');
            } else if c.is_ascii_digit() {
                // `1.` or `1)` would start an ordered list: escape the
                // delimiter after the digits.
                let digits = chars[i..].iter().take_while(|d| d.is_ascii_digit()).count();
                if matches!(chars.get(i + digits), Some('.' | ')')) {
                    out.extend(&chars[i..i + digits]);
                    out.push('\\');
                    out.push(chars[i + digits]);
                    // Skip what we just wrote.
                    return format!(
                        "{out}{}",
                        escape(&chars[i + digits + 1..].iter().collect::<String>(), false)
                    );
                }
            }
        }
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' => out.push('\\'),
            '&' if next.is_some_and(|n| n.is_ascii_alphanumeric() || n == '#') => out.push('\\'),
            _ => {}
        }
        out.push(c);
        line_start = c == '\n';
    }
    out
}

/// `text` with a backslash before each `mark` that `opens` says would begin
/// markup, judged from what is before and after it.
fn escape_where(text: &str, mark: char, opens: fn(&str, &str) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (at, found) in text.match_indices(mark) {
        if opens(&text[..at], &text[at + found.len()..]) {
            out.push_str(&text[from..at]);
            out.push('\\');
            from = at;
        }
    }
    out.push_str(&text[from..]);
    out
}

/// Whether a `:` with `after` following it begins `:name:`, as the GFM reader
/// takes an emoji shortcode.
fn opens_emoji(_before: &str, after: &str) -> bool {
    let name = after
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-')))
        .unwrap_or(after.len());
    let Some(rest) = after[name..].strip_prefix(':') else {
        return false;
    };
    name > 0 && !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether the `:` between `before` and `after` is that of an address which
/// the GFM reader links where it stands bare in text: `http`, `https` or `ftp`
/// before `//` and a domain, or `mailto:` or `xmpp:` before an email address.
fn opens_address(before: &str, after: &str) -> bool {
    let word = before.trim_end_matches(|c: char| c.is_ascii_alphanumeric());
    let scheme = &before[word.len()..];
    if ["mailto", "xmpp"].contains(&scheme) {
        return after
            .split(char::is_whitespace)
            .next()
            .and_then(|address| address.split_once('@'))
            .is_some_and(|(_, domain)| domain.contains('.'));
    }
    ["http", "https", "ftp"]
        .iter()
        .any(|known| scheme.eq_ignore_ascii_case(known))
        && after
            .strip_prefix("//")
            .is_some_and(|rest| rest.starts_with(char::is_alphanumeric))
}

/// Whether an `@` between `before` and `after` begins a citation, as the
/// Pandoc reader takes one: a key follows, and what precedes is not the end
/// of a word (a `-` asks for the citation even there).
fn opens_citation(before: &str, after: &str) -> bool {
    let key = after.starts_with(|c: char| c.is_alphanumeric() || c == '{');
    key && !before.ends_with(|c: char| c.is_alphanumeric() || c == '.')
}

/// Whether `$source$` reads back as math with exactly this source: nothing
/// empty, no `$`, no space at an edge, one line, no trailing backslash.
fn dollar_inline_holds(source: &str) -> bool {
    !source.is_empty()
        && !source.contains(['$', '\n', '\r'])
        && source == source.trim()
        && !source.ends_with('\\')
}

/// The lines of a displayed equation, and whether the first goes on the
/// opening `$$` line, or `None` when the equation has to be carried.
///
/// The escapes, in the order README M7 gives: a first line that a reader
/// would take for something else shares the `$$` line (the reader trims an
/// equation, so that break is not part of the source); an indented line, and
/// for GFM a line that opens a block, is joined onto the line before it, and a
/// layout comment on the last line records the breaks
/// ([`crate::math_layout`]). What cannot be joined, or would be altered by
/// joining, is carried.
fn display_body(source: &str, gfm: bool) -> Option<(Vec<String>, bool)> {
    if source.contains(['$', '\r', '\t']) || source != source.trim() || source.is_empty() {
        return None;
    }
    let lines: Vec<&str> = source.split('\n').collect();
    if lines.iter().any(|l| l.is_empty() || *l != l.trim_end()) {
        return None;
    }
    if lines.last()?.starts_with(math_layout::MARK) {
        return None;
    }
    // Pandoc's reader keeps a list marker or a heading on the first line, but
    // reads a line of dashes, equals signs or stars as a rule, an underline
    // or a table, and a `:` or `~` after the `$$` line as a definition.
    let first = lines[0];
    let pandoc_hazard = first
        .chars()
        .all(|c| matches!(c, '-' | '=' | '*' | '_' | ' '))
        || first.starts_with([':', '~']);
    let on_opener = pandoc_hazard || (gfm && opens_block(first));
    // Text on the `$$` line can head a table, which a pipe or a `+` rule
    // line makes; those equations are carried.
    if on_opener && (source.contains('|') || lines.iter().any(|l| l.starts_with('+'))) {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    let mut joins: Vec<(usize, usize)> = Vec::new();
    // Where the last output line starts in the text above the comment.
    let mut start = 0;
    for (i, line) in lines.iter().enumerate() {
        let text = line.trim_start_matches(' ');
        let indent = line.len() - text.len();
        // With text on the `$$` line, every line under it follows a paragraph
        // line just as it would in GFM, and a `:` or `~` reads as a definition.
        let strict = gfm || on_opener;
        if i > 0
            && (indent > 0
                || (strict && opens_block(line))
                || (on_opener && line.starts_with([':', '~'])))
        {
            let last = out.last_mut()?;
            joins.push((start + last.len(), indent));
            last.push(' ');
            last.push_str(text);
        } else {
            if let Some(last) = out.last() {
                start += last.len() + 1;
            }
            out.push((*line).to_owned());
        }
    }
    if !joins.is_empty() {
        if source.contains('%') {
            return None;
        }
        out.push(math_layout::comment(&joins));
    }
    // What was written has to read back as the source.
    let text = out.join("\n");
    let read_back = math_layout::restore(&text).unwrap_or(text);
    (read_back == source).then_some((out, on_opener))
}

/// Whether a reader that parses block structure first, as GitHub's renderer
/// does, would start a block at `line`: a list marker, a heading, a quote, a
/// fence, an HTML block, a thematic break or a setext underline.
fn opens_block(line: &str) -> bool {
    let Some(first) = line.chars().next() else {
        return false;
    };
    let after = |n: usize| line[n..].is_empty() || line[n..].starts_with(' ');
    match first {
        '#' => {
            let hashes = line.chars().take_while(|&c| c == '#').count();
            hashes <= 6 && after(hashes)
        }
        '>' => true,
        '-' | '+' | '*' | '_' => {
            let thematic = line.chars().filter(|&c| c == first).count() >= 3
                && line.chars().all(|c| c == first || c == ' ');
            let marker = first != '_' && after(1);
            let underline = first == '-' && line.chars().all(|c| c == '-');
            thematic || marker || underline
        }
        '=' => line.chars().all(|c| c == '='),
        '`' | '~' => line.chars().take_while(|&c| c == first).count() >= 3,
        '0'..='9' => {
            let digits = line.chars().take_while(char::is_ascii_digit).count();
            digits <= 9
                && matches!(line[digits..].chars().next(), Some('.' | ')'))
                && after(digits + 1)
        }
        '<' => line[1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')),
        _ => false,
    }
}

/// The carrier for a displayed equation: a fenced block labeled `math`, which
/// GitHub and GitLab render as math and any other reader shows as labeled
/// code. The fence is longer than any run of backticks in the source. A lone
/// CR would split a line, so that source goes to [`block_carrier`].
fn math_fence(source: &str) -> Option<Vec<String>> {
    if source.contains('\r') {
        return None;
    }
    let longest = source.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    let mut out = vec![format!("{fence}math")];
    out.extend(source.split('\n').map(str::to_owned));
    out.push(fence);
    Some(out)
}

/// The carrier for an opaque block that its own format shows its reader: a
/// fenced code block of its text, labeled in one word (Pandoc reads a fence
/// with two as inline code). `None` if a carriage return other than those of
/// CRLF line endings would be lost.
fn shown_block(format: &str, kind: &str, raw: &str) -> Option<Vec<String>> {
    let crlf = raw.contains('\r');
    let text = raw.replace("\r\n", "\n");
    if text.contains('\r') || (crlf && text.matches('\n').count() != raw.matches('\r').count()) {
        return None;
    }
    let fence = "`".repeat(longest_run(&text, '`').max(2) + 1);
    let flag = if crlf { decode::SHOWN_CRLF } else { "" };
    let mut out = vec![format!("{fence}omega:{format}:{kind}{flag}")];
    out.extend(text.split('\n').map(str::to_owned));
    out.push(fence);
    Some(out)
}

/// A block carrier (see the module docs).
fn block_carrier(format: &str, kind: &str, raw: &str) -> Vec<String> {
    // `-->` would end the comment early; a lone CR would split a line.
    let lone_cr = raw.split("\r\n").any(|part| part.contains('\r'));
    // Panache ends the comment's first line as a paragraph when a later line
    // is a setext underline (`=` or `-` alone), so that raw text is encoded.
    let underline = raw.lines().any(|l| {
        let l = l.trim();
        !l.is_empty() && (l.chars().all(|c| c == '=') || l.chars().all(|c| c == '-'))
    });
    if raw.contains("-->") || lone_cr || underline {
        let mut out = vec![format!("<!-- omega64:{format} {kind}")];
        let encoded = base64::encode(raw.as_bytes());
        out.extend(
            encoded
                .as_bytes()
                .chunks(76)
                .map(|c| String::from_utf8_lossy(c).into_owned()),
        );
        out.push("-->".to_owned());
        return out;
    }
    // The body is the raw text's lines; the line break before `-->` is the
    // carrier's, so a raw text ending in a line break gets an empty last
    // line.
    let mut out = vec![format!("<!-- omega:{format} {kind}")];
    out.extend(raw.split('\n').map(str::to_owned));
    out.push("-->".to_owned());
    out
}

fn encoded_carrier(format: &str, kind: &str, raw: &str) -> String {
    let encoded = base64::encode(raw.as_bytes());
    format!("[{encoded}](omega64:{format}:{kind})")
}

/// Pandoc takes a paragraph that begins with `Table:` beside a table for its
/// caption, and its parser here some that are further away.
fn escape_caption(lines: &mut [String]) {
    if let Some(first) = lines.first_mut()
        && ["Table:", "table:"]
            .iter()
            .any(|mark| first.starts_with(mark))
    {
        first.insert("Table".len(), '\\');
    }
}

/// An inline carrier (see the module docs).
fn inline_carrier(format: &str, kind: &str, raw: &str) -> String {
    // Link text loses whitespace at the edges of a line, and a tab is not safe
    // in it, so raw text with any of those is encoded. A line break with text
    // against it on both sides is a soft break, which reads back as written
    // (a code span's own carrier is encoded all the same). A line that looks
    // like the start of a block may be indented by the paragraph it is in
    // ([`Spelling::indent`]), which would change the text.
    let kept = raw.is_empty()
        || raw.split('\n').all(|l| !l.is_empty() && l == l.trim())
            && !(format == "code" && raw.contains('\n'))
            && !raw.split('\n').skip(1).any(opens_in_paragraph);
    if !kept || raw.contains(['\r', '\t']) {
        encoded_carrier(format, kind, raw)
    } else {
        // Pandoc and GFM give meaning to `$`, `^`, `~`, `@`, braces and `|`
        // in text; a backslash removes it in every flavor.
        let mut text = String::new();
        for c in escape(raw, false).chars() {
            if "$^~@{}|".contains(c) {
                text.push('\\');
            }
            text.push(c);
        }
        format!("[{text}](omega:{format}:{kind})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Panache;
    use omega_core::Embed;

    /// Embed Markdown, project it, and check the projection reads back as
    /// the same meaning.
    fn trip(source: &str) -> String {
        let embedder = Panache::default();
        let tree = embedder.embed(source);
        let projected = CommonMark.project(&tree, source);
        let again = embedder.embed(&projected);
        assert_eq!(
            again.semantic(&projected),
            tree.semantic(source),
            "projection of {source:?} was {projected:?}"
        );
        projected
    }

    #[test]
    fn default_spelling() {
        assert_eq!(
            trip("Title\n=====\n\nSome _text_ with __strong__ and ``code``.\n\n* a\n* b\n"),
            "# Title\n\nSome *text* with **strong** and `code`.\n\n- a\n- b\n"
        );
    }

    #[test]
    fn escaping_reads_back() {
        trip("a \\* b \\_ c \\` d \\[e\\] \\<f> &amp; &copy;\n");
        trip("\\# not a heading\n\n1\\. not a list\n\n\\- not a bullet\n");
        trip("a\\\nb  \nc\n");
    }

    #[test]
    fn code() {
        assert_eq!(trip("`` a`b ``\n"), "``a`b``\n");
        assert_eq!(
            trip("~~~ rust\nfn x() {}\n```\n~~~\n"),
            "````rust\nfn x() {}\n```\n````\n"
        );
        trip("    indented\n      more\n");
    }

    #[test]
    fn links() {
        assert_eq!(trip("<http://a.b>\n"), "<http://a.b>\n");
        assert_eq!(trip("<ab@cd.ef>\n"), "<ab@cd.ef>\n");
        assert_eq!(trip("[a *b*](<x y> \"t\")\n"), "[a *b*](<x y> \"t\")\n");
        trip("[a](x(y)z)\n");
        // The parser takes a bare `"` for the start of a title.
        assert_eq!(trip("[a](<http://x/r\">)\n"), "[a](<http://x/r\">)\n");
        // Text equal to a relative target isn't an autolink.
        assert_eq!(trip("[a.md](a.md)\n"), "[a.md](a.md)\n");
    }

    #[test]
    fn an_inline_carrier_over_lines_is_readable() {
        let shown = |raw: &str| inline_carrier("rst", "X", raw);
        assert_eq!(shown("a_\nb"), "[a\\_\nb](omega:rst:X)");
        // The paragraph may indent a line that looks like a block's start.
        assert!(shown("a\n: b").contains("omega64:"));
        for raw in [
            "a\nb",
            "a\n: b",
            "a\n# b",
            "a\n1. b\nc",
            "a\n  b",
            "a \nb",
            "a\n\nb",
            "a\r\nb",
        ] {
            let text = format!("x {} y\n", shown(raw));
            let tree = Panache::default().embed(&text);
            let paragraph = tree.node(tree.root()).children[0];
            let carried = tree.node(paragraph).children[1];
            assert_eq!(tree.raw(carried, &text), raw, "{text}");
        }
        assert!(shown("a\n  b").contains("omega64:"));
    }

    #[test]
    fn containers() {
        trip("> a\n> b\n>\n> - c\n>\n>   d\n");
        trip("3. a\n4. b\n\n- c\n\n  d\n- e\n");
        // Two adjacent bullet lists stay two lists.
        let projected = trip("- a\n\n* b\n");
        assert_eq!(projected, "- a\n\n* b\n");
        // An HTML block on a marker's line: its raw text loses the item's
        // indentation, and the projection puts it back once.
        assert_eq!(
            trip("- <div>\n  body\n  </div>\n"),
            "- <div>\n  body\n  </div>\n"
        );
    }

    #[test]
    fn carriers_round_trip() {
        let mut tree = Tree::new(0);
        let p = tree.push(tree.root(), Kind::Paragraph, vec![0..0]);
        let t = tree.push(p, Kind::Text, vec![0..0]);
        tree.set_attr(t, "value", "see ");
        let raws = [":ref:`x`", "`a\n   b`_", "[*]_ \\ --> ]"];
        for raw in raws {
            let o = tree.push(
                p,
                Kind::Opaque {
                    format: "rst",
                    kind: "INTERPRETED_TEXT".into(),
                },
                vec![0..0],
            );
            tree.set_attr(o, "raw", raw);
        }
        for raw in [
            ".. note:: x\n\n   y\n",
            "-->\n",
            "no newline",
            "\t tabs  \n\n\n",
        ] {
            let o = tree.push(
                tree.root(),
                Kind::Opaque {
                    format: "rst",
                    kind: "DIRECTIVE".into(),
                },
                vec![0..0],
            );
            tree.set_attr(o, "raw", raw);
        }
        let projected = CommonMark.project(&tree, "");
        let again = Panache::default().embed(&projected);
        assert_eq!(again.check(projected.len()), Ok(()));
        assert_eq!(again.semantic(&projected), tree.semantic(""), "{projected}");
    }

    #[test]
    fn deep_sections_use_the_level_annotation() {
        let mut tree = Tree::new(0);
        let mut parent = tree.root();
        for level in 1..=8 {
            parent = tree.push(parent, Kind::Section { level }, vec![0..0]);
            let title = tree.push(parent, Kind::Title, vec![0..0]);
            let t = tree.push(title, Kind::Text, vec![0..0]);
            tree.set_attr(t, "value", format!("L{level}"));
        }
        let projected = CommonMark.project(&tree, "");
        assert!(
            projected.contains("<!-- omega:level 7 -->\n###### L7"),
            "{projected}"
        );
        let again = Panache::default().embed(&projected);
        assert_eq!(again.semantic(&projected), tree.semantic(""), "{projected}");
    }
}
