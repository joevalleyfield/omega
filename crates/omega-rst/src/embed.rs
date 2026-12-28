//! Embedding into Ω's semantic tree (README, "The model"): the CST's
//! constructs that Ω's common vocabulary names become semantic nodes, with
//! their payloads decoded the way docutils defines them; everything else is
//! an opaque leaf covering its CST node, carried exactly (law L8).
//!
//! Sections are the one construct this layer computes rather than reads.
//! The CST keeps section titles flat, because a title's level depends on the
//! titles before it. Levels follow docutils' `check_subsection`: a title's
//! *style* (an overline or not, and the adornment character) gets the next
//! level the first time it appears, and the style keeps that level after.
//! A section runs from its title to the next title of the same or a higher
//! level. A title that skips a level (docutils' "Inconsistent title style")
//! is rejected there and stays an opaque node here, without establishing its
//! style.
//!
//! Decoding (cross-format conventions, shared with the Markdown side):
//!
//! - `Text` nodes are the maximal runs of text between non-text inline
//!   nodes. Escapes are resolved as docutils does (`\*` is `*`, `\ ` and a
//!   backslash before a line ending vanish), soft line breaks are `\n`, each
//!   line's indentation and trailing whitespace are dropped, tabs are
//!   expanded, and the value is trimmed at the start and end of its
//!   paragraph or title.
//! - `InlineCode.value` is the literal's text as written (docutils keeps
//!   backslashes there). `CodeBlock.value` is the literal block dedented,
//!   every line ending in `\n`. One shape of the `code` directive is a code
//!   block too, with its argument as `language`, its value keeping indentation
//!   that the lines share, tabs and blank lines at the ends (see
//!   [`carrier::decode_code_directive`]).
//! - `Link` only exists for links whose target is written inline: an
//!   embedded URI (`` `text <uri>`_ ``), or a standalone URI or email
//!   address. Other references need document-wide resolution and are opaque.
//! - `OrderedList.start` is the first enumerator's number; `enumtype` is
//!   `loweralpha`, `upperalpha`, `lowerroman` or `upperroman` (absent for
//!   arabic).
//! - Empty comments (`..` alone, docutils' idiom for ending a block) and
//!   the declaration of the Ω carrier role aren't content and don't appear.
//!   Carriers (comments and roles naming another format) decode to that
//!   format's opaque nodes, with a `raw` attribute.
//! - An `image` directive is a paragraph that holds only an `Image`, and a
//!   substitution reference to a definition that is one is the `Image` (see
//!   [`crate::image`]).
//! - Every opaque rST node gets a `raw` attribute holding its text
//!   independent of position: dedented, with `\n` line endings and no final
//!   line ending. The same construct then has the same meaning wherever it
//!   sits, except for a tab it keeps, which is as wide as in the source only
//!   at a column that agrees, modulo 8, with the source's. So a block keeps
//!   its tabs only where the column the rST view's default spelling gives it
//!   agrees with the column it has in the source (see
//!   [`Embedder::respell_tabs`]); elsewhere they are the spaces docutils
//!   reads (see [`dedented`]).

// Span lists (`vec![start..end]`) are lists of ranges by design.
#![allow(clippy::single_range_in_vec_init)]

use std::collections::HashSet;
use std::fmt::Write as _;
use std::ops::Range;

use omega_core::{
    Among, Block, Embed, Inventory, Kind, NodeId, Reading, Tree, collapsed, link_key,
};
use omega_core::{Canon, HeadingSpellings};
use rowan::NodeOrToken;

use crate::block::list::describe_enumerator;
use crate::block::{admonition, table};
use crate::carrier;
use crate::image::{self, Picture};
use crate::names::{Names, address, holds_blocks};
use crate::project::{ADMONITION_INDENT, DEFINITION_INDENT, QUOTE_INDENT, item_columns};
use crate::text::{
    column_at, dedented, dedented_untabbed, expand, is_blank_char, tab_reaches_past, unescape,
};
use crate::{Rst, SyntaxKind, SyntaxNode, SyntaxToken};

type Element = NodeOrToken<SyntaxNode, SyntaxToken>;

/// A top-level CST element as the core compares it: its text, and its kinds
/// and token texts without positions.
fn block(element: &Element) -> Block {
    let mut block = Block {
        text: String::new(),
        shape: String::new(),
    };
    describe(element, &mut block);
    block
}

fn describe(element: &Element, into: &mut Block) {
    match element {
        NodeOrToken::Node(node) => {
            into.shape.push('(');
            into.shape.push(kind_mark(node.kind() as u16));
            for child in node.children_with_tokens() {
                describe(&child, into);
            }
            into.shape.push(')');
        }
        NodeOrToken::Token(token) => {
            into.text.push_str(token.text());
            into.shape.push(kind_mark(token.kind() as u16));
            // The length keeps a token's text from reading as more structure.
            let _ = write!(into.shape, "{}:", token.text().len());
            into.shape.push_str(token.text());
        }
    }
}

/// A syntax kind as one character, from a private-use area.
fn kind_mark(kind: u16) -> char {
    char::from_u32(0xF_0000 + u32::from(kind)).expect("a private-use character")
}

/// What the parser makes of markup docutils reports an error for: an inline
/// start-string with no end (or a role clash), and lines it drops.
const ERRORS: [SyntaxKind; 2] = [SyntaxKind::PROBLEMATIC, SyntaxKind::ERROR];

impl Embed for Rst {
    fn unparsed(&self, source: &str) -> Vec<String> {
        crate::parse(source)
            .descendants()
            .filter(|node| ERRORS.contains(&node.kind()))
            .map(|node| node.text().to_string())
            .collect()
    }

    fn reports_error(&self, kind: &str) -> bool {
        ERRORS.iter().any(|error| format!("{error:?}") == kind)
    }

    fn format(&self) -> &'static str {
        "rst"
    }

    fn enumerator_spelling(&self, enumtype: Option<&str>, ordinal: u64) -> Option<String> {
        crate::block::list::enumerator_text(enumtype, ordinal)
    }

    fn read(&self, source: &str) -> Reading {
        self.read_among(source, &[])
    }

    fn read_among(&self, source: &str, names: &[String]) -> Reading {
        read(source, names, false)
    }

    fn rename_links(
        &self,
        tree: &Tree,
        source: &str,
        old: &str,
        new: &str,
    ) -> Vec<(Range<usize>, String)> {
        let mut edits = crate::names::renamed_references(source, old, new);
        // The lines of the table cells passed so far, with how much longer the
        // text of each gets.
        let mut lines: Vec<(Range<usize>, isize)> = Vec::new();
        for id in tree.preorder() {
            let node = tree.node(id);
            if node.kind == Kind::TableCell {
                lines.extend(node.spans.iter().map(|span| (span.clone(), 0)));
            }
            let by = node.attrs.get("reference");
            if node.kind != Kind::Link || by.is_none_or(|name| link_key(name) != link_key(old)) {
                continue;
            }
            let at = node.extent();
            let raw = &source[at.clone()];
            // Links in one carrier share its place.
            if edits.iter().any(|(seen, _)| *seen == at) {
                continue;
            }
            let spelled = crate::names::renamed(raw, old, new)
                .or_else(|| carrier::rename_nested(raw, old, new));
            if let Some(text) = spelled {
                let inside = |(line, _): &&mut (Range<usize>, isize)| {
                    line.start <= at.start && at.end <= line.end
                };
                if let Some((_, longer)) = lines.iter_mut().find(inside) {
                    *longer += text.chars().count() as isize - raw.chars().count() as isize;
                }
                edits.push((at, text));
            }
        }
        // What follows a cell on its line stays in its column, if the blanks
        // between allow it.
        for (line, longer) in lines {
            let rest = source[line.end..].lines().next().unwrap_or_default();
            let blanks = rest.len() - rest.trim_start_matches(' ').len();
            if rest.trim().is_empty() || longer == 0 {
                continue;
            }
            let room = blanks.min(longer.max(0).unsigned_abs());
            let pad = " ".repeat(longer.min(0).unsigned_abs());
            edits.push((line.end..line.end + room, pad));
        }
        edits
    }

    fn unread_links(&self, tree: &Tree, source: &str, name: &str) -> usize {
        let unread = tree.preorder().into_iter().filter(|&id| {
            matches!(&tree.node(id).kind, Kind::Opaque { format: "rst", .. })
                && crate::names::may_refer(&tree.raw(id, source), name)
        });
        unread.count()
    }

    /// rST fixes a section's level by the order its adornment style first
    /// appears, so a heading at a level the document already has reuses that
    /// level's style, and one a level deeper than any takes a style the
    /// document hasn't used. Any other level has no spelling.
    fn spellings(&self, tree: &Tree, source: &str) -> Inventory {
        crate::spellings(tree, source)
    }

    fn heading_spellings(
        &self,
        tree: &Tree,
        source: &str,
        level: usize,
        title: &str,
        canon: &Canon,
    ) -> HeadingSpellings {
        // The (overlined, character) style of each level, from the sections
        // the document has.
        let mut styles: Vec<Option<(bool, char)>> = Vec::new();
        for node in tree.preorder() {
            let Kind::Section { level: l } = tree.node(node).kind else {
                continue;
            };
            let Some(&heading) = tree.node(node).children.first() else {
                continue;
            };
            let text = &source[tree.node(heading).extent()];
            let lines: Vec<&str> = text.lines().collect();
            let Some(rule) = lines.last().filter(|_| lines.len() >= 2) else {
                continue;
            };
            let Some(c) = rule.chars().next() else {
                continue;
            };
            if c.is_alphanumeric() || !rule.chars().all(|x| x == c) {
                continue;
            }
            if styles.len() < l {
                styles.resize(l, None);
            }
            styles[l - 1].get_or_insert((lines.len() >= 3 && lines[0] == *rule, c));
        }
        let spelled = |(overline, c): (bool, char)| {
            let rule = c.to_string().repeat(title.chars().count().max(3));
            if overline {
                format!("{rule}\n{title}\n{rule}\n")
            } else {
                format!("{title}\n{rule}\n")
            }
        };
        // The chosen style's adornment for the level, if it lists one.
        let styled: Vec<String> = level
            .checked_sub(1)
            .and_then(|at| canon.adornments.get(at))
            .map(|&adornment| spelled(adornment))
            .into_iter()
            .collect();
        let usual = match styles.get(level.wrapping_sub(1)) {
            Some(Some(style)) => Some(*style),
            _ if level == styles.len() + 1 && styles.iter().all(Option::is_some) => {
                let used: Vec<char> = styles.iter().flatten().map(|&(_, c)| c).collect();
                "=-`:'\"~^_*+#"
                    .chars()
                    .find(|c| !used.contains(c))
                    .map(|c| (false, c))
            }
            _ => None,
        };
        HeadingSpellings::styled(styled, usual.map(spelled).into_iter().collect())
    }
}

