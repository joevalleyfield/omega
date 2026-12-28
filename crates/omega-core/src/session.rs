//! Sessions: the interval during which Ω holds authority over a document
//! (README, "Sessions"). A session embeds a source text, hands out IDs that
//! name nodes, applies structured writes, and flushes text.
//!
//! In stage 0 the trivia layer is the source text itself, so flushing an
//! unedited session gives back exactly what was embedded (law L2), and a
//! write is a splice of the source followed by a re-embed.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use crate::canon::{Canon, HeadingSpellings};
use crate::lock::{self, Diagnosis, Reading, starts_common_list_item};
use crate::spec::Spec;
use crate::spelling::Inventory;
use crate::tree::{Kind, NodeId, Tree, link_key};

mod add;
mod follow;
mod headings;
mod merge;
mod put;
mod replace;
mod save;
mod show;
mod task;

pub use add::AddError;
pub use follow::{Address, Addresses, Astray};
pub use merge::{
    Added, Clash, Compared, Conflict, Markers, Meeting, Merged, Pick, Place, SettleError, Unmerged,
    append3, compare3, merge3, settle3,
};
pub use put::{PutError, Via};
pub use replace::{Change, ReplaceError};
pub use save::{SaveError, Saved, Shifted};
pub use task::TaskError;

/// A front end: turns source text into a semantic [`Tree`] whose spans
/// index into that text. Implemented by `omega-md` and `omega-rst`.
pub trait Embed {
    /// The format's short name, as used in [`Kind::Opaque`] (`"md"`, `"rst"`).
    fn format(&self) -> &'static str;

    /// What the front end makes of `source`, unchecked: its tree may be wrong
    /// about positions and this call may panic. Everything else goes through
    /// [`Embed::embed`].
    fn read(&self, source: &str) -> Reading;

    /// [`Embed::read`] for a text that is part of a document which also
    /// defines the link names `names` (as [`Tree::link_names`] gives them), so
    /// that a link by one of them is read as the link it is there. A format
    /// without named links leaves the default.
    fn read_among(&self, source: &str, _names: &[String]) -> Reading {
        self.read(source)
    }

    /// Whether the unindented line `line` (without its line ending) begins a
    /// list item in this format. It limits where a lock may begin or end.
    fn starts_list_item(&self, line: &str) -> bool {
        starts_common_list_item(line)
    }

    /// The text of each place in `source` that this format's reader reports
    /// it couldn't parse (markup its reference reader would call an error),
    /// wherever it sits, inside an opaque construct too if the front end looks
    /// there. A write through a view asks, so that it doesn't store a mistake
    /// (README, "Writes through a foreign view"). It is not a validator: the
    /// default, and a format with no such errors, reports nothing.
    fn unparsed(&self, _source: &str) -> Vec<String> {
        Vec::new()
    }

    /// The edits that let the links of the document `tree`, with spans into
    /// `source`, that go by the heading `old` go by `new` (README, "Links to a
    /// heading"), the heading itself left alone. A link that says the
    /// heading's words says the new ones. A format whose links don't go by a
    /// heading's words leaves the default.
    fn rename_links(
        &self,
        _tree: &Tree,
        _source: &str,
        _old: &str,
        _new: &str,
    ) -> Vec<(Range<usize>, String)> {
        Vec::new()
    }

    /// How many constructs that the front end keeps whole may still hold a link
    /// by the heading `name`, where [`Embed::rename_links`] doesn't look.
    fn unread_links(&self, _tree: &Tree, _source: &str, _name: &str) -> usize {
        0
    }

    /// Whether `source` may hold an address that leads to a place in it, by a
    /// quick look. A format without such addresses leaves the default.
    fn has_addresses(&self, _source: &str) -> bool {
        false
    }

    /// The addresses of the headings of `source`, whose tree is `tree`, and
    /// the links by address (README, "Addresses of headings in Markdown").
    /// `source` has no byte order mark. `None` for a format without them.
    fn addresses(&self, _tree: &Tree, _source: &str) -> Option<Addresses> {
        None
    }

    /// Whether an opaque node of this format named `kind` is such a place.
    /// It is asked about constructs that arrive in a carrier.
    fn reports_error(&self, _kind: &str) -> bool {
        false
    }

    /// Read `source` through the checks: the front end's own tree if it reads
    /// the text faithfully, else a tree in which the text it can't read is in
    /// locked blocks (README, "Locked blocks"). A panic in [`Embed::read`]
    /// doesn't pass this call. Front ends don't override it.
    fn embed(&self, source: &str) -> Tree {
        lock::open(self, source)
    }

    /// How the document `tree`, with spans into `source`, spells this
    /// format's counted choices (README, "Spelling inventory"). Writes ask it
    /// what the document does. The default counts nothing, so writes take
    /// their default spelling.
    fn spellings(&self, _tree: &Tree, _source: &str) -> Inventory {
        Inventory::default()
    }

    /// Ways to write the one-line heading `title` (inline source) at section
    /// `level` in this format, best first, for [`Session::retype`]. The format
    /// knows its own syntax, and what the document already uses: `tree` and
    /// `source` are the current document (rST fixes a level by the order
    /// adornment styles first appear, so it reuses the document's own). The
    /// session accepts a spelling only if the result reads back at that level.
    /// `canon` is the style chosen for the file: the ways that follow it come
    /// first, and [`HeadingSpellings::following`] counts them.
    /// A format that can't make headings leaves the default, no spellings.
    fn heading_spellings(
        &self,
        _tree: &Tree,
        _source: &str,
        _level: usize,
        _title: &str,
        _canon: &Canon,
    ) -> HeadingSpellings {
        HeadingSpellings::default()
    }

    /// How this format writes the enumerator for item number `ordinal` in a
    /// numbered list of the kind `enumtype` names (`loweralpha`, `upperalpha`,
    /// `lowerroman`, `upperroman`; `None` is arabic), without punctuation, or
    /// `None` when it has no spelling there (past `z`, say). The default
    /// knows arabic numerals only, so a format whose lists use letters or
    /// numerals overrides it; the session uses it to keep such a list
    /// counting when items come and go.
    fn enumerator_spelling(&self, enumtype: Option<&str>, ordinal: u64) -> Option<String> {
        enumtype.is_none().then(|| ordinal.to_string())
    }
}

/// A front end that reads each text as part of a document defining the link
/// names `names` ([`Embed::read_among`]).
#[derive(Debug, Clone)]
pub struct Among<'a, E: ?Sized> {
    pub embedder: &'a E,
    pub names: Vec<String>,
}

impl<E: Embed + ?Sized> Embed for Among<'_, E> {
    fn format(&self) -> &'static str {
        self.embedder.format()
    }

    fn read(&self, source: &str) -> Reading {
        self.embedder.read_among(source, &self.names)
    }

    fn read_among(&self, source: &str, names: &[String]) -> Reading {
        let names = [&self.names, names].concat();
        self.embedder.read_among(source, &names)
    }

    fn starts_list_item(&self, line: &str) -> bool {
        self.embedder.starts_list_item(line)
    }

    fn unparsed(&self, source: &str) -> Vec<String> {
        self.embedder.unparsed(source)
    }

    fn rename_links(
        &self,
        tree: &Tree,
        source: &str,
        old: &str,
        new: &str,
    ) -> Vec<(Range<usize>, String)> {
        self.embedder.rename_links(tree, source, old, new)
    }

    fn unread_links(&self, tree: &Tree, source: &str, name: &str) -> usize {
        self.embedder.unread_links(tree, source, name)
    }

    fn has_addresses(&self, source: &str) -> bool {
        self.embedder.has_addresses(source)
    }

    fn addresses(&self, tree: &Tree, source: &str) -> Option<Addresses> {
        self.embedder.addresses(tree, source)
    }

    fn reports_error(&self, kind: &str) -> bool {
        self.embedder.reports_error(kind)
    }

    fn spellings(&self, tree: &Tree, source: &str) -> Inventory {
        self.embedder.spellings(tree, source)
    }

    fn heading_spellings(
        &self,
        tree: &Tree,
        source: &str,
        level: usize,
        title: &str,
        canon: &Canon,
    ) -> HeadingSpellings {
        self.embedder
            .heading_spellings(tree, source, level, title, canon)
    }

    fn enumerator_spelling(&self, enumtype: Option<&str>, ordinal: u64) -> Option<String> {
        self.embedder.enumerator_spelling(enumtype, ordinal)
    }
}

/// A projector: writes a document in its format, in the format's default
/// spelling (stage 0 has no styles yet).
///
/// `source` is the text `tree`'s spans index into, in whatever format the
/// tree came from. An opaque node of the projector's own format is written as
/// its raw text; an opaque node of another format, and anything else the
/// format can't express, travels in the format's carriers, which its
/// [`Embed`] decodes.
pub trait Project {
    /// The format's short name, as [`Embed::format`].
    fn format(&self) -> &'static str;

    fn project(&self, tree: &Tree, source: &str) -> String;

    /// [`Project::project`] where `source` is already in this format: the
    /// view's own spelling of what a text of the view says. A view keeps some
    /// layout that the meaning doesn't hold (whether a list is loose), and
    /// has to read it in the right format. The default has none to read.
    fn project_own(&self, tree: &Tree, source: &str) -> String {
        self.project(tree, source)
    }

    /// [`Project::project`] for blocks that go into a document that defines
    /// `substitutions` ([`Tree::substitutions`]): one that says what the blocks
    /// need is used, and no other takes its name. The default needs none.
    fn project_into(&self, tree: &Tree, source: &str, _substitutions: &[String]) -> String {
        self.project(tree, source)
    }

    /// Split `projected`, this projector's output, into the declarations it
    /// opens with and the blocks that rely on them. A declaration
    /// says nothing in the semantic tree and has to precede its uses (rST
    /// declares the roles its inline carriers use). A write through a foreign
    /// view puts the blocks in one place and any missing declaration at the
    /// document's start. One that belongs in a list (the images that rST text
    /// holds) is the list's first line, a blank line and its own text; it goes
    /// into the list the document has. The default has none.
    fn declarations<'t>(&self, projected: &'t str) -> (Vec<String>, &'t str) {
        (Vec::new(), projected)
    }

    /// Spellings of `blocks`, this projector's output without declarations,
    /// that fit better where they replace the text `replaced`, best first:
    /// for what the old text says in its own format and a view doesn't show.
    /// rST's `::` introducing a literal block stands in the paragraph before
    /// it, a link written `_` names a target, and an image's directive has its
    /// options in an order. A write
    /// through a foreign view tries these before `blocks` itself, and checks
    /// each the same way. The default has none.
    fn in_place(&self, _blocks: &str, _replaced: &str) -> Vec<String> {
        Vec::new()
    }
}

/// What [`Session::retype`] turns a block into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retype {
    /// A paragraph becomes a heading of this level, taking the blocks after
    /// it up to the next heading of its level or higher.
    Heading { level: usize },
    /// A heading becomes a paragraph; the blocks it held stay after it.
    Paragraph,
}

/// A section's text with its headings at their new levels, and what to say
/// if that is the text taken.
type Relevelled = (String, Option<String>);

/// What a write says where a heading had to be written as `way`, which the
/// chosen style `name` doesn't give it.
fn heading_note(name: &str, way: &str) -> String {
    let lines: Vec<&str> = way.lines().collect();
    let first = lines.first().copied().unwrap_or_default();
    let mark = |line: &str| line.chars().next().unwrap_or(' ');
    let how = match lines[..] {
        _ if first.starts_with('#') && lines.len() == 1 => format!("as `{first}`"),
        [over, _, under] if over == under => format!("with `{}` above and below", mark(under)),
        [.., under] if lines.len() > 1 => format!("with the underline `{}`", mark(under)),
        _ => format!("as `{first}`"),
    };
    format!(
        "a heading was written {how}, not as the style `{name}` says: its own form doesn't \
         read back there"
    )
}

/// New digits for existing items' markers, and the number a new item takes.
type Renumbering = (Vec<(Range<usize>, String)>, Option<u64>);

/// What [`Session::enclose`] wraps blocks in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enclose {
    /// One block quote around all of them.
    Quote,
    /// One bullet list with a single item that holds all of them.
    Item,
    /// One bullet list with an item for each block.
    List,
}

/// A node's name for the length of a session. IDs survive writes that
/// don't touch their node; they never name a different node, and they mean
/// nothing to another session (for a clone, see [`Session`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u64);

/// Why a write was refused. A refused write changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The ID was never handed out by this session, or its node is gone.
    UnknownId(Id),
    /// The write would look or write inside a locked block ([`Kind::Locked`]):
    /// split, join, retype or wrap one, put something into one, or put one,
    /// alone or in a section, into a list, list item or quote. The ID names
    /// the block asked about. A locked block's whole text can be replaced,
    /// and it can be moved or deleted whole (README, "Locked blocks"); a
    /// write of those that would change a lock it keeps is
    /// [`WriteError::Inexpressible`].
    Locked(Id),
    /// The node covers several source ranges (a table cell, say), so there
    /// is no single range to replace. Stage 0 only writes contiguous nodes.
    NotContiguous(Id),
    /// The operation applies to blocks (a paragraph, a list item, a section),
    /// and this node is not one: the document, a title, or inline content.
    NotABlock(Id),
    /// No spelling of the document without this node means the tree without
    /// it: removing it would merge its neighbours, leave an empty container,
    /// or otherwise change what the rest means. The document is unchanged.
    Inexpressible(Id),
    /// Blocks go into the document or a section; this node is neither.
    NotAContainer(Id),
    /// The position is not among the container's children (a section's
    /// title is always first), or the container is inside the block being
    /// moved.
    BadIndex(Id),
}

/// A document under Ω's authority. `E` is the front end that embeds it.
///
/// A clone is the session as it stands, without reading the text again: it
/// names every node by the same [`Id`]. From then on the two are separate,
/// and an ID either one hands out afterwards means nothing in the other.
#[derive(Clone)]
pub struct Session<E: Embed> {
    embedder: E,
    source: String,
    tree: Tree,
    /// Which node each live ID names in the current tree.
    nodes: HashMap<Id, NodeId>,
    /// The reverse, for every node in the current tree.
    ids: HashMap<NodeId, Id>,
    next: u64,
    /// Whether [`Session::dedent_range`] writes a tab-indented line of rST as
    /// spaces (set by a write that is trying again after a refusal).
    expand_tabs: bool,
    /// The style chosen for the file ([`Session::set_canon`]).
    canon: Canon,
    /// What accepted writes had to say about the style, not yet taken.
    style_notes: Vec<String>,
    /// Which candidate the last [`Session::realize`] that accepted one took.
    accepted: usize,
    /// Link names that a save in progress is going to define.
    coming: Vec<String>,
    /// The headings links go by in the text that save is to give, and those of
    /// them that a link was written for before the heading was there.
    coming_headings: Vec<String>,
    awaited: Vec<String>,
    /// The substitutions of the edited view that a save in progress reads.
    coming_substitutions: Vec<String>,
    /// Whether a write under way looks after where links lead
    /// ([`Session::keeping_links`]).
    keeping: bool,
}

impl<E: Embed> Session<E> {
    /// Start a session by embedding `source`. Every node gets an ID. Text the
    /// front end can't read faithfully opens as locked blocks
    /// ([`Kind::Locked`]); they have no nodes inside, so no ID names anything
    /// in them.
    pub fn open(embedder: E, source: String) -> Self {
        let tree = embedder.embed(&source);
        let mut session = Self {
            embedder,
            source,
            tree,
            nodes: HashMap::new(),
            ids: HashMap::new(),
            next: 0,
            expand_tabs: false,
            canon: Canon::default(),
            style_notes: Vec::new(),
            accepted: 0,
            coming: Vec::new(),
            coming_headings: Vec::new(),
            coming_substitutions: Vec::new(),
            awaited: Vec::new(),
            keeping: false,
        };
        for node in session.tree.preorder() {
            session.fresh(node);
        }
        session
    }

