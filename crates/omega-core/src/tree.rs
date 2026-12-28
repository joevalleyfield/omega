//! The semantic tree: nodes with kinds, children, and the source spans they
//! came from.

use std::collections::BTreeMap;
use std::ops::Range;

/// What a node is: the vocabulary.
///
/// The constructs Markdown and rST both express natively, plus sections,
/// definition lists, tables, admonitions and the definitions of links' names.
/// Everything else is [`Kind::Opaque`], carried exactly and never interpreted
/// (law L8). Payloads live in [`Node::attrs`]; the contract per kind:
///
/// | Kind | Attributes |
/// |---|---|
/// | `Text` | `value`: the decoded text (escapes resolved, soft line breaks as `\n`) |
/// | `InlineCode` | `value` |
/// | `CodeBlock` | `value` (the content), `language` if given; `info` (the fence's whole info string, as written) where it says more than the language |
/// | `Link` | `target` for a link that says where it leads, with an optional `title`; or `reference` for a link by name: the name, as written, that a `LinkDefinition` of the document defines (README, "Named links"), or the words of a heading ("Links to a heading"). `attributes` (the `{…}` after one with a target, as written, in Pandoc) |
/// | `LinkDefinition` | `name`, as written; `target`; `title` |
/// | `OrderedList` | `start` (decimal) |
/// | `ListItem` | `task` (`"open"` or `"done"`) if it begins with a checkbox, `[ ]` or `[x]`, which its content doesn't hold (README, "Task items") |
/// | `DefinitionList`, `DefinitionItem`, `Term`, `Classifier`, `Definition` | none; which children each has is on the kinds |
/// | `Table` | `align`: `left`, `center`, `right` or `none` for each column, with spaces between, where any column has one |
/// | `TableRow` | `header` (`"true"`) on the first row |
/// | `TableCell` | none |
/// | `Admonition` | `kind`: one of [`ADMONITIONS`]; absent for rST's general `admonition`, which its title says all of |
/// | `AdmonitionTitle` | none |
/// | `Image` | `target`, its address, or `reference`: the name a `LinkDefinition` gives it; `alt` where it has a text; `title`; and what only some format can say of it ([`IMAGE_DETAILS`]) (README, "Images") |
/// | `Math` | `source`: the LaTeX as the author wrote it, without delimiters, after the format's own unescaping; `display` (`"true"`) for a displayed equation, absent for inline math |
/// | `Opaque` | `raw`, when the opaque's exact text differs from its source spans: it arrived in a carrier, or its spans include container prefixes (a Markdown block quote's `> `) that aren't its own |
///
/// Shared decoding conventions, so the same meaning decodes to the same
/// values from every format:
/// 1. `Text` nodes are maximal runs between other inline nodes (`Emphasis`,
///    `Strong`, `InlineCode`, `Link`, `HardBreak`, `Opaque`); escapes don't split
///    a run, and empty `Text` nodes aren't emitted.
/// 2. In `Text.value`, soft line breaks are `\n` (CRLF and CR normalized); each
///    line loses its leading indentation and trailing whitespace; the value is
///    trimmed at the start and end of its paragraph or title; interior spaces
///    stay as written. A space or tab given by character reference is text:
///    none of this trims it.
/// 3. A `Link`'s children are its visible text. A standalone URI or email has
///    one `Text` child, the address as written; `target` gets `mailto:` for an
///    email. Links may carry an optional `title` (Markdown only).
/// 4. `CodeBlock.value` ends every line, the last included, in `\n`.
///    `InlineCode.value` is the code as the format defines it.
/// 5. A `Title` holds only the title's inline content.
/// 6. A `Term` or `Classifier` is one line: a line break in its text is a
///    space. So is a `TableCell`, in inline code too, and an
///    `AdmonitionTitle`.
/// 7. An `Image`'s `alt` is text without markup, on one line, each run of
///    white space in it one space; none and an empty one are the same.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Kind {
    Document,
    /// Decoded text between inline constructs.
    Text,
    /// A hard line break inside a paragraph.
    HardBreak,
    /// A section: a [`Kind::Title`], then its content. `level` starts at 1.
    /// In rST the level comes from the order adornment styles first appear;
    /// in Markdown from the heading's level.
    Section {
        level: usize,
    },
    /// A section's title (inline content).
    Title,
    Paragraph,
    BlockQuote,
    BulletList,
    OrderedList,
    ListItem,
    /// A definition list: [`Kind::DefinitionItem`]s, at least one (README,
    /// "Definition lists").
    DefinitionList,
    /// One entry: at least one [`Kind::Term`], each followed by its
    /// [`Kind::Classifier`]s, then any number of [`Kind::Definition`]s.
    DefinitionItem,
    /// What is defined (inline content).
    Term,
    /// What kind of thing the term before it is, in rST's `term : classifier`
    /// (inline content).
    Classifier,
    /// What an item says of its terms (blocks; none is an empty definition).
    Definition,
    /// A table: [`Kind::TableRow`]s, the first of them the header and at least
    /// one more (README, "Tables").
    Table,
    /// One row: as many [`Kind::TableCell`]s as the table has columns.
    TableRow,
    /// One cell (inline content; none is an empty cell). An rST cell of several
    /// lines has a span for each, so the cells of a row can alternate in the
    /// source.
    TableCell,
    /// A note, a warning or a tip (README, "Admonitions"): an
    /// [`Kind::AdmonitionTitle`] if it has one, which one with no `kind`
    /// always does, then at least one block.
    Admonition,
    /// What the author calls an admonition in place of its kind's name
    /// ([`admonition_name`]; inline content).
    AdmonitionTitle,
    CodeBlock,
    ThematicBreak,
    Emphasis,
    Strong,
    InlineCode,
    Link,
    /// A picture (README, "Images"). An inline node with no children; one that
    /// stands alone is the only child of its paragraph, or of the link that is.
    Image,
    /// Where the links that name it lead: Markdown's `[name]: target`, rST's
    /// `.. _name: target` (README, "Named links"). A block that shows nothing
    /// itself. At most one of a document defines a name; a definition that has
    /// no effect, or that formats would read differently, is opaque.
    LinkDefinition,
    /// Math, inline or displayed: LaTeX held as text (the attributes above).
    /// Inline it is a child of a paragraph or title; displayed it may also
    /// be a block of its own. The node holds no expression tree: a view
    /// derives one from `source` (`omega-math`).
    Math,
    /// Source the front end can't read faithfully, kept verbatim and never
    /// looked inside (README, "Locked blocks"). A block of the document or a
    /// section with no children and one span; only [`crate::Embed::embed`]
    /// makes one. Its meaning ([`Tree::semantic`]) includes its exact text.
    Locked {
        format: &'static str,
    },
    /// A construct outside the vocabulary: its front end (`"md"`, `"rst"`) and
    /// the front end's own name for it (e.g. `"DIRECTIVE"`).
    Opaque {
        format: &'static str,
        kind: String,
    },
}