/// The front end as it reads for the residual: a link by name and the
/// definition of one have the text they are written as, too, in `raw` (README,
/// "Named links"), and an admonition has the title it is written with, line
/// breaks and all.
pub(crate) struct Written;

impl Embed for Written {
    fn format(&self) -> &'static str {
        "rst"
    }

    fn read(&self, source: &str) -> Reading {
        self.read_among(source, &[])
    }

    fn read_among(&self, source: &str, names: &[String]) -> Reading {
        read(source, names, true)
    }
}

/// Read `source`, part of a document that also defines the link names `names`.
/// `written`: see [`Written`].
fn read(source: &str, names: &[String], written: bool) -> Reading {
    let cst = crate::parse(source);
    let mut embedder = Embedder::new(source, Names::of(&cst, source, names), written);
    embedder.document(&cst);
    // The titles are read first, then the links that go by their words.
    let titles: Vec<String> = embedder
        .tree
        .preorder()
        .into_iter()
        .filter(|&n| embedder.tree.node(n).kind == Kind::Title)
        .filter_map(|n| embedder.tree.title_words(n))
        .collect();
    if !titles.is_empty() {
        let mut names = Names::of(&cst, source, names);
        let headings = names.add_titles(&titles);
        let refers = |n: SyntaxNode| {
            matches!(n.kind(), SyntaxKind::REFERENCE | SyntaxKind::TABLE)
                || n.kind() == SyntaxKind::INTERPRETED_TEXT
                // An image's link can go by a title.
                || n.kind() == SyntaxKind::SUBSTITUTION_REFERENCE
                || n.kind() == SyntaxKind::DIRECTIVE
        };
        if cst.descendants().any(refers) {
            embedder = Embedder::new(source, names, written);
            embedder.document(&cst);
        }
        embedder.tree.set_heading_names(headings);
    }
    embedder.respell_tabs();
    let substitutions = std::mem::take(&mut embedder.names.substitution_texts);
    embedder.tree.set_substitutions(substitutions);
    // A name is resolved in Ω's semantic layer, not in the CST, so no block's
    // syntax depends on a definition elsewhere.
    Reading {
        tree: embedder.tree,
        blocks: cst.children_with_tokens().map(|e| block(&e)).collect(),
        definitions: String::new(),
    }
}

/// A piece of an inline run: decoded text with the source it came from, or
/// an inline construct.
enum Seg {
    Text(String, Range<usize>),
    Node(SyntaxNode),
}

struct Embedder<'a> {
    source: &'a str,
    /// The names of links.
    names: Names,
    /// Whether the tree says how the text is written too: see [`Written`].
    written: bool,
    tree: Tree,
    /// While a paragraph with a [`carrier::hard_breaks_comment`] is read:
    /// the line ends that were hard, and how many line ends of its text have
    /// been read.
    hard: Option<(Vec<usize>, usize)>,
    /// While a title with a [`carrier::breaks_comment`] is read: the
    /// positions of the spaces that were hard breaks, and how many
    /// characters of its text have been read.
    title_hard: Option<(Vec<usize>, usize)>,
    /// The text node that a carried tab was last added to, so the text
    /// beside the tab joins it: `a`, a tab and `b` are one run of text.
    tab_text: Option<NodeId>,
    /// While the first paragraph of a task item is read: the bytes its
    /// checkbox takes, which are not its text.
    checkbox: usize,
    /// Where the parts of the lists of images' definitions start
    /// ([`image::listed`]).
    listed: HashSet<usize>,
}

impl<'a> Embedder<'a> {
    fn new(source: &'a str, names: Names, written: bool) -> Self {
        Self {
            source,
            names,
            written,
            tree: Tree::new(source.len()),
            hard: None,
            title_hard: None,
            tab_text: None,
            checkbox: 0,
            listed: HashSet::new(),
        }
    }

    fn document(&mut self, cst: &SyntaxNode) {
        self.find_lists(cst);
        let root = self.tree.root();
        let blocks: Vec<SyntaxNode> = cst.children().collect();
        let mut levels = title_levels(&blocks);
        // Where each block's section would start: at its title, or at the
        // comment before it that gives the title's level.
        let mut starts: Vec<usize> = blocks.iter().map(|b| range(b).start).collect();
        let mut annotation = vec![false; blocks.len()];
        let mut breaks: Vec<Option<(Vec<usize>, Vec<usize>)>> = vec![None; blocks.len()];
        for i in 0..blocks.len() {
            if levels[i].is_none() {
                continue;
            }
            // The comments just before a title, each an annotation on it.
            let mut j = i;
            while let Some(k) = (0..j)
                .rev()
                .find(|&k| blocks[k].kind() != SyntaxKind::BLANK_LINE)
            {
                if blocks[k].kind() != SyntaxKind::COMMENT {
                    break;
                }
                let raw = self.raw_block(&blocks[k]);
                if let Some(level) = carrier::decode_level(&raw) {
                    levels[i] = Some(level);
                } else if let Some(list) = carrier::decode_breaks(&raw) {
                    breaks[i] = Some(list);
                } else {
                    break;
                }
                starts[i] = range(&blocks[k]).start;
                annotation[k] = true;
                j = k;
            }
        }
        let len = self.source.len();
        // Where each accepted title's section ends: at the next accepted
        // title of the same or a higher level, or at the end of the source.
        let ends: Vec<usize> = (0..blocks.len())
            .map(|i| {
                let Some(level) = levels[i] else {
                    return len;
                };
                (i + 1..blocks.len())
                    .find(|&j| levels[j].is_some_and(|l| l <= level))
                    .map_or(len, |j| starts[j])
            })
            .collect();

        // Open sections, innermost last, each with its level.
        let mut open: Vec<(NodeId, usize)> = Vec::new();
        for (i, block) in blocks.iter().enumerate() {
            if annotation[i] {
                continue;
            }
            if let Some(level) = levels[i] {
                while open.last().is_some_and(|&(_, l)| l >= level) {
                    open.pop();
                }
                let parent = open.last().map_or(root, |&(id, _)| id);
                let title = range(block);
                let section =
                    self.tree
                        .push(parent, Kind::Section { level }, vec![starts[i]..ends[i]]);
                let node = self.tree.push(section, Kind::Title, vec![title]);
                let elems = title_elements(block);
                self.title_hard = breaks[i].as_ref().map(|(_, hard)| (hard.clone(), 0));
                self.inline(node, &elems, true);
                self.title_hard = None;
                if let Some((soft, _)) = &breaks[i] {
                    self.restore_breaks(node, soft);
                }
                open.push((section, level));
            } else {
                let parent = open.last().map_or(root, |&(id, _)| id);
                self.block(parent, block);
            }
        }
    }

    /// Turn the spaces a [`carrier::breaks_comment`] names back into line
    /// breaks. A position that is not a space (the title was edited) is
    /// left alone.
    fn restore_breaks(&mut self, title: NodeId, positions: &[usize]) {
        let children = self.tree.node(title).children.clone();
        let mut offset = 0;
        for slot in carrier::break_slots(&self.tree, &children) {
            if self.tree.node(slot).kind == Kind::HardBreak {
                offset += 1;
                continue;
            }
            let value = self
                .tree
                .node(slot)
                .attrs
                .get("value")
                .cloned()
                .unwrap_or_default();
            let width = value.chars().count();
            let mut chars: Vec<char> = value.chars().collect();
            let mut changed = false;
            for &p in positions {
                if p >= offset && p < offset + width && chars[p - offset] == ' ' {
                    chars[p - offset] = '\n';
                    changed = true;
                }
            }
            if changed {
                self.tree
                    .set_attr(slot, "value", chars.into_iter().collect::<String>());
            }
            offset += width;
        }
    }