    /// `reader`, reading a text as part of this document: a link in it may
    /// name what the document defines (README, "Named links").
    fn among<'a, R: Embed + ?Sized>(&self, reader: &'a R) -> Among<'a, R> {
        let mut names: Vec<String> = self.tree.defined_names().collect();
        // Another format's view lists the headings that links go by, and
        // brackets around another heading's words are text there.
        names.extend(if reader.format() == self.embedder.format() {
            self.tree.heading_names().to_vec()
        } else {
            self.tree.linked_headings()
        });
        names.extend(self.coming.iter().cloned());
        names.extend(self.coming_headings.iter().cloned());
        // Only the format that has substitutions reads by them.
        names.extend(if reader.format() == self.embedder.format() {
            self.tree.substitutions().to_vec()
        } else {
            self.coming_substitutions.clone()
        });
        Among {
            embedder: reader,
            names,
        }
    }

    /// Have writes from here on spell by `canon`, the style chosen for this
    /// file, where it fixes what they spell (README, "Writes follow a chosen
    /// style"). The default chooses none.
    pub fn set_canon(&mut self, canon: Canon) {
        self.canon = canon;
    }

    /// The style writes spell by.
    pub fn canon(&self) -> &Canon {
        &self.canon
    }

    /// Where accepted writes since the last call spelled something otherwise
    /// than the chosen style says, in words.
    pub fn take_style_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.style_notes)
    }

    /// Say so if text that is kept whole may still have links by the heading
    /// `old`, which was renamed.
    fn note_unread_links(&mut self, old: &str) {
        let left = self.embedder.unread_links(&self.tree, &self.source, old);
        if left > 0 {
            let places = if left == 1 { "place" } else { "places" };
            self.style_note(format!(
                "links by the heading {old:?} were given its new words, except perhaps in {left} \
                 {places} that Ω keeps as written (a directive, say): look for the old words there"
            ));
        }
    }

    fn style_note(&mut self, note: String) {
        if !self.style_notes.contains(&note) {
            self.style_notes.push(note);
        }
    }

    fn fresh(&mut self, node: NodeId) -> Id {
        let id = Id(self.next);
        self.next += 1;
        self.nodes.insert(id, node);
        self.ids.insert(node, id);
        id
    }

    /// The front end that embeds this session's document.
    pub fn embedder(&self) -> &E {
        &self.embedder
    }

    /// The current semantic tree.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The ID naming `node` of the current tree.
    pub fn id(&self, node: NodeId) -> Id {
        self.ids[&node]
    }

    /// The node an ID names, if it is still live.
    pub fn node(&self, id: Id) -> Option<NodeId> {
        self.nodes.get(&id).copied()
    }

    /// Why each locked block is there, in document order (README, "Cause
    /// codes"). It is worked out from the current text when asked, which costs
    /// one reading of the file and at most one of each locked block's text;
    /// nothing when there is no lock. No cause is part of the tree.
    pub fn lock_causes(&self) -> Vec<(Id, Diagnosis)> {
        let (ids, extents): (Vec<Id>, Vec<Range<usize>>) = self
            .tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(self.tree.node(n).kind, Kind::Locked { .. }))
            .map(|n| (self.id(n), self.tree.node(n).extent()))
            .unzip();
        let found = lock::diagnose(&self.embedder, &self.source, &extents);
        ids.into_iter().zip(found).collect()
    }

    /// The source text a contiguous node covers.
    pub fn text(&self, id: Id) -> Result<&str, WriteError> {
        let span = self.single_span(id)?;
        Ok(&self.source[span])
    }

    /// Refuse a write on the locked block `id` names, or into it.
    fn unlocked(&self, id: Id) -> Result<(), WriteError> {
        match self.node(id) {
            Some(n) if matches!(self.tree.node(n).kind, Kind::Locked { .. }) => {
                Err(WriteError::Locked(id))
            }
            _ => Ok(()),
        }
    }

    /// Where the last locked block in the subtree at `node` ends, if it holds
    /// one (`node` itself included).
    fn last_lock_end(&self, node: NodeId) -> Option<usize> {
        let mut stack = vec![node];
        let mut last = None;
        while let Some(n) = stack.pop() {
            let node = self.tree.node(n);
            if matches!(node.kind, Kind::Locked { .. }) {
                last = last.max(Some(node.extent().end));
            }
            stack.extend(&node.children);
        }
        last
    }

    /// `text`, the section `section`'s source from its start to its end (its
    /// headings perhaps respelled), without the blank space that ends it. A
    /// lock's own bytes are kept: where nothing but blank space follows the
    /// last one, the cut is made there.
    fn section_body<'t>(&self, section: NodeId, text: &'t str) -> &'t str {
        let end = self.tree.node(section).extent().end;
        match self.last_lock_end(section) {
            Some(lock) if self.source[lock..end].trim().is_empty() => {
                &text[..text.len() - (end - lock)]
            }
            _ => text.trim_end(),
        }
    }

    fn single_span(&self, id: Id) -> Result<Range<usize>, WriteError> {
        let node = self.node(id).ok_or(WriteError::UnknownId(id))?;
        match self.tree.node(node).spans.as_slice() {
            [span] => Ok(span.clone()),
            _ => Err(WriteError::NotContiguous(id)),
        }
    }

    /// What a later line of the block `id` names starts with in the source,
    /// to stay inside its containers: a list item's indent, a quote's marker.
    /// Empty for a block of the document or a section, and for an unknown ID.
    pub fn continuation_prefix(&self, id: Id) -> String {
        self.node(id)
            .map_or_else(String::new, |node| self.continuation(&[node]))
    }

    /// The document as text. In stage 0 this is the source with every write
    /// applied, byte for byte.
    pub fn flush(&self) -> &str {
        &self.source
    }

    /// Run a write on the document without its byte order mark, if it has
    /// one, and put the mark back (README, "Byte order mark"). Writes work
    /// from line starts, and the mark is not part of the first line.
    fn past_mark<T>(&mut self, write: impl FnOnce(&mut Self) -> T) -> T {
        if !self.source.starts_with(lock::BYTE_ORDER_MARK) {
            return write(self);
        }
        let len = lock::BYTE_ORDER_MARK.len();
        self.source.drain(..len);
        self.tree.unshift(len);
        let result = write(self);
        self.source.insert_str(0, lock::BYTE_ORDER_MARK);
        self.tree.shift(len);
        result
    }

    /// The document viewed in `projector`'s format: the source itself when
    /// that's the document's own format (law L2), else a projection.
    pub fn view<P: Project + ?Sized>(&self, projector: &P) -> String {
        if projector.format() == self.embedder.format() {
            self.source.clone()
        } else {
            projector.project(&self.tree, &self.source)
        }
    }

    /// Replace the source of the node `id` names with `source`, already
    /// spelled in the document's own format, then re-embed.
    ///
    /// Re-anchoring is by span (a degenerate form of the README's
    /// re-anchoring): a node keeps its ID when the re-embedded tree has a node
    /// of the same kind at the same spans, shifted past the bytes that
    /// actually changed. That covers nodes before and after the change, nodes
    /// that contain it, and the replaced node itself when it still parses as
    /// the same kind covering exactly the new text, even under a new parent.
    /// Nodes the change cuts into lose their IDs; new nodes get fresh ones.
    /// The whole document is re-embedded because one node's text can change
    /// how its neighbours parse (an rST paragraph ending in `::` makes the
    /// next block literal).
    ///
    /// This is a text edit: the result is read like a newly opened document,
    /// so it is accepted even when it fails the checks, and locks. On a locked
    /// block ([`Kind::Locked`]) it edits the block's whole raw text, the line
    /// ending that its span includes too, and the block unlocks if the result
    /// passes. It keeps its ID only if a locked block covers exactly the text
    /// written.
    pub fn replace(&mut self, id: Id, source: &str) -> Result<(), WriteError> {
        // The document node covers the byte order mark too, so replacing it
        // replaces the file as it stands.
        if self.node(id) == Some(self.tree.root()) {
            return self.replace_in(id, source);
        }
        self.past_mark(|s| s.replace_in(id, source))
    }

    fn replace_in(&mut self, id: Id, source: &str) -> Result<(), WriteError> {
        let edit = self.single_span(id)?;
        let target = self.nodes[&id];
        let text = splice(&self.source, &edit, source);
        // Reading depends on the text alone, so an unchanged text keeps the
        // tree it was already read as.
        let tree = if text == self.source {
            self.tree.clone()
        } else {
            self.embedder.embed(&text)
        };
        let write = Write::Node {
            target,
            edit,
            source: source.to_owned(),
        };
        self.commit(text, tree, write);
        Ok(())
    }

    /// Delete the block `id` names, with the blank lines that separated it
    /// from its neighbours.
    ///
    /// The result is checked, not assumed. It tries candidate ranges (the
    /// block with the blank lines after it, or before it, or alone) and uses
    /// the first one where the re-read document equals the old tree minus this
    /// subtree ([`Tree::semantic_without`]). If none does, it returns
    /// [`WriteError::Inexpressible`] and nothing changes.
    ///
    /// A locked block goes whole, and a section takes the locks it holds.
    ///
    /// The deleted node and its descendants lose their IDs; every other node
    /// keeps its own.
    pub fn delete(&mut self, id: Id) -> Result<(), WriteError> {
        self.checked(id, |s| s.delete_in(id))
    }

    fn delete_in(&mut self, id: Id) -> Result<(), WriteError> {
        self.single_span(id)?;
        let target = self.nodes[&id];
        if !self.is_block(target) {
            return Err(WriteError::NotABlock(id));
        }
        // The only block of a quote, list item, definition or admonition would
        // leave an empty container; delete the container instead.
        let parent = self.tree.parent(target).expect("a block has a parent");
        let siblings = &self.tree.node(parent).children;
        let last_of_several = siblings.len() > 1 && siblings.last() == Some(&target);
        let title = self.has_admonition_title(parent);
        if siblings.len() == 1 + usize::from(title)
            && matches!(
                self.tree.node(parent).kind,
                Kind::BlockQuote
                    | Kind::ListItem
                    | Kind::BulletList
                    | Kind::OrderedList
                    | Kind::DefinitionList
                    | Kind::Definition
                    | Kind::Admonition
            )
        {
            return Err(WriteError::Inexpressible(id));
        }
        let rows = self.rows();
        let at = row_of(&rows, target);
        let len = subtree_len(&rows, at);
        let expected: Vec<(Row, Option<NodeId>)> = rows
            .iter()
            .enumerate()
            .filter(|(i, _)| !(at..at + len).contains(i))
            .map(|(_, (row, node))| (row.clone(), Some(*node)))
            .collect();
        // Items left in a numbered list close the gap.
        let marks = if self.tree.node(parent).kind == Kind::OrderedList {
            let order: Vec<Option<NodeId>> = siblings
                .iter()
                .filter(|&&k| k != target)
                .map(|&k| Some(k))
                .collect();
            self.renumbering(parent, &order)
                .map(|(edits, _)| edits)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let texts = self.relocated(
            &self.removals_of(target, last_of_several),
            &[(0, String::new())],
            &marks,
        );
        self.realize(id, texts, expected).map(|_| ())
    }

    /// Insert blocks, already written in the document's own format, as
    /// children of the document, a section, a block quote or a list item, at
    /// child position `index`. A section's title is child 0, so its blocks
    /// start at 1, and a list item can't take position 0 (the new block would
    /// share the marker's line). Returns the new blocks' IDs, in order.
    ///
    /// `source` is written without the container's line prefix; the prefix
    /// (`> `, a list item's indent) is added. The result is checked: the
    /// re-read document must equal the old tree with the blocks `source`
    /// parses to on its own added at that place. `source` must not contain a
    /// heading (that would change the sections around it) and must hold at
    /// least one block; otherwise [`WriteError::Inexpressible`]. Every
    /// existing node keeps its ID.
    pub fn insert_source(
        &mut self,
        parent: Id,
        index: usize,
        source: &str,
    ) -> Result<Vec<Id>, WriteError> {
        self.checked(parent, |s| s.insert_source_in(parent, index, source))
    }

    fn insert_source_in(
        &mut self,
        parent: Id,
        index: usize,
        source: &str,
    ) -> Result<Vec<Id>, WriteError> {
        self.unlocked(parent)?;
        let p = self.node(parent).ok_or(WriteError::UnknownId(parent))?;
        let kids = self.container_children(parent, p)?;
        if index < self.first_block(p) || index > kids.len() {
            return Err(WriteError::BadIndex(parent));
        }
        let src = self.in_document_endings(ensure_newline(source));
        let alone = lock::strict(&self.among(&self.embedder), &src)
            .ok_or(WriteError::Inexpressible(parent))?;
        let alone_rows = alone.semantic(&src);
        if alone.node(alone.root()).children.is_empty()
            || alone
                .node(alone.root())
                .children
                .iter()
                .any(|&c| matches!(alone.node(c).kind, Kind::Section { .. }))
        {
            return Err(WriteError::Inexpressible(parent));
        }
        let rows = self.rows();
        let pr = row_of(&rows, p);
        let depth = rows[pr].0.0;
        let at = insertion_row(&rows, pr, index);
        let mut expected: Vec<(Row, Option<NodeId>)> = rows
            .iter()
            .map(|(row, node)| (row.clone(), Some(*node)))
            .collect();
        let added = alone_rows
            .into_iter()
            .skip(1)
            .map(|(d, kind, attrs)| ((d + depth, kind, attrs), None));
        expected.splice(at..at, added);
        let cont = self.continuation(&kids);
        let texts = self
            .added_insertions(
                &kids,
                index,
                &src,
                &cont,
                self.runs_on(&kids, index, &alone),
            )
            .into_iter()
            .map(|(pos, text)| splice(&self.source, &(pos..pos), &text))
            .collect();
        let fresh = self.realize(parent, texts, expected)?;
        Ok(fresh
            .into_iter()
            .filter(|(d, _)| *d == depth + 1)
            .map(|(_, id)| id)
            .collect())
    }

    /// Insert the block `spec` describes, written by `projector` (which must
    /// be for the document's own format) in its default form, like
    /// [`Session::insert_source`]. Returns the new block's ID.
    ///
    /// The text the projector writes is checked as well as where it goes: parsed
    /// on its own it must give exactly the tree `spec` describes. If the
    /// projector can't write the spec faithfully (a character it has no way to
    /// escape, say), this returns [`WriteError::Inexpressible`] and nothing
    /// changes.
    pub fn insert_node(
        &mut self,
        parent: Id,
        index: usize,
        spec: &Spec,
        projector: &impl Project,
    ) -> Result<Id, WriteError> {
        self.checked(parent, |s| s.insert_node_in(parent, index, spec, projector))
    }

    fn insert_node_in(
        &mut self,
        parent: Id,
        index: usize,
        spec: &Spec,
        projector: &impl Project,
    ) -> Result<Id, WriteError> {
        self.unlocked(parent)?;
        if projector.format() != self.embedder.format() {
            return Err(WriteError::Inexpressible(parent));
        }
        let wanted = spec.to_tree();
        let text = projector.project(&wanted, "");
        let alone = lock::strict(&self.among(&self.embedder), &text)
            .ok_or(WriteError::Inexpressible(parent))?;
        let spelled = alone.node(alone.root()).children.clone();
        let [only] = spelled.as_slice() else {
            return Err(WriteError::Inexpressible(parent));
        };
        let want = wanted.semantic_subtree("", wanted.node(wanted.root()).children[0]);
        if alone.semantic_subtree(&text, *only) != want {
            return Err(WriteError::Inexpressible(parent));
        }
        let new = self.insert_source(parent, index, &text)?;
        match new.as_slice() {
            [one] => Ok(*one),
            _ => Err(WriteError::Inexpressible(parent)),
        }
    }

    /// Move the block `id` names to be child `index` of `parent`, counting
    /// children as they will be after the block has left its old place. The
    /// block and everything inside it keep their IDs.
    ///
    /// Where it lands decides what it becomes. A block moved into a list
    /// becomes an item there (a new item, with the list's marker); a list item
    /// moved into a list stays an item (and takes that list's marker); an item
    /// moved anywhere else becomes the blocks it held, and its ID is gone.
    /// Moving a list's only item takes the emptied list with it. Numbered lists
    /// are not renumbered, so a move that would leave the numbers out of order
    /// is refused where the format requires them in order.
    ///
    /// Both the old and the new container must be the document, a section, a
    /// block quote or a list item. The block's lines get the new container's
    /// prefix (`> `, a list item's indent). A section moves whole, with its
    /// subsections, and takes the level its new place gives it: one below its
    /// new parent, with every heading inside it moved by the same number of
    /// levels, written in the front end's own spelling for the level
    /// ([`Embed::heading_spellings`]). A section can't go among the blocks of
    /// its new parent, since the blocks after it would become its content. The result is checked: the re-read document must
    /// equal the old tree with that subtree moved, else
    /// [`WriteError::Inexpressible`].
    ///
    /// A locked block moves with its bytes unchanged, among the blocks of the
    /// document or a section, and a section carries its locks along. Putting
    /// either into a list, list item or quote is [`WriteError::Locked`].
    ///
    /// A line indented with a tab keeps its tab when the block moves, as long
    /// as the result reads the same. If it doesn't (the tab would be another
    /// width in the new place, or it begins in the prefix being taken off and
    /// reaches past it), the write is tried again with the indentation of
    /// rST lines written as the spaces docutils reads it as, so a move
    /// succeeds wherever the same move of the text written with spaces does.
    pub fn move_block(&mut self, id: Id, parent: Id, index: usize) -> Result<(), WriteError> {
        self.checked(id, |s| s.move_block_in(id, parent, index))
    }

    fn move_block_in(&mut self, id: Id, parent: Id, index: usize) -> Result<(), WriteError> {
        self.with_tab_retry(|s| s.move_block_once(id, parent, index))
    }

    /// Run a write; if it is refused as [`WriteError::Inexpressible`] on rST
    /// text that holds a tab, run it once more with `expand_tabs` set (see
    /// [`Session::move_block`]), and keep the first refusal if that fails too.
    /// A refused write changes nothing, so running it again is safe.
    fn with_tab_retry<T>(
        &mut self,
        mut write: impl FnMut(&mut Self) -> Result<T, WriteError>,
    ) -> Result<T, WriteError> {
        let first = write(self);
        if matches!(first, Err(WriteError::Inexpressible(_)))
            && self.embedder.format() == "rst"
            && self.source.contains('\t')
        {
            self.expand_tabs = true;
            let again = write(self);
            self.expand_tabs = false;
            if again.is_ok() {
                return again;
            }
        }
        first
    }

    fn move_block_once(&mut self, id: Id, parent: Id, index: usize) -> Result<(), WriteError> {
        self.unlocked(parent)?;
        let extent = self.single_span(id)?;
        let target = self.nodes[&id];
        let old_parent = self.tree.parent(target).ok_or(WriteError::NotABlock(id))?;
        let is_list =
            |n: NodeId| matches!(self.tree.node(n).kind, Kind::BulletList | Kind::OrderedList);
        let item = self.tree.node(target).kind == Kind::ListItem;
        if !self.is_block(target)
            || !(self.is_container(old_parent) || (item && is_list(old_parent)))
        {
            return Err(WriteError::NotABlock(id));
        }
        let p = self.node(parent).ok_or(WriteError::UnknownId(parent))?;
        let dest_list = is_list(p);
        if !(self.is_container(p) || dest_list) {
            return Err(WriteError::NotAContainer(parent));
        }
        // Only top-level blocks lock, so a lock stays among them.
        let flow = matches!(
            self.tree.node(p).kind,
            Kind::Document | Kind::Section { .. }
        );
        if !flow && self.last_lock_end(target).is_some() {
            return Err(WriteError::Locked(id));
        }
        // A list holds items. What lands in one becomes an item, and an item
        // that lands anywhere else dissolves into the blocks it held.
        if dest_list && matches!(self.tree.node(target).kind, Kind::Section { .. }) {
            return Err(WriteError::Inexpressible(id));
        }
        let all = self.tree.node(p).children.clone();
        let mut up = Some(p);
        while let Some(n) = up {
            if n == target {
                return Err(WriteError::BadIndex(parent));
            }
            up = self.tree.parent(n);
        }
        // Moving a list's only item takes the (then empty) list away with it.
        let lone_in_list = is_list(old_parent)
            && self.tree.node(old_parent).children.len() == 1
            && p != old_parent;
        let kids: Vec<NodeId> = all
            .into_iter()
            .filter(|&k| k != target && !(lone_in_list && k == old_parent))
            .collect();
        if index < self.first_block(p) || index > kids.len() {
            return Err(WriteError::BadIndex(parent));
        }
        // A section takes the level its new place gives it.
        if let Kind::Section { level } = self.tree.node(target).kind
            && let Some(wanted) = match self.tree.node(p).kind {
                Kind::Document => Some(1),
                Kind::Section { level } => Some(level + 1),
                _ => None,
            }
            && wanted != level
        {
            return self.move_section_to(id, p, index);
        }

        let rows = self.rows();
        let at = row_of(&rows, target);
        let len = subtree_len(&rows, at);
        let shift = |rest: &[(Row, NodeId)], pr: usize| rest[pr].0.0 + 1;
        // The rows that move: the block as it was, wrapped in a new item, or
        // (an item going to a block container) just what the item held.
        let mut moved: Vec<(Row, Option<NodeId>)> = rows[at..at + len]
            .iter()
            .map(|(row, node)| (row.clone(), Some(*node)))
            .collect();
        let was = moved[0].0.0;
        let rest: Vec<(Row, NodeId)> = rows
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                !(at..at + len).contains(i) && !(lone_in_list && *i == at.saturating_sub(1))
            })
            .map(|(_, r)| r.clone())
            .collect();
        let pr = row_of(&rest, p);
        let into = insertion_row(&rest, pr, index);
        let depth = shift(&rest, pr);
        match (item, dest_list) {
            (false, true) => {
                for (row, _) in &mut moved {
                    row.0 = row.0 + depth + 1 - was;
                }
                moved.insert(0, ((depth, Kind::ListItem, BTreeMap::new()), None));
            }
            (true, false) => {
                moved.remove(0);
                for (row, _) in &mut moved {
                    row.0 = row.0 + depth - (was + 1);
                }
            }
            _ => {
                for (row, _) in &mut moved {
                    row.0 = row.0 + depth - was;
                }
            }
        }
        let mut expected: Vec<(Row, Option<NodeId>)> = rest
            .iter()
            .map(|(row, node)| (row.clone(), Some(*node)))
            .collect();
        expected.splice(into..into, moved);
        if expected
            .iter()
            .map(|(row, n)| (row.0, *n))
            .eq(rows.iter().map(|(row, n)| (row.0, Some(*n))))
        {
            return Ok(()); // already there
        }
        if kids.is_empty() {
            return Err(WriteError::Inexpressible(id));
        }

        // The text that goes in: the block's text with its container's prefix
        // off; for an item, its content without its marker; wrapped in the
        // destination list's marker when it lands in a list.
        let plain = match self.tree.node(target).kind {
            // A lock's text is its source bytes, indentation and all.
            Kind::Locked { .. } => Some(self.source[extent.clone()].to_owned()),
            _ if item => self.unwrapped(target),
            _ => self.dedented(target),
        }
        .ok_or(WriteError::Inexpressible(id))?;
        // A section's span includes the blank lines after it, which belong
        // to the gap between it and what follows, not to the section.
        let is_section = matches!(self.tree.node(target).kind, Kind::Section { .. });
        let plain = if is_section {
            self.section_body(target, &plain)
        } else {
            &plain
        };
        // Numbered lists stay numbered in order from their first number: the
        // items after the change get new digits, and an item that arrives takes
        // its place in the count.
        let mut marks: Vec<(Range<usize>, String)> = Vec::new();
        let mut number = None;
        if dest_list && self.tree.node(p).kind == Kind::OrderedList {
            let mut order: Vec<Option<NodeId>> = kids.iter().map(|&k| Some(k)).collect();
            order.insert(index - self.first_block(p), None);
            if let Some((edits, new)) = self.renumbering(p, &order) {
                marks.extend(edits);
                number = new;
            }
        }
        if is_list(old_parent)
            && old_parent != p
            && !lone_in_list
            && self.tree.node(old_parent).kind == Kind::OrderedList
        {
            let order: Vec<Option<NodeId>> = self
                .tree
                .node(old_parent)
                .children
                .iter()
                .filter(|&&k| k != target)
                .map(|&k| Some(k))
                .collect();
            if let Some((edits, _)) = self.renumbering(old_parent, &order) {
                marks.extend(edits);
            }
        }
        let src = if dest_list {
            let marker = self
                .list_marker(p, &kids, index, number)
                .ok_or(WriteError::Inexpressible(id))?;
            ensure_newline(&wrap_item(plain, &marker))
        } else {
            ensure_newline(plain)
        };
        let cont = self.continuation(&kids);
        // A lone item takes its list with it, and the blank line that set the
        // list apart goes too (so nesting and un-nesting are exact inverses).
        let last_of_several = lone_in_list
            || (self.tree.node(old_parent).children.len() > 1
                && self.tree.node(old_parent).children.last() == Some(&target));
        let mut gone = self.removals_of(target, last_of_several);
        if is_section {
            gone.insert(0, extent.clone());
        }
        let texts = self.relocated(
            &gone,
            &self.insertions(&kids, index, &src, &cont, dest_list),
            &marks,
        );
        self.realize(id, texts, expected).map(|_| ())
    }

    /// An item's content as plain blocks: from just after its marker (so a
    /// task checkbox stays with it) to its end, with the container's prefix
    /// and the marker's width taken off the lines after the first.
    fn unwrapped(&self, item: NodeId) -> Option<String> {
        let first = *self.tree.node(item).children.first()?;
        let from = match self.marker_span(item) {
            Some(m) => m.end,
            None => self.tree.node(first).extent().start,
        };
        let cont = self.item_cont(item);
        let end = self.tree.node(item).extent().end;
        self.dedent_range(from, end, &cont).map(|d| d.plain)
    }

    /// What the lines after the first of a list item's content start with: the
    /// prefix of the item's line, then spaces as wide as its marker. A task
    /// checkbox doesn't count: the lines under it line up with the text. Nor
    /// do spaces that belong to the item's first block, as in Markdown's
    /// indented code on a marker line.
    fn item_cont(&self, item: NodeId) -> String {
        match self.marker_span(item) {
            Some(m) => {
                let first = self.tree.node(item).children.first();
                let end = first
                    .map(|&c| self.tree.node(c).extent().start)
                    .filter(|&start| start > m.start && start < m.end)
                    .unwrap_or(m.end);
                let width = self.source[m.start..end].trim_start().chars().count();
                format!("{}{}", self.cont_of(item), " ".repeat(width))
            }
            None => self
                .tree
                .node(item)
                .children
                .first()
                .map_or_else(|| self.cont_of(item), |&c| self.cont_of(c)),
        }
    }

    /// The source range of an item's marker: its indentation, the bullet or
    /// enumerator with its delimiter, and the spaces after it. `None` if the
    /// item doesn't start with one this knows (then callers go by the first
    /// block's position instead).
    fn marker_span(&self, item: NodeId) -> Option<Range<usize>> {
        let start = self.tree.node(item).extent().start;
        let rest = &self.source[start..];
        let lead = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let text = &rest[lead..];
        let mut chars = text.char_indices().peekable();
        let paren = text.starts_with('(');
        if paren {
            chars.next();
        }
        let mut end = match chars.peek().copied() {
            Some((_, c)) if !paren && matches!(c, '-' | '+' | '*' | '•' | '‣' | '⁃') => {
                c.len_utf8()
            }
            Some((at, c)) if c.is_ascii_alphanumeric() || c == '#' => {
                // An enumerator: digits, letters (also roman numerals) or `#`.
                let word = text[at..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '#')
                    .collect::<String>();
                let after = at + word.len();
                if word.len() > 9 || !matches!(text[after..].chars().next(), Some('.' | ')')) {
                    return None;
                }
                after + 1
            }
            _ => return None,
        };
        let rest = text.as_bytes();
        while matches!(rest.get(end), Some(b' ' | b'\t')) {
            end += 1;
        }
        Some(start..start + lead + end)
    }

    /// The marker for a new item at `index` among `list`'s items `kids`: the
    /// list's own marker, and for a numbered list the next number in the
    /// list's own numerals. `None` when a numbered list's next number has no
    /// spelling.
    fn list_marker(
        &self,
        list: NodeId,
        kids: &[NodeId],
        index: usize,
        number: Option<u64>,
    ) -> Option<String> {
        // The marker alone: no indentation a span may start with, and no
        // task checkbox after it.
        let marker_of = |item: NodeId| -> String {
            match self.marker_span(item) {
                Some(m) => self.source[m].trim_start().to_owned(),
                None => {
                    let start = self.tree.node(item).extent().start;
                    let first = self.tree.node(item).children.first();
                    let end = first.map_or(start, |&c| self.tree.node(c).extent().start);
                    self.source[start..end.max(start)].trim_start().to_owned()
                }
            }
        };
        let Some(&reference) = kids.first() else {
            return Some("- ".to_owned());
        };
        let marker = marker_of(reference);
        if self.tree.node(list).kind != Kind::OrderedList {
            return Some(marker);
        }
        // "(3) " is an opening parenthesis, a word, and the delimiter and
        // spacing after it.
        let open = usize::from(marker.starts_with('('));
        let len: usize = marker[open..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '#')
            .map(char::len_utf8)
            .sum();
        let word = &marker[open..open + len];
        let number = number.or_else(|| {
            let numeric = |m: &str| {
                let m = m.strip_prefix('(').unwrap_or(m);
                m.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse::<u64>()
                    .ok()
            };
            index
                .checked_sub(1)
                .and_then(|i| kids.get(i))
                .and_then(|&k| numeric(&marker_of(k)))
                .map(|n| n + 1)
                .or_else(|| numeric(&marker))
                .or(Some(1))
        })?;
        let word = self.enumerated(list, word, number)?;
        Some(format!(
            "{}{word}{}",
            &marker[..open],
            &marker[open + len..]
        ))
    }

    /// Candidate texts for taking out one range and putting text in at
    /// another place: every removal range paired with every insertion, except
    /// where the insertion would land inside the removed range.
    fn relocated(
        &self,
        removals: &[Range<usize>],
        puts: &[(usize, String)],
        marks: &[(Range<usize>, String)],
    ) -> Vec<String> {
        let mut texts = Vec::new();
        for gone in removals {
            for (pos, put) in puts {
                if *pos > gone.start && *pos < gone.end {
                    continue;
                }
                // Every edit refers to the text as it is now, so apply them
                // from the end; at one position the removal goes first.
                let mut edits: Vec<(Range<usize>, &str)> =
                    vec![(gone.clone(), ""), (*pos..*pos, put.as_str())];
                edits.extend(
                    marks
                        .iter()
                        .filter(|(r, _)| r.end <= gone.start || r.start >= gone.end)
                        .map(|(r, t)| (r.clone(), t.as_str())),
                );
                edits.sort_by(|a, b| b.0.start.cmp(&a.0.start).then(b.0.end.cmp(&a.0.end)));
                let mut text = self.source.clone();
                for (range, with) in edits {
                    text.replace_range(range, with);
                }
                texts.push(text);
            }
        }
        texts
    }

    /// New enumerators for the markers of a numbered list whose items, in the
    /// order they will have, are `order` (`None` marks an item that doesn't
    /// exist yet). The count runs from the list's first number, written in
    /// the list's own numerals (digits, letters or roman numerals; `#` is left
    /// to docutils). Returns the edits for the existing items that need one,
    /// and the number the new item takes. `None` if some marker can't be
    /// found or has no spelling for its number (past `z`).
    fn renumbering(&self, list: NodeId, order: &[Option<NodeId>]) -> Option<Renumbering> {
        let start: u64 = self.tree.node(list).attrs.get("start")?.parse().ok()?;
        let (mut edits, mut new) = (Vec::new(), None);
        for (at, item) in order.iter().enumerate() {
            let number = start + at as u64;
            match item {
                None => new = Some(number),
                Some(item) => {
                    let word = self.marker_word(*item)?;
                    let current = &self.source[word.clone()];
                    let wanted = self.enumerated(list, current, number)?;
                    if current != wanted {
                        edits.push((word, wanted));
                    }
                }
            }
        }
        Some((edits, new))
    }

    /// The enumerator word of a numbered item's marker, in the source: its
    /// digits, letters, roman numerals or `#`, without the punctuation around
    /// them.
    fn marker_word(&self, item: NodeId) -> Option<Range<usize>> {
        let span = self.marker_span(item)?;
        let marker = &self.source[span.clone()];
        let lead = marker.len() - marker.trim_start_matches([' ', '\t']).len();
        let open = usize::from(marker[lead..].starts_with('('));
        let from = lead + open;
        let len: usize = marker[from..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '#')
            .map(char::len_utf8)
            .sum();
        (len > 0).then(|| span.start + from..span.start + from + len)
    }

    /// The word for item number `ordinal` of `list`, written like the word
    /// `current` that stands in a marker now: digits stay digits, `#` stays
    /// `#` (docutils counts those itself), and letters or numerals follow the
    /// list's own kind.
    fn enumerated(&self, list: NodeId, current: &str, ordinal: u64) -> Option<String> {
        if current == "#" {
            return Some(current.to_owned());
        }
        if current.bytes().all(|b| b.is_ascii_digit()) {
            return Some(ordinal.to_string());
        }
        let enumtype = self.tree.node(list).attrs.get("enumtype");
        self.embedder
            .enumerator_spelling(enumtype.map(String::as_str), ordinal)
    }

    /// Make the list item `id` a child of the item before it: it goes into
    /// that item's last list (as its last item), or into a new list at the end
    /// of that item. Reading order doesn't change, and every node keeps its ID
    /// (a new list node appears when the item before had none). The first item
    /// of a list has nothing to go into: [`WriteError::BadIndex`].
    /// [`Session::unnest_item`] undoes this.
    pub fn nest_item(&mut self, id: Id) -> Result<(), WriteError> {
        self.checked(id, |s| s.nest_item_in(id))
    }

    fn nest_item_in(&mut self, id: Id) -> Result<(), WriteError> {
        self.with_tab_retry(|s| s.nest_item_once(id))
    }

    fn nest_item_once(&mut self, id: Id) -> Result<(), WriteError> {
        self.unlocked(id)?;
        let extent = self.single_span(id)?;
        let target = self.nodes[&id];
        let list = self.tree.parent(target).ok_or(WriteError::NotABlock(id))?;
        if self.tree.node(target).kind != Kind::ListItem
            || !matches!(
                self.tree.node(list).kind,
                Kind::BulletList | Kind::OrderedList
            )
        {
            return Err(WriteError::NotABlock(id));
        }
        let siblings = self.tree.node(list).children.clone();
        let at = siblings.iter().position(|&k| k == target).unwrap_or(0);
        let Some(prev) = at.checked_sub(1).map(|i| siblings[i]) else {
            return Err(WriteError::BadIndex(id));
        };
        // An item that already ends in a list takes this one as its last item.
        if let Some(&sub) = self.tree.node(prev).children.last()
            && matches!(
                self.tree.node(sub).kind,
                Kind::BulletList | Kind::OrderedList
            )
        {
            let end = self.tree.node(sub).children.len();
            let sub = self.id(sub);
            return self.move_block(id, sub, end);
        }

        let rows = self.rows();
        let (at_row, len) = (
            row_of(&rows, target),
            subtree_len(&rows, row_of(&rows, target)),
        );
        let was = rows[at_row].0.0;
        let rest: Vec<(Row, NodeId)> = rows
            .iter()
            .enumerate()
            .filter(|(i, _)| !(at_row..at_row + len).contains(i))
            .map(|(_, r)| r.clone())
            .collect();
        let pr = row_of(&rest, prev);
        let into = pr + subtree_len(&rest, pr);
        let depth = rest[pr].0.0 + 1;
        let (_, kind, attrs) = rows[row_of(&rows, list)].0.clone();
        let mut attrs = attrs;
        // The item is the first of a new list, and a new list starts at 1 (or
        // `a`, or `i`) whatever the item was numbered before.
        let first = if kind == Kind::OrderedList {
            let word = self
                .marker_word(target)
                .ok_or(WriteError::Inexpressible(id))?;
            attrs.insert("start".to_owned(), "1".to_owned());
            Some(
                self.enumerated(list, &self.source[word], 1)
                    .ok_or(WriteError::Inexpressible(id))?,
            )
        } else {
            None
        };
        let mut moved: Vec<(Row, Option<NodeId>)> = vec![((depth, kind, attrs), None)];
        moved.extend(
            rows[at_row..at_row + len]
                .iter()
                .map(|((d, k, a), n)| ((d + depth + 1 - was, k.clone(), a.clone()), Some(*n))),
        );
        let mut expected: Vec<(Row, Option<NodeId>)> = rest
            .iter()
            .map(|(row, n)| (row.clone(), Some(*n)))
            .collect();
        expected.splice(into..into, moved);

        let plain = self.dedented(target).ok_or(WriteError::Inexpressible(id))?;
        let plain = match &first {
            Some(word) => with_marker_word(&plain, word),
            None => plain,
        };
        let src = ensure_newline(&plain);
        let held = self.tree.node(prev).children.clone();
        let cont = self.continuation(&held);
        let mut marks = Vec::new();
        if self.tree.node(list).kind == Kind::OrderedList {
            let order: Vec<Option<NodeId>> = siblings
                .iter()
                .filter(|&&k| k != target)
                .map(|&k| Some(k))
                .collect();
            if let Some((edits, _)) = self.renumbering(list, &order) {
                marks = edits;
            }
        }
        let last_of_several = siblings.last() == Some(&target);
        let texts = self.relocated(
            &self.removals(&extent, last_of_several),
            &self.insertions(&held, held.len(), &src, &cont, true),
            &marks,
        );
        self.realize(id, texts, expected).map(|_| ())
    }

    /// Make the list item `id` a sibling of the item it is nested in, right
    /// after it. The items after it in its list come along as its children
    /// (they stay after it in reading order, and nothing else would keep
    /// them there); they join the item's own last list when it has one. This
    /// works only when the list ends the item it is in, since anything after
    /// the list would otherwise be reordered. Every node keeps its ID.
    ///
    /// [`Session::nest_item`] on the item undoes it only for the last item of
    /// a list. For one with items after it, bring those items out too (each
    /// comes out as a sibling after the item), then nest the item and each of
    /// them again, in order.
    pub fn unnest_item(&mut self, id: Id) -> Result<(), WriteError> {
        self.checked(id, |s| s.unnest_item_in(id))
    }

    fn unnest_item_in(&mut self, id: Id) -> Result<(), WriteError> {
        self.with_tab_retry(|s| s.unnest_item_once(id))
    }

    fn unnest_item_once(&mut self, id: Id) -> Result<(), WriteError> {
        self.unlocked(id)?;
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let sub = self.tree.parent(target).ok_or(WriteError::NotABlock(id))?;
        let holder = self.tree.parent(sub).ok_or(WriteError::NotABlock(id))?;
        let outer = self.tree.parent(holder).ok_or(WriteError::NotABlock(id))?;
        let is_list =
            |n: NodeId| matches!(self.tree.node(n).kind, Kind::BulletList | Kind::OrderedList);
        if self.tree.node(target).kind != Kind::ListItem
            || !is_list(sub)
            || self.tree.node(holder).kind != Kind::ListItem
            || !is_list(outer)
        {
            return Err(WriteError::NotABlock(id));
        }
        if self.tree.node(holder).children.last() != Some(&sub) {
            return Err(WriteError::Inexpressible(id));
        }
        let at = self
            .tree
            .node(outer)
            .children
            .iter()
            .position(|&k| k == holder)
            .unwrap_or(0);
        let kids = &self.tree.node(sub).children;
        let after = kids.iter().position(|&k| k == target).unwrap_or(0) + 1;
        let followers: Vec<Id> = kids[after..].iter().map(|&k| self.id(k)).collect();
        let outer = self.id(outer);
        self.atomically(|session| {
            // Each follower joins the target's last list, in order, so the
            // target ends its list and can leave.
            for follower in followers {
                session.nest_item(follower)?;
            }
            session.move_block(id, outer, at + 1)
        })
    }

    /// Run several writes as one: if any fails, the document, tree and IDs are
    /// as they were before the first.
    fn atomically<T, X>(&mut self, steps: impl FnOnce(&mut Self) -> Result<T, X>) -> Result<T, X> {
        let saved = (
            self.source.clone(),
            self.tree.clone(),
            self.nodes.clone(),
            self.ids.clone(),
            self.next,
        );
        let said = self.style_notes.len();
        let result = steps(self);
        if result.is_err() {
            (self.source, self.tree, self.nodes, self.ids, self.next) = saved;
            self.style_notes.truncate(said);
        }
        result
    }

    /// Unwrap a container and keep what it held, where it was: a block quote
    /// (its blocks stay, without the `> `), a list (each item's blocks stay,
    /// without the markers) or a section (its heading goes; its blocks and
    /// subsections stay). Every other node keeps its ID. It undoes
    /// [`Session::enclose`] and [`Session::enclose_section`].
    ///
    /// A section's blocks and subsections become the parent's, so a section can
    /// only be dissolved where they would still read as the parent's: its
    /// heading's removal makes what follows belong to the heading before it, so
    /// only a parent's first subsection works (the result is checked, and
    /// [`WriteError::Inexpressible`] otherwise). Other kinds of node:
    /// [`WriteError::NotABlock`].
    pub fn dissolve(&mut self, id: Id) -> Result<(), WriteError> {
        self.checked(id, |s| s.dissolve_in(id))
    }

    fn dissolve_in(&mut self, id: Id) -> Result<(), WriteError> {
        self.with_tab_retry(|s| s.dissolve_once(id))
    }

    fn dissolve_once(&mut self, id: Id) -> Result<(), WriteError> {
        self.unlocked(id)?;
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let kind = self.tree.node(target).kind.clone();
        if !self.is_block(target) {
            return Err(WriteError::NotABlock(id));
        }
        let (shift, is_list, is_section) = match kind {
            Kind::BlockQuote => (1, false, false),
            Kind::BulletList | Kind::OrderedList => (2, true, false),
            Kind::Section { .. } => (1, false, true),
            _ => return Err(WriteError::NotABlock(id)),
        };
        let extent = self.single_span(id)?;
        let children = self.tree.node(target).children.clone();
        let parent = self.tree.parent(target).ok_or(WriteError::NotABlock(id))?;

        let rows = self.rows();
        let at = row_of(&rows, target);
        let len = subtree_len(&rows, at);
        let title_len = if is_section {
            subtree_len(&rows, at + 1)
        } else {
            0
        };
        let mut expected: Vec<(Row, Option<NodeId>)> = rows[..at]
            .iter()
            .map(|(row, n)| (row.clone(), Some(*n)))
            .collect();
        let mut i = at + 1;
        while i < at + len {
            let (row, node) = &rows[i];
            if is_list && self.tree.parent(*node) == Some(target) {
                i += 1; // an item: its blocks stay, the item goes
                continue;
            }
            if is_section && i == at + 1 {
                i += title_len; // the title goes with its heading
                continue;
            }
            let mut row = row.clone();
            row.0 -= shift;
            expected.push((row, Some(*node)));
            i += 1;
        }
        expected.extend(
            rows[at + len..]
                .iter()
                .map(|(row, n)| (row.clone(), Some(*n))),
        );

        let bytes = self.source.as_bytes();
        let mut visible = extent.start;
        while matches!(bytes.get(visible), Some(b' ' | b'\t')) {
            visible += 1;
        }
        let outer = self.cont_of(target);
        let texts: Vec<String> = if is_section {
            let after = children
                .get(1)
                .map_or(extent.end, |&c| self.tree.node(c).extent().start);
            vec![splice(&self.source, &(extent.start..after), "")]
        } else if is_list {
            let mut parts = Vec::new();
            for &item in &children {
                parts.push(self.unwrapped(item).ok_or(WriteError::Inexpressible(id))?);
            }
            let tail = parts
                .last()
                .map(|l| l[l.trim_end().len()..].to_owned())
                .unwrap_or_default();
            let trimmed: Vec<&str> = parts.iter().map(|p| p.trim_end()).collect();
            [("\n\n"), ("\n")]
                .iter()
                .map(|gap| {
                    let body = ensure_newline(&format!("{}{tail}", trimmed.join(gap)));
                    splice(
                        &self.source,
                        &(visible..extent.end),
                        &indent_after_first(&body, &outer),
                    )
                })
                .collect()
        } else {
            let first = *children.first().ok_or(WriteError::Inexpressible(id))?;
            let inner = self.cont_of(first);
            // What is in front of the quote's lines outside the quote. A quote
            // with a marker (`> `) has it in `outer` already; an unmarked one
            // (rST's indentation) has its blocks' prefix equal to the line's
            // own, so what is outside comes from the container around it.
            let outer = if outer == inner {
                match self.tree.node(parent).kind {
                    Kind::Document | Kind::Section { .. } => String::new(),
                    Kind::ListItem => self.item_cont(parent),
                    _ => return Err(WriteError::Inexpressible(id)),
                }
            } else {
                outer
            };
            let from = line_start(bytes, extent.start) + outer.len();
            if from > extent.end {
                return Err(WriteError::Inexpressible(id));
            }
            let plain = self
                .dedent_range(self.tree.node(first).extent().start, extent.end, &inner)
                .ok_or(WriteError::Inexpressible(id))?
                .plain;
            // `from` counts the outer prefix in bytes, which is its width
            // only where the line's own indentation is spaces. With a tab in
            // it (a retry), the line's indentation is written as the prefix.
            let line = line_start(bytes, extent.start);
            let indentation = self.source[line..]
                .bytes()
                .take_while(|b| matches!(b, b' ' | b'\t'))
                .count();
            if self.expand_tabs
                && self.source[line..line + indentation].contains('\t')
                && line + indentation >= extent.start.min(from)
                && !outer.contains(|c: char| !c.is_whitespace())
            {
                vec![splice(
                    &self.source,
                    &(line..extent.end),
                    &format!("{outer}{}", indent_after_first(&plain, &outer)),
                )]
            } else {
                vec![splice(
                    &self.source,
                    &(from..extent.end),
                    &indent_after_first(&plain, &outer),
                )]
            }
        };
        self.realize(id, texts, expected).map(|_| ())
    }

    /// Wrap neighbouring blocks (`ids`, in document order, consecutive
    /// children of one container) in a new container, and return the new
    /// container's ID. Every wrapped block keeps its ID, and its text is
    /// otherwise unchanged. A section can't be wrapped (a quote or a list
    /// item can't hold a heading's content), and neither can a list item
    /// (it is already in a list). The result is checked like a move.
    pub fn enclose(&mut self, ids: &[Id], with: Enclose) -> Result<Id, WriteError> {
        match ids.first() {
            Some(&first) => self.checked(first, |s| s.enclose_in(ids, with)),
            None => self.past_mark(|s| s.enclose_in(ids, with)),
        }
    }

    fn enclose_in(&mut self, ids: &[Id], with: Enclose) -> Result<Id, WriteError> {
        self.with_tab_retry(|s| s.enclose_once(ids, with))
    }

    fn enclose_once(&mut self, ids: &[Id], with: Enclose) -> Result<Id, WriteError> {
        let (nodes, _) = self.run_to_enclose(ids)?;
        let first_id = ids[0];
        let rows = self.rows();
        let at = row_of(&rows, nodes[0]);
        let last_at = row_of(&rows, nodes[nodes.len() - 1]);
        let end_row = last_at + subtree_len(&rows, last_at);
        let depth = rows[at].0.0;
        let mut expected: Vec<(Row, Option<NodeId>)> = rows[..at]
            .iter()
            .map(|(row, n)| (row.clone(), Some(*n)))
            .collect();
        let bare = |kind: Kind, depth: usize| ((depth, kind, BTreeMap::new()), None);
        let push = |expected: &mut Vec<_>, range: std::ops::Range<usize>, by: usize| {
            for (row, n) in &rows[range] {
                let mut row = row.clone();
                row.0 += by;
                expected.push((row, Some(*n)));
            }
        };
        match with {
            Enclose::Quote => {
                expected.push(bare(Kind::BlockQuote, depth));
                push(&mut expected, at..end_row, 1);
            }
            Enclose::Item => {
                expected.push(bare(Kind::BulletList, depth));
                expected.push(bare(Kind::ListItem, depth + 1));
                push(&mut expected, at..end_row, 2);
            }
            Enclose::List => {
                expected.push(bare(Kind::BulletList, depth));
                let mut row = at;
                for &n in &nodes {
                    let len = subtree_len(&rows, row_of(&rows, n));
                    expected.push(bare(Kind::ListItem, depth + 1));
                    push(&mut expected, row..row + len, 2);
                    row += len;
                }
            }
        }
        expected.extend(
            rows[end_row..]
                .iter()
                .map(|(row, n)| (row.clone(), Some(*n))),
        );

        // The source range the blocks occupy, without the blank lines after.
        let bytes = self.source.as_bytes();
        let cont = self.cont_of(nodes[0]);
        let start = self.tree.node(nodes[0]).extent().start;
        let mut end = self.tree.node(nodes[nodes.len() - 1]).extent().end;
        while end > start && bytes[end - 1] == b'\n' {
            let line = line_start(bytes, end - 1);
            if line > start && is_blank(&bytes[line..end - 1]) {
                end = line;
            } else {
                break;
            }
        }
        let whole = self
            .dedent_range(start, end, &cont)
            .ok_or(WriteError::Inexpressible(first_id))?;
        let singly: Vec<String> = nodes
            .iter()
            .map(|&n| self.dedented(n).map(|t| ensure_newline(t.trim_end())))
            .collect::<Option<_>>()
            .ok_or(WriteError::Inexpressible(first_id))?;
        let quoted = |text: &str| -> String {
            text.split_inclusive('\n')
                .map(|line| {
                    if line.trim().is_empty() {
                        format!(">{line}")
                    } else {
                        format!("> {line}")
                    }
                })
                .collect()
        };
        let plain = ensure_newline(&whole.plain);
        let (bullets, following) = self.new_list_bullets(nodes[0]);
        let bodies: Vec<String> = match with {
            // Indentation is how rST spells a quote; Markdown reads it as code
            // and the check refuses that candidate.
            Enclose::Quote => vec![quoted(&plain), indent(&plain, "    ")],
            Enclose::Item => bullets
                .iter()
                .map(|marker| ensure_newline(&wrap_item(&plain, marker)))
                .collect(),
            Enclose::List => bullets
                .iter()
                .flat_map(|marker| {
                    let items: Vec<String> = singly.iter().map(|t| wrap_item(t, marker)).collect();
                    [items.concat(), items.join("\n")]
                })
                .collect(),
        };
        let texts: Vec<String> = bodies
            .iter()
            .map(|body| {
                format!(
                    "{}{}{}",
                    &self.source[..whole.visible],
                    indent_after_first(body, &cont),
                    &self.source[end..]
                )
            })
            .collect();
        // How many candidates each bullet has, to tell which was taken.
        let each = bodies.len() / bullets.len().max(1);
        let new = self.realize(first_id, texts, expected)?;
        if !matches!(with, Enclose::Quote)
            && let Some(marker) = bullets.get(self.accepted / each.max(1))
        {
            self.note_bullet(marker, self.accepted / each.max(1) >= following);
        }
        // The first new row is the outermost container.
        new.first()
            .map(|&(_, id)| id)
            .ok_or(WriteError::Inexpressible(first_id))
    }

    /// Markers, best first, for a bullet list wrapped around `first`, and how
    /// many of the first of them follow the chosen style. Those are the
    /// style's bullets, where it fixes one. Then come the document's own
    /// bullet at that nesting depth if it has one, then `- `, for where the
    /// others don't read back (beside a list that has the same bullet, say).
    fn new_list_bullets(&self, first: NodeId) -> (Vec<String>, usize) {
        let depth = 1 + std::iter::successors(self.tree.parent(first), |&n| self.tree.parent(n))
            .filter(|&n| self.tree.node(n).kind == Kind::BulletList)
            .count();
        let usual = self
            .embedder
            .spellings(&self.tree, &self.source)
            .usual("bullet", Some(("depth", depth)))
            .map(|bullet| format!("{bullet} "));
        let default = "- ".to_owned();
        let copied: Vec<String> = usual
            .clone()
            .filter(|marker| *marker != default)
            .into_iter()
            .chain([default.clone()])
            .collect();
        let mut styled: Vec<String> = self
            .canon
            .bullets()
            .into_iter()
            .map(|bullet| self.canon.spaced(&bullet.to_string()))
            .collect();
        // A style may leave the bullet free and fix the space after it.
        if styled.is_empty() && self.canon.spaces_after_list_marker.is_some() {
            styled = copied
                .iter()
                .map(|marker| self.canon.spaced(marker.trim_end()))
                .collect();
        }
        if styled.is_empty() {
            return (copied.clone(), copied.len());
        }
        let following = styled.len();
        for marker in copied {
            if !styled.contains(&marker) {
                styled.push(marker);
            }
        }
        (styled, following)
    }

    /// Say that a new list got `marker` if that is not what the style says.
    fn note_bullet(&mut self, marker: &str, departs: bool) {
        if departs {
            let note = format!(
                "the new list is marked `{marker}`, not as the style `{}` says: its own \
                 marker doesn't read back there",
                self.canon.name
            );
            self.style_note(note);
        }
    }

    /// The nodes `ids` name and their shared parent, if they are neighbouring
    /// blocks (in order) that can be wrapped.
    fn run_to_enclose(&self, ids: &[Id]) -> Result<(Vec<NodeId>, NodeId), WriteError> {
        let (&first_id, &last_id) = ids
            .first()
            .zip(ids.last())
            .ok_or(WriteError::NotABlock(Id(0)))?;
        let nodes: Vec<NodeId> = ids
            .iter()
            .map(|&i| {
                self.unlocked(i)?;
                self.node(i).ok_or(WriteError::UnknownId(i))
            })
            .collect::<Result<_, _>>()?;
        let parent = self
            .tree
            .parent(nodes[0])
            .ok_or(WriteError::NotABlock(first_id))?;
        for (&i, &n) in ids.iter().zip(&nodes) {
            let kind = &self.tree.node(n).kind;
            if !self.is_block(n)
                || self.tree.parent(n) != Some(parent)
                || matches!(
                    kind,
                    Kind::Section { .. } | Kind::ListItem | Kind::DefinitionItem | Kind::TableRow
                )
            {
                return Err(WriteError::NotABlock(i));
            }
        }
        let kids = &self.tree.node(parent).children;
        let from = kids.iter().position(|&k| k == nodes[0]);
        if from.is_none_or(|f| kids.get(f..f + nodes.len()) != Some(&nodes[..])) {
            return Err(WriteError::BadIndex(last_id));
        }
        Ok((nodes, parent))
    }

    /// Put the neighbouring blocks `ids` under a new heading with the text
    /// `title`, and return the new section's ID. A section runs to the next
    /// heading of its level or higher, so the blocks must be the last blocks
    /// of their section (or of the document): nothing but subsections may
    /// follow them, or the blocks after would be pulled in too. The new
    /// heading's level is that of the subsections that follow, or one deeper
    /// than the section the blocks are in. Every block keeps its ID. The
    /// result is checked like a move; a title the format reads as anything but
    /// plain text is refused.
    pub fn enclose_section(&mut self, ids: &[Id], title: &str) -> Result<Id, WriteError> {
        match ids.first() {
            Some(&first) => self.checked(first, |s| s.enclose_section_in(ids, title)),
            None => self.past_mark(|s| s.enclose_section_in(ids, title)),
        }
    }

    fn enclose_section_in(&mut self, ids: &[Id], title: &str) -> Result<Id, WriteError> {
        let (nodes, parent) = self.run_to_enclose(ids)?;
        let (first_id, last_id) = (ids[0], ids[ids.len() - 1]);
        let title = title.trim();
        if title.is_empty() || title.contains('\n') {
            return Err(WriteError::Inexpressible(first_id));
        }
        let kids = &self.tree.node(parent).children;
        let after = kids
            .iter()
            .position(|&k| k == nodes[nodes.len() - 1])
            .map(|i| i + 1);
        let next = after.and_then(|i| kids.get(i)).copied();
        let level = match (self.tree.node(parent).kind.clone(), next) {
            (Kind::Document | Kind::Section { .. }, Some(n)) => match self.tree.node(n).kind {
                Kind::Section { level } => level,
                _ => return Err(WriteError::Inexpressible(last_id)),
            },
            (Kind::Document, None) => 1,
            (Kind::Section { level }, None) => level + 1,
            _ => return Err(WriteError::NotAContainer(Id(0))),
        };
        let headings = self.headings(level, title);
        // Two candidates to a spelling.
        let texts: Vec<String> = headings
            .ways
            .iter()
            .flat_map(|spelled| [format!("{spelled}\n"), spelled.clone()])
            .map(|put| {
                let at = self.tree.node(nodes[0]).extent().start;
                format!("{}{put}{}", &self.source[..at], &self.source[at..])
            })
            .collect();
        let rows = self.rows();
        let mut items = outline_items(&rows);
        let at = items
            .iter()
            .position(|item| item.rows()[0].1 == Some(nodes[0]))
            .ok_or(WriteError::Inexpressible(first_id))?;
        let text_attrs = BTreeMap::from([("value".to_owned(), title.to_owned())]);
        items.insert(
            at,
            Item::Heading(
                level,
                vec![
                    ((0, Kind::Section { level }, BTreeMap::new()), None),
                    ((1, Kind::Title, BTreeMap::new()), None),
                    ((2, Kind::Text, text_attrs), None),
                ],
            ),
        );
        let expected = renest(&rows[0], items);
        let new = self.realize(first_id, texts, expected)?;
        self.note_heading(&headings, self.accepted / 2);
        new.first()
            .map(|&(_, id)| id)
            .ok_or(WriteError::Inexpressible(first_id))
    }

    /// Add a new section with the text `title`, and no blocks, as child `index`
    /// of `parent` (the document or a section; a section's title is child 0, so
    /// its blocks start at 1), and return its ID. A section runs to the next
    /// heading of its level or higher, so nothing but sections may follow the
    /// place, or what follows would be pulled in: that is refused with
    /// [`WriteError::Inexpressible`]. The level is that of the section just
    /// before the place, else of the one just after, else one below `parent`
    /// (1 for the document). Every existing node keeps its ID.
    ///
    /// The heading is written by the front end ([`Embed::heading_spellings`]) and
    /// the result is checked like the other writes. A title that is empty, has
    /// a line break, or that the format reads as anything but plain text is
    /// refused: a caller that needs a placeholder supplies one.
    pub fn insert_section(
        &mut self,
        parent: Id,
        index: usize,
        title: &str,
    ) -> Result<Id, WriteError> {
        self.checked(parent, |s| s.insert_section_in(parent, index, title))
    }

    fn insert_section_in(
        &mut self,
        parent: Id,
        index: usize,
        title: &str,
    ) -> Result<Id, WriteError> {
        self.unlocked(parent)?;
        let p = self.node(parent).ok_or(WriteError::UnknownId(parent))?;
        if !matches!(
            self.tree.node(p).kind,
            Kind::Document | Kind::Section { .. }
        ) {
            return Err(WriteError::NotAContainer(parent));
        }
        let title = title.trim();
        if title.is_empty() || title.contains('\n') {
            return Err(WriteError::Inexpressible(parent));
        }
        let kids = self.tree.node(p).children.clone();
        if index < self.first_block(p) || index > kids.len() {
            return Err(WriteError::BadIndex(parent));
        }
        let level_of = |n: NodeId| match self.tree.node(n).kind {
            Kind::Section { level } => Some(level),
            _ => None,
        };
        if kids[index..].iter().any(|&k| level_of(k).is_none()) {
            return Err(WriteError::Inexpressible(parent));
        }
        let level = kids[..index]
            .iter()
            .rev()
            .find_map(|&k| level_of(k))
            .or_else(|| kids.get(index).and_then(|&k| level_of(k)))
            .unwrap_or(match self.tree.node(p).kind {
                Kind::Section { level } => level + 1,
                _ => 1,
            });
        let headings = self.headings(level, title);
        // Which spelling each candidate is.
        let (ranks, texts): (Vec<usize>, Vec<String>) = headings
            .ways
            .iter()
            .enumerate()
            .flat_map(|(rank, spelled)| {
                let src = if spelled.ends_with('\n') {
                    spelled.clone()
                } else {
                    format!("{spelled}\n")
                };
                self.insertions_as(&kids, index, &src, "", false, true, None)
                    .into_iter()
                    .map(|(at, text)| (rank, splice(&self.source, &(at..at), &text)))
                    .collect::<Vec<_>>()
            })
            .unzip();
        let rows = self.rows();
        let mut items = outline_items(&rows);
        let dest = match kids.get(index) {
            Some(&next) => items
                .iter()
                .position(|item| item.rows()[0].1 == Some(next))
                .ok_or(WriteError::Inexpressible(parent))?,
            None => match self.tree.node(p).kind {
                Kind::Section { level: above } => {
                    let heading = items
                        .iter()
                        .position(|item| item.rows()[0].1 == Some(p))
                        .ok_or(WriteError::Inexpressible(parent))?;
                    heading
                        + 1
                        + items[heading + 1..]
                            .iter()
                            .take_while(|item| !matches!(item, Item::Heading(l, _) if *l <= above))
                            .count()
                }
                _ => items.len(),
            },
        };
        let text_attrs = BTreeMap::from([("value".to_owned(), title.to_owned())]);
        items.insert(
            dest,
            Item::Heading(
                level,
                vec![
                    ((0, Kind::Section { level }, BTreeMap::new()), None),
                    ((1, Kind::Title, BTreeMap::new()), None),
                    ((2, Kind::Text, text_attrs), None),
                ],
            ),
        );
        let expected = renest(&rows[0], items);
        let new = self.realize(parent, texts, expected)?;
        if let Some(&rank) = ranks.get(self.accepted) {
            self.note_heading(&headings, rank);
        }
        new.first()
            .map(|&(_, id)| id)
            .ok_or(WriteError::Inexpressible(parent))
    }

    /// The ways to write a heading at `level`, under the chosen style.
    fn headings(&self, level: usize, title: &str) -> HeadingSpellings {
        self.embedder
            .heading_spellings(&self.tree, &self.source, level, title, &self.canon)
    }

    /// Say that a heading was written in its spelling `rank` if that one
    /// doesn't follow the style.
    fn note_heading(&mut self, headings: &HeadingSpellings, rank: usize) {
        if rank >= headings.following
            && let Some(way) = headings.ways.get(rank)
        {
            let note = heading_note(&self.canon.name, way);
            self.style_note(note);
        }
    }

    /// Take the section `id` names out of the section it is in. It becomes a
    /// peer just above that parent, with its subsections, and every heading in
    /// it moves up by the same number of levels (so a level-2 section under a
    /// level-1 parent becomes level 1). Its position in the reading order
    /// changes: it jumps over the parent's heading and blocks.
    ///
    /// [`Session::section_in`] undoes this when the section was the parent's
    /// first subsection. Every node keeps its ID. The headings are written by
    /// the front end ([`Embed::heading_spellings`]); the result is checked like
    /// the other operations, and refused with [`WriteError::Inexpressible`] if
    /// it can't be written (in rST, for a level whose underline style the
    /// document doesn't have).
    pub fn section_out(&mut self, id: Id) -> Result<(), WriteError> {
        self.checked(id, |s| s.section_out_in(id))
    }

    fn section_out_in(&mut self, id: Id) -> Result<(), WriteError> {
        self.unlocked(id)?;
        self.move_section(id, true)
    }

    /// Put the section `id` names inside the section just after it. It becomes
    /// that section's first subsection, right after its blocks, and every
    /// heading in it moves down by the same number of levels. Reading order
    /// changes only in that the section now follows the blocks of its new
    /// parent. Every node keeps its ID. See [`Session::section_out`].
    pub fn section_in(&mut self, id: Id) -> Result<(), WriteError> {
        self.checked(id, |s| s.section_in_in(id))
    }

    fn section_in_in(&mut self, id: Id) -> Result<(), WriteError> {
        self.unlocked(id)?;
        self.move_section(id, false)
    }

    /// Move the section `id` names to be child `index` of `parent` (the
    /// document or a section), where `index` counts the parent's children as
    /// they will be after it leaves. The section takes the level its place
    /// gives it, one below its new parent, and every heading inside it moves
    /// by the same number of levels. Reached from [`Session::move_block`].
    fn move_section_to(&mut self, id: Id, parent: NodeId, index: usize) -> Result<(), WriteError> {
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let Kind::Section { level } = self.tree.node(target).kind else {
            return Err(WriteError::NotABlock(id));
        };
        let new_level = match self.tree.node(parent).kind {
            Kind::Document => 1,
            Kind::Section { level } => level + 1,
            _ => return Err(WriteError::NotAContainer(id)),
        };
        let delta = new_level as isize - level as isize;
        let extent = self.single_span(id)?;
        let kids: Vec<NodeId> = self
            .tree
            .node(parent)
            .children
            .iter()
            .copied()
            .filter(|&k| k != target)
            .collect();
        // What follows it must be a section: a block after it would become
        // part of it.
        let next = kids.get(index).copied();
        if next.is_some_and(|n| !matches!(self.tree.node(n).kind, Kind::Section { .. })) {
            return Err(WriteError::Inexpressible(id));
        }

        // The tree it should become.
        let rows = self.rows();
        let mut items = outline_items(&rows);
        let here = items
            .iter()
            .position(|item| item.rows()[0].1 == Some(target))
            .ok_or(WriteError::Inexpressible(id))?;
        let mut end = here + 1;
        while end < items.len() {
            if matches!(&items[end], Item::Heading(l, _) if *l <= level) {
                break;
            }
            end += 1;
        }
        let mut moving: Vec<Item> = items.drain(here..end).collect();
        shift_levels(&mut moving, delta).ok_or(WriteError::Inexpressible(id))?;
        let dest = match next {
            Some(n) => items
                .iter()
                .position(|item| item.rows()[0].1 == Some(n))
                .ok_or(WriteError::Inexpressible(id))?,
            // The end of the parent: past its blocks and subsections.
            None => match self.tree.node(parent).kind {
                Kind::Section { level: above } => {
                    let heading = items
                        .iter()
                        .position(|item| item.rows()[0].1 == Some(parent))
                        .ok_or(WriteError::Inexpressible(id))?;
                    heading
                        + 1
                        + items[heading + 1..]
                            .iter()
                            .take_while(|item| !matches!(item, Item::Heading(l, _) if *l <= above))
                            .count()
                }
                _ => items.len(),
            },
        };
        items.splice(dest..dest, moving);
        let expected = renest(&rows[0], items);

        let moved = self.relevelled(id, target, &extent, delta)?;
        // What ends the document takes the blank line before it along, so
        // none is left dangling at the end.
        let old_parent = self.tree.parent(target).ok_or(WriteError::NotABlock(id))?;
        let old_kids = &self.tree.node(old_parent).children;
        let last_of_several = old_kids.len() > 1
            && old_kids.last() == Some(&target)
            && self.source[extent.end..].trim().is_empty();
        // Best first: the last of several is cleanest when the blank line
        // before it goes too; otherwise its own span (which already holds the
        // blank lines after it).
        let mut gone = self.removals(&extent, last_of_several);
        if last_of_several {
            gone.push(extent.clone());
        } else {
            gone.insert(0, extent.clone());
        }
        let mut texts = Vec::new();
        let mut notes = Vec::new();
        for (moved, note) in &moved {
            let puts = match (next, kids.last()) {
                (Some(n), _) => self.insertions(&[n], 0, moved, "", false),
                (None, Some(&last)) => self.insertions(&[last], 1, moved, "", false),
                (None, None) => return Err(WriteError::Inexpressible(id)),
            };
            texts.extend(self.relocated(&gone, &puts, &[]));
            notes.resize(texts.len(), note.clone());
        }
        self.realize_noted(id, texts, notes, expected)
    }

    /// The text of the section `target` (whose source is `extent`) with every
    /// heading in it written `delta` levels deeper, in the front end's own
    /// spellings for the new levels. The texts are best first: the n-th takes
    /// each heading's n-th spelling, or its last if it has fewer.
    fn relevelled(
        &self,
        id: Id,
        target: NodeId,
        extent: &Range<usize>,
        delta: isize,
    ) -> Result<Vec<Relevelled>, WriteError> {
        let mut headings = Vec::new();
        let mut stack = vec![target];
        while let Some(n) = stack.pop() {
            let node = self.tree.node(n);
            if let Kind::Section { level: l } = node.kind
                && let Some(&title) = node.children.first()
            {
                let runs = &self.tree.node(title).children;
                if let (Some(&first), Some(&last)) = (runs.first(), runs.last()) {
                    let words = self.source
                        [self.tree.node(first).extent().start..self.tree.node(last).extent().end]
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    headings.push((self.tree.node(title).extent(), l, words));
                }
            }
            stack.extend(node.children.iter().rev());
        }
        headings.sort_by_key(|(at, _, _)| std::cmp::Reverse(at.start));
        let mut spelled = Vec::new();
        for (at, old, words) in headings {
            let new = usize::try_from(old as isize + delta)
                .ok()
                .ok_or(WriteError::Inexpressible(id))?;
            let ways = self.headings(new, &words);
            if ways.ways.is_empty() {
                return Err(WriteError::Inexpressible(id));
            }
            spelled.push((at, ways));
        }
        let ranks = spelled.iter().map(|(_, ways)| ways.ways.len()).max();
        let mut texts: Vec<Relevelled> = Vec::new();
        for rank in 0..ranks.unwrap_or(1) {
            let mut text = self.source[extent.clone()].to_owned();
            // The headings are last first, so earlier offsets stay good.
            let mut note = None;
            for (at, headings) in &spelled {
                let taken = rank.min(headings.ways.len() - 1);
                let way = &headings.ways[taken];
                if taken >= headings.following {
                    note = Some(heading_note(&self.canon.name, way));
                }
                text.replace_range(at.start - extent.start..at.end - extent.start, way);
            }
            let moved = ensure_newline(self.section_body(target, &text));
            if !texts.iter().any(|(text, _)| *text == moved) {
                texts.push((moved, note));
            }
        }
        Ok(texts)
    }

    fn move_section(&mut self, id: Id, out: bool) -> Result<(), WriteError> {
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let Kind::Section { level } = self.tree.node(target).kind else {
            return Err(WriteError::NotABlock(id));
        };
        let parent = self.tree.parent(target).ok_or(WriteError::NotABlock(id))?;
        let extent = self.single_span(id)?;

        // Where it goes: next to this node, and the level it will have.
        let (anchor, index, new_level, before) = if out {
            let Kind::Section { level: above } = self.tree.node(parent).kind else {
                return Err(WriteError::NotAContainer(id));
            };
            (parent, 0, above, parent)
        } else {
            let kids = &self.tree.node(parent).children;
            let at = kids.iter().position(|&k| k == target).unwrap_or(0);
            let next = *kids.get(at + 1).ok_or(WriteError::BadIndex(id))?;
            let Kind::Section { level: next_level } = self.tree.node(next).kind else {
                return Err(WriteError::BadIndex(id));
            };
            // After the new parent's blocks, or its title if it has none.
            let held = &self.tree.node(next).children;
            let last = held
                .iter()
                .copied()
                .skip(1)
                .take_while(|&c| !matches!(self.tree.node(c).kind, Kind::Section { .. }))
                .last()
                .unwrap_or(held[0]);
            (last, 1, next_level + 1, next)
        };
        let delta = new_level as isize - level as isize;

        // The tree it should become.
        let rows = self.rows();
        let mut items = outline_items(&rows);
        let here = items
            .iter()
            .position(|item| item.rows()[0].1 == Some(target))
            .ok_or(WriteError::Inexpressible(id))?;
        let mut end = here + 1;
        while end < items.len() {
            if matches!(&items[end], Item::Heading(l, _) if *l <= level) {
                break;
            }
            end += 1;
        }
        let mut moving: Vec<Item> = items.drain(here..end).collect();
        shift_levels(&mut moving, delta).ok_or(WriteError::Inexpressible(id))?;
        let beside = items
            .iter()
            .position(|item| item.rows()[0].1 == Some(before))
            .ok_or(WriteError::Inexpressible(id))?;
        let dest = if out {
            beside
        } else {
            beside
                + 1
                + items[beside + 1..]
                    .iter()
                    .take_while(|item| matches!(item, Item::Block(_)))
                    .count()
        };
        items.splice(dest..dest, moving);
        let expected = renest(&rows[0], items);

        let moved = self.relevelled(id, target, &extent, delta)?;

        let mut gone = vec![extent.clone()];
        gone.extend(self.removals(&extent, false));
        let (texts, notes): (Vec<String>, Vec<Option<String>>) = moved
            .iter()
            .flat_map(|(moved, note)| {
                let puts = self.insertions(&[anchor], index, moved, "", false);
                self.relocated(&gone, &puts, &[])
                    .into_iter()
                    .map(move |text| (text, note.clone()))
            })
            .unzip();
        self.realize_noted(id, texts, notes, expected)
    }

    /// Move where the section `id` names starts, by `by` blocks: negative
    /// moves its heading up, so the blocks just above it become the section's
    /// first blocks; positive moves it down, so its first blocks leave it
    /// (they stay in whatever section or container came before). The section
    /// keeps its ID, and so does everything else.
    ///
    /// This only crosses blocks. If another heading is in the way, or the
    /// document runs out, it returns [`WriteError::BadIndex`]. The result is
    /// checked like the other operations: the re-read document must be the
    /// old tree with the heading moved past those blocks, else
    /// [`WriteError::Inexpressible`].
    pub fn shift_heading(&mut self, id: Id, by: isize) -> Result<(), WriteError> {
        self.past_mark(|s| s.shift_heading_in(id, by))
    }

    fn shift_heading_in(&mut self, id: Id, by: isize) -> Result<(), WriteError> {
        self.unlocked(id)?;
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        if !matches!(self.tree.node(target).kind, Kind::Section { .. }) {
            return Err(WriteError::NotABlock(id));
        }
        if by == 0 {
            return Ok(());
        }
        let title = *self
            .tree
            .node(target)
            .children
            .first()
            .filter(|&&t| self.tree.node(t).kind == Kind::Title)
            .ok_or(WriteError::Inexpressible(id))?;
        let heading_text = self.tree.node(title).extent();

        let rows = self.rows();
        let mut items = outline_items(&rows);
        let here = items
            .iter()
            .position(|item| item.rows()[0].1 == Some(target))
            .ok_or(WriteError::Inexpressible(id))?;
        let steps = by.unsigned_abs();
        let crossed: Vec<usize> = if by < 0 {
            (here.checked_sub(steps).ok_or(WriteError::BadIndex(id))?..here).collect()
        } else {
            (here + 1..here + 1 + steps).collect()
        };
        if crossed
            .iter()
            .any(|&i| !matches!(items.get(i), Some(Item::Block(_))))
        {
            return Err(WriteError::BadIndex(id));
        }
        let node_of = |item: &Item| item.rows()[0].1.expect("an existing block");
        let nearest = node_of(
            &items[if by < 0 {
                crossed[0]
            } else {
                crossed[steps - 1]
            }],
        );

        let heading = items.remove(here);
        items.insert(if by < 0 { here - steps } else { here + steps }, heading);
        let expected = renest(&rows[0], items);

        let src = ensure_newline(&self.source[heading_text.clone()]);
        let puts = if by < 0 {
            self.insertions(&[nearest], 0, &src, "", false)
        } else {
            self.insertions(&[nearest], 1, &src, "", false)
        };
        let texts = self.relocated(&self.removals(&heading_text, false), &puts, &[]);
        self.realize(id, texts, expected).map(|_| ())
    }

    /// Turn the block `id` names into another kind (see [`Retype`]): a
    /// paragraph into a heading, or a heading into a paragraph. Returns the
    /// new block's ID. The block's inline content keeps its IDs; the block
    /// itself is a different kind, so it gets a new one.
    ///
    /// The block must be directly in the document or a section. A heading
    /// closes any open sections of its level or deeper, so a new heading takes
    /// the blocks after it up to the next heading of its level or higher, and
    /// a heading turned into a paragraph leaves what it held in the section
    /// before it, if there is one. The front end writes the heading
    /// ([`Embed::heading_spellings`]). The result is checked: the re-read
    /// document must equal the retyped tree, with the blocks a new heading
    /// takes moved into its section, else [`WriteError::Inexpressible`].
    pub fn retype(&mut self, id: Id, to: Retype) -> Result<Id, WriteError> {
        self.checked(id, |s| s.retype_in(id, to))
    }

    fn retype_in(&mut self, id: Id, to: Retype) -> Result<Id, WriteError> {
        self.unlocked(id)?;
        let target = self.node(id).ok_or(WriteError::UnknownId(id))?;
        let parent = self.tree.parent(target).ok_or(WriteError::NotABlock(id))?;
        if !matches!(
            self.tree.node(parent).kind,
            Kind::Document | Kind::Section { .. }
        ) {
            return Err(WriteError::NotABlock(id));
        }
        match (&self.tree.node(target).kind, to) {
            (Kind::Paragraph, Retype::Heading { level }) => {
                self.paragraph_to_heading(id, target, level)
            }
            (Kind::Section { .. }, Retype::Paragraph) => self.heading_to_paragraph(id, target),
            _ => Err(WriteError::NotABlock(id)),
        }
    }

    fn paragraph_to_heading(
        &mut self,
        id: Id,
        target: NodeId,
        level: usize,
    ) -> Result<Id, WriteError> {
        if level == 0 {
            return Err(WriteError::BadIndex(id));
        }
        let extent = self.single_span(id)?;
        let dedent = self
            .dedent_lines(target)
            .ok_or(WriteError::Inexpressible(id))?;
        let title = dedent
            .plain
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let headings = self.headings(level, &title);
        let texts = headings
            .ways
            .iter()
            .map(|spelled| {
                // The heading is the paragraph rewritten, so it ends its
                // lines as the paragraph's last line did.
                let ending = last_line_ending(&self.source, extent.end);
                let spelled = with_line_ending(spelled, ending);
                splice(&self.source, &(dedent.visible..extent.end), &spelled)
            })
            .collect();

        let rows = self.rows();
        let mut items = outline_items(&rows);
        let at = items
            .iter()
            .position(|item| item.rows()[0].1 == Some(target))
            .ok_or(WriteError::Inexpressible(id))?;
        let Item::Block(block) = &items[at] else {
            return Err(WriteError::Inexpressible(id));
        };
        // The text keeps its nodes, one level deeper, under a new title.
        let mut heading = vec![
            ((0, Kind::Section { level }, BTreeMap::new()), None),
            ((1, Kind::Title, BTreeMap::new()), None),
        ];
        // A title is one line: the paragraph's soft line breaks become spaces.
        heading.extend(block[1..].iter().map(|((d, k, a), n)| {
            let mut attrs = a.clone();
            if let (Kind::Text, Some(value)) = (k, attrs.get_mut("value")) {
                *value = value.replace('\n', " ");
            }
            ((d + 1, k.clone(), attrs), *n)
        }));
        items[at] = Item::Heading(level, heading);
        let expected = renest(&rows[0], items);
        let depth = self.new_block_depth(&expected);
        let fresh = self.realize(id, texts, expected)?;
        self.note_heading(&headings, self.accepted);
        fresh
            .into_iter()
            .find(|(d, _)| *d == depth.unwrap_or(1))
            .map(|(_, id)| id)
            .ok_or(WriteError::Inexpressible(id))
    }

    fn heading_to_paragraph(&mut self, id: Id, target: NodeId) -> Result<Id, WriteError> {
        let title = *self
            .tree
            .node(target)
            .children
            .first()
            .filter(|&&t| self.tree.node(t).kind == Kind::Title)
            .ok_or(WriteError::Inexpressible(id))?;
        let inline = self.tree.node(title).children.clone();
        let (Some(&first), Some(&last)) = (inline.first(), inline.last()) else {
            return Err(WriteError::Inexpressible(id));
        };
        let words =
            &self.source[self.tree.node(first).extent().start..self.tree.node(last).extent().end];
        let edit = self.tree.node(title).extent();
        let ending = last_line_ending(&self.source, edit.end);
        let texts = vec![splice(
            &self.source,
            &edit,
            &format!("{}{ending}", words.trim()),
        )];

        let rows = self.rows();
        let mut items = outline_items(&rows);
        let at = items
            .iter()
            .position(|item| item.rows()[0].1 == Some(target))
            .ok_or(WriteError::Inexpressible(id))?;
        let Item::Heading(_, heading) = &items[at] else {
            return Err(WriteError::Inexpressible(id));
        };
        // The title's text becomes the paragraph's, one level up; what the
        // section held stays where it was in the document.
        let mut paragraph = vec![((0, Kind::Paragraph, BTreeMap::new()), None)];
        paragraph.extend(
            heading[2..]
                .iter()
                .map(|((d, k, a), n)| ((d - 1, k.clone(), a.clone()), *n)),
        );
        items[at] = Item::Block(paragraph);
        let expected = renest(&rows[0], items);
        let depth = self.new_block_depth(&expected);
        let fresh = self.realize(id, texts, expected)?;
        fresh
            .into_iter()
            .find(|(d, _)| *d == depth.unwrap_or(1))
            .map(|(_, id)| id)
            .ok_or(WriteError::Inexpressible(id))
    }

    /// The depth of the first new (unmatched) block-level row in `expected`.
    fn new_block_depth(&self, expected: &[(Row, Option<NodeId>)]) -> Option<usize> {
        expected
            .iter()
            .find(|(row, node)| {
                node.is_none() && matches!(row.1, Kind::Section { .. } | Kind::Paragraph)
            })
            .map(|(row, _)| row.0)
    }

    /// Split the paragraph `id` names in two at byte offset `at` of its text
    /// (see [`Session::text`]); whitespace around the cut is dropped. The
    /// original keeps its ID as the first half, and the second half's ID is
    /// returned.
    ///
    /// The paragraph must be directly in the document, a section, a block quote
    /// or a list item; the second half takes the container's line prefix. The write
    /// is accepted only if each half is exactly one paragraph on its own and
    /// the two together say what the original said: the same text, ignoring
    /// whitespace, with no emphasis, link or code span cut in two. Else
    /// [`WriteError::Inexpressible`].
    pub fn split(&mut self, id: Id, at: usize) -> Result<Id, WriteError> {
        self.checked(id, |s| s.split_in(id, at))
    }

    fn split_in(&mut self, id: Id, at: usize) -> Result<Id, WriteError> {
        self.with_tab_retry(|s| s.split_once(id, at))
    }

    fn split_once(&mut self, id: Id, at: usize) -> Result<Id, WriteError> {
        self.unlocked(id)?;
        let extent = self.single_span(id)?;
        let target = self.nodes[&id];
        self.require_paragraph(id, target)?;
        let text = &self.source[extent.clone()];
        if at == 0 || at >= text.len() || !text.is_char_boundary(at) {
            return Err(WriteError::BadIndex(id));
        }
        let cont = self.cont_of(target);
        let dedent = self
            .dedent_lines(target)
            .ok_or(WriteError::Inexpressible(id))?;
        let plain_at = dedent
            .plain_offset(extent.start + at)
            .filter(|&k| dedent.plain.is_char_boundary(k))
            .ok_or(WriteError::BadIndex(id))?;
        let (a, b) = (
            dedent.plain[..plain_at].trim_end(),
            dedent.plain[plain_at..].trim_start(),
        );
        if a.is_empty() || b.is_empty() {
            return Err(WriteError::BadIndex(id));
        }
        let rows = self.rows();
        let row = row_of(&rows, target);
        let len = subtree_len(&rows, row);
        let depth = rows[row].0.0;
        let (Some(first), Some(second)) = (
            self.paragraph_alone(&ensure_newline(a), depth),
            self.paragraph_alone(&ensure_newline(b), depth),
        ) else {
            return Err(WriteError::Inexpressible(id));
        };
        let old: Vec<&Row> = rows[row..row + len].iter().map(|(r, _)| r).collect();
        if flat(first.iter().chain(&second)) != flat(old.iter().copied()) {
            return Err(WriteError::Inexpressible(id));
        }
        let mut expected: Vec<(Row, Option<NodeId>)> = Vec::new();
        expected.extend(rows[..row].iter().map(|(r, n)| (r.clone(), Some(*n))));
        expected.extend(
            first
                .into_iter()
                .enumerate()
                .map(|(i, r)| (r, (i == 0).then_some(target))),
        );
        expected.extend(second.into_iter().map(|r| (r, None)));
        expected.extend(rows[row + len..].iter().map(|(r, n)| (r.clone(), Some(*n))));
        // The first half ends the line it was cut from, so it keeps that
        // line's ending, and the blank line the split adds takes the same one.
        let cut_ending = first_line_ending(&dedent.plain[a.len()..]);
        let written = indent_after_first(&format!("{a}{cut_ending}{cut_ending}{b}"), &cont);
        let texts = vec![splice(
            &self.source,
            &(dedent.visible..extent.end),
            &written,
        )];
        let fresh = self.realize(id, texts, expected)?;
        fresh
            .into_iter()
            .find(|(d, _)| *d == depth)
            .map(|(_, id)| id)
            .ok_or(WriteError::Inexpressible(id))
    }

    /// Join the paragraph `second` names onto the end of the paragraph
    /// `first` names, which must be adjacent in the document, a section, a quote
    /// or a list item.
    /// The line break between them is a soft one. `first` keeps its ID; the
    /// second paragraph's ID is retired.
    ///
    /// Accepted only if the joined text is exactly one paragraph that says
    /// what the two said: no emphasis, link or code span may form or break
    /// across the join. Else [`WriteError::Inexpressible`].
    pub fn merge(&mut self, first: Id, second: Id) -> Result<(), WriteError> {
        self.checked(second, |s| s.merge_in(first, second))
    }

    fn merge_in(&mut self, first: Id, second: Id) -> Result<(), WriteError> {
        self.with_tab_retry(|s| s.merge_once(first, second))
    }

    fn merge_once(&mut self, first: Id, second: Id) -> Result<(), WriteError> {
        self.unlocked(first)?;
        self.unlocked(second)?;
        let (_ea, eb) = (self.single_span(first)?, self.single_span(second)?);
        let (na, nb) = (self.nodes[&first], self.nodes[&second]);
        let parent = self.require_paragraph(first, na)?;
        self.require_paragraph(second, nb)?;
        let kids = &self.tree.node(parent).children;
        let ia = kids.iter().position(|&k| k == na);
        if ia.is_none() || kids.get(ia.unwrap() + 1) != Some(&nb) {
            return Err(WriteError::BadIndex(second));
        }
        let cont = self.cont_of(na);
        if cont != self.cont_of(nb) {
            return Err(WriteError::Inexpressible(first));
        }
        let (Some(da), Some(db)) = (self.dedent_lines(na), self.dedent_lines(nb)) else {
            return Err(WriteError::Inexpressible(first));
        };
        let joined = format!("{}\n{}", da.plain.trim_end(), db.plain.trim_start());
        let rows = self.rows();
        let ra = row_of(&rows, na);
        let la = subtree_len(&rows, ra);
        let rb = row_of(&rows, nb);
        let lb = subtree_len(&rows, rb);
        let depth = rows[ra].0.0;
        let Some(merged) = self.paragraph_alone(&ensure_newline(&joined), depth) else {
            return Err(WriteError::Inexpressible(first));
        };
        let old = rows[ra..ra + la]
            .iter()
            .chain(&rows[rb..rb + lb])
            .map(|(r, _)| r);
        if flat(merged.iter()) != flat(old) {
            return Err(WriteError::Inexpressible(first));
        }
        let mut expected: Vec<(Row, Option<NodeId>)> = Vec::new();
        expected.extend(rows[..ra].iter().map(|(r, n)| (r.clone(), Some(*n))));
        expected.extend(
            merged
                .into_iter()
                .enumerate()
                .map(|(i, r)| (r, (i == 0).then_some(na))),
        );
        expected.extend(rows[rb + lb..].iter().map(|(r, n)| (r.clone(), Some(*n))));
        let written = indent_after_first(&joined, &cont);
        let texts = vec![splice(&self.source, &(da.visible..eb.end), &written)];
        self.realize(first, texts, expected).map(|_| ())
    }

    /// The container of `node` if it is a paragraph directly inside one (the
    /// document, a section, a quote or a list item), else the error for `id`.
    fn require_paragraph(&self, id: Id, node: NodeId) -> Result<NodeId, WriteError> {
        match self.tree.parent(node) {
            Some(p) if self.tree.node(node).kind == Kind::Paragraph && self.is_container(p) => {
                Ok(p)
            }
            _ => Err(WriteError::NotABlock(id)),
        }
    }

    /// The rows of `src` parsed on its own, with its one top-level block
    /// placed at `depth`, if it is exactly one paragraph.
    fn paragraph_alone(&self, src: &str, depth: usize) -> Option<Vec<Row>> {
        let alone = lock::strict(&self.among(&self.embedder), src)?;
        let kids = &alone.node(alone.root()).children;
        if kids.len() != 1 || alone.node(kids[0]).kind != Kind::Paragraph {
            return None;
        }
        Some(
            alone
                .semantic(src)
                .into_iter()
                .skip(1)
                .map(|(d, kind, attrs)| (d + depth - 1, kind, attrs))
                .collect(),
        )
    }

    /// The container `node` (named by `id`) and its children.
    fn container_children(&self, id: Id, node: NodeId) -> Result<Vec<NodeId>, WriteError> {
        if !self.is_container(node) {
            return Err(WriteError::NotAContainer(id));
        }
        Ok(self.tree.node(node).children.clone())
    }

    /// A node whose children are blocks: the document, a section, a block
    /// quote, a list item, a definition or an admonition.
    fn is_container(&self, node: NodeId) -> bool {
        matches!(
            self.tree.node(node).kind,
            Kind::Document
                | Kind::Section { .. }
                | Kind::BlockQuote
                | Kind::ListItem
                | Kind::Definition
                | Kind::Admonition
        )
    }

    /// The first child position that holds blocks: the title of a section or
    /// an admonition is 0.
    fn first_block(&self, node: NodeId) -> usize {
        let section = matches!(self.tree.node(node).kind, Kind::Section { .. });
        usize::from(section || self.has_admonition_title(node))
    }

    fn has_admonition_title(&self, node: NodeId) -> bool {
        let first = self.tree.node(node).children.first();
        first.is_some_and(|&c| self.tree.node(c).kind == Kind::AdmonitionTitle)
    }

    /// What the lines of the admonition `node` start with after its first. In
    /// rST the first of its blocks can begin on the directive's own line, so
    /// the least indented of the lines under it says how far in they are.
    fn admonition_cont(&self, node: NodeId) -> String {
        let held = self.tree.node(node);
        if self.embedder.format() != "rst" {
            let last = held.children.last();
            return last.map_or_else(String::new, |&c| self.line_prefix(c));
        }
        let blank = |c: char| matches!(c, ' ' | '\t');
        let under = self.source[held.extent()].lines().skip(1);
        under
            .filter(|line| !line.trim().is_empty())
            .map(|line| &line[..line.len() - line.trim_start_matches(blank).len()])
            .min_by_key(|lead| lead.len())
            .map_or_else(|| format!("{}   ", self.cont_of(node)), str::to_owned)
    }

    /// What a container's continuation lines start with, learned from its
    /// first child: that child's line prefix with list markers turned into
    /// spaces (`- ` becomes two spaces, `> ` stays). Empty for the document and
    /// sections.
    fn continuation(&self, kids: &[NodeId]) -> String {
        kids.first()
            .map_or_else(String::new, |&k| match self.tree.parent(k) {
                Some(p) if self.tree.node(p).kind == Kind::ListItem => self.item_cont(p),
                _ => self.cont_of(k),
            })
    }

    /// The continuation prefix implied by the line `node` starts on.
    fn cont_of(&self, node: NodeId) -> String {
        // The document and sections have no prefix; any indentation a block
        // there starts with is the block's own.
        let flow = self.tree.parent(node).is_some_and(|p| {
            matches!(
                self.tree.node(p).kind,
                Kind::Document | Kind::Section { .. }
            )
        });
        if flow {
            return String::new();
        }
        match self.tree.parent(node) {
            Some(p) if self.tree.node(p).kind == Kind::Admonition => self.admonition_cont(p),
            _ => self.line_prefix(node),
        }
    }

    /// The start of the line `node` starts on, up to `node`, with list markers
    /// turned into spaces.
    fn line_prefix(&self, node: NodeId) -> String {
        let bytes = self.source.as_bytes();
        let mut start = self.tree.node(node).extent().start;
        // A list item's later blocks start their span at the line's start,
        // indentation included.
        while matches!(bytes.get(start), Some(b' ' | b'\t')) {
            start += 1;
        }
        let line = line_start(bytes, start);
        self.source[line..start]
            .chars()
            .map(|c| {
                if c == '>' || c.is_whitespace() {
                    c
                } else {
                    ' '
                }
            })
            .collect()
    }

    /// The text of the block `node` with its container's continuation prefix
    /// taken off every line after the first (and the indentation its span
    /// may start with), or `None` if a line doesn't carry the prefix (lazy
    /// continuation, say).
    fn dedented(&self, node: NodeId) -> Option<String> {
        self.dedent_lines(node).map(|d| d.plain)
    }

    /// Like [`Session::dedented`], and also records where each line's kept
    /// text sits in the source, so a source offset can be mapped into the
    /// dedented text.
    fn dedent_lines(&self, node: NodeId) -> Option<Dedent> {
        let cont = self.cont_of(node);
        let extent = self.tree.node(node).extent();
        self.dedent_range(extent.start, extent.end, &cont)
    }

    /// The text from `start` (past any indentation) to `end`, with `cont` taken
    /// off every line after the first.
    fn dedent_range(&self, start: usize, end: usize, cont: &str) -> Option<Dedent> {
        let bytes = self.source.as_bytes();
        let mut visible = start;
        while visible < end && matches!(bytes[visible], b' ' | b'\t') {
            visible += 1;
        }
        let extent = start..end;
        let mut plain = String::new();
        let mut lines = Vec::new();
        let mut at = visible;
        for (i, line) in self.source[visible..extent.end]
            .split_inclusive('\n')
            .enumerate()
        {
            let body = line.trim_end_matches(['\n', '\r']);
            if i > 0
                && self.expand_tabs
                && let Some((ws, rest)) = tab_indented(body, cont)
            {
                // A tab in the indentation reaches past the container's
                // columns, which docutils (and so the re-read) counts as
                // spaces: take the container's columns off those.
                lines.push(DedentLine {
                    kept: at + (body.len() - rest.len()),
                    end: at + body.len(),
                    plain: plain.len() + ws.len(),
                });
                plain.push_str(&ws);
                plain.push_str(&line[body.len() - rest.len()..]);
                at += line.len();
                continue;
            }
            let kept = if i == 0 || cont.is_empty() {
                0
            } else if body.trim().is_empty() || body.trim_end() == cont.trim_end() {
                body.len()
            } else if line.starts_with(cont) {
                cont.len()
            } else {
                // A lazy continuation line: part of the paragraph above, but
                // without the container's prefix (or with part of it). Keep
                // what it shares with the prefix off and the rest as it is;
                // writing it back prefixes it fully. The caller's check
                // refuses the result if the line wasn't really part of the
                // block.
                line.bytes()
                    .zip(cont.bytes())
                    .take_while(|(a, b)| a == b)
                    .count()
            };
            lines.push(DedentLine {
                kept: at + kept,
                end: at + body.len(),
                plain: plain.len(),
            });
            plain.push_str(&line[kept..]);
            at += line.len();
        }
        Some(Dedent {
            plain,
            lines,
            visible,
        })
    }

    /// `(position, text)` edits that put the block `src` (ending in a
    /// newline, with no container prefix) as child `index` among `kids` (the
    /// container's children), best first: with a blank line to separate it,
    /// then without. `cont` is the container's continuation prefix; a spot
    /// that would have to share a line with a list marker yields nothing.
    fn insertions(
        &self,
        kids: &[NodeId],
        index: usize,
        src: &str,
        cont: &str,
        tight: bool,
    ) -> Vec<(usize, String)> {
        self.insertions_as(kids, index, src, cont, tight, false, None)
    }

    /// Whether the blocks of `new` are definitions of links' names that go
    /// among others, which stand on consecutive lines.
    fn runs_on(&self, kids: &[NodeId], index: usize, new: &Tree) -> bool {
        let defines = |tree: &Tree, id: NodeId| tree.node(id).kind == Kind::LinkDefinition;
        let after = index.checked_sub(1).and_then(|at| kids.get(at));
        after.is_some_and(|&k| defines(&self.tree, k))
            && kids.get(index).is_none_or(|&k| defines(&self.tree, k))
            && new
                .node(new.root())
                .children
                .iter()
                .all(|&k| defines(new, k))
    }

    /// How many links outside the block `id` go by a name that it defines, or
    /// by a heading in it, or lead to one by its address, and so would lead nowhere without it.
    pub fn links_by(&self, id: Id) -> usize {
        let Some(node) = self.node(id) else {
            return 0;
        };
        let mut inside = vec![node];
        let mut at = 0;
        while let Some(&n) = inside.get(at) {
            inside.extend(&self.tree.node(n).children);
            at += 1;
        }
        let key = |n: NodeId, attr: &str| self.tree.node(n).attrs.get(attr).map(|a| link_key(a));
        let headings: Vec<String> = self
            .tree
            .heading_names()
            .iter()
            .map(|h| link_key(h))
            .collect();
        let defined: Vec<String> = inside
            .iter()
            .filter_map(|&n| match self.tree.node(n).kind {
                Kind::LinkDefinition => key(n, "name"),
                Kind::Title => {
                    let words = link_key(&self.tree.title_words(n)?);
                    headings.contains(&words).then_some(words)
                }
                _ => None,
            })
            .collect();
        self.tree
            .preorder()
            .into_iter()
            .filter(|n| !defined.is_empty() && !inside.contains(n))
            .filter(|&n| key(n, "reference").is_some_and(|name| defined.contains(&name)))
            .count()
            + self.links_to(id)
    }

    /// The insertions of source a write adds: those that end its lines as
    /// the line before does ([`Self::insertions_as`]), then the same ones
    /// with `\n`, which is what a mixed document got before the rule. The
    /// second kind is the fallback for text the CRLF spelling can't hold (a
    /// carrier of foreign text reads only with `\n` endings), so the rule
    /// never makes a write the document took before come back refused.
    fn added_insertions(
        &self,
        kids: &[NodeId],
        index: usize,
        src: &str,
        cont: &str,
        tight: bool,
    ) -> Vec<(usize, String)> {
        let mut out = self.insertions_as(kids, index, src, cont, tight, true, None);
        for put in self.insertions_as(kids, index, src, cont, tight, true, Some("\n")) {
            if !out.contains(&put) {
                out.push(put);
            }
        }
        out
    }

    /// [`Self::insertions`] with the endings a write chooses. The blank line
    /// it adds, and for source the write adds (`added`) the lines too, end as
    /// the line before them does (README, "Line endings"), a bare `\n` in a
    /// document that mixes endings included; the lines a move carries keep
    /// their own. `fixed` says to use that ending instead.
    #[allow(clippy::too_many_arguments)]
    fn insertions_as(
        &self,
        kids: &[NodeId],
        index: usize,
        src: &str,
        cont: &str,
        tight: bool,
        added: bool,
        fixed: Option<&'static str>,
    ) -> Vec<(usize, String)> {
        let bytes = self.source.as_bytes();
        // The block and the blank line at this depth (`>` inside a quote), as
        // they end when put where `at` is.
        let shape = |at: usize| {
            let ending = fixed.unwrap_or_else(|| self.ending_before(at));
            let body = indent(src, cont);
            let body = if added {
                with_line_ending(&body, ending)
            } else {
                body
            };
            (body, format!("{}{ending}", cont.trim_end()), ending)
        };
        if let Some(&next) = kids.get(index) {
            let start = self.tree.node(next).extent().start;
            let at = line_start(bytes, start);
            let (body, gap, _) = shape(at);
            if !bytes[at..start]
                .iter()
                .all(|b| matches!(b, b' ' | b'\t' | b'>'))
            {
                return Vec::new();
            }
            // A block that follows a non-blank line needs a blank one of its
            // own, or it may fuse with that line (`---` under a heading line
            // makes a setext heading).
            let previous = bytes[..at].strip_suffix(b"\n").unwrap_or(&bytes[..at]);
            let previous = previous.rsplit(|&b| b == b'\n').next().unwrap_or(&[]);
            let lead = if at > 0
                && !previous
                    .iter()
                    .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'>'))
            {
                gap.as_str()
            } else {
                ""
            };
            // Items of a list sit on consecutive lines, not blank-line apart.
            let mut out = if tight {
                vec![
                    (at, body.clone()),
                    (at, format!("{body}{gap}")),
                    (at, format!("{lead}{body}")),
                    (at, format!("{lead}{body}{gap}")),
                ]
            } else {
                vec![
                    (at, format!("{lead}{body}{gap}")),
                    (at, format!("{lead}{body}")),
                    (at, format!("{body}{gap}")),
                    (at, body.clone()),
                ]
            };
            out.dedup();
            return out;
        }
        let base = kids.last().map_or(bytes.len(), |&k| {
            // A section's span ends after its trailing blank lines; the
            // new block goes right after its last line of content.
            let extent = self.tree.node(k).extent();
            let mut end = extent.end;
            while end > extent.start && bytes[end - 1] == b'\n' {
                let line = line_start(bytes, end - 1);
                if line > extent.start && is_blank(&bytes[line..end - 1]) {
                    end = line;
                } else {
                    break;
                }
            }
            end
        });
        // After the rest of the last block's line.
        let rest = &bytes[base..];
        let end = if base > 0 && bytes[base - 1] == b'\n' {
            base // the block already ends with its line
        } else {
            match rest.iter().position(|&b| b == b'\n') {
                Some(i) if is_blank(&rest[..i]) => base + i + 1,
                None if is_blank(rest) => bytes.len(),
                _ => base,
            }
        };
        let (body, gap, ending) = shape(end);
        let lead = if end > 0 && bytes[end - 1] != b'\n' {
            ending
        } else {
            ""
        };
        let spaced = (end, format!("{lead}{gap}{body}"));
        let close = (end, format!("{lead}{body}"));
        if end == 0 || tight {
            vec![close, spaced]
        } else {
            vec![spaced, close]
        }
    }

    /// Install `tree` as the embedding of `text`, and re-anchor IDs as
    /// `write` says.
    fn commit(&mut self, text: String, tree: Tree, write: Write) {
        let (nodes, ids) = match &write {
            Write::Aligned(aligned) => self.align_by_position(aligned, &tree),
            Write::Node {
                target,
                edit,
                source,
            } => self.align_by_span(edit, source, &tree, *target),
        };
        self.source = text;
        self.tree = tree;
        self.nodes = nodes;
        self.ids = ids;
        for node in self.tree.preorder() {
            if !self.ids.contains_key(&node) {
                self.fresh(node);
            }
        }
    }

    /// The document as `(row, node)` in preorder: what each node means, for
    /// building the tree an operation should produce.
    fn rows(&self) -> Vec<(Row, NodeId)> {
        self.tree
            .semantic(&self.source)
            .into_iter()
            .zip(self.tree.preorder())
            .collect()
    }

    /// `text`, a candidate for a structured write or a piece of one, with the
    /// document's line endings (README, "Line endings"). When every line
    /// ending in the document is CRLF, a bare `\n` can only be one the write
    /// spelled, and becomes CRLF. Otherwise `text` is left as it is.
    fn in_document_endings(&self, text: String) -> String {
        let pairs = self.source.matches("\r\n").count();
        if pairs == 0 || pairs != self.source.matches('\n').count() {
            return text;
        }
        text.replace("\r\n", "\n").replace('\n', "\r\n")
    }

    /// Try each candidate text in turn; install the first whose embedding
    /// means exactly `expected`, aligning IDs by position (a `Some` row is
    /// that old node, a `None` row is new). Returns the new rows' depth and
    /// fresh ID. If none passes, refuse with [`WriteError::Inexpressible`]
    /// naming `id`; nothing changes.
    fn realize(
        &mut self,
        id: Id,
        texts: Vec<String>,
        expected: Vec<(Row, Option<NodeId>)>,
    ) -> Result<Vec<(usize, Id)>, WriteError> {
        // A candidate that is meant to hold no lock must be read faithfully
        // as it stands; there is no use searching it for boundaries.
        let locks = expected
            .iter()
            .any(|(row, _)| matches!(row.1, Kind::Locked { .. }));
        for (choice, text) in texts.into_iter().enumerate() {
            let text = self.in_document_endings(text);
            let tree = if locks {
                lock::trial(&self.embedder, &text)
            } else {
                lock::strict(&self.embedder, &text)
            };
            let Some(tree) = tree else {
                continue;
            };
            if self.leads_elsewhere(&tree) {
                continue;
            }
            let got = tree.semantic(&text);
            let same = got.len() == expected.len()
                && (got.iter().zip(&expected).all(|(g, (e, _))| g == e)
                    || self.same_with_tabs_read_in_place(&tree, &text, &got, &expected));
            // For each node, the old one it is, and whether the write made it.
            let aligned: Vec<(Option<NodeId>, bool)> = if same {
                let old = expected.iter().map(|(_, old)| *old);
                old.map(|old| (old, old.is_none())).collect()
            } else if let Some(aligned) = {
                let rows: Vec<_> = got.iter().cloned().zip(tree.preorder()).collect();
                self.with_images_defined_anew(&tree, &text, &rows, &expected)
                    .filter(|(read, _)| *read == got.len())
            } {
                aligned.1
            } else {
                let Some((aligned, awaited)) = self.led_elsewhere(&tree, &got, &expected) else {
                    continue;
                };
                self.awaited.extend(awaited);
                aligned
            };
            let depths: Vec<usize> = got.iter().map(|row| row.0).collect();
            let old = aligned.iter().map(|(old, _)| *old).collect();
            self.commit(text, tree, Write::Aligned(old));
            self.accepted = choice;
            return Ok(self
                .tree
                .preorder()
                .into_iter()
                .zip(&aligned)
                .zip(depths)
                .filter(|((_, (_, made)), _)| *made)
                .map(|((new, _), depth)| (depth, self.ids[&new]))
                .collect());
        }
        Err(WriteError::Inexpressible(id))
    }

    /// Whether a name that links go by leads to a heading here and to an
    /// address in `tree`, or the other way about. The links say the same name,
    /// so the comparison of meanings doesn't see it.
    fn leads_elsewhere(&self, tree: &Tree) -> bool {
        let keys = |names: Vec<String>| -> Vec<String> {
            names.iter().map(|name| link_key(name)).collect()
        };
        if self.tree.heading_names().is_empty() && tree.heading_names().is_empty() {
            return false;
        }
        let defined = keys(tree.defined_names().collect());
        let headings = keys(tree.linked_headings());
        let had_headings = keys(self.tree.linked_headings());
        let had_defined = keys(self.tree.defined_names().collect());
        let to_address = had_headings.iter().any(|name| defined.contains(name));
        to_address || headings.iter().any(|name| had_defined.contains(name))
    }

    /// Whether `got`, the rows of `tree`, differ from `expected` only in what
    /// a heading's words lead to: a reference that led nowhere is a link now
    /// that a heading has its words, or, while a view is saved, a link still
    /// waits for the heading the view gives it. Then for each row, the old
    /// node it is and whether the write made it, and the headings waited for.
    /// A link that lost its heading is a difference.
    #[allow(clippy::type_complexity)]
    fn led_elsewhere(
        &self,
        tree: &Tree,
        got: &[Row],
        expected: &[(Row, Option<NodeId>)],
    ) -> Option<(Vec<(Option<NodeId>, bool)>, Vec<String>)> {
        let own = self.embedder.format();
        let unread = |row: &Row| matches!(row.1, Kind::Opaque { format, .. } if format == own);
        let by = |row: &Row, names: &[String]| {
            let name = row.2.get("reference").filter(|_| row.1 == Kind::Link)?;
            let key = link_key(name);
            names.iter().any(|n| link_key(n) == key).then_some(key)
        };
        let len = |rows: &mut dyn Iterator<Item = usize>, depth: usize| {
            1 + rows.take_while(|&d| d > depth).count()
        };
        let (mut out, mut awaited) = (Vec::new(), Vec::new());
        let (mut i, mut j) = (0, 0);
        while let (Some(g), Some((e, old))) = (got.get(i), expected.get(j)) {
            if g == e {
                out.push((*old, old.is_none()));
                (i, j) = (i + 1, j + 1);
            } else if g.0 == e.0 && unread(e) && by(g, tree.heading_names()).is_some() {
                let kids = len(&mut got[i + 1..].iter().map(|r| r.0), g.0);
                out.extend(std::iter::repeat_n((None, false), kids));
                (i, j) = (i + kids, j + 1);
            } else if g.0 == e.0
                && unread(g)
                && let Some(name) = by(e, &self.coming_headings)
            {
                awaited.push(name);
                out.push((None, old.is_none()));
                j += len(&mut expected[j + 1..].iter().map(|(r, _)| r.0), e.0);
                i += 1;
            } else {
                return None;
            }
        }
        (i == got.len() && j == expected.len()).then_some((out, awaited))
    }

    /// [`Session::realize`] for candidates that each come with what to say
    /// if it is the one taken.
    fn realize_noted(
        &mut self,
        id: Id,
        texts: Vec<String>,
        notes: Vec<Option<String>>,
        expected: Vec<(Row, Option<NodeId>)>,
    ) -> Result<(), WriteError> {
        self.realize(id, texts, expected)?;
        if let Some(Some(note)) = notes.into_iter().nth(self.accepted) {
            self.style_note(note);
        }
        Ok(())
    }

    /// How many of `got`, rows of `tree` as read from `text`, mean what all of
    /// `expected` says, where what goes by the name of a substitution
    /// (`|name|`) is what an edit of its definition makes it (README, "Images"):
    /// an image, one in a link, or a reference Ω keeps whole. For each of those
    /// rows, the old node it is and whether the write made it. A name that has
    /// lost its definition, or has two now, is a difference.
    #[allow(clippy::type_complexity)]
    fn with_images_defined_anew(
        &self,
        tree: &Tree,
        text: &str,
        got: &[(Row, NodeId)],
        expected: &[(Row, Option<NodeId>)],
    ) -> Option<(usize, Vec<(Option<NodeId>, bool)>)> {
        if tree.substitutions() == self.tree.substitutions() {
            return None;
        }
        let name = |tree: &Tree, source: &str, node: NodeId| -> Option<String> {
            let kind = &tree.node(node).kind;
            let shows = matches!(kind, Kind::Image | Kind::Link | Kind::Opaque { .. });
            let said = source.get(tree.node(node).extent()).filter(|_| shows)?;
            let name = said.strip_prefix('|')?.strip_suffix('|')?;
            (!name.contains('|')).then(|| crate::collapsed(name))
        };
        // Two definitions of one name are an error, and it is no image then.
        let defined_once = |name: &str| {
            let wanted = format!(".. |{}|", name.to_lowercase());
            let of_it = |text: &&String| {
                let text = text.to_lowercase();
                text.starts_with(&wanted) || text.contains(&format!("\n{wanted}"))
            };
            tree.substitutions().iter().filter(of_it).count() == 1
        };
        let len = |depths: &mut dyn Iterator<Item = usize>, depth: usize| {
            1 + depths.take_while(|&d| d > depth).count()
        };
        let mut out = Vec::new();
        let (mut i, mut j) = (0, 0);
        while let Some((e, old)) = expected.get(j) {
            let (g, new) = got.get(i)?;
            if g == e {
                out.push((*old, old.is_none()));
                (i, j) = (i + 1, j + 1);
                continue;
            }
            let old = (*old)?;
            let said = name(&self.tree, &self.source, old)?;
            let was_image = !matches!(e.1, Kind::Opaque { .. });
            if g.0 != e.0
                || name(tree, text, *new).as_ref() != Some(&said)
                || (was_image && !defined_once(&said))
            {
                return None;
            }
            let now = len(&mut got[i + 1..].iter().map(|(r, _)| r.0), g.0);
            let was = len(&mut expected[j + 1..].iter().map(|(r, _)| r.0), e.0);
            for k in 0..now {
                // The image stays the image if a link comes around it.
                let same = expected[j..j + was]
                    .iter()
                    .find(|(row, _)| row.1 == got[i + k].0.1)
                    .and_then(|(_, old)| *old);
                out.push((same, false));
            }
            (i, j) = (i + now, j + was);
        }
        Some((i, out))
    }

    /// Whether `got` (the rows of `tree`, read from `text`) means what
    /// `expected` says, when raw text of opaque nodes is compared with each
    /// tab read as the spaces docutils reads it as, at the column its node
    /// has. A block keeps a tab in its raw text only where its column agrees
    /// with the default spelling's, so a moved block can hold a tab where the
    /// old one held spaces and the other way about, and still be the same.
    /// Only for rST, where a tab goes to the next multiple of 8 columns.
    fn same_with_tabs_read_in_place(
        &self,
        tree: &Tree,
        text: &str,
        got: &[Row],
        expected: &[(Row, Option<NodeId>)],
    ) -> bool {
        if self.embedder.format() != "rst"
            || got.len() != expected.len()
            || !(text.contains('\t') || self.source.contains('\t'))
        {
            return false;
        }
        let new_nodes = tree.preorder();
        got.iter()
            .zip(expected)
            .enumerate()
            .all(|(i, (g, (e, old)))| {
                if g == e {
                    return true;
                }
                let (Some(raw_g), Some(raw_e)) = (g.2.get("raw"), e.2.get("raw")) else {
                    return false;
                };
                let (Some(&new), Some(&old)) = (new_nodes.get(i), old.as_ref()) else {
                    return false;
                };
                let mut g = g.clone();
                let mut e = e.clone();
                g.2.insert(
                    "raw".to_owned(),
                    tabs_read_at(raw_g, column_of(text, tree.node(new).extent().start)),
                );
                e.2.insert(
                    "raw".to_owned(),
                    tabs_read_at(
                        raw_e,
                        column_of(&self.source, self.tree.node(old).extent().start),
                    ),
                );
                g == e
            })
    }

    /// Whether `node` is a block among blocks: the kinds that stand alone in
    /// a container (the document, a section, a quote, a list item, a
    /// definition or an admonition), the items of lists and the rows of tables.
    fn is_block(&self, node: NodeId) -> bool {
        let kind = &self.tree.node(node).kind;
        let Some(parent) = self.tree.parent(node) else {
            return false;
        };
        let parent = &self.tree.node(parent).kind;
        matches!(
            kind,
            Kind::Section { .. }
                | Kind::Paragraph
                | Kind::BlockQuote
                | Kind::BulletList
                | Kind::OrderedList
                | Kind::ListItem
                | Kind::DefinitionList
                | Kind::DefinitionItem
                | Kind::Table
                | Kind::TableRow
                | Kind::Admonition
                | Kind::CodeBlock
                | Kind::ThematicBreak
                | Kind::LinkDefinition
                | Kind::Locked { .. }
                | Kind::Opaque { .. }
        ) && matches!(
            parent,
            Kind::Document
                | Kind::Section { .. }
                | Kind::BlockQuote
                | Kind::ListItem
                | Kind::BulletList
                | Kind::OrderedList
                | Kind::DefinitionList
                | Kind::Definition
                | Kind::Table
                | Kind::Admonition
        )
    }

    /// [`Session::removals`] of the block `node`. The last of several
    /// definitions on consecutive lines leaves the blank line after them, which
    /// sets the rest apart from what follows.
    fn removals_of(&self, node: NodeId, last_of_several: bool) -> Vec<Range<usize>> {
        let extent = self.tree.node(node).extent();
        let mut out = self.removals(&extent, last_of_several);
        let bytes = self.source.as_bytes();
        let line = line_start(bytes, extent.start);
        let above = bytes[..line].strip_suffix(b"\n").unwrap_or_default();
        let above = &above[line_start(above, above.len())..];
        if self.tree.node(node).kind == Kind::LinkDefinition
            && !above.iter().all(|b| b.is_ascii_whitespace() || *b == b'>')
        {
            out.insert(0, line..extent.end);
            out.dedup();
        }
        out
    }

    /// Candidate source ranges that remove a block of `extent`, best first:
    /// whole lines plus the blank lines after, plus the blank lines before
    /// (for a last block), the whole lines alone, and the extent alone.
    fn removals(&self, extent: &Range<usize>, last_of_several: bool) -> Vec<Range<usize>> {
        let bytes = self.source.as_bytes();
        // A line holding only a block quote's `>` markers is as blank as an
        // empty one. (For a format with no such markers a lone `>` paragraph
        // is misjudged, but the semantic check in `delete` still guards the
        // result.)
        let blank = |line: &[u8]| {
            line.iter()
                .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'>'))
        };
        // Back to the start of the line when only indentation precedes it.
        let line_start = bytes[..extent.start]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |i| i + 1);
        let start = if blank(&bytes[line_start..extent.start]) {
            line_start
        } else {
            extent.start
        };
        // Forward over the blank lines after.
        let mut after = extent.end;
        while after < bytes.len() {
            let line_end = bytes[after..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len(), |i| after + i + 1);
            if !blank(&bytes[after..line_end]) {
                break;
            }
            after = line_end;
        }
        // Back over the blank lines before.
        let mut before = start;
        while before > 0 {
            let prev_start = bytes[..before - 1]
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |i| i + 1);
            if !blank(&bytes[prev_start..before]) {
                break;
            }
            before = prev_start;
        }
        // A last block takes the blank lines before it, and leaves the ones
        // after, which separate its container from what follows. Any other
        // block takes the ones after.
        let end = extent.end.max(start);
        let mut out = if last_of_several {
            vec![before..end, start..end, start..after]
        } else if after == bytes.len() {
            vec![before..after, start..after, before..end, start..end]
        } else {
            vec![start..after, before..end, start..end]
        };
        out.push(extent.clone());
        // A block on a list marker's line leaves the marker, with its own
        // line ending, so the next line doesn't fuse into it.
        let kept = if self.source[..extent.end].ends_with("\r\n") {
            extent.end - 2
        } else if self.source[..extent.end].ends_with('\n') {
            extent.end - 1
        } else {
            extent.end
        };
        if kept > extent.start {
            out.push(extent.start..kept);
        }
        let mut seen = Vec::new();
        out.retain(|r| {
            let new = !seen.contains(r);
            seen.push(r.clone());
            new
        });
        out
    }

    /// After an operation the new tree means what the operation said it
    /// should (checked before committing), so its nodes correspond in
    /// preorder to the old nodes they came from: the strongest evidence
    /// there is.
    fn align_by_position(&self, aligned: &[Option<NodeId>], tree: &Tree) -> Aligned {
        let mut nodes = HashMap::new();
        let mut ids = HashMap::new();
        for (new, old) in tree.preorder().into_iter().zip(aligned) {
            if let Some(old) = old {
                let id = self.ids[old];
                nodes.insert(id, new);
                ids.insert(new, id);
            }
        }
        (nodes, ids)
    }

    /// After a rewrite in place, a node keeps its ID when the new tree has a
    /// node of the same kind at its spans, shifted past the bytes that
    /// changed. `target` keeps its ID only if a node of its kind now covers
    /// exactly what was written.
    fn align_by_span(
        &self,
        edit: &Range<usize>,
        source: &str,
        tree: &Tree,
        target: NodeId,
    ) -> Aligned {
        // Re-anchor against only the bytes that changed: text the old and new
        // spellings share at either end isn't part of the edit. This makes
        // self-assignment an empty edit that touches no node.
        let old = self.source[edit.clone()].as_bytes();
        let new = source.as_bytes();
        let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let suffix = old[prefix..]
            .iter()
            .rev()
            .zip(new[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let changed = edit.start + prefix..edit.end - suffix;
        let changed_len = new.len() - prefix - suffix;

        // Index the new tree by (kind, spans); several nodes can share both
        // (a block quote directly inside a block quote), so keep them in
        // preorder and hand them out in that order.
        let mut by_place: HashMap<(Kind, Vec<Range<usize>>), Vec<NodeId>> = HashMap::new();
        for node in tree.preorder() {
            let n = tree.node(node);
            by_place
                .entry((n.kind.clone(), n.spans.clone()))
                .or_default()
                .push(node);
        }
        for list in by_place.values_mut() {
            list.reverse();
        }

        let mut nodes = HashMap::new();
        let mut ids = HashMap::new();
        for old in self.tree.preorder() {
            let n = self.tree.node(old);
            // The written node keeps its ID only if a node of its kind now
            // covers exactly what was written (PutGet: the ID reads back the
            // new text). Trimming the edit to the bytes that changed would
            // otherwise leave it on a prefix, such as the first of two copies.
            let moved = if old == target {
                Some(vec![edit.start..edit.start + source.len()])
            } else {
                shift(&n.spans, &changed, changed_len)
            };
            let Some(spans) = moved else {
                continue;
            };
            if let Some(new) = by_place
                .get_mut(&(n.kind.clone(), spans))
                .and_then(Vec::pop)
            {
                let id = self.ids[&old];
                nodes.insert(id, new);
                ids.insert(new, id);
            }
        }
        (nodes, ids)
    }
}

/// Which node each live ID names, and the reverse.
type Aligned = (HashMap<Id, NodeId>, HashMap<NodeId, Id>);

/// What a commit is doing to the document, for re-anchoring.
enum Write {
    /// `target` was rewritten in place: `source` now covers `edit`.
    Node {
        target: NodeId,
        edit: Range<usize>,
        source: String,
    },
    /// Each node of the new tree is the old node listed, or new (`None`).
    Aligned(Vec<Option<NodeId>>),
}

/// One step of a document read as a flat sequence: a heading (its level and
/// rows, section row then title) or a block (its rows). Row depths are
/// relative to the item.
enum Item {
    Heading(usize, Vec<(Row, Option<NodeId>)>),
    Block(Vec<(Row, Option<NodeId>)>),
}

impl Item {
    fn rows(&self) -> &[(Row, Option<NodeId>)] {
        match self {
            Item::Heading(_, rows) | Item::Block(rows) => rows,
        }
    }
}

/// Move every heading in `items` `delta` levels deeper. `None` if one would
/// go above level 1.
fn shift_levels(items: &mut [Item], delta: isize) -> Option<()> {
    for item in items {
        if let Item::Heading(l, heading) = item {
            *l = usize::try_from(*l as isize + delta)
                .ok()
                .filter(|&l| l >= 1)?;
            heading[0].0.1 = Kind::Section { level: *l };
        }
    }
    Some(())
}

/// The document's rows (root first) as a flat sequence of headings and
/// blocks in document order, sections opened out.
fn outline_items(rows: &[(Row, NodeId)]) -> Vec<Item> {
    fn walk(rows: &[(Row, NodeId)], mut at: usize, end: usize, depth: usize, out: &mut Vec<Item>) {
        while at < end {
            let len = subtree_len(rows, at);
            let rebased =
                |range: std::ops::Range<usize>, base: usize| -> Vec<(Row, Option<NodeId>)> {
                    rows[range]
                        .iter()
                        .map(|((d, k, a), n)| ((d - base, k.clone(), a.clone()), Some(*n)))
                        .collect()
                };
            if let Kind::Section { level } = rows[at].0.1 {
                let title = subtree_len(rows, at + 1);
                let mut heading = rebased(at..at + 1, depth);
                heading.extend(rebased(at + 1..at + 1 + title, depth));
                out.push(Item::Heading(level, heading));
                walk(rows, at + 1 + title, at + len, depth + 1, out);
            } else {
                out.push(Item::Block(rebased(at..at + len, depth)));
            }
            at += len;
        }
    }
    let mut out = Vec::new();
    walk(rows, 1, rows.len(), 1, &mut out);
    out
}

/// A flat sequence of headings and blocks nested into rows again by the
/// stack rule: a heading closes the open sections of its level or deeper and
/// opens its own; a block goes in the innermost open section.
fn renest(root: &(Row, NodeId), items: Vec<Item>) -> Vec<(Row, Option<NodeId>)> {
    let mut out = vec![(root.0.clone(), Some(root.1))];
    let mut open: Vec<usize> = Vec::new();
    for item in items {
        if let Item::Heading(level, _) = &item {
            while open.last().is_some_and(|&l| l >= *level) {
                open.pop();
            }
        }
        let base = open.len() + 1;
        let (Item::Heading(_, rows) | Item::Block(rows)) = &item;
        out.extend(
            rows.iter()
                .map(|((d, k, a), n)| ((d + base, k.clone(), a.clone()), *n)),
        );
        if let Item::Heading(level, _) = &item {
            open.push(*level);
        }
    }
    out
}

/// A block's text with its container's prefix taken off (see
/// [`Session::dedent_lines`]).
struct Dedent {
    plain: String,
    lines: Vec<DedentLine>,
    /// Where the block's text starts in the source, past any indentation.
    visible: usize,
}

/// The column of byte `at` of `text` as docutils counts it: a tab goes to the
/// next multiple of 8 columns of its line.
fn column_of(text: &str, at: usize) -> usize {
    let line = &text[line_start(text.as_bytes(), at)..at];
    line.chars().fold(0, |col, c| {
        if c == '\t' {
            (col / 8 + 1) * 8
        } else {
            col + 1
        }
    })
}

/// `raw`, a block's lines with the container's prefix off, with each tab
/// written as the spaces it is read as when the lines begin at column `col`.
fn tabs_read_at(raw: &str, col: usize) -> String {
    if !raw.contains('\t') {
        return raw.to_owned();
    }
    let mut out = String::with_capacity(raw.len());
    let mut at = col;
    for c in raw.chars() {
        match c {
            '\t' => {
                let next = (at / 8 + 1) * 8;
                out.extend(std::iter::repeat_n(' ', next - at));
                at = next;
            }
            '\n' => {
                out.push(c);
                at = col;
            }
            _ => {
                out.push(c);
                at += 1;
            }
        }
    }
    out
}

/// For a line of rST whose indentation holds a tab, under the container
/// prefix `cont` (spaces and tabs, as the marker line's own indentation can be): the indentation left after the prefix's
/// columns come off, as spaces with every tab expanded to the next multiple of
/// 8 columns of the line (docutils' rule), and the rest of the line. A tab's
/// width depends on the column it is at, so a line that keeps one is read
/// differently once the prefix is another width; and a tab that begins in the
/// prefix and reaches past it can't be taken off by characters. A line
/// indented less than `cont` keeps no indentation.
fn tab_indented<'a>(body: &'a str, cont: &str) -> Option<(String, &'a str)> {
    if !cont.bytes().all(|b| matches!(b, b' ' | b'\t')) {
        return None;
    }
    let rest = body.trim_start_matches([' ', '\t']);
    let ws = &body[..body.len() - rest.len()];
    if !(ws.contains('\t') || cont.contains('\t')) || rest.is_empty() {
        return None;
    }
    let columns = |text: &str| {
        text.chars().fold(0usize, |col, c| {
            if c == '\t' {
                (col / 8 + 1) * 8
            } else {
                col + 1
            }
        })
    };
    Some((" ".repeat(columns(ws).saturating_sub(columns(cont))), rest))
}