/// The kinds of [`Kind::Admonition`] there are: rST's.
pub const ADMONITIONS: [&str; 9] = [
    "note",
    "tip",
    "hint",
    "important",
    "attention",
    "caution",
    "warning",
    "danger",
    "error",
];

/// What an [`Kind::Image`] may have that not every format can say: a size and
/// the like, as rST's options of these names; what Markdown's text for it says
/// as markup; Pandoc's attributes; and that its text is shown as its caption.
pub const IMAGE_DETAILS: [&str; 9] = [
    "width",
    "height",
    "scale",
    "align",
    "loading",
    "class",
    "description",
    "attributes",
    "caption",
];

/// Whether the marked-up `description` of an image may be what its text `alt`
/// is without the markup, by a quick look: its letters and digits are there in
/// order. One that can't be is out of date (README, "Images").
pub fn may_say(description: &str, alt: &str) -> bool {
    let mut said = description.chars();
    let mut words = alt.chars().filter(|c| c.is_alphanumeric());
    description.contains('&') || words.all(|c| said.any(|d| d == c))
}

/// What readers show for an admonition of the kind `kind` that has no title:
/// `Note` for `note`. A title that is only this is none.
pub fn admonition_name(kind: &str) -> String {
    let (first, rest) = kind.split_at(kind.len().min(1));
    first.to_uppercase() + rest
}