    /// A tab kept in a block's raw text is as wide as in the source only
    /// where the block is put at a column that agrees, modulo 8, with its
    /// column in the source. The rST view writes lists and quotes in its own
    /// spelling, so where the column that spelling gives a block disagrees
    /// with the source's, the block's tabs are written as the spaces docutils
    /// reads them as (see [`dedented_untabbed`]). Inline nodes sit wherever
    /// the text puts them and are left as they are.
    fn respell_tabs(&mut self) {
        let mut stack = vec![(self.tree.root(), 0usize)];
        let mut changes = Vec::new();
        while let Some((id, column)) = stack.pop() {
            let node = self.tree.node(id);
            match &node.kind {
                Kind::Document | Kind::Section { .. } => {
                    stack.extend(node.children.iter().map(|&c| (c, column)));
                }
                Kind::BlockQuote => {
                    stack.extend(node.children.iter().map(|&c| (c, column + QUOTE_INDENT)));
                }
                Kind::BulletList | Kind::OrderedList => {
                    let columns = item_columns(&self.tree, id, column);
                    for (&item, column) in node.children.iter().zip(columns) {
                        stack.extend(self.tree.node(item).children.iter().map(|&c| (c, column)));
                    }
                }
                Kind::Admonition => {
                    let column = column + ADMONITION_INDENT;
                    stack.extend(node.children.iter().map(|&c| (c, column)));
                }
                Kind::DefinitionList | Kind::DefinitionItem => {
                    stack.extend(node.children.iter().map(|&c| (c, column)));
                }
                Kind::Definition => {
                    let column = column + DEFINITION_INDENT;
                    stack.extend(node.children.iter().map(|&c| (c, column)));
                }
                Kind::Opaque { format: "rst", .. } => {
                    let extent = node.extent();
                    if node.attrs.get("raw").is_some_and(|raw| raw.contains('\t')) {
                        let lead = self.source[extent.clone()]
                            .find(|c| c != ' ' && c != '\t')
                            .unwrap_or(0);
                        let at = column_at(self.source, extent.start + lead);
                        if at % 8 != column % 8 {
                            changes.push((
                                id,
                                dedented_untabbed(self.source, extent.start, extent.end),
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        for (id, raw) in changes {
            self.tree.set_attr(id, "raw", raw);
        }
    }

    fn range_text(&self, range: Range<usize>) -> &str {
        &self.source[range]
    }

    /// A node's text, positioned: see [`dedented`].
    fn raw_block(&self, node: &SyntaxNode) -> String {
        let r = range(node);
        dedented(self.source, r.start, r.end, None)
    }

    /// A decoded carrier: the opaque construct of another format, or the
    /// math that the native spellings could not hold.
    fn carried(&mut self, parent: NodeId, carried: carrier::Carried, at: Range<usize>) {
        if carried.format == "math" {
            let id = self.tree.push(parent, Kind::Math, vec![at]);
            self.tree.set_attr(id, "source", carried.raw);
            if carried.kind == "DISPLAY" {
                self.tree.set_attr(id, "display", "true");
            }
            return;
        }
        if let Some((code, language)) = blank_code_of(&carried) {
            self.code_node(parent, at, code, language, None);
            return;
        }
        if carried.format == "md"
            && carried.kind == "BLOCK_QUOTE"
            && carrier::is_empty_quote(&carried.raw)
        {
            self.tree.push(parent, Kind::BlockQuote, vec![at]);
            return;
        }
        if carried.format == "nest"
            && let Some(frags) = carrier::decode_nest(&carried.raw)
            && frags
                .iter()
                .flat_map(carrier::Frag::names)
                .all(|name| self.names.knows_as(name))
        {
            for frag in &frags {
                self.fragment(parent, frag, &at);
            }
            return;
        }
        let id = self.tree.push(
            parent,
            Kind::Opaque {
                format: carried.format,
                kind: carried.kind,
            },
            vec![at],
        );
        self.tree.set_attr(id, "raw", carried.raw);
    }

    fn code_node(
        &mut self,
        parent: NodeId,
        at: Range<usize>,
        value: String,
        language: Option<String>,
        info: Option<String>,
    ) {
        let id = self.tree.push(parent, Kind::CodeBlock, vec![at]);
        self.tree.set_attr(id, "value", value);
        if let Some(language) = language {
            self.tree.set_attr(id, "language", language);
        }
        if let Some(info) = info {
            self.tree.set_attr(id, "info", info);
        }
    }

    /// The code block `block`, at `at`, with what a comment before it adds
    /// (see [`carrier::code_info_comment`]).
    fn code(
        &mut self,
        parent: NodeId,
        block: &SyntaxNode,
        mut at: Range<usize>,
        value: String,
        mut language: Option<String>,
    ) {
        let mut info = None;
        if let Some(comment) = Self::comment_before_code(block)
            && let Some((named, extra)) =
                carrier::decode_code_info(&self.raw_block(&comment), language.as_deref())
        {
            at.start = range(&comment).start;
            (language, info) = (named, extra);
        }
        self.code_node(parent, at, value, language, info);
    }

    /// The comment before `block`, with only blank lines and a literal
    /// block's `::` between.
    fn comment_before_code(block: &SyntaxNode) -> Option<SyntaxNode> {
        let mut before = block.prev_sibling_or_token();
        while let Some(element) = before {
            match element {
                NodeOrToken::Node(node) if node.kind() == SyntaxKind::BLANK_LINE => {
                    before = node.prev_sibling_or_token();
                }
                NodeOrToken::Node(node) => {
                    return (node.kind() == SyntaxKind::COMMENT).then_some(node);
                }
                NodeOrToken::Token(token) => before = token.prev_sibling_or_token(),
            }
        }
        None
    }

    /// Whether `comment` gives the code block after it an info string.
    fn describes_code_after(&self, comment: &SyntaxNode) -> bool {
        let block = std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
            .find(|n| n.kind() != SyntaxKind::BLANK_LINE);
        let language = match block {
            Some(block) => match block.kind() {
                SyntaxKind::LITERAL_BLOCK => None,
                SyntaxKind::DIRECTIVE => {
                    match carrier::decode_code_directive(&self.raw_block(&block)) {
                        Some((_, language)) => language,
                        None => return false,
                    }
                }
                SyntaxKind::COMMENT => {
                    match carrier::decode_block(&self.raw_block(&block))
                        .as_ref()
                        .and_then(blank_code_of)
                    {
                        Some((_, language)) => language,
                        None => return false,
                    }
                }
                _ => return false,
            },
            None => return false,
        };
        carrier::decode_code_info(&self.raw_block(comment), language.as_deref()).is_some()
    }

    /// The node for a piece of a `nest` carrier; all of them take the
    /// carrier's span.
    fn fragment(&mut self, parent: NodeId, frag: &carrier::Frag, at: &Range<usize>) {
        use carrier::Frag;
        let (kind, value, kids): (Kind, Option<&str>, &[Frag]) = match frag {
            Frag::Break => {
                self.tree.push(parent, Kind::HardBreak, vec![at.clone()]);
                return;
            }
            Frag::Tab | Frag::Space => {
                if let Some((_, seen)) = self.title_hard.as_mut() {
                    *seen += 1;
                }
                let text = if matches!(frag, Frag::Tab) { "\t" } else { " " };
                self.add_text(parent, text, at.clone(), true);
                return;
            }
            Frag::Image(attrs) => {
                let id = self.tree.push(parent, Kind::Image, vec![at.clone()]);
                for (key, value) in attrs {
                    self.tree.set_attr(id, key, value.as_str());
                }
                return;
            }
            Frag::Math { source, display } => {
                let id = self.tree.push(parent, Kind::Math, vec![at.clone()]);
                self.tree.set_attr(id, "source", source.as_str());
                if *display {
                    self.tree.set_attr(id, "display", "true");
                }
                return;
            }
            Frag::Opaque { format, kind, raw } => {
                let kind = Kind::Opaque {
                    format,
                    kind: kind.clone(),
                };
                let id = self.tree.push(parent, kind, vec![at.clone()]);
                self.tree.set_attr(id, "raw", raw.as_str());
                return;
            }
            Frag::Text(t) | Frag::Code(t) => {
                if let Some((_, seen)) = self.title_hard.as_mut() {
                    *seen += t.chars().count();
                }
                let kind = if matches!(frag, Frag::Text(_)) {
                    Kind::Text
                } else {
                    Kind::InlineCode
                };
                (kind, Some(t), &[])
            }
            Frag::Em(k) => (Kind::Emphasis, None, k),
            Frag::Strong(k) => (Kind::Strong, None, k),
            Frag::Link(.., k) | Frag::Named(.., k) => (Kind::Link, None, k),
        };
        let id = self.tree.push(parent, kind, vec![at.clone()]);
        if let Some(value) = value {
            self.tree.set_attr(id, "value", value);
        }
        if let Frag::Named(name, _) = frag {
            self.tree.set_attr(id, "reference", collapsed(name));
        }
        if let Frag::Link(target, title, attributes, _) = frag {
            self.tree.set_attr(id, "target", target.as_str());
            if let Some(title) = title {
                self.tree.set_attr(id, "title", title.as_str());
            }
            if let Some(attributes) = attributes {
                self.tree.set_attr(id, "attributes", attributes.as_str());
            }
        }
        for kid in kids {
            self.fragment(id, kid, at);
        }
    }

    /// The locked text that `comment` and what follows it show (README,
    /// "Locked blocks in rST"), and where they end: a marker, `::`, and a
    /// literal block indented under the marker, with only blank lines
    /// between. `None` leaves each to be read as what it is.
    fn verbatim(&self, comment: &SyntaxNode) -> Option<(carrier::Carried, usize)> {
        use SyntaxKind::*;
        if self.tab_past_column(&range(comment)) {
            return None;
        }
        let marker = carrier::decode_marker(&self.raw_block(comment))?;
        let mut colons = false;
        let mut next = comment.next_sibling_or_token();
        let block = loop {
            match next? {
                NodeOrToken::Node(node) if node.kind() == BLANK_LINE => {
                    next = node.next_sibling_or_token();
                }
                NodeOrToken::Node(node) if node.kind() == LITERAL_BLOCK && colons => break node,
                NodeOrToken::Node(_) => return None,
                NodeOrToken::Token(token) => {
                    match token.kind() {
                        LITERAL_MARKER if !colons => colons = true,
                        WHITESPACE | NEWLINE => {}
                        _ => return None,
                    }
                    next = token.next_sibling_or_token();
                }
            }
        };
        // The marker's column, plus the three that put the block under it.
        let at = range(comment).start;
        let dots = at + self.source[at..].find("..")?;
        let under = " ".repeat(column_at(self.source, dots) + 3);
        let r = range(&block);
        let from = self.source[..r.start]
            .rfind(['\n', '\r'])
            .map_or(0, |i| i + 1);
        let text = self.source[from..r.end]
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let shown = text
            .strip_suffix('\n')
            .unwrap_or(&text)
            .split('\n')
            .map(|line| {
                line.strip_prefix(under.as_str())
                    .or_else(|| line.chars().all(is_blank_char).then_some(""))
            })
            .collect::<Option<Vec<_>>>()?;
        Some((marker.restore(&shown)?, r.end))
    }

    /// The next block after `comment`, with only blank lines between, if it
    /// is a paragraph.
    fn paragraph_after(comment: &SyntaxNode) -> Option<SyntaxNode> {
        let mut next = comment.next_sibling_or_token();
        while let Some(element) = next {
            match element {
                NodeOrToken::Node(node) if node.kind() == SyntaxKind::BLANK_LINE => {
                    next = node.next_sibling_or_token();
                }
                NodeOrToken::Node(node) if node.kind() == SyntaxKind::PARAGRAPH => {
                    return Some(node);
                }
                NodeOrToken::Node(_) => return None,
                NodeOrToken::Token(token) => next = token.next_sibling_or_token(),
            }
        }
        None
    }

    /// The comment before `paragraph`, with only blank lines between, if it
    /// is a [`carrier::hard_breaks_comment`]: where it starts, and the line
    /// ends it names.
    fn hard_breaks_before(&self, paragraph: &SyntaxNode) -> Option<(usize, Vec<usize>)> {
        let mut before = paragraph.prev_sibling_or_token();
        while let Some(element) = before {
            match element {
                NodeOrToken::Node(node) if node.kind() == SyntaxKind::BLANK_LINE => {
                    before = node.prev_sibling_or_token();
                }
                NodeOrToken::Node(node) if node.kind() == SyntaxKind::COMMENT => {
                    let ends = carrier::decode_hard_breaks(&self.raw_block(&node))?;
                    return Some((range(&node).start, ends));
                }
                NodeOrToken::Node(_) => return None,
                NodeOrToken::Token(token) => before = token.prev_sibling_or_token(),
            }
        }
        None
    }

    /// Where the [`carrier::TASKS_COMMENT`] before `list` starts, if one is
    /// there with only blank lines between.
    fn tasks_comment(&self, list: &SyntaxNode) -> Option<usize> {
        let mut before = list.prev_sibling_or_token();
        while let Some(element) = before {
            match element {
                NodeOrToken::Node(node) if node.kind() == SyntaxKind::BLANK_LINE => {
                    before = node.prev_sibling_or_token();
                }
                NodeOrToken::Node(node) => {
                    return (node.kind() == SyntaxKind::COMMENT
                        && self.raw_block(&node).trim() == carrier::TASKS_COMMENT)
                        .then(|| range(&node).start);
                }
                NodeOrToken::Token(token) => before = token.prev_sibling_or_token(),
            }
        }
        None
    }

    /// Where `list` starts with the comments that annotate it (README, "Task
    /// items" and "A list's spacing across views"), which are part of it.
    fn annotated_start(&self, list: &SyntaxNode) -> usize {
        std::iter::successors(list.prev_sibling(), SyntaxNode::prev_sibling)
            .filter(|n| n.kind() != SyntaxKind::BLANK_LINE)
            .take_while(|n| self.annotates_a_list(n))
            .last()
            .map_or_else(|| range(list).start, |n| range(&n).start)
    }

    fn annotates_a_list(&self, node: &SyntaxNode) -> bool {
        node.kind() == SyntaxKind::COMMENT
            && [
                carrier::TASKS_COMMENT,
                carrier::TIGHT_COMMENT,
                carrier::LOOSE_COMMENT,
            ]
            .contains(&self.raw_block(node).trim())
    }

    /// Whether a list is the next thing after `comment`, blank lines and other
    /// comments on the list aside.
    fn list_after(&self, comment: &SyntaxNode) -> bool {
        std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
            .find(|n| n.kind() != SyntaxKind::BLANK_LINE && !self.annotates_a_list(n))
            .is_some_and(|n| {
                matches!(
                    n.kind(),
                    SyntaxKind::BULLET_LIST | SyntaxKind::ENUMERATED_LIST
                )
            })
    }

    /// The first block of `item`: blank lines and a paragraph's own
    /// hard-breaks comment aside.
    fn first_of(&self, item: &SyntaxNode) -> Option<SyntaxNode> {
        item.children().find(|n| match n.kind() {
            SyntaxKind::BLANK_LINE => false,
            SyntaxKind::COMMENT => carrier::decode_hard_breaks(&self.raw_block(n)).is_none(),
            _ => true,
        })
    }

    /// The checkbox `paragraph` begins with, if it is the first paragraph of
    /// an item of a list under a [`carrier::TASKS_COMMENT`].
    fn task_of(&self, paragraph: &SyntaxNode) -> Option<(bool, usize)> {
        let item = paragraph.parent()?;
        if item.kind() != SyntaxKind::LIST_ITEM {
            return None;
        }
        // Only blank lines and comments on the paragraph come before it.
        if self.first_of(&item)? != *paragraph {
            return None;
        }
        self.tasks_comment(&item.parent()?)?;
        // A paragraph under a comment begins with its indentation.
        let text = &self.source[range(paragraph)];
        let after = text.trim_start_matches([' ', '\t']);
        carrier::task_box(after).map(|(done, len)| (done, text.len() - after.len() + len))
    }

    /// Whether the list item `item` has a checkbox, and if so whether it is
    /// ticked.
    fn task_item(&self, item: &SyntaxNode) -> Option<bool> {
        self.first_of(item)
            .and_then(|first| self.task_of(&first))
            .map(|(done, _)| done)
    }

    /// Whether the hard-breaks comment `comment` is read with the paragraph
    /// after it.
    fn hard_breaks_apply(&self, comment: &SyntaxNode) -> bool {
        Self::paragraph_after(comment).is_some()
    }

    /// Whether `block`, a literal block, is the one a marker before it shows,
    /// and so already read with the marker.
    fn shown_by_a_marker(&self, block: &SyntaxNode) -> bool {
        let mut before = block.prev_sibling_or_token();
        while let Some(element) = before {
            match element {
                NodeOrToken::Node(node) if node.kind() == SyntaxKind::BLANK_LINE => {
                    before = node.prev_sibling_or_token();
                }
                NodeOrToken::Node(node) => {
                    return node.kind() == SyntaxKind::COMMENT
                        && self
                            .verbatim(&node)
                            .is_some_and(|(_, end)| end == range(block).end);
                }
                NodeOrToken::Token(token) => before = token.prev_sibling_or_token(),
            }
        }
        false
    }

    /// Whether, on a line after the first of the block at `r`, a tab in the
    /// indentation reaches past the block's column. Ω writes its own
    /// spellings with spaces there, so such a block isn't read as one: it
    /// stays rST's, with the raw text docutils would read (see
    /// [`dedented`]).
    fn tab_past_column(&self, r: &Range<usize>) -> bool {
        let lead = self.source[r.clone()]
            .find(|c| c != ' ' && c != '\t')
            .unwrap_or(0);
        let column = column_at(self.source, r.start + lead);
        self.source[r.clone()]
            .split(['\n', '\r'])
            .skip(1)
            .any(|line| tab_reaches_past(line, column))
    }

    fn opaque(&mut self, parent: NodeId, node: &SyntaxNode, inline: bool) -> NodeId {
        let r = range(node);
        let raw = if inline {
            dedented(self.source, r.start, r.end, Some(usize::MAX))
        } else {
            self.raw_block(node)
        };
        let id = self.tree.push(
            parent,
            Kind::Opaque {
                format: "rst",
                kind: format!("{:?}", node.kind()),
            },
            vec![r],
        );
        self.tree.set_attr(id, "raw", raw);
        id
    }

    /// Add the semantic counterpart of the block `node` under `parent`;
    /// blank lines have none.
    fn block(&mut self, parent: NodeId, node: &SyntaxNode) {
        use SyntaxKind::*;
        let r = range(node);
        match node.kind() {
            BLANK_LINE => {}
            PARAGRAPH => {
                let checkbox = self.task_of(node);
                if checkbox.is_some_and(|(_, len)| self.source[r.start + len..r.end].trim() == "\\")
                {
                    // A box before a block that is not text.
                    return;
                }
                self.checkbox = checkbox.map_or(0, |(_, len)| len);
                let (start, ends) = match self.hard_breaks_before(node) {
                    Some((start, ends)) => (start, Some(ends)),
                    None => (r.start + self.checkbox, None),
                };
                let id = self.tree.push(parent, Kind::Paragraph, vec![start..r.end]);
                let elems: Vec<Element> = node.children_with_tokens().collect();
                self.hard = ends.map(|ends| (ends, 0));
                self.inline(id, &elems, true);
                self.hard = None;
            }
            BLOCK_QUOTE | BULLET_LIST | LIST_ITEM => {
                let kind = match node.kind() {
                    BLOCK_QUOTE => Kind::BlockQuote,
                    BULLET_LIST => Kind::BulletList,
                    _ => Kind::ListItem,
                };
                // A list's comment about its checkboxes is part of it.
                let start = match node.kind() {
                    BULLET_LIST => self.annotated_start(node),
                    _ => r.start,
                };
                let id = self.tree.push(parent, kind, vec![start..r.end]);
                if node.kind() == LIST_ITEM
                    && let Some(done) = self.task_item(node)
                {
                    let state = if done { "done" } else { "open" };
                    self.tree.set_attr(id, "task", state);
                }
                for child in node.children() {
                    self.block(id, &child);
                }
            }
            ENUMERATED_LIST => {
                let start = self.annotated_start(node);
                let id = self
                    .tree
                    .push(parent, Kind::OrderedList, vec![start..r.end]);
                let marker = node
                    .children()
                    .find(|c| c.kind() == LIST_ITEM)
                    .and_then(|item| {
                        item.children_with_tokens()
                            .filter_map(NodeOrToken::into_token)
                            .find(|t| t.kind() == ENUMERATOR)
                    });
                if let Some((enumtype, start)) = marker.and_then(|m| describe_enumerator(m.text()))
                {
                    self.tree.set_attr(id, "start", start.to_string());
                    if let Some(enumtype) = enumtype {
                        self.tree.set_attr(id, "enumtype", enumtype);
                    }
                }
                for child in node.children() {
                    self.block(id, &child);
                }
            }
            DEFINITION_LIST => self.definition_list(parent, node),
            TABLE => match self.table_cells(node) {
                Some((table, cells)) => self.table(parent, node, table, cells),
                None => {
                    self.opaque(parent, node, false);
                }
            },
            LITERAL_BLOCK if self.shown_by_a_marker(node) => {}
            LITERAL_BLOCK => {
                let value = literal_value(self.range_text(r.clone()));
                self.code(parent, node, r, value, None);
            }
            TRANSITION => {
                self.tree.push(parent, Kind::ThematicBreak, vec![r]);
            }
            TARGET | COMMENT if self.defines(node) => self.definition(parent, node),
            COMMENT if self.titles_a_definition(node) => {}
            COMMENT => {
                let text = self.raw_block(node);
                if text.trim_matches(is_blank_char) == ".." {
                    return;
                }
                if self.annotates_a_list(node) && self.list_after(node) {
                    // An annotation on the list after it.
                    return;
                }
                if self.aligns_a_table(node) {
                    // An annotation on the table after it.
                    return;
                }
                if carrier::decode_hard_breaks(&text).is_some() && self.hard_breaks_apply(node) {
                    // An annotation on the paragraph after it.
                    return;
                }
                if self.describes_code_after(node) {
                    // An annotation on the code block after it.
                    return;
                }
                if self.annotates_an_image(node) || self.listed(node) {
                    return;
                }
                if let Some((carried, end)) = self.verbatim(node) {
                    self.carried(parent, carried, r.start..end);
                } else if !self.tab_past_column(&r)
                    && let Some(carried) = carrier::decode_block(&text)
                {
                    match blank_code_of(&carried) {
                        Some((value, language)) => self.code(parent, node, r, value, language),
                        None => self.carried(parent, carried, r),
                    }
                } else {
                    self.opaque(parent, node, false);
                }
            }
            SUBSTITUTION_DEFINITION if self.listed(node) => {}
            DIRECTIVE if self.image(parent, node) => {}
            DIRECTIVE if holds_blocks(node) => self.admonition(parent, node),
            DIRECTIVE => {
                let raw = self.raw_block(node);
                if carrier::is_role_declaration(&raw) {
                    return;
                }
                if let Some((value, language)) = carrier::decode_code_directive(&raw)
                    // With no option line it is ordinary rST, read as the
                    // spaces docutils reads; with one it is Ω's spelling.
                    && (raw.split('\n').nth(1) == Some("") || !self.tab_past_column(&r))
                {
                    self.code(parent, node, r, value, language);
                    return;
                }
                match math_directive_source(&raw) {
                    Some(source) => {
                        let id = self.tree.push(parent, Kind::Math, vec![r]);
                        self.tree.set_attr(id, "source", source);
                        self.tree.set_attr(id, "display", "true");
                    }
                    None => {
                        self.opaque(parent, node, false);
                    }
                }
            }
            _ => {
                self.opaque(parent, node, false);
            }
        }
    }

    /// Whether `node` is of a list of images' definitions that Ω wrote
    /// (README, "Images"): the comment that begins it, or one in it.
    fn listed(&self, node: &SyntaxNode) -> bool {
        self.listed.contains(&range(node).start)
    }

    fn find_lists(&mut self, cst: &SyntaxNode) {
        if self.written || !self.source.contains(image::LIST) {
            return;
        }
        for comment in cst.descendants() {
            let listed = image::listed(&comment, &|node: &SyntaxNode| self.raw_block(node));
            if !listed.is_empty() {
                self.listed.insert(range(&comment).start);
                self.listed.extend(listed.iter().map(|n| range(n).start));
            }
        }
    }

    /// The image that the directive `node` is.
    fn picture(&self, node: &SyntaxNode) -> Option<Picture> {
        if node.kind() != SyntaxKind::DIRECTIVE {
            return None;
        }
        image::block(&self.raw_block(node)).filter(|picture| self.names.reads(picture))
    }

    /// The comment before `node` that says more of the image it is.
    fn annotates_an_image(&self, comment: &SyntaxNode) -> bool {
        carrier::decode_image(&self.raw_block(comment)).is_some()
            && std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
                .find(|n| n.kind() != SyntaxKind::BLANK_LINE)
                .is_some_and(|n| self.picture(&n).is_some())
    }

    /// An image that stands as a block is a paragraph that is only the image
    /// (README, "Images"). Returns whether the directive `node` is one.
    fn image(&mut self, parent: NodeId, node: &SyntaxNode) -> bool {
        let Some(mut picture) = self.picture(node) else {
            return false;
        };
        let mut at = range(node);
        if let Some(comment) = Self::before(node).filter(|n| n.kind() == SyntaxKind::COMMENT)
            && let Some(said) = carrier::decode_image(&self.raw_block(&comment))
        {
            let plain = picture.clone();
            picture.annotate(&said);
            if !self.names.reads(&picture) {
                picture = plain;
            }
            at.start = range(&comment).start;
        }
        let id = self.tree.push(parent, Kind::Paragraph, vec![at.clone()]);
        picture.place(&mut self.tree, id, &at);
        if self.written {
            let raw = dedented(self.source, at.start, at.end, None);
            self.tree.set_attr(id, "raw", raw);
        }
        true
    }

    /// An admonition whose content the parser read (README, "Admonitions").
    fn admonition(&mut self, parent: NodeId, node: &SyntaxNode) {
        let id = self.tree.push(parent, Kind::Admonition, vec![range(node)]);
        let name = node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| t.kind() == SyntaxKind::DIRECTIVE_NAME);
        let option = node
            .children()
            .find(|n| n.kind() == SyntaxKind::DIRECTIVE_OPTION);
        let kind = match option {
            Some(option) => admonition::class(&option.text().to_string()),
            None => name.and_then(|name| admonition::kind(name.text())),
        };
        if let Some(kind) = kind {
            self.tree.set_attr(id, "kind", kind);
        }
        for child in node.children() {
            match child.kind() {
                SyntaxKind::DIRECTIVE_OPTION => {}
                SyntaxKind::DIRECTIVE_ARGUMENT => {
                    let words = collapsed(&unescape(&child.text().to_string()));
                    let name = kind.map(omega_core::admonition_name);
                    if !self.written && name == Some(words) {
                        continue;
                    }
                    let title = self
                        .tree
                        .push(id, Kind::AdmonitionTitle, vec![range(&child)]);
                    let elems: Vec<Element> = child.children_with_tokens().collect();
                    self.inline(title, &elems, true);
                    if !self.written {
                        self.tree.on_one_line(title);
                    }
                }
                _ => self.block(id, &child),
            }
        }
    }

    /// The rows of the table `node`, and what each cell says, read on its own as
    /// docutils does. `None` for a table outside the model (README, "Tables").
    fn table_cells(&self, node: &SyntaxNode) -> Option<(table::Plain, Vec<Vec<CellText>>)> {
        let plain = table::plain(node, self.source)?;
        let cells = plain
            .rows
            .iter()
            .map(|row| {
                let read = |cell| CellText::read(cell, &self.names, self.written);
                row.cells.iter().map(read).collect()
            })
            .collect::<Option<Vec<Vec<_>>>>()?;
        Some((plain, cells))
    }

    fn table(
        &mut self,
        parent: NodeId,
        node: &SyntaxNode,
        plain: table::Plain,
        cells: Vec<Vec<CellText>>,
    ) {
        let mut at = range(node);
        let align = Self::before(node)
            .filter(|comment| self.aligns_a_table(comment))
            .and_then(|comment| {
                at.start = range(&comment).start;
                carrier::decode_align(&self.raw_block(&comment)).map(str::to_owned)
            });
        let id = self.tree.push(parent, Kind::Table, vec![at]);
        if let Some(align) = align {
            self.tree.set_attr(id, "align", align);
        }
        for (n, (row, cells)) in plain.rows.into_iter().zip(cells).enumerate() {
            let row = self.tree.push(id, Kind::TableRow, vec![row.range]);
            if n == 0 {
                self.tree.set_attr(row, "header", "true");
            }
            for cell in cells {
                cell.place(&mut self.tree, row);
            }
        }
    }

    /// The block before `node`, blank lines aside.
    fn before(node: &SyntaxNode) -> Option<SyntaxNode> {
        std::iter::successors(node.prev_sibling(), SyntaxNode::prev_sibling)
            .find(|n| n.kind() != SyntaxKind::BLANK_LINE)
    }

    /// Whether `comment` names the alignment of each column of the table after
    /// it.
    fn aligns_a_table(&self, comment: &SyntaxNode) -> bool {
        if comment.kind() != SyntaxKind::COMMENT {
            return false;
        }
        let text = self.raw_block(comment);
        let Some(align) = carrier::decode_align(&text) else {
            return false;
        };
        std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
            .find(|n| n.kind() != SyntaxKind::BLANK_LINE)
            .and_then(|table| self.table_cells(&table))
            .is_some_and(|(plain, _)| plain.rows[0].cells.len() == align.split(' ').count())
    }

    /// A definition list. An item whose body is the comment that says its
    /// term shares the next item's definition is one item with that one.
    fn definition_list(&mut self, parent: NodeId, node: &SyntaxNode) {
        use SyntaxKind::*;
        // A term that says nothing (`\` alone on its line) has no spelling
        // in the other formats.
        let blank = |part: &SyntaxNode| {
            let elems: Vec<Element> = part.children_with_tokens().collect();
            matches!(part.kind(), TERM | CLASSIFIER) && self.segments(&elems, true, true).is_empty()
        };
        if node
            .children()
            .any(|item| item.children().any(|p| blank(&p)))
        {
            self.opaque(parent, node, false);
            return;
        }
        let list = self
            .tree
            .push(parent, Kind::DefinitionList, vec![range(node)]);
        let items: Vec<SyntaxNode> = node
            .children()
            .filter(|c| c.kind() == DEFINITION_LIST_ITEM)
            .collect();
        let mut from = 0;
        while from < items.len() {
            let mut last = from;
            while last + 1 < items.len() && self.body_is(&items[last], carrier::SAME_AS_NEXT) {
                last += 1;
            }
            let span = range(&items[from]).start..range(&items[last]).end;
            let item = self.tree.push(list, Kind::DefinitionItem, vec![span]);
            for shared in &items[from..=last] {
                for part in shared.children() {
                    let kind = match part.kind() {
                        TERM => Kind::Term,
                        CLASSIFIER => Kind::Classifier,
                        _ => continue,
                    };
                    let id = self.tree.push(item, kind, vec![range(&part)]);
                    let elems: Vec<Element> = part.children_with_tokens().collect();
                    self.inline(id, &elems, true);
                }
            }
            if !self.body_is(&items[last], carrier::NO_DEFINITION)
                && let Some(body) = items[last].children().find(|c| c.kind() == DEFINITION)
            {
                self.definitions(item, &body);
            }
            from = last + 1;
        }
    }

    /// Whether the body of the definition list item `item` is the comment
    /// `mark` and nothing else.
    fn body_is(&self, item: &SyntaxNode, mark: &str) -> bool {
        let body = item
            .children()
            .find(|c| c.kind() == SyntaxKind::DEFINITION)
            .into_iter()
            .flat_map(|body| body.children())
            .filter(|c| c.kind() != SyntaxKind::BLANK_LINE)
            .collect::<Vec<_>>();
        matches!(body.as_slice(), [only] if self.is_mark(only, mark))
    }

    fn is_mark(&self, node: &SyntaxNode, mark: &str) -> bool {
        node.kind() == SyntaxKind::COMMENT && self.raw_block(node).trim() == mark
    }

    /// The definitions in the body of an item: one, or more where the comment
    /// that starts another stands in it. An empty first one is a definition
    /// where the body begins with that comment.
    fn definitions(&mut self, item: NodeId, body: &SyntaxNode) {
        let blocks: Vec<SyntaxNode> = body
            .children()
            .filter(|c| c.kind() != SyntaxKind::BLANK_LINE)
            .collect();
        let marks: Vec<usize> = (0..blocks.len())
            .filter(|&n| self.is_mark(&blocks[n], carrier::DEFINITION))
            .collect();
        let mut starts = marks.clone();
        if starts.first() != Some(&0) {
            starts.insert(0, 0);
        }
        for (n, &from) in starts.iter().enumerate() {
            let to = starts.get(n + 1).copied().unwrap_or(blocks.len());
            let held = &blocks[from..to];
            let start = if n == 0 {
                range(body).start
            } else {
                range(&held[0]).start
            };
            let end = match held.last() {
                Some(last) if to < blocks.len() => range(last).end,
                _ => range(body).end,
            };
            let id = self.tree.push(item, Kind::Definition, vec![start..end]);
            for (at, block) in held.iter().enumerate() {
                if !marks.contains(&(from + at)) {
                    self.block(id, block);
                }
            }
        }
    }

    /// A text run under `parent`; in a paragraph with a
    /// [`carrier::hard_breaks_comment`], cut into text and hard breaks at the
    /// line ends the comment names.
    fn text(&mut self, parent: NodeId, value: String, span: Range<usize>) {
        if self.title_hard.is_some() {
            return self.title_text(parent, value, span);
        }
        let ends = value.matches('\n').count();
        let Some((hard, seen)) = self.hard.as_mut() else {
            return self.plain_text(parent, value, span);
        };
        let first = *seen;
        *seen += ends;
        let named: Vec<usize> = (0..ends).filter(|k| hard.contains(&(first + k))).collect();
        // The source's line ends in the run, to give the pieces their bytes.
        let at: Vec<usize> = self.source[span.clone()]
            .match_indices('\n')
            .map(|(i, _)| span.start + i)
            .take(ends)
            .collect();
        if named.is_empty() || at.len() != ends {
            return self.plain_text(parent, value, span);
        }
        let mut from = span.start;
        let mut rest = value.as_str();
        let mut done = 0;
        for k in named {
            // The text up to this line end, with the soft ones before it.
            let skip = k - done;
            let cut = rest
                .match_indices('\n')
                .nth(skip)
                .map_or(rest.len(), |(i, _)| i);
            let end = at[k];
            let nl_start = if end > from && self.source.as_bytes()[end - 1] == b'\r' {
                end - 1
            } else {
                end
            };
            let piece = &rest[..cut];
            if !piece.is_empty() {
                self.plain_text(parent, piece.to_owned(), from..nl_start.max(from));
            }
            self.tree
                .push(parent, Kind::HardBreak, vec![nl_start.max(from)..end + 1]);
            from = end + 1;
            rest = &rest[cut + 1..];
            done = k + 1;
        }
        if !rest.is_empty() {
            self.plain_text(parent, rest.to_owned(), from..span.end);
        }
    }

    /// A text run in a title whose comment names hard breaks: cut at the
    /// spaces that were hard breaks. A run whose source is not the text
    /// itself (an escape in it) is cut only where the source's unescaped
    /// spaces line up with the text's.
    fn title_text(&mut self, parent: NodeId, value: String, span: Range<usize>) {
        let (hard, seen) = self.title_hard.as_mut().expect("in a title");
        let first = *seen;
        let width = value.chars().count();
        *seen += width;
        let chars: Vec<char> = value.chars().collect();
        let named: Vec<usize> = hard
            .iter()
            .filter(|&&p| p >= first && p < first + width && chars[p - first] == ' ')
            .map(|&p| p - first)
            .collect();
        // The byte offset in the source of each unescaped space, in order.
        let source = &self.source[span.clone()];
        let mut spaces = Vec::new();
        let mut it = source.char_indices();
        while let Some((i, c)) = it.next() {
            match c {
                '\\' => {
                    it.next();
                }
                ' ' => spaces.push(span.start + i),
                _ => {}
            }
        }
        let in_value: Vec<usize> = (0..width).filter(|&k| chars[k] == ' ').collect();
        if named.is_empty() || spaces.len() != in_value.len() {
            return self.plain_text(parent, value, span);
        }
        let mut from = span.start;
        let mut done = 0;
        for k in named {
            let nth = in_value.iter().position(|&p| p == k).expect("a space");
            let at = spaces[nth];
            let piece: String = chars[done..k].iter().collect();
            if !piece.is_empty() {
                self.plain_text(parent, piece, from..at);
            }
            self.tree.push(parent, Kind::HardBreak, vec![at..at + 1]);
            from = at + 1;
            done = k + 1;
        }
        let rest: String = chars[done..].iter().collect();
        if !rest.is_empty() {
            self.plain_text(parent, rest, from..span.end);
        }
    }

    fn plain_text(&mut self, parent: NodeId, value: String, span: Range<usize>) {
        self.add_text(parent, &value, span, false);
    }

    /// Text under `parent`: joined to the text node before it if that holds
    /// a carried tab (or `tab` says this is one), else a node of its own.
    fn add_text(&mut self, parent: NodeId, value: &str, span: Range<usize>, tab: bool) {
        let last = self.tree.node(parent).children.last().copied();
        let joins = last.filter(|&l| {
            self.tree.node(l).kind == Kind::Text
                && (tab || self.tab_text == Some(l))
                && self.tree.node(l).attrs.contains_key("value")
        });
        if let Some(id) = joins {
            let joined = format!("{}{value}", self.tree.node(id).attrs["value"]);
            self.tree.set_attr(id, "value", joined);
            self.tab_text = tab.then_some(id);
            return;
        }
        let id = self.tree.push(parent, Kind::Text, vec![span]);
        self.tree.set_attr(id, "value", value);
        self.tab_text = tab.then_some(id);
    }

    /// Turn the elements of an inline container into `Text` and inline
    /// nodes under `parent`. `edges` trims the value at the start and end of
    /// a paragraph or title.
    fn inline(&mut self, parent: NodeId, elems: &[Element], edges: bool) {
        let mut checkbox = std::mem::take(&mut self.checkbox);
        for mut seg in self.segments(elems, true, edges) {
            if checkbox > 0 {
                // The box is plain text, at the start of the first run.
                checkbox = 0;
                if let Seg::Text(value, span) = &mut seg {
                    let rest = value.get(3..).unwrap_or("").trim_start_matches([' ', '\n']);
                    *value = rest.to_owned();
                    let after = self.source[span.start..span.end].get(3..).unwrap_or("");
                    span.start = span.end - after.trim_start_matches([' ', '\t']).len();
                    if value.is_empty() {
                        continue;
                    }
                }
            }
            match seg {
                Seg::Text(value, span) => self.text(parent, value, span),
                Seg::Node(node) => self.inline_node(parent, &node),
            }
        }
    }

    /// Cut `elems` into text runs and inline nodes. The text is assembled
    /// as docutils sees it (tabs expanded, each line's indentation and
    /// trailing whitespace gone), then unescaped if `decode`.
    fn segments(&self, elems: &[Element], decode: bool, edges: bool) -> Vec<Seg> {
        use SyntaxKind::*;
        let mut out = Vec::new();
        let mut run = String::new();
        let mut span: Option<Range<usize>> = None;
        let mut line_start = true;
        let mut at_start = true;
        let flush = |out: &mut Vec<Seg>,
                     run: &mut String,
                     span: &mut Option<Range<usize>>,
                     at_start: &mut bool,
                     last: bool| {
            let text = std::mem::take(run);
            let covered = span.take();
            let mut value = if decode { unescape(&text) } else { text };
            if edges {
                if *at_start {
                    value = value.trim_start_matches([' ', '\n']).to_owned();
                }
                if last {
                    value = value.trim_end_matches([' ', '\n']).to_owned();
                }
            }
            if let (false, Some(covered)) = (value.is_empty(), covered) {
                out.push(Seg::Text(value, covered));
                *at_start = false;
            }
        };
        let extend = |span: &mut Option<Range<usize>>, r: Range<usize>| {
            *span = Some(match span.take() {
                Some(s) => s.start.min(r.start)..s.end.max(r.end),
                None => r,
            });
        };
        for (i, element) in elems.iter().enumerate() {
            match element {
                NodeOrToken::Token(token) => {
                    let r = token_range(token);
                    match token.kind() {
                        INLINE_MARKER => {}
                        WHITESPACE => {
                            let next = elems.get(i + 1);
                            let trailing = match next {
                                None => true,
                                Some(NodeOrToken::Token(t)) => t.kind() == NEWLINE,
                                Some(NodeOrToken::Node(n)) => n.kind() == EMBEDDED_TARGET,
                            };
                            if line_start || trailing {
                                continue;
                            }
                            let col = column_at(self.source, r.start);
                            run.push_str(&expand(token.text(), col));
                            extend(&mut span, r);
                        }
                        NEWLINE => {
                            run.push('\n');
                            line_start = true;
                            extend(&mut span, r);
                        }
                        LITERAL_MARKER => {
                            // docutils: `foo ::` drops the marker and the
                            // space before it; `foo::` keeps one colon.
                            if run.ends_with([' ', '\n']) {
                                let kept = run.trim_end_matches([' ', '\n']).len();
                                run.truncate(kept);
                            } else {
                                run.push(':');
                            }
                            extend(&mut span, r);
                        }
                        _ => {
                            let col = column_at(self.source, r.start);
                            run.push_str(&expand(token.text(), col));
                            line_start = false;
                            extend(&mut span, r);
                        }
                    }
                }
                NodeOrToken::Node(node) => {
                    flush(&mut out, &mut run, &mut span, &mut at_start, false);
                    out.push(Seg::Node(node.clone()));
                    at_start = false;
                    line_start = false;
                }
            }
        }
        flush(&mut out, &mut run, &mut span, &mut at_start, true);
        out
    }

    fn inline_node(&mut self, parent: NodeId, node: &SyntaxNode) {
        use SyntaxKind::*;
        let r = range(node);
        match node.kind() {
            EMPHASIS | STRONG => {
                let kind = if node.kind() == EMPHASIS {
                    Kind::Emphasis
                } else {
                    Kind::Strong
                };
                let id = self.tree.push(parent, kind, vec![r]);
                let elems: Vec<Element> = node.children_with_tokens().collect();
                self.inline(id, &elems, false);
            }
            INLINE_LITERAL => {
                let elems: Vec<Element> = node.children_with_tokens().collect();
                let value: String = self
                    .segments(&elems, false, false)
                    .into_iter()
                    .filter_map(|s| match s {
                        Seg::Text(value, _) => Some(value),
                        Seg::Node(_) => None,
                    })
                    .collect();
                if let Some((_, seen)) = self.title_hard.as_mut() {
                    *seen += value.chars().count();
                }
                let id = self.tree.push(parent, Kind::InlineCode, vec![r]);
                self.tree.set_attr(id, "value", value);
            }
            REFERENCE => self.reference(parent, node),
            SUBSTITUTION_REFERENCE => {
                let text = node.text().to_string();
                let name = text.strip_prefix('|').and_then(|t| t.strip_suffix('|'));
                let name = name.map(unescape);
                match name.and_then(|name| self.names.picture(&name).cloned()) {
                    Some(picture) => {
                        picture.place(&mut self.tree, parent, &r);
                        let placed = self.tree.node(parent).children.last().copied();
                        if let Some(id) = placed.filter(|_| self.written) {
                            let raw = dedented(self.source, r.start, r.end, Some(usize::MAX));
                            self.tree.set_attr(id, "raw", raw);
                        }
                    }
                    None => {
                        self.opaque(parent, node, true);
                    }
                }
            }
            INTERPRETED_TEXT => self.interpreted(parent, node),
            _ => {
                self.opaque(parent, node, true);
            }
        }
    }

    /// A reference is a `Link` only when its target is written inline;
    /// anything that needs the document to resolve it is opaque.
    fn reference(&mut self, parent: NodeId, node: &SyntaxNode) {
        use SyntaxKind::*;
        let r = range(node);
        let elems: Vec<Element> = node.children_with_tokens().collect();
        let embedded = node.children().find(|c| c.kind() == EMBEDDED_TARGET);
        if let Some(embedded) = embedded {
            let e = range(&embedded);
            let alias = &self.source[e.start + 1..e.end - 1];
            let named = alias.ends_with('_') && !alias.ends_with("\\_") && !has_scheme(alias);
            let name = alias.strip_suffix('_').filter(|_| named);
            let name = name.map(|name| collapsed(&unescape(name)));
            // The name alone would be the text as well, as docutils compares
            // names and not as it is written.
            let texted = !self.range_text(r.start + 1..e.start).trim().is_empty();
            if name.as_ref().is_some_and(|n| !texted || !self.knows(n)) {
                self.opaque(parent, node, true);
                return;
            }
            let target = address(alias);
            let id = self.tree.push(parent, Kind::Link, vec![r.clone()]);
            let before: Vec<Element> = elems
                .iter()
                .take_while(|el| !matches!(el, NodeOrToken::Node(n) if n.kind() == EMBEDDED_TARGET))
                .cloned()
                .collect();
            let mut segs = self.segments(&before, true, false);
            // The whitespace between the text and `<` belongs to neither.
            if let Some(Seg::Text(value, _)) = segs.last_mut() {
                let kept = value.trim_end_matches([' ', '\n']).len();
                value.truncate(kept);
                if value.is_empty() {
                    segs.pop();
                }
            }
            // Something written before `<` is the link's text even when it
            // reads as empty (`` `\ <uri>` ``).
            if segs.is_empty() && self.range_text(r.start + 1..e.start).trim().is_empty() {
                // `<uri>` alone: the address is also the visible text.
                let text = self.tree.push(id, Kind::Text, vec![e.clone()]);
                self.tree.set_attr(text, "value", target.clone());
            } else {
                for seg in segs {
                    match seg {
                        Seg::Text(value, span) => {
                            let text = self.tree.push(id, Kind::Text, vec![span]);
                            self.tree.set_attr(text, "value", value);
                        }
                        Seg::Node(inner) => self.inline_node(id, &inner),
                    }
                }
            }
            match name {
                Some(name) => self.names_by(id, name),
                None => self.tree.set_attr(id, "target", target),
            }
            return;
        }
        let standalone = node
            .children_with_tokens()
            .all(|el| matches!(el, NodeOrToken::Token(ref t) if t.kind() == TEXT));
        if standalone {
            let written = self.range_text(r.clone()).to_owned();
            let target = if has_scheme(&written) {
                unescape(&written)
            } else {
                format!("mailto:{}", unescape(&written))
            };
            let id = self.tree.push(parent, Kind::Link, vec![r.clone()]);
            let text = self.tree.push(id, Kind::Text, vec![r]);
            self.tree.set_attr(text, "value", written);
            self.tree.set_attr(id, "target", target);
            return;
        }
        // `name_` or `` `a name`_ ``: the name is the text.
        let anonymous = elems.last().is_none_or(|el| el.to_string() == "__");
        if let ([Seg::Text(value, span)], false) =
            (self.segments(&elems, true, false).as_slice(), anonymous)
            && self.knows(value)
        {
            let id = self.tree.push(parent, Kind::Link, vec![r]);
            let text = self.tree.push(id, Kind::Text, vec![span.clone()]);
            self.tree.set_attr(text, "value", value.clone());
            self.names_by(id, collapsed(value));
            return;
        }
        self.opaque(parent, node, true);
    }

    /// Make `id` a link by `name`.
    fn names_by(&mut self, id: NodeId, name: String) {
        self.tree.set_attr(id, "reference", name);
        if self.written {
            let at = self.tree.node(id).extent();
            let raw = dedented(self.source, at.start, at.end, Some(usize::MAX));
            self.tree.set_attr(id, "raw", raw);
        }
    }

    /// Whether links are read by the name `name`.
    fn knows(&self, name: &str) -> bool {
        self.names.knows(name)
    }

    fn defines(&self, node: &SyntaxNode) -> bool {
        self.named_by(node).is_some()
    }

    /// The name that `node` defines, and its address.
    fn named_by(&self, node: &SyntaxNode) -> Option<&(String, String)> {
        self.names.definition(range(node).start)
    }

    /// The definition of a link's name that `node`, a target or a comment,
    /// is, with the title that a comment before it gives.
    fn definition(&mut self, parent: NodeId, node: &SyntaxNode) {
        let Some((name, address)) = self.named_by(node).cloned() else {
            return;
        };
        let mut start = range(node).start;
        let title = if node.kind() == SyntaxKind::COMMENT {
            carrier::decode_link_definition(&self.raw_block(node)).and_then(|(_, _, title)| title)
        } else {
            Self::before(node)
                .filter(|before| before.kind() == SyntaxKind::COMMENT)
                .and_then(|comment| {
                    let title = carrier::decode_link_title(&self.raw_block(&comment))?;
                    start = range(&comment).start;
                    Some(title)
                })
        };
        let at = start..range(node).end;
        let raw = dedented(self.source, at.start, at.end, None);
        let id = self.tree.push(parent, Kind::LinkDefinition, vec![at]);
        if self.written {
            self.tree.set_attr(id, "raw", raw);
        }
        self.tree.set_attr(id, "name", name);
        self.tree.set_attr(id, "target", address);
        if let Some(title) = title {
            self.tree.set_attr(id, "title", title);
        }
    }

    /// Whether `comment` gives the title of the definition after it.
    fn titles_a_definition(&self, comment: &SyntaxNode) -> bool {
        carrier::decode_link_title(&self.raw_block(comment)).is_some()
            && std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling)
                .find(|n| n.kind() != SyntaxKind::BLANK_LINE)
                .is_some_and(|n| n.kind() == SyntaxKind::TARGET && self.defines(&n))
    }

    /// Interpreted text is opaque (which element a role makes is semantic),
    /// unless it's an inline carrier.
    fn interpreted(&mut self, parent: NodeId, node: &SyntaxNode) {
        use SyntaxKind::*;
        let tokens: Vec<SyntaxToken> = node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .collect();
        let role = tokens
            .iter()
            .find(|t| t.kind() == ROLE)
            .map(|t| t.text().trim_matches(':').to_owned());
        let ticks: Vec<&SyntaxToken> = tokens
            .iter()
            .filter(|t| t.kind() == INLINE_MARKER)
            .collect();
        let prefixed = tokens.first().is_some_and(|t| t.kind() == ROLE);
        let content = match ticks.as_slice() {
            [open, .., close] if prefixed => {
                Some(&self.source[token_range(open).end..token_range(close).start])
            }
            _ => None,
        };
        // The `math` role holds LaTeX as written.
        if let (Some("math"), Some(content)) = (role.as_deref(), content)
            && !content.trim().is_empty()
        {
            let id = self.tree.push(parent, Kind::Math, vec![range(node)]);
            self.tree.set_attr(id, "source", content);
            return;
        }
        let carried = match (role, content) {
            (Some(role), Some(content)) => carrier::decode_inline(&role, content),
            _ => None,
        };
        match carried {
            Some(carried) => self.carried(parent, carried, range(node)),
            None => {
                self.opaque(parent, node, true);
            }
        }
    }
}

/// What a table cell says: its text read as a document of its own, and where
/// each line of it is in the source.
struct CellText {
    tree: Tree,
    /// For each line, its bytes in the cell's text and in the source.
    lines: Vec<(Range<usize>, Range<usize>)>,
}

impl CellText {
    /// `None` if the cell holds anything but text for one paragraph.
    fn read(cell: &table::PlainCell, names: &Names, written: bool) -> Option<Self> {
        let mut text = String::new();
        let mut lines = Vec::new();
        for (n, (line, at)) in cell.lines.iter().enumerate() {
            if n > 0 {
                text.push('\n');
            }
            lines.push((text.len()..text.len() + line.len(), at.clone()));
            text.push_str(line);
        }
        let blocks: Vec<SyntaxKind> = crate::parse(&text)
            .children()
            .map(|block| block.kind())
            .filter(|&kind| kind != SyntaxKind::BLANK_LINE)
            .collect();
        if !matches!(blocks.as_slice(), [] | [SyntaxKind::PARAGRAPH]) {
            return None;
        }
        let embedder: &dyn Embed = if written { &Written } else { &Rst };
        let names = names.given.clone();
        let mut tree = Among { embedder, names }.embed(&text);
        for id in tree.preorder() {
            // The width of a column decides where a cell's lines break.
            let node = tree.node(id);
            if matches!(node.kind, Kind::Text | Kind::InlineCode)
                && let Some(value) = node.attrs.get("value").filter(|v| v.contains('\n'))
            {
                let value = value.replace('\n', " ");
                tree.set_attr(id, "value", value);
            }
        }
        Some(Self { tree, lines })
    }

    /// Add the cell to `row`, with the spans of the source.
    fn place(&self, tree: &mut Tree, row: NodeId) {
        let mut spans: Vec<Range<usize>> = self
            .lines
            .iter()
            .map(|(_, at)| at.clone())
            .filter(|at| !at.is_empty())
            .collect();
        if spans.is_empty() {
            spans.extend(self.lines.first().map(|(_, at)| at.clone()));
        }
        let cell = tree.push(row, Kind::TableCell, spans);
        let root = self.tree.root();
        let Some(&paragraph) = self.tree.node(root).children.first() else {
            return;
        };
        let children = |id: NodeId| self.tree.node(id).children.iter().rev().copied();
        let mut stack: Vec<_> = children(paragraph).map(|c| (c, cell)).collect();
        while let Some((from, parent)) = stack.pop() {
            let node = self.tree.node(from);
            let spans = node.spans.iter().flat_map(|s| self.spans(s)).collect();
            let id = tree.push(parent, node.kind.clone(), spans);
            for (key, value) in &node.attrs {
                tree.set_attr(id, key, value.clone());
            }
            stack.extend(children(from).map(|c| (c, id)));
        }
    }

    /// The source of the bytes `range` of the cell's text, line by line.
    fn spans(&self, range: &Range<usize>) -> Vec<Range<usize>> {
        let mut out = Vec::new();
        for (text, at) in &self.lines {
            let (from, to) = (range.start.max(text.start), range.end.min(text.end));
            if from < to {
                out.push(at.start + from - text.start..at.start + to - text.start);
            }
        }
        if out.is_empty() {
            // Nothing but a line break, or an empty range.
            let line = self.lines.iter().find(|(text, _)| range.start <= text.end);
            let at = line.map_or(0, |(text, at)| {
                at.start + range.start.saturating_sub(text.start)
            });
            out.push(at..at);
        }
        out
    }
}

/// The LaTeX of a `.. math::` directive that holds one equation and no
/// options, the content indented under the directive line: the lines
/// without their common indentation. Anything else (options, an argument,
/// several equations) is `None`, and the directive stays opaque.
fn math_directive_source(raw: &str) -> Option<String> {
    let mut lines = raw.lines();
    let head = lines.next()?;
    let name = head
        .strip_prefix("..")?
        .trim_start()
        .strip_prefix("math::")?;
    if !name.trim().is_empty() {
        return None;
    }
    let body: Vec<&str> = lines.collect();
    let first = body.iter().position(|l| !l.trim().is_empty())?;
    let body = &body[first..];
    if body.iter().any(|l| l.trim().is_empty()) || body[0].trim_start().starts_with(':') {
        return None;
    }
    let indent = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
    let common = body.iter().map(|l| indent(l)).min()?;
    // The directive's content is indented relative to the marker.
    if common == 0 || body.iter().any(|l| l.contains('\t')) {
        return None;
    }
    let lines: Vec<&str> = body.iter().map(|l| l[common..].trim_end()).collect();
    Some(lines.join("\n"))
}

/// The section level of each top-level block that is an accepted section
/// title, `None` for every other block (and for rejected titles).
fn title_levels(blocks: &[SyntaxNode]) -> Vec<Option<usize>> {
    // docutils' `memo.title_styles`: (has overline, adornment character).
    let mut styles: Vec<(bool, char)> = Vec::new();
    // Levels of the sections open at this point.
    let mut depth = 0;
    blocks
        .iter()
        .map(|block| {
            let style = title_style(block)?;
            let known = styles.iter().position(|s| *s == style);
            let level = known.unwrap_or(styles.len()) + 1;
            if level > depth + 1 {
                return None;
            }
            depth = level;
            if known.is_none() {
                styles.push(style);
            }
            Some(level)
        })
        .collect()
}

/// The lines of a section title node, each as its elements without the line
/// ending. A title is an optional overline, the text line and an underline.
/// (Its tokens can't say which is which: a title of just punctuation lexes
/// as an adornment.)
fn title_lines(block: &SyntaxNode) -> Vec<Vec<Element>> {
    let mut lines: Vec<Vec<Element>> = vec![Vec::new()];
    for element in block.children_with_tokens() {
        if matches!(&element, NodeOrToken::Token(t) if t.kind() == SyntaxKind::NEWLINE) {
            lines.push(Vec::new());
        } else if let Some(line) = lines.last_mut() {
            line.push(element);
        }
    }
    // The last line ended with a line ending, or the source ended there.
    if lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

/// A section title's style, or `None` if `block` isn't one.
fn title_style(block: &SyntaxNode) -> Option<(bool, char)> {
    if block.kind() != SyntaxKind::SECTION_TITLE {
        return None;
    }
    let lines = title_lines(block);
    let underline = lines.last()?;
    let ch = match underline.first()? {
        NodeOrToken::Token(t) => t.text().chars().next()?,
        NodeOrToken::Node(_) => return None,
    };
    Some((lines.len() >= 3, ch))
}

/// The elements of a section title's text line.
fn title_elements(block: &SyntaxNode) -> Vec<Element> {
    let mut lines = title_lines(block);
    let at = usize::from(lines.len() >= 3);
    if at < lines.len() {
        lines.swap_remove(at)
    } else {
        Vec::new()
    }
}

fn range(node: &SyntaxNode) -> Range<usize> {
    usize::from(node.text_range().start())..usize::from(node.text_range().end())
}

fn token_range(token: &SyntaxToken) -> Range<usize> {
    usize::from(token.text_range().start())..usize::from(token.text_range().end())
}

/// Whether `text` starts with a URI scheme (`name:`).
fn has_scheme(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once(':') else {
        return false;
    };
    scheme
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// A literal block's content: lines expanded and right-stripped like
/// docutils' input lines, leading and trailing blank lines dropped, the
/// common indentation removed, each line ending in `\n`.
fn literal_value(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = normalized
        .split('\n')
        .map(|l| expand(l, 0).trim_end_matches(is_blank_char).to_owned())
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let first = lines
        .iter()
        .position(|l| !l.is_empty())
        .unwrap_or(lines.len());
    let lines = &lines[first..];
    let common = lines
        .iter()
        .filter(|l| !l.is_empty())
        .map(|l| l.len() - l.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    let mut out = String::new();
    for line in lines {
        out.push_str(line.get(common..).unwrap_or(""));
        out.push('\n');
    }
    out
}

/// The code and language of a carried Markdown fence that is nothing but
/// whitespace.
fn blank_code_of(carried: &carrier::Carried) -> Option<(String, Option<String>)> {
    (carried.format == "md" && carried.kind == "CODE_BLOCK")
        .then(|| carrier::decode_blank_code(&carried.raw))
        .flatten()
}