/// Where one line's kept text sits in the source, and in `Dedent::plain`.
struct DedentLine {
    /// Source offset of the first kept byte.
    kept: usize,
    /// Source offset of the end of the line, before its line ending.
    end: usize,
    /// Offset of the line in `plain`.
    plain: usize,
}

impl Dedent {
    /// The offset in `plain` of the source offset `at`, or `None` if `at`
    /// falls in a prefix that was taken off.
    fn plain_offset(&self, at: usize) -> Option<usize> {
        let line = self.lines.iter().rev().find(|l| l.kept <= at)?;
        (at <= line.end).then(|| line.plain + (at - line.kept))
    }
}

/// A node's meaning: depth, kind and attributes ([`Tree::semantic`]).
type Row = (usize, Kind, BTreeMap<String, String>);

/// What a new title does to the links that go by the old one's words.
struct Renaming {
    old: String,
    new: String,
    edits: Vec<(Range<usize>, String)>,
}

/// `raw` with the first `old` at or after `from` made `new`, where white space
/// in the two can differ (a construct's own text has no container prefix), and
/// where the new text ends.
fn replaced_once(raw: &str, from: usize, old: &str, new: &str) -> Option<(String, usize)> {
    let ends_at = |start: usize| {
        let mut rest = raw[start..].char_indices().peekable();
        let mut want = old.chars().peekable();
        while let Some(c) = want.next() {
            let (_, found) = rest.next()?;
            if c.is_whitespace() && found.is_whitespace() {
                while want.next_if(|c| c.is_whitespace()).is_some() {}
                while rest.next_if(|(_, c)| c.is_whitespace()).is_some() {}
            } else if c != found {
                return None;
            }
        }
        Some(rest.peek().map_or(raw.len(), |(at, _)| start + at))
    };
    let starts = raw[from..].char_indices().map(|(at, _)| from + at);
    let (start, end) = starts
        .into_iter()
        .find_map(|start| Some((start, ends_at(start)?)))?;
    let text = format!("{}{new}{}", &raw[..start], &raw[end..]);
    Some((text, start + new.len()))
}