/// A node's index in its [`Tree`]. Valid only for that tree; a [`Session`]
/// hands out [`crate::Id`]s that survive writes.
///
/// [`Session`]: crate::Session
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

/// One node: its kind, where it came from, and its children in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: Kind,
    /// Byte ranges of the source this node covers, in order and not
    /// overlapping. Usually one; several for units that aren't contiguous
    /// (a grid-table cell is one range per line).
    pub spans: Vec<Range<usize>>,
    pub children: Vec<NodeId>,
    /// Payloads, per the table on [`Kind`]. Sorted, so trees compare
    /// deterministically.
    pub attrs: BTreeMap<String, String>,
}

impl Node {
    /// From the start of the first span to the end of the last.
    pub fn extent(&self) -> Range<usize> {
        let start = self.spans.first().map_or(0, |s| s.start);
        let end = self.spans.last().map_or(0, |s| s.end);
        start..end
    }
}

/// Whether no spans of `a` and `b` overlap and `a` begins first: cells side by
/// side in a row, each a rectangle over the row's lines.
fn alternate(a: &Node, b: &Node) -> bool {
    a.extent().start <= b.extent().start
        && a.spans
            .iter()
            .all(|x| b.spans.iter().all(|y| x.end <= y.start || y.end <= x.start))
}

/// A semantic tree, stored as an arena: nodes live in one vector and refer
/// to each other by [`NodeId`]. The root is a [`Kind::Document`] covering the
/// whole source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Node>,
    /// The words of the headings that links go by ([`Tree::heading_names`]).
    heading_names: Vec<String>,
    /// See [`Tree::substitutions`].
    substitutions: Vec<String>,
    /// The name and address of each definition of the document that this is
    /// a part of ([`Tree::forest`]).
    addresses: Vec<(String, String)>,
}

impl Tree {
    /// A tree holding only the document node, covering `0..len`.
    pub fn new(len: usize) -> Self {
        Self {
            nodes: vec![Node {
                kind: Kind::Document,
                spans: vec![0..len],
                children: Vec::new(),
                attrs: BTreeMap::new(),
            }],
            heading_names: Vec::new(),
            substitutions: Vec::new(),
            addresses: Vec::new(),
        }
    }

    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }

    /// Add a node as the last child of `parent`.
    pub fn push(&mut self, parent: NodeId, kind: Kind, spans: Vec<Range<usize>>) -> NodeId {
        let id = NodeId(u32::try_from(self.nodes.len()).expect("fewer than 2^32 nodes"));
        self.nodes.push(Node {
            kind,
            spans,
            children: Vec::new(),
            attrs: BTreeMap::new(),
        });
        self.nodes[parent.0 as usize].children.push(id);
        id
    }

    /// Move every position `by` bytes later, for a text that has `by` more
    /// bytes in front of it. The document still begins at 0.
    pub(crate) fn shift(&mut self, by: usize) {
        for span in self.nodes.iter_mut().flat_map(|n| &mut n.spans) {
            *span = span.start + by..span.end + by;
        }
        if let Some(root) = self.nodes[0].spans.first_mut() {
            root.start = 0;
        }
    }

    /// The reverse of [`Tree::shift`].
    pub(crate) fn unshift(&mut self, by: usize) {
        for span in self.nodes.iter_mut().flat_map(|n| &mut n.spans) {
            *span = span.start.saturating_sub(by)..span.end.saturating_sub(by);
        }
    }

    /// Let `id`'s last span end at `end`, for a construct that a reader
    /// completes after it has read what follows it.
    pub fn set_end(&mut self, id: NodeId, end: usize) {
        if let Some(span) = self.nodes[id.0 as usize].spans.last_mut() {
            span.end = end;
        }
    }

    /// Set an attribute on `id` (see the table on [`Kind`]).
    pub fn set_attr(&mut self, id: NodeId, key: &str, value: impl Into<String>) {
        self.nodes[id.0 as usize]
            .attrs
            .insert(key.to_owned(), value.into());
    }

    /// The exact text an opaque node carries: its `raw` attribute if it
    /// arrived in a carrier, else its source spans.
    pub fn raw<'s>(&'s self, id: NodeId, source: &'s str) -> std::borrow::Cow<'s, str> {
        let node = self.node(id);
        match node.attrs.get("raw") {
            Some(raw) => raw.as_str().into(),
            None => node
                .spans
                .iter()
                .map(|s| &source[s.clone()])
                .collect::<String>()
                .into(),
        }
    }

    /// The tree's meaning: `(depth, kind, attributes)` in preorder, without
    /// spans, and with every opaque node's raw text in its `raw` attribute.
    /// Two documents mean the same thing in v0 when their semantic outlines
    /// are equal (a first, strict answer to the README's Q7).
    pub fn semantic(&self, source: &str) -> Vec<(usize, Kind, BTreeMap<String, String>)> {
        self.semantic_without(source, None)
    }

    /// [`Tree::semantic`] with the subtree rooted at `skip` left out: what
    /// the document should mean after that node is deleted.
    pub fn semantic_without(
        &self,
        source: &str,
        skip: Option<NodeId>,
    ) -> Vec<(usize, Kind, BTreeMap<String, String>)> {
        let mut out = Vec::new();
        let mut stack = vec![(self.root(), 0)];
        while let Some((id, depth)) = stack.pop() {
            if Some(id) == skip {
                continue;
            }
            let node = self.node(id);
            let mut attrs = node.attrs.clone();
            if matches!(node.kind, Kind::Opaque { .. } | Kind::Locked { .. }) {
                attrs.insert("raw".to_owned(), self.raw(id, source).into_owned());
            }
            out.push((depth, node.kind.clone(), attrs));
            stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
        }
        out
    }

    /// The meaning of the subtree rooted at `id`, like [`Tree::semantic`] but
    /// with depths counted from `id` (which is depth 0).
    pub fn semantic_subtree(
        &self,
        source: &str,
        id: NodeId,
    ) -> Vec<(usize, Kind, BTreeMap<String, String>)> {
        let mut out = Vec::new();
        let mut stack = vec![(id, 0)];
        while let Some((n, depth)) = stack.pop() {
            let node = self.node(n);
            let mut attrs = node.attrs.clone();
            if matches!(node.kind, Kind::Opaque { .. } | Kind::Locked { .. }) {
                attrs.insert("raw".to_owned(), self.raw(n, source).into_owned());
            }
            out.push((depth, node.kind.clone(), attrs));
            stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
        }
        out
    }

    /// A document holding only copies of the subtrees rooted at `ids`, in
    /// that order, with the same spans into the same source: what a
    /// projector is given to show those blocks alone.
    pub fn forest(&self, ids: &[NodeId]) -> Tree {
        let len = self.node(self.root()).extent().end;
        let mut out = Tree::new(len);
        out.substitutions.clone_from(&self.substitutions);
        let root = out.root();
        let mut stack: Vec<_> = ids.iter().rev().map(|&id| (id, root)).collect();
        while let Some((from, parent)) = stack.pop() {
            let node = self.node(from);
            let new = out.push(parent, node.kind.clone(), node.spans.clone());
            for (key, value) in &node.attrs {
                out.set_attr(new, key, value.clone());
            }
            stack.extend(node.children.iter().rev().map(|&c| (c, new)));
        }
        // Only an image by name is written with its address too.
        let named = |node: &Node| node.kind == Kind::Image && node.attrs.contains_key("reference");
        if out.nodes.iter().any(named) {
            out.addresses = self.definitions();
        }
        out
    }

    /// Make each line break in the text under `id` a space, for a node that is
    /// one line by the conventions on [`Kind`].
    pub fn on_one_line(&mut self, id: NodeId) {
        for at in self.subtree(id) {
            let node = &mut self.nodes[at.0 as usize];
            if matches!(node.kind, Kind::Text | Kind::InlineCode)
                && let Some(value) = node.attrs.get_mut("value")
            {
                *value = value.replace('\n', " ");
            }
        }
    }

    /// The names links can go by, as written: what the document defines, and
    /// the words of its headings where they name one.
    pub fn link_names(&self) -> Vec<String> {
        let defined = self.defined_names();
        defined.chain(self.heading_names.iter().cloned()).collect()
    }

    /// The names of the document's [`Kind::LinkDefinition`]s, as written.
    pub(crate) fn defined_names(&self) -> impl Iterator<Item = String> + '_ {
        self.nodes
            .iter()
            .filter(|node| node.kind == Kind::LinkDefinition)
            .filter_map(|node| node.attrs.get("name").cloned())
    }

    /// The headings that a link can go by the words of (README, "Links to a
    /// heading"): in rST every one that nothing else shares its words with, in
    /// Markdown the ones a view lists. The reader says which; they are not
    /// part of what the tree means.
    pub fn heading_names(&self) -> &[String] {
        &self.heading_names
    }

    pub fn set_heading_names(&mut self, names: Vec<String>) {
        self.heading_names = names;
    }

    /// The substitutions that the document defines, each as its front end
    /// writes the definition: rST's images by name are read by them, in a part
    /// of the document too ([`crate::Among`]). Not part of what the tree means.
    pub fn substitutions(&self) -> &[String] {
        &self.substitutions
    }

    pub fn set_substitutions(&mut self, definitions: Vec<String>) {
        self.substitutions = definitions;
    }

    /// The name and address of each definition of links' names here, and of
    /// the document that this is a part of.
    fn definitions(&self) -> Vec<(String, String)> {
        let defined = self.nodes.iter().filter_map(|node| {
            (node.kind == Kind::LinkDefinition)
                .then(|| {
                    Some((
                        node.attrs.get("name")?.clone(),
                        node.attrs.get("target")?.clone(),
                    ))
                })
                .flatten()
        });
        defined.chain(self.addresses.iter().cloned()).collect()
    }

    /// Let the definitions of `document` give the addresses of names used here.
    pub(crate) fn know_definitions(&mut self, document: &Tree) {
        self.addresses.extend(document.definitions());
    }

    /// The address that the name `name` leads to, where a definition says.
    pub fn address_of(&self, name: &str) -> Option<String> {
        let key = link_key(name);
        let mut defined = self.definitions().into_iter();
        defined.find(|(n, _)| link_key(n) == key).map(|(_, to)| to)
    }

    /// The image that `paragraph` is, if it is nothing else: the image, alone
    /// or as all that a link shows.
    pub fn sole_image(&self, paragraph: NodeId) -> Option<NodeId> {
        let node = self.node(paragraph);
        let only_child = |id: NodeId| match self.node(id).children[..] {
            [only] => Some(only),
            _ => None,
        };
        let mut only = only_child(paragraph)?;
        if self.node(only).kind == Kind::Link {
            only = only_child(only)?;
        }
        (node.kind == Kind::Paragraph && self.node(only).kind == Kind::Image).then_some(only)
    }

    /// Those of [`Tree::heading_names`] that links do go by.
    pub fn linked_headings(&self) -> Vec<String> {
        let used: std::collections::HashSet<String> = self
            .nodes
            .iter()
            .filter_map(|node| node.attrs.get("reference"))
            .map(|name| link_key(name))
            .collect();
        let linked = |name: &&String| used.contains(&link_key(name));
        self.heading_names.iter().filter(linked).cloned().collect()
    }

    /// The words of the title `title` that a link can go by: its text without
    /// markup, on one line. `None` if it has none, or holds what formats
    /// could take for other words.
    pub fn title_words(&self, title: NodeId) -> Option<String> {
        words(self.subtree(title).iter().skip(1).map(|&n| {
            let node = self.node(n);
            (&node.kind, &node.attrs)
        }))
    }

    /// `id` and every node below it, in preorder.
    fn subtree(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(id) = stack.pop() {
            out.push(id);
            stack.extend(self.node(id).children.iter().rev());
        }
        out
    }

    /// The node whose children include `id`, or `None` for the root.
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.preorder()
            .into_iter()
            .find(|&p| self.node(p).children.contains(&id))
    }

    /// Every node, parents before children, children in order.
    pub fn preorder(&self) -> Vec<NodeId> {
        let mut out = Vec::with_capacity(self.nodes.len());
        let mut stack = vec![self.root()];
        while let Some(id) = stack.pop() {
            out.push(id);
            stack.extend(self.node(id).children.iter().rev());
        }
        out
    }

    /// The tree as `(depth, kind, spans)` rows in preorder: a readable dump,
    /// and the structural comparison IDs can't disturb.
    pub fn outline(&self) -> Vec<(usize, Kind, Vec<Range<usize>>)> {
        let mut out = Vec::new();
        let mut stack = vec![(self.root(), 0)];
        while let Some((id, depth)) = stack.pop() {
            let node = self.node(id);
            out.push((depth, node.kind.clone(), node.spans.clone()));
            stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
        }
        out
    }

    /// Check the shape every front end must produce for a source of `len`
    /// bytes:
    /// - the root covers `0..len`;
    /// - each node's spans are non-empty as a list, in order, not overlapping,
    ///   and inside the source;
    /// - each child span lies inside one of its parent's spans;
    /// - siblings are in source order and don't overlap.
    pub fn check(&self, len: usize) -> Result<(), String> {
        self.check_shape(len, false)
    }

    /// [`Tree::check`] as a test of a front end's reading: siblings may also
    /// share exactly the same spans, as the nodes decoded from one rST nesting
    /// carrier do (they have no bytes of their own).
    pub fn check_reading(&self, len: usize) -> Result<(), String> {
        self.check_shape(len, true)
    }

    fn check_shape(&self, len: usize, shared: bool) -> Result<(), String> {
        let root = self.node(self.root());
        if root.spans != [0..len] {
            return Err(format!("root spans {:?}, source is 0..{len}", root.spans));
        }
        for id in self.preorder() {
            let node = self.node(id);
            if node.spans.is_empty() {
                return Err(format!("{:?} {:?} has no spans", id, node.kind));
            }
            for pair in node.spans.windows(2) {
                if pair[0].end > pair[1].start {
                    return Err(format!("{:?} {:?}: spans out of order", id, node.kind));
                }
            }
            if node.spans.iter().any(|s| s.start > s.end || s.end > len) {
                return Err(format!("{:?} {:?}: span outside the source", id, node.kind));
            }
            for &child in &node.children {
                let inner = self.node(child);
                let contained = inner.spans.iter().all(|c| {
                    node.spans
                        .iter()
                        .any(|p| p.start <= c.start && c.end <= p.end)
                });
                if !contained {
                    return Err(format!(
                        "{:?} {:?} {:?} is not inside its parent {:?} {:?}",
                        child, inner.kind, inner.spans, node.kind, node.spans
                    ));
                }
            }
            for pair in node.children.windows(2) {
                let (a, b) = (self.node(pair[0]), self.node(pair[1]));
                if a.kind == Kind::TableCell && b.kind == Kind::TableCell && alternate(a, b) {
                    continue;
                }
                if a.extent().end > b.extent().start && !(shared && a.spans == b.spans) {
                    return Err(format!(
                        "siblings {:?} {:?} and {:?} {:?} overlap or are out of order",
                        a.kind,
                        a.extent(),
                        b.kind,
                        b.extent()
                    ));
                }
            }
        }
        Ok(())
    }
}