/// `raw`, what a construct at `spans` of `source` says, with those of `edits`
/// that are inside it made.
fn edited_raw(
    raw: &str,
    spans: &[Range<usize>],
    edits: &[(Range<usize>, String)],
    source: &str,
) -> String {
    let mut inside: Vec<_> = edits
        .iter()
        .filter(|(at, _)| spans.iter().any(|s| s.start <= at.start && at.end <= s.end))
        .collect();
    inside.sort_by_key(|(at, _)| at.start);
    let (mut text, mut from) = (raw.to_owned(), 0);
    for (at, new) in inside {
        let Some((edited, next)) = replaced_once(&text, from, &source[at.clone()], new) else {
            break;
        };
        (text, from) = (edited, next);
    }
    text
}

impl Renaming {
    /// Have the links among `rows` that go by the old words go by the new, in
    /// the constructs that are kept whole too. `tree` and `source` are the
    /// document's.
    fn apply(&self, rows: &mut [(Row, Option<NodeId>)], tree: &Tree, source: &str) {
        let old = link_key(&self.old);
        for (row, node) in rows.iter_mut() {
            let (Kind::Opaque { .. }, Some(node)) = (&row.1, node) else {
                continue;
            };
            let Some(raw) = row.2.get("raw") else {
                continue;
            };
            let text = edited_raw(raw, &tree.node(*node).spans, &self.edits, source);
            row.2.insert("raw".to_owned(), text);
        }
        for at in 0..rows.len() {
            let row = &mut rows[at].0;
            let depth = row.0;
            let by = row.2.get("reference").filter(|_| row.1 == Kind::Link);
            if by.is_none_or(|name| link_key(name) != old) {
                continue;
            }
            row.2.insert("reference".to_owned(), self.new.clone());
            // A link of nothing but the heading's words says the new ones.
            let only = rows.get(at + 2).is_none_or(|(next, _)| next.0 <= depth);
            if let Some((text, _)) = rows.get_mut(at + 1).filter(|_| only)
                && text.0 == depth + 1
                && text.1 == Kind::Text
                && text
                    .2
                    .get("value")
                    .is_some_and(|value| link_key(value) == old)
            {
                text.2.insert("value".to_owned(), self.new.clone());
            }
        }
    }
}