/// The text of a run of inline nodes in preorder, on one line; see
/// [`Tree::title_words`].
pub(crate) fn words<'a>(
    nodes: impl Iterator<Item = (&'a Kind, &'a BTreeMap<String, String>)>,
) -> Option<String> {
    let mut text = String::new();
    for (kind, attrs) in nodes {
        match kind {
            Kind::Text | Kind::InlineCode => text.push_str(attrs.get("value")?),
            Kind::Emphasis | Kind::Strong => {}
            Kind::Link if attrs.contains_key("target") => {}
            _ => return None,
        }
    }
    let text = collapsed(&text);
    (!text.is_empty()).then_some(text)
}

/// `name` with its runs of white space made one space each, and none at its
/// ends: how a link's name is held.
pub fn collapsed(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What two names of links have in common if every format takes them for one
/// name: white space and case aside, and `ß` as `ss`, as CommonMark folds it.
pub fn link_key(name: &str) -> String {
    collapsed(name)
        .chars()
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .replace('ß', "ss")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_tree_is_a_document_covering_the_source() {
        let tree = Tree::new(5);
        assert_eq!(tree.outline(), [(0, Kind::Document, vec![0..5])]);
        assert_eq!(tree.check(5), Ok(()));
    }

    #[test]
    fn check_rejects_a_child_outside_its_parent() {
        let mut tree = Tree::new(10);
        let section = tree.push(tree.root(), Kind::Section { level: 1 }, vec![0..5]);
        tree.push(section, Kind::Paragraph, vec![4..7]);
        assert!(
            tree.check(10)
                .unwrap_err()
                .contains("not inside its parent")
        );
    }

    #[test]
    fn check_rejects_overlapping_siblings() {
        let mut tree = Tree::new(10);
        tree.push(tree.root(), Kind::Paragraph, vec![0..5]);
        tree.push(tree.root(), Kind::Paragraph, vec![4..9]);
        assert!(tree.check(10).unwrap_err().contains("overlap"));
    }

    #[test]
    fn semantic_outlines_ignore_spans_and_include_opaque_raw_text() {
        let a_source = "x *y*";
        let mut a = Tree::new(a_source.len());
        let p = a.push(a.root(), Kind::Paragraph, vec![0..5]);
        let t = a.push(p, Kind::Text, vec![0..2]);
        a.set_attr(t, "value", "x ");
        a.push(
            p,
            Kind::Opaque {
                format: "md",
                kind: "X".into(),
            },
            vec![2..5],
        );

        // The same meaning, spelled elsewhere: the opaque's text arrives in
        // a carrier.
        let b_source = "  x <carrier>";
        let mut b = Tree::new(b_source.len());
        let p = b.push(b.root(), Kind::Paragraph, vec![2..13]);
        let t = b.push(p, Kind::Text, vec![2..4]);
        b.set_attr(t, "value", "x ");
        let o = b.push(
            p,
            Kind::Opaque {
                format: "md",
                kind: "X".into(),
            },
            vec![4..13],
        );
        b.set_attr(o, "raw", "*y*");

        assert_eq!(a.semantic(a_source), b.semantic(b_source));
        assert_ne!(a.outline(), b.outline());
    }

    #[test]
    fn multi_span_nodes_nest_inside_any_parent_span() {
        let mut tree = Tree::new(20);
        let cell = tree.push(
            tree.root(),
            Kind::Opaque {
                format: "rst",
                kind: "CELL".into(),
            },
            vec![2..5, 12..15],
        );
        tree.push(cell, Kind::Paragraph, vec![3..5, 12..14]);
        assert_eq!(tree.check(20), Ok(()));
    }
}