/// Where the node is among `rows`.
fn row_of(rows: &[(Row, NodeId)], node: NodeId) -> usize {
    rows.iter()
        .position(|(_, n)| *n == node)
        .expect("a live node has a row")
}

/// How many rows the subtree starting at `at` spans.
fn subtree_len(rows: &[(Row, NodeId)], at: usize) -> usize {
    let depth = rows[at].0.0;
    1 + rows[at + 1..]
        .iter()
        .take_while(|(r, _)| r.0 > depth)
        .count()
}

/// The row where child number `index` of the container at row `pr` starts, or
/// the row just past the container's subtree if `index` is its child count.
fn insertion_row(rows: &[(Row, NodeId)], pr: usize, index: usize) -> usize {
    let end = pr + subtree_len(rows, pr);
    let child_depth = rows[pr].0.0 + 1;
    rows[pr + 1..end]
        .iter()
        .enumerate()
        .filter(|(_, (r, _))| r.0 == child_depth)
        .nth(index)
        .map_or(end, |(i, _)| pr + 1 + i)
}

/// What rows say, as text with all whitespace removed: the content of text
/// runs, code, images and opaque nodes. Two paragraphs with the same `flat` hold the
/// same words in the same order; a cut through emphasis, a link or a code
/// span changes it (the markers become literal text).
fn flat<'a>(rows: impl Iterator<Item = &'a Row>) -> String {
    rows.flat_map(|(_, kind, attrs)| {
        let key = match kind {
            Kind::Text | Kind::InlineCode => "value",
            Kind::Math => "source",
            Kind::Opaque { .. } | Kind::Locked { .. } => "raw",
            Kind::Image => "",
            _ => return Vec::new(),
        };
        let said = attrs.iter().filter(|(k, _)| key.is_empty() || *k == key);
        said.map(|(_, value)| value).collect::<Vec<_>>()
    })
    .flat_map(|v| v.chars().filter(|c| !c.is_whitespace()))
    .collect()
}

fn is_blank(line: &[u8]) -> bool {
    line.iter()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

/// The start of the line `at` is on.
fn line_start(bytes: &[u8], at: usize) -> usize {
    bytes[..at]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1)
}

/// `src` with `cont` in front of every line; a blank line gets the prefix
/// without its trailing spaces (`>` stays, an indent disappears).
fn indent(src: &str, cont: &str) -> String {
    if cont.is_empty() {
        return src.to_owned();
    }
    let mut out = String::with_capacity(src.len() + cont.len() * 4);
    for line in src.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        out.push_str(if body.is_empty() {
            cont.trim_end()
        } else {
            cont
        });
        out.push_str(line);
    }
    out
}

/// `plain` as a list item: `marker` on the first line, and the lines after
/// it indented to line up with the text.
fn wrap_item(plain: &str, marker: &str) -> String {
    let width = " ".repeat(marker.chars().count());
    let mut out = String::new();
    for (i, line) in plain.split_inclusive('\n').enumerate() {
        let body = line.trim_end_matches(['\n', '\r']);
        if i == 0 {
            out.push_str(marker);
        } else if !body.is_empty() {
            out.push_str(&width);
        }
        out.push_str(line);
    }
    out
}

/// [`indent`], except that the first line is left as it is (it follows a
/// prefix already in the source).
fn indent_after_first(src: &str, cont: &str) -> String {
    if cont.is_empty() {
        return src.to_owned();
    }
    match src.split_once('\n') {
        Some((first, rest)) => format!("{first}\n{}", indent(rest, cont)),
        None => src.to_owned(),
    }
}

/// `text`, with a final newline if it lacks one.
/// `text` with the enumerator word of the marker it starts with (an ordered
/// item's `3`, `c` or `iv`, after any indentation and opening parenthesis)
/// replaced.
fn with_marker_word(text: &str, to: &str) -> String {
    let lead = text.len() - text.trim_start().len();
    let from = lead + usize::from(text[lead..].starts_with('('));
    let len: usize = text[from..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '#')
        .map(char::len_utf8)
        .sum();
    format!("{}{to}{}", &text[..from], &text[from + len..])
}

/// The ending of the first line of `text`: `"\r\n"` if that line ends so,
/// else `"\n"` (also when `text` has no line ending).
fn first_line_ending(text: &str) -> &'static str {
    match text.find('\n') {
        Some(i) if text[..i].ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

impl<E: Embed> Session<E> {
    /// The ending a line added at byte `at` takes: that of the line before it
    /// (CRLF or `\n`), or of the document's first line when it has none. A
    /// document with no line break yet gets `\n`. A lone CR is not written
    /// (task `261201-line-ending-dialects`).
    fn ending_before(&self, at: usize) -> &'static str {
        let before = &self.source[..at.min(self.source.len())];
        match before.rfind('\n') {
            Some(i) if before[..i].ends_with('\r') => "\r\n",
            Some(_) => "\n",
            None => first_line_ending(&self.source),
        }
    }
}

/// The ending of the last line of `source[..end]`: `"\r\n"` if it ends so,
/// else `"\n"`.
fn last_line_ending(source: &str, end: usize) -> &'static str {
    if source[..end].ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// `text`, which is spelled with `\n` alone, with each line ending changed to
/// `ending`: a block rewritten in place ends its lines as the block did.
fn with_line_ending(text: &str, ending: &str) -> String {
    if ending == "\n" || text.contains('\r') {
        text.to_owned()
    } else {
        text.replace('\n', ending)
    }
}

fn ensure_newline(text: &str) -> String {
    if text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    }
}

/// `text` with `new` written over `edit`.
fn splice(text: &str, edit: &Range<usize>, new: &str) -> String {
    let mut out = String::with_capacity(text.len() - edit.len() + new.len());
    out.push_str(&text[..edit.start]);
    out.push_str(new);
    out.push_str(&text[edit.end..]);
    out
}

/// Where `spans` land after `edit` is replaced by `len` bytes, or `None` if
/// any of them overlaps the edit without containing it. A span ending where
/// the edit starts precedes it; a span starting where it ends follows it.
fn shift(spans: &[Range<usize>], edit: &Range<usize>, len: usize) -> Option<Vec<Range<usize>>> {
    let moved = |at: usize| at + len - edit.len();
    spans
        .iter()
        .map(|s| {
            if s.end <= edit.start {
                Some(s.clone())
            } else if s.start >= edit.end {
                Some(moved(s.start)..moved(s.end))
            } else if s.start <= edit.start && s.end >= edit.end {
                Some(s.start..moved(s.end))
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lock::Block;

    /// A toy front end: blank-line-separated blocks; a block starting with
    /// `# ` is a level-1 section title, and the section runs to the next one.
    #[derive(Clone)]
    struct Toy;

    impl Embed for Toy {
        fn format(&self) -> &'static str {
            "toy"
        }

        fn read(&self, source: &str) -> Reading {
            let blocks = source
                .split_inclusive("\n\n")
                .map(|text| Block {
                    text: text.to_owned(),
                    shape: text.to_owned(),
                })
                .collect();
            Reading {
                tree: self.tree_of(source),
                blocks,
                definitions: String::new(),
            }
        }
    }

    impl Toy {
        fn tree_of(&self, source: &str) -> Tree {
            // Blocks as (span, is a title).
            let mut blocks = Vec::new();
            let mut at = 0;
            for block in source.split_inclusive("\n\n") {
                let span = at..at + block.trim_end().len();
                at += block.len();
                if !span.is_empty() {
                    blocks.push((span, block.starts_with("# ")));
                }
            }
            let mut tree = Tree::new(source.len());
            let mut section = None;
            for (k, (span, title)) in blocks.iter().enumerate() {
                if *title {
                    // A section runs to the next title, or to the end.
                    let end = blocks[k + 1..]
                        .iter()
                        .find(|(_, t)| *t)
                        .map_or(source.len(), |(s, _)| s.start);
                    let s = tree.push(
                        tree.root(),
                        Kind::Section { level: 1 },
                        vec![span.start..end],
                    );
                    tree.push(s, Kind::Title, vec![span.clone()]);
                    section = Some(s);
                } else {
                    tree.push(
                        section.unwrap_or(tree.root()),
                        Kind::Paragraph,
                        vec![span.clone()],
                    );
                }
            }
            tree
        }
    }

    fn session(text: &str) -> Session<Toy> {
        Session::open(Toy, text.to_owned())
    }

    /// The ID of the `n`th node (preorder) of the current tree.
    fn nth(s: &Session<Toy>, n: usize) -> Id {
        s.id(s.tree().preorder()[n])
    }

    #[test]
    fn an_unedited_session_flushes_its_source() {
        let s = session("# A\n\npara\n\n# B\n\nmore\n");
        assert_eq!(s.flush(), "# A\n\npara\n\n# B\n\nmore\n");
        assert_eq!(s.tree().check(s.flush().len()), Ok(()));
    }

    #[test]
    fn self_assignment_is_a_no_op() {
        let mut s = session("# A\n\npara\n\n# B\n\nmore\n");
        let before = s.tree().outline();
        let ids: Vec<Id> = s.tree().preorder().into_iter().map(|n| s.id(n)).collect();
        for &id in &ids {
            let text = s.text(id).unwrap().to_owned();
            s.replace(id, &text).unwrap();
        }
        assert_eq!(s.flush(), "# A\n\npara\n\n# B\n\nmore\n");
        assert_eq!(s.tree().outline(), before);
        assert!(ids.iter().all(|&id| s.node(id).is_some()));
    }

    /// [`Toy`], counting the texts it is asked to read.
    struct Counted<'a>(&'a std::cell::Cell<usize>);

    impl Embed for Counted<'_> {
        fn format(&self) -> &'static str {
            Toy.format()
        }

        fn read(&self, source: &str) -> Reading {
            self.0.set(self.0.get() + 1);
            Toy.read(source)
        }
    }

    #[test]
    fn a_replace_that_leaves_the_text_unchanged_reads_nothing_again() {
        let reads = std::cell::Cell::new(0);
        let mut s = Session::open(Counted(&reads), "one\n\ntwo\n".to_owned());
        let para = s.id(s.tree().preorder()[1]);
        let opened = reads.get();
        s.replace(para, "one").unwrap();
        assert_eq!(reads.get(), opened);
        s.replace(para, "1").unwrap();
        assert!(reads.get() > opened);
        assert_eq!(s.flush(), "1\n\ntwo\n");
    }

    #[test]
    fn a_clone_names_the_same_nodes_and_is_written_on_its_own() {
        let original = session("one\n\ntwo\n");
        let mut copy = original.clone();
        let para = nth(&original, 1);
        assert_eq!(copy.text(para), Ok("one"));
        copy.replace(para, "1").unwrap();
        assert_eq!(copy.flush(), "1\n\ntwo\n");
        assert_eq!(original.flush(), "one\n\ntwo\n");
        assert_eq!(original.text(para), Ok("one"));
    }

    #[test]
    fn a_write_changes_only_its_node_and_untouched_ids_survive() {
        let mut s = session("# A\n\npara\n\n# B\n\nmore\n");
        let (doc, a, title_a, para, b, more) = (
            nth(&s, 0),
            nth(&s, 1),
            nth(&s, 2),
            nth(&s, 3),
            nth(&s, 4),
            nth(&s, 6),
        );
        s.replace(para, "a longer paragraph").unwrap();
        assert_eq!(s.flush(), "# A\n\na longer paragraph\n\n# B\n\nmore\n");
        // The paragraph is the same kind at the shifted span; everything
        // else either precedes, follows or contains the edit.
        for id in [doc, a, title_a, para, b, more] {
            assert!(s.node(id).is_some(), "{id:?} lost");
        }
        assert_eq!(s.text(more).unwrap(), "more");
        assert_eq!(s.text(para).unwrap(), "a longer paragraph");
        // Re-embedding the flushed text gives the same structure.
        assert_eq!(s.tree().outline(), Toy.embed(s.flush()).outline());
    }

    #[test]
    fn a_write_that_changes_a_nodes_kind_retires_its_id_only() {
        let mut s = session("para\n\nmore\n");
        let para = nth(&s, 1);
        let more = nth(&s, 2);
        s.replace(para, "# Now a title").unwrap();
        assert_eq!(s.node(para), None);
        // `more` is now inside the new section, but it is still the same
        // paragraph at the same place, so it keeps its ID.
        assert_eq!(s.text(more).unwrap(), "more");
        assert_eq!(s.tree().check(s.flush().len()), Ok(()));
    }

    #[test]
    fn writes_to_unknown_or_retired_ids_are_refused() {
        let mut s = session("para\n");
        let para = nth(&s, 1);
        s.replace(para, "# Title").unwrap();
        assert_eq!(s.replace(para, "x"), Err(WriteError::UnknownId(para)));
        assert_eq!(s.flush(), "# Title\n");
    }

    #[test]
    fn the_lens_laws_hold_on_the_toy_front_end() {
        use crate::laws;
        let text = "# A\n\npara\n\n# B\n\nmore\n";
        let mut s = session(text);
        laws::get_put(&mut s).unwrap();
        let ids: Vec<Id> = s.tree().preorder().into_iter().map(|n| s.id(n)).collect();
        for id in ids {
            for new in ["", "x", "# T", "twice twice", "a\n\nb"] {
                let mut s = session(text);
                laws::put_get(&mut s, id, new).unwrap();
            }
        }
    }

    #[test]
    fn a_written_id_never_reads_back_less_than_was_written() {
        // Writing a paragraph twice over leaves two paragraphs and no one
        // node reading back the whole text, so the ID is retired rather than
        // left on the first copy.
        let mut s = session("para\n\nmore\n");
        let para = nth(&s, 1);
        s.replace(para, "para\n\npara").unwrap();
        assert_eq!(s.flush(), "para\n\npara\n\nmore\n");
        assert_eq!(s.node(para), None);
        assert_eq!(s.tree().check(s.flush().len()), Ok(()));
    }

    #[test]
    fn delete_removes_a_block_and_keeps_the_rest_named() {
        let mut s = session("# A\n\npara\n\n# B\n\nmore\n");
        let (a, para, b, more) = (nth(&s, 1), nth(&s, 3), nth(&s, 4), nth(&s, 6));
        s.delete(para).unwrap();
        assert!(!s.flush().contains("para"));
        assert_eq!(s.node(para), None);
        for id in [a, b, more] {
            assert!(s.node(id).is_some());
        }
        assert_eq!(s.text(more).unwrap(), "more");
        s.delete(more).unwrap();
        assert!(!s.flush().contains("more"));
        assert_eq!(s.tree().check(s.flush().len()), Ok(()));
    }

    #[test]
    fn delete_refuses_what_is_not_a_block() {
        let mut s = session("# A\n\npara\n");
        let (doc, title) = (nth(&s, 0), nth(&s, 2));
        assert_eq!(s.delete(doc), Err(WriteError::NotABlock(doc)));
        assert_eq!(s.delete(title), Err(WriteError::NotABlock(title)));
        assert_eq!(s.flush(), "# A\n\npara\n");
    }

    #[test]
    fn the_delete_law_holds_on_the_toy_front_end() {
        use crate::laws;
        let text = "# A\n\npara\n\n# B\n\nmore\n\nlast\n";
        let ids: Vec<Id> = {
            let s = session(text);
            s.tree().preorder().into_iter().map(|n| s.id(n)).collect()
        };
        let mut deleted = 0;
        for id in ids {
            let mut s = session(text);
            if laws::delete(&mut s, id).unwrap() {
                deleted += 1;
            }
        }
        assert!(deleted >= 4, "only {deleted} deletes happened");
    }

    #[test]
    fn insert_puts_blocks_where_asked() {
        let mut s = session("# A\n\npara\n\n# B\n\nmore\n");
        let a = nth(&s, 1);
        let para = nth(&s, 3);
        let new = s.insert_source(a, 1, "fresh").unwrap();
        assert_eq!(new.len(), 1);
        assert_eq!(s.text(new[0]).unwrap(), "fresh");
        let kids = &s.tree().node(s.node(a).unwrap()).children;
        assert_eq!(s.id(kids[1]), new[0]);
        assert_eq!(s.text(para).unwrap(), "para");
        // At the end of a section, and not before its title.
        s.insert_source(a, 3, "last").unwrap();
        assert_eq!(s.insert_source(a, 0, "x"), Err(WriteError::BadIndex(a)));
        assert_eq!(
            s.insert_source(a, 1, "# T"),
            Err(WriteError::Inexpressible(a))
        );
        let title = nth(&s, 2);
        assert_eq!(
            s.insert_source(title, 0, "x"),
            Err(WriteError::NotAContainer(title))
        );
    }

    #[test]
    fn move_relocates_a_block_and_keeps_every_id() {
        let mut s = session("# A\n\none\n\ntwo\n\n# B\n\nmore\n");
        let a = nth(&s, 1);
        let (one, two) = (nth(&s, 3), nth(&s, 4));
        let b = nth(&s, 5);
        s.move_block(one, a, 2).unwrap();
        let kids = &s.tree().node(s.node(a).unwrap()).children;
        assert_eq!((s.id(kids[1]), s.id(kids[2])), (two, one));
        s.move_block(one, b, 1).unwrap();
        let kids = &s.tree().node(s.node(b).unwrap()).children;
        assert_eq!(s.id(kids[1]), one);
        assert_eq!(s.text(one).unwrap(), "one");
        // A section can't go into itself or its own descendants.
        assert_eq!(s.move_block(a, a, 1), Err(WriteError::BadIndex(a)));
    }

    #[test]
    fn the_insert_and_move_laws_hold_on_the_toy_front_end() {
        use crate::laws;
        let text = "intro\n\n# A\n\none\n\ntwo\n\n# B\n\nmore\n";
        let ids: Vec<Id> = {
            let s = session(text);
            s.tree().preorder().into_iter().map(|n| s.id(n)).collect()
        };
        let (mut inserted, mut moved) = (0, 0);
        for &parent in &ids {
            for index in 0..5 {
                let mut s = session(text);
                inserted += usize::from(laws::insert(&mut s, parent, index, "new").unwrap());
            }
            for &id in &ids {
                for index in 0..4 {
                    let mut s = session(text);
                    moved += usize::from(laws::move_block(&mut s, id, parent, index).unwrap());
                }
            }
        }
        assert!(inserted >= 6, "only {inserted} inserts happened");
        assert!(moved >= 10, "only {moved} moves happened");
    }

    #[test]
    fn split_and_merge_round_trip_a_paragraph() {
        let mut s = session("# A\n\none two\n\nthree\n");
        let one = nth(&s, 3);
        let three = nth(&s, 4);
        let two = s.split(one, 3).unwrap();
        assert_eq!(s.flush(), "# A\n\none\n\ntwo\n\nthree\n");
        assert_eq!(s.text(one).unwrap(), "one");
        assert_eq!(s.text(two).unwrap(), "two");
        assert!(s.node(three).is_some());
        s.merge(one, two).unwrap();
        assert_eq!(s.flush(), "# A\n\none\ntwo\n\nthree\n");
        assert_eq!(s.node(two), None);
        // Not at the ends, not through a char boundary, not a title.
        assert_eq!(s.split(one, 0), Err(WriteError::BadIndex(one)));
        let title = nth(&s, 2);
        assert_eq!(s.split(title, 1), Err(WriteError::NotABlock(title)));
        // Only neighbours merge.
        assert_eq!(s.merge(three, one), Err(WriteError::BadIndex(one)));
    }

    #[test]
    fn the_split_and_merge_laws_hold_on_the_toy_front_end() {
        use crate::laws;
        let text = "# A\n\none two three\n\nfour five\n\n# B\n\nsix\n";
        let ids: Vec<Id> = {
            let s = session(text);
            s.tree().preorder().into_iter().map(|n| s.id(n)).collect()
        };
        let (mut split, mut merged) = (0, 0);
        for &id in &ids {
            for at in [0, 1, 3, 4, 8, 20] {
                let mut s = session(text);
                split += usize::from(laws::split(&mut s, id, at).unwrap());
            }
            for &other in &ids {
                let mut s = session(text);
                merged += usize::from(laws::merge(&mut s, id, other).unwrap());
            }
        }
        assert!(split >= 4, "only {split} splits happened");
        assert!(merged >= 1, "only {merged} merges happened");
    }

    #[test]
    fn spans_shift_around_an_edit() {
        let edit = 10..15;
        assert_eq!(shift(&[0..5], &edit, 8), Some(vec![0..5]));
        assert_eq!(shift(&[20..25], &edit, 8), Some(vec![23..28]));
        assert_eq!(shift(&[5..30], &edit, 2), Some(vec![5..27]));
        assert_eq!(shift(&[12..13], &edit, 2), None);
        assert_eq!(shift(&[0..5, 20..25], &edit, 5), Some(vec![0..5, 20..25]));
    }
}
