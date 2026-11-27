//! Reading a document through the checks, and locking what the front end
//! can't read faithfully (README, "Locked blocks").

use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::session::Embed;
use crate::tree::{Kind, NodeId, Tree};

/// What a front end made of one text, as [`Embed::read`] gives it: unchecked.
#[derive(Debug, Clone)]
pub struct Reading {
    /// The semantic tree, spans indexing into the text read.
    pub tree: Tree,
    /// The top-level blocks of the concrete syntax tree, in order, blank lines
    /// included. A faithful front end's block texts, joined, are the text.
    pub blocks: Vec<Block>,
    /// The text of the definitions other blocks may depend on (Markdown's link
    /// reference and footnote definitions), one after another; empty if none.
    pub definitions: String,
}

/// One top-level block of a concrete syntax tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// What the tree prints for this block.
    pub text: String,
    /// Its structure with positions left out: its kinds and token texts.
    pub shape: String,
}

/// The default for [`Embed::starts_list_item`]: a bullet, or an enumerator
/// (digits, `#`, one letter, a roman numeral or a Pandoc `@label`, closed by
/// `.` or `)`), followed by a space or the end of the line. It errs towards
/// calling a line an item, which at worst locks more.
pub fn starts_common_list_item(line: &str) -> bool {
    let ends_marker = |rest: &str| rest.is_empty() || rest.starts_with([' ', '\t']);
    if let Some(rest) = line.strip_prefix(['-', '+', '*', '•', '‣', '⁃']) {
        return ends_marker(rest);
    }
    let body = line.strip_prefix('(').unwrap_or(line);
    let Some(close) = body.find(['.', ')']) else {
        return false;
    };
    let word = &body[..close];
    let all = |test: fn(char) -> bool| !word.is_empty() && word.chars().all(test);
    let enumerator = word == "#"
        || (word.len() <= 9 && all(|c| c.is_ascii_digit()))
        || (word.len() == 1 && all(|c| c.is_ascii_alphabetic()))
        || all(|c| "ivxlcdmIVXLCDM".contains(c))
        || word
            .strip_prefix('@')
            .is_some_and(|l| l.chars().all(|c| c.is_alphanumeric() || "_-".contains(c)));
    enumerator && ends_marker(&body[close + 1..])
}

/// How many readings one boundary search may ask of the front end before it
/// gives up and locks the whole file.
const MAX_READINGS: usize = 256;

/// Stands for the text before a stretch that doesn't start the file, so that
/// the stretch isn't read as the file's start (front matter, a title block).
const LEAD: &str = "x\n\n";

/// The front end's reading of `source`, or `None` if it panicked.
fn attempt<E: Embed + ?Sized>(embedder: &E, source: &str) -> Option<Reading> {
    // The front end is only borrowed to read, and nothing of a reading that
    // panicked is kept.
    catch_unwind(AssertUnwindSafe(|| embedder.read(source))).ok()
}

/// The checks: the concrete tree prints back as `source`, the semantic tree is
/// well formed ([`Tree::check_reading`]), and every span begins and ends
/// between characters.
fn faithful(reading: &Reading, source: &str) -> bool {
    let mut rest = source;
    for block in &reading.blocks {
        match rest.strip_prefix(block.text.as_str()) {
            Some(after) => rest = after,
            None => return false,
        }
    }
    let tree = &reading.tree;
    rest.is_empty()
        && tree.check_reading(source.len()).is_ok()
        && tree.preorder().into_iter().all(|n| {
            tree.node(n)
                .spans
                .iter()
                .all(|s| source.is_char_boundary(s.start) && source.is_char_boundary(s.end))
        })
}

/// The tree of `source` if the front end reads all of it faithfully.
pub(crate) fn strict<E: Embed + ?Sized>(embedder: &E, source: &str) -> Option<Tree> {
    attempt(embedder, source)
        .filter(|r| faithful(r, source))
        .map(|r| r.tree)
}

/// [`Embed::embed`].
pub(crate) fn open<E: Embed + ?Sized>(embedder: &E, source: &str) -> Tree {
    match attempt(embedder, source) {
        None => whole(embedder.format(), source),
        Some(reading) if faithful(&reading, source) => reading.tree,
        Some(reading) => Search::new(embedder, source, &reading)
            .tree()
            .unwrap_or_else(|| whole(embedder.format(), source)),
    }
}

/// The whole file as one locked block.
fn whole(format: &'static str, source: &str) -> Tree {
    let mut tree = Tree::new(source.len());
    let root = tree.root();
    tree.push(root, Kind::Locked { format }, vec![0..source.len()]);
    tree
}

fn blank(text: &str) -> bool {
    text.bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

/// A line of the source that isn't blank.
struct Line {
    /// Its number among all the lines.
    number: usize,
    start: usize,
    /// Past its line ending.
    end: usize,
    indented: bool,
    item: bool,
    /// Whether the last unindented line up to and including this one begins a
    /// list item.
    under_item: bool,
}

/// The source's lines, for judging where a lock may begin and end.
struct Lines {
    full: Vec<Line>,
}

impl Lines {
    fn new<E: Embed + ?Sized>(embedder: &E, source: &str) -> Self {
        let mut full = Vec::new();
        let (mut at, mut under_item) = (0, false);
        for (number, line) in source.split_inclusive('\n').enumerate() {
            let start = at;
            at += line.len();
            if blank(line) {
                continue;
            }
            let indented = line.starts_with([' ', '\t']);
            let item = !indented && embedder.starts_list_item(line.trim_end_matches(['\n', '\r']));
            if !indented {
                under_item = item;
            }
            full.push(Line {
                number,
                start,
                end: at,
                indented,
                item,
                under_item,
            });
        }
        Self { full }
    }

    /// Whether a lock may begin or end at the line start `at` (README, "Where
    /// a lock may begin and end"). With only blank lines to one side, `at` is
    /// as good as that end of the file.
    fn edge(&self, at: usize) -> bool {
        let next = self.full.partition_point(|l| l.start < at);
        let (Some(before), Some(after)) = (next.checked_sub(1), self.full.get(next)) else {
            return true;
        };
        let before = &self.full[before];
        // A blank line lies between them, so one is beside the edge.
        after.number > before.number + 1 && !after.indented && !(after.item && before.under_item)
    }

    /// The part of `gap` a lock covers: from its first line that isn't blank
    /// to its last. `None` if there is none.
    fn locked(&self, gap: Range<usize>) -> Option<Range<usize>> {
        let from = self.full.partition_point(|l| l.start < gap.start);
        let to = self.full.partition_point(|l| l.end <= gap.end);
        (from < to).then(|| self.full[from].start..self.full[to - 1].end)
    }
}

/// An open stretch: the blocks `blocks` of the unfaithful reading, found at
/// `at` in the source.
struct Stretch {
    blocks: Range<usize>,
    at: Range<usize>,
}

/// Finding what of a source read unfaithfully can stay open.
struct Search<'a, E: Embed + ?Sized> {
    embedder: &'a E,
    source: &'a str,
    reading: &'a Reading,
    lines: Lines,
    readings: usize,
}

impl<'a, E: Embed + ?Sized> Search<'a, E> {
    fn new(embedder: &'a E, source: &'a str, reading: &'a Reading) -> Self {
        Self {
            embedder,
            source,
            reading,
            lines: Lines::new(embedder, source),
            readings: 0,
        }
    }

    /// The document's tree with locks, or `None` if no safe boundary is found.
    fn tree(mut self) -> Option<Tree> {
        let stretches = self.stretches();
        if self.readings >= MAX_READINGS {
            return None;
        }
        // What no stretch covers is locked.
        let mut locks = Vec::new();
        let mut from = 0;
        let mut open: Vec<&Stretch> = Vec::new();
        for stretch in &stretches {
            if blank(&self.source[stretch.at.clone()]) {
                continue;
            }
            locks.extend(self.lines.locked(from..stretch.at.start));
            from = stretch.at.end;
            open.push(stretch);
        }
        locks.extend(self.lines.locked(from..self.source.len()));
        // With nothing left open, or nothing to lock, there is no boundary.
        if open.is_empty()
            || locks.is_empty()
            || !locks
                .iter()
                .all(|l| self.lines.edge(l.start) && self.lines.edge(l.end))
        {
            return None;
        }
        self.assemble(&locks, &open)
    }

    fn block_text(&self, blocks: Range<usize>) -> String {
        self.reading.blocks[blocks]
            .iter()
            .map(|b| b.text.as_str())
            .collect()
    }

    fn line_starts_at(&self, at: usize) -> bool {
        at == 0 || at == self.source.len() || self.source.as_bytes().get(at - 1) == Some(&b'\n')
    }

    /// Whether `at..at + len` begins and ends where a stretch may.
    fn bounded(&self, at: &Range<usize>) -> bool {
        [at.start, at.end]
            .into_iter()
            .all(|e| self.line_starts_at(e) && self.lines.edge(e))
    }

    /// The longest passing stretches: at the start, then at the end, then in
    /// order between them.
    fn stretches(&mut self) -> Vec<Stretch> {
        let count = self.reading.blocks.len();
        let len = self.source.len();
        let mut found = Vec::new();

        // From the start: the leading blocks whose text matches the source.
        let mut ends = vec![0];
        for block in &self.reading.blocks {
            let at = ends[ends.len() - 1];
            if !self.source.as_bytes()[at..].starts_with(block.text.as_bytes()) {
                break;
            }
            ends.push(at + block.text.len());
        }
        let mut first = Stretch {
            blocks: 0..0,
            at: 0..0,
        };
        for n in (1..ends.len()).rev() {
            let at = 0..ends[n];
            if self.bounded(&at) && self.passes(0..n, at.clone()) {
                first = Stretch { blocks: 0..n, at };
                break;
            }
        }

        // From the end, without overlapping the start.
        let mut starts = vec![len];
        for block in self.reading.blocks[first.blocks.end..].iter().rev() {
            let end = starts[starts.len() - 1];
            if !self.source.as_bytes()[..end].ends_with(block.text.as_bytes()) {
                break;
            }
            starts.push(end - block.text.len());
        }
        let mut last = Stretch {
            blocks: count..count,
            at: len..len,
        };
        for n in (1..starts.len()).rev() {
            let at = starts[n]..len;
            if at.start >= first.at.end
                && self.bounded(&at)
                && self.passes(count - n..count, at.clone())
            {
                last = Stretch {
                    blocks: count - n..count,
                    at,
                };
                break;
            }
        }

        // Between them: this keeps two failures apart.
        let mut cursor = first.at.end;
        let mut i = first.blocks.end;
        let (until, limit) = (last.blocks.start, last.at.start);
        found.push(first);
        while i < until && self.readings < MAX_READINGS {
            match self.next_stretch(i, until, cursor..limit) {
                Some(stretch) => {
                    cursor = stretch.at.end;
                    i = stretch.blocks.end;
                    found.push(stretch);
                }
                None => i += 1,
            }
        }
        found.push(last);
        found
    }

    /// The longest passing stretch that starts with block `i`, within
    /// `region` of the source and ending before block `until`.
    fn next_stretch(&mut self, i: usize, until: usize, region: Range<usize>) -> Option<Stretch> {
        if blank(&self.reading.blocks[i].text) {
            return None;
        }
        let within = &self.source[region.clone()];
        // How far the blocks' text is still found: a longer run can't be
        // where a shorter one isn't.
        let mut text = String::new();
        let mut longest = i;
        for n in i..until {
            text.push_str(&self.reading.blocks[n].text);
            if !within.contains(&text) {
                break;
            }
            longest = n + 1;
        }
        for end in (i + 1..=longest).rev() {
            let text = self.block_text(i..end);
            // The first place the text sits that may bound a stretch.
            let at = occurrences(within, &text)
                .map(|o| region.start + o..region.start + o + text.len())
                .find(|at| self.bounded(at));
            if let Some(at) = at
                && self.passes(i..end, at.clone())
            {
                return Some(Stretch { blocks: i..end, at });
            }
        }
        None
    }

    /// Whether the blocks `blocks`, whose text is the source at `at`, are what
    /// that text reads as when read apart.
    fn passes(&mut self, blocks: Range<usize>, at: Range<usize>) -> bool {
        let stretch = &self.source[at.clone()];
        let lead = if at.start > 0 { LEAD } else { "" };
        let mut apart = format!("{lead}{stretch}");
        if self.reads_as(&apart, lead.len()..apart.len(), blocks.clone()) {
            return true;
        }
        if !stretch.contains('[') || self.reading.definitions.is_empty() {
            return false;
        }
        let end = apart.len();
        self.append_definitions(&mut apart);
        self.reads_as(&apart, lead.len()..end, blocks)
    }

    fn append_definitions(&self, text: &mut String) {
        text.push_str(if text.ends_with('\n') { "\n" } else { "\n\n" });
        text.push_str(&self.reading.definitions);
    }

    /// Whether `text` reads faithfully and its blocks over `within` have the
    /// shapes of the blocks `blocks`.
    fn reads_as(&mut self, text: &str, within: Range<usize>, blocks: Range<usize>) -> bool {
        if self.readings >= MAX_READINGS {
            return false;
        }
        self.readings += 1;
        attempt(self.embedder, text).is_some_and(|r| {
            faithful(&r, text)
                && shapes_over(&r.blocks, within)
                    .is_some_and(|got| got.eq(self.reading.blocks[blocks].iter().map(|b| &b.shape)))
        })
    }

    /// The whole file's tree: the front end's reading of the source with each
    /// lock overwritten by a placeholder paragraph of its length, so that no
    /// position moves and the front end builds the sections itself.
    fn assemble(&mut self, locks: &[Range<usize>], open: &[&Stretch]) -> Option<Tree> {
        let mut masked = String::with_capacity(self.source.len());
        let mut from = 0;
        for lock in locks {
            let text = &self.source[lock.clone()];
            let ending = text.len() - text.trim_end_matches(['\n', '\r']).len();
            masked.push_str(&self.source[from..lock.start]);
            masked.extend(std::iter::repeat_n('x', text.len() - ending));
            masked.push_str(&text[text.len() - ending..]);
            from = lock.end;
        }
        masked.push_str(&self.source[from..]);
        if let Some(tree) = self.assemble_from(&masked, locks, open) {
            return Some(tree);
        }
        if self.reading.definitions.is_empty() {
            return None;
        }
        // A definition inside a lock is hidden by its placeholder.
        self.append_definitions(&mut masked);
        self.assemble_from(&masked, locks, open)
    }

    fn assemble_from(
        &self,
        masked: &str,
        locks: &[Range<usize>],
        open: &[&Stretch],
    ) -> Option<Tree> {
        let reading = attempt(self.embedder, masked).filter(|r| faithful(r, masked))?;
        // Each placeholder is a block of its own, and each open stretch has
        // the blocks it had.
        let placeholders = locks
            .iter()
            .all(|lock| shapes_over(&reading.blocks, lock.clone()).is_some_and(|s| s.count() == 1));
        let unchanged = open.iter().all(|stretch| {
            shapes_over(&reading.blocks, stretch.at.clone()).is_some_and(|got| {
                got.eq(self.reading.blocks[stretch.blocks.clone()]
                    .iter()
                    .map(|b| &b.shape))
            })
        });
        if !(placeholders && unchanged) {
            return None;
        }
        let from = &reading.tree;
        let len = self.source.len();
        let mut tree = Tree::new(len);
        let mut placed = 0;
        let root = tree.root();
        copy(
            from,
            from.root(),
            &mut tree,
            root,
            &Placing {
                format: self.embedder.format(),
                locks,
                len,
            },
            &mut placed,
        )?;
        (placed == locks.len() && tree.check_reading(len).is_ok()).then_some(tree)
    }
}

struct Placing<'a> {
    format: &'static str,
    locks: &'a [Range<usize>],
    /// The source's length; the masked text may run past it with definitions.
    len: usize,
}

/// Copy the children of `node` under `parent`, putting a locked block where
/// each placeholder paragraph is and dropping what lies past the source.
/// `None` if the masked tree has something else reaching into a lock.
fn copy(
    from: &Tree,
    node: NodeId,
    into: &mut Tree,
    parent: NodeId,
    placing: &Placing<'_>,
    placed: &mut usize,
) -> Option<()> {
    let flow = matches!(
        into.node(parent).kind,
        Kind::Document | Kind::Section { .. }
    );
    for &child in &from.node(node).children {
        let old = from.node(child);
        let extent = old.extent();
        if extent.start >= placing.len && placing.len > 0 {
            continue;
        }
        let lock = placing
            .locks
            .iter()
            .find(|l| extent.start < l.end && l.start < extent.end);
        if let Some(lock) = lock
            && !matches!(old.kind, Kind::Section { .. })
        {
            // Only the placeholder itself may reach into a lock.
            if !flow || old.kind != Kind::Paragraph || extent.start != lock.start {
                return None;
            }
            if extent.end > lock.end {
                return None;
            }
            let format = placing.format;
            into.push(parent, Kind::Locked { format }, vec![lock.clone()]);
            *placed += 1;
            continue;
        }
        let spans = old
            .spans
            .iter()
            .map(|s| s.start.min(placing.len)..s.end.min(placing.len))
            .collect();
        let new = into.push(parent, old.kind.clone(), spans);
        for (key, value) in &old.attrs {
            into.set_attr(new, key, value);
        }
        copy(from, child, into, new, placing, placed)?;
    }
    Some(())
}

/// The shapes of the blocks that cover exactly `within`, or `None` if no run
/// of blocks starts and ends there.
fn shapes_over(blocks: &[Block], within: Range<usize>) -> Option<impl Iterator<Item = &String>> {
    let mut at = 0;
    let mut first = None;
    for (n, block) in blocks.iter().enumerate() {
        if at == within.start && first.is_none() {
            first = Some(n);
        }
        at += block.text.len();
        if at == within.end
            && let Some(first) = first
        {
            return Some(blocks[first..=n].iter().map(|b| &b.shape));
        }
    }
    None
}

/// Every place `needle` (not empty) starts in `haystack`, in order,
/// overlapping places included.
fn occurrences<'a>(haystack: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    let step = needle.chars().next().map_or(1, char::len_utf8);
    let mut from = 0;
    std::iter::from_fn(move || {
        let found = from + haystack.get(from..)?.find(needle)?;
        from = found + step;
        Some(found)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::Spec;
    use crate::{Enclose, Id, Project, Retype, Session, WriteError};

    /// A toy front end that is unfaithful on request. A blank line is a block
    /// of its own; a line starting `# ` or `- ` starts a block; other lines
    /// join the block above. A block holding one of these words is read badly:
    ///
    /// - `!drop`: the concrete tree loses two of its bytes, which shifts every
    ///   later position;
    /// - `!grow`: it gains two, so later spans can run past the end;
    /// - `!swap`: its first two bytes change places, so lengths agree;
    /// - `!span`: the tree prints back, but the semantic tree is malformed;
    /// - `!cut`: the tree prints back, but a span splits a character;
    /// - `!panic`: reading panics;
    /// - `!apart`: faithful in a text of several blocks that starts with it,
    ///   and a panic anywhere else.
    ///
    /// A block saying `use[d]` has another shape when the text defines `[d]:`.
    struct Flaky;

    impl Embed for Flaky {
        fn format(&self) -> &'static str {
            "toy"
        }

        fn read(&self, source: &str) -> Reading {
            let mut texts: Vec<String> = Vec::new();
            let mut open = false;
            for line in source.split_inclusive('\n') {
                let blank = line.trim().is_empty();
                let starts = line.starts_with("# ") || line.starts_with("- ");
                if open && !blank && !starts {
                    texts.last_mut().unwrap().push_str(line);
                } else {
                    texts.push(line.to_owned());
                }
                open = !blank && !line.starts_with("# ");
            }
            let definitions: String = texts
                .iter()
                .filter(|t| t.starts_with('['))
                .cloned()
                .collect();
            let mut blocks = Vec::new();
            let mut bad_span = false;
            let mut cut = None;
            for text in texts {
                assert!(!text.contains("!panic"), "the toy panics, as asked");
                if text.contains("!apart") {
                    assert!(
                        source.starts_with(&text) && source.len() > text.len(),
                        "the toy panics apart, as asked"
                    );
                }
                let kind = if text.trim().is_empty() {
                    "blank"
                } else if text.starts_with("# ") {
                    "heading"
                } else if text.starts_with('[') {
                    "definition"
                } else if text.contains("use[d]") && definitions.contains("[d]:") {
                    "linked"
                } else {
                    "paragraph"
                };
                let mut printed = text.clone();
                if text.contains("!drop") {
                    printed.replace_range(0..2, "");
                }
                if text.contains("!grow") {
                    printed.insert_str(0, "++");
                }
                if text.contains("!swap") {
                    let mut chars: Vec<char> = printed.chars().collect();
                    chars.swap(0, 1);
                    printed = chars.into_iter().collect();
                }
                bad_span |= text.contains("!span");
                if text.contains("!cut") {
                    cut = Some(blocks.len());
                }
                let shape = format!("{kind}:{printed}");
                blocks.push((
                    kind,
                    Block {
                        text: printed,
                        shape,
                    },
                ));
            }
            // The semantic tree, at the positions the concrete tree reports.
            let mut at = 0;
            let mut placed = Vec::new();
            for (i, (kind, block)) in blocks.iter().enumerate() {
                let span = at..at + block.text.len();
                at = span.end;
                if *kind != "blank" {
                    placed.push((*kind, span, i));
                }
            }
            let len = source.len();
            let mut tree = Tree::new(len);
            let mut section = None;
            for (k, (kind, span, i)) in placed.iter().enumerate() {
                if *kind == "heading" {
                    let end = placed[k + 1..]
                        .iter()
                        .find(|p| p.0 == "heading")
                        .map_or(len.max(span.end), |p| p.1.start);
                    let s = tree.push(
                        tree.root(),
                        Kind::Section { level: 1 },
                        vec![span.start..end],
                    );
                    tree.push(s, Kind::Title, vec![span.clone()]);
                    section = Some(s);
                    continue;
                }
                let parent = section.unwrap_or(tree.root());
                let mut span = span.clone();
                if cut == Some(*i) {
                    span.start += 1;
                }
                let kind = match *kind {
                    "definition" => Kind::Opaque {
                        format: "toy",
                        kind: "DEFINITION".into(),
                    },
                    _ => Kind::Paragraph,
                };
                let id = tree.push(parent, kind, vec![span.clone()]);
                if tree.node(id).kind == Kind::Paragraph
                    && let Some(words) = source.get(span)
                {
                    tree.set_attr(id, "value", words.trim_end());
                }
            }
            if bad_span {
                tree.push(tree.root(), Kind::Paragraph, vec![len..len + 1]);
            }
            Reading {
                tree,
                blocks: blocks.into_iter().map(|(_, b)| b).collect(),
                definitions,
            }
        }

        fn heading_spellings(&self, _: &Tree, _: &str, _: usize, title: &str) -> Vec<String> {
            vec![format!("# {title}\n")]
        }
    }

    /// The locked blocks' text, in order.
    fn locks_in(tree: &Tree, source: &str) -> Vec<String> {
        tree.preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Locked { .. }))
            .map(|n| source[tree.node(n).extent()].to_owned())
            .collect()
    }

    fn locks(source: &str) -> Vec<String> {
        let s = Session::open(Flaky, source.to_owned());
        assert_eq!(s.flush(), source, "an unedited session keeps the source");
        assert_eq!(s.tree().check(source.len()), Ok(()), "{source:?}");
        locks_in(s.tree(), source)
    }

    /// The open paragraphs' text, as their spans cut it from the source.
    fn open_paragraphs(source: &str) -> Vec<String> {
        let tree = Flaky.embed(source);
        tree.preorder()
            .into_iter()
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .map(|n| source[tree.node(n).extent()].trim_end().to_owned())
            .collect()
    }

    #[test]
    fn every_kind_of_failure_locks_its_block_and_leaves_the_rest_open() {
        for fault in ["!drop", "!grow", "!swap"] {
            let source = format!("one\n\ntwo {fault} two\n\nthree\n\nfour\n");
            assert_eq!(locks(&source), [format!("two {fault} two\n")], "{fault}");
            assert_eq!(open_paragraphs(&source), ["one", "three", "four"]);
        }
    }

    #[test]
    fn the_checks_run_when_nothing_panics() {
        // A tree that prints back and is malformed, and one whose span splits
        // a character: neither is used. The block that makes each read apart
        // badly is the one that locks.
        assert_eq!(locks("one\n\n!span\n\nthree\n"), ["!span\n"]);
        assert_eq!(locks("one\n\né !cut\n\nthree\n"), ["é !cut\n"]);
    }

    #[test]
    fn a_locked_block_holds_the_sources_bytes_and_nothing_inside_it() {
        let source = "one\r\n\r\ntwo !swap\r\nmore\r\n\r\nthree\r\n";
        let s = Session::open(Flaky, source.to_owned());
        let lock = s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| matches!(s.tree().node(n).kind, Kind::Locked { .. }))
            .expect("a lock");
        assert_eq!(s.text(s.id(lock)), Ok("two !swap\r\nmore\r\n"));
        assert!(s.tree().node(lock).children.is_empty());
        let rows = s.tree().semantic(source);
        let raw = rows
            .iter()
            .find(|r| matches!(r.1, Kind::Locked { .. }))
            .and_then(|r| r.2.get("raw"));
        assert_eq!(raw.map(String::as_str), Some("two !swap\r\nmore\r\n"));
    }

    #[test]
    fn a_file_without_a_failure_gets_the_front_ends_own_tree() {
        let source = "intro\n\n# A\n\none\n\n[d]: x\n\nuse[d]\n";
        assert_eq!(Flaky.embed(source), Flaky.read(source).tree);
    }

    #[test]
    fn adjacent_failures_make_one_lock_and_separate_ones_two() {
        assert_eq!(
            locks("a\n\n!drop one\n\n\n!swap two\n\nb\n"),
            ["!drop one\n\n\n!swap two\n"]
        );
        let source = "a\n\n!drop one\n\nb\n\nc\n\n!swap two\n\nd\n";
        assert_eq!(locks(source), ["!drop one\n", "!swap two\n"]);
        assert_eq!(open_paragraphs(source), ["a", "b", "c", "d"]);
    }

    #[test]
    fn blocks_that_are_only_shifted_stay_open() {
        for fault in ["!drop", "!grow"] {
            let source = format!("{fault} here\n\nlater\n\n# H\n\nlast\n");
            assert_eq!(locks(&source), [format!("{fault} here\n")], "{fault}");
            assert_eq!(open_paragraphs(&source), ["later", "last"]);
        }
    }

    #[test]
    fn a_failure_at_either_end_of_the_file_locks_to_that_end() {
        assert_eq!(locks("!drop first\n\nb\n"), ["!drop first\n"]);
        assert_eq!(locks("a\n\n!drop last"), ["!drop last"]);
        // With nothing left open it is the whole-file lock, blank lines and all.
        assert_eq!(locks("\n\n!drop only\n\n\n"), ["\n\n!drop only\n\n\n"]);
    }

    #[test]
    fn without_a_safe_boundary_the_whole_file_is_one_lock() {
        let source = "a\n# H\n!drop\n# I\nb\n\n\n";
        assert_eq!(locks(source), [source]);
    }

    #[test]
    fn a_lock_edge_needs_a_blank_line_beside_it() {
        // `# H` starts a block with no blank line, on both sides.
        assert_eq!(
            locks("a\n\nbefore\n# H !drop\nafter\n\nz\n"),
            ["before\n# H !drop\nafter\n"]
        );
    }

    #[test]
    fn no_lock_edge_has_an_indented_line_next() {
        // At the end edge the indented line joins the lock.
        assert_eq!(
            locks("a\n\n!drop\n\n  indented\n\nz\n"),
            ["!drop\n\n  indented\n"]
        );
        // At the start edge the indented first line pulls in what is above.
        assert_eq!(
            locks("a\n\nabove\n\n  !drop\n\nz\n"),
            ["above\n\n  !drop\n"]
        );
    }

    #[test]
    fn no_lock_edge_splits_list_items_apart() {
        assert_eq!(
            locks("a\n\n- one\n\n- !drop\n\n- three\n\nz\n"),
            ["- one\n\n- !drop\n\n- three\n"]
        );
        // An indented line between doesn't hide the item before it.
        assert_eq!(
            locks("a\n\n- one\n  more\n\n- !drop\n\nz\n"),
            ["- one\n  more\n\n- !drop\n"]
        );
        // At the end edge alone: a paragraph above the failing item.
        assert_eq!(
            locks("a\n\n- !drop\n\n- two\n\nz\n"),
            ["- !drop\n\n- two\n"]
        );
        // At the start edge alone: a plain block follows.
        assert_eq!(
            locks("a\n\n- one\n\n- !drop\n\nz\n"),
            ["- one\n\n- !drop\n"]
        );
    }

    #[test]
    fn a_block_under_a_heading_locks_by_itself() {
        let source = "# A\n\none\n\n!swap two\n\nthree\n\n# B\n\nfour\n";
        assert_eq!(locks(source), ["!swap two\n"]);
        let tree = Flaky.embed(source);
        let rows: Vec<(usize, Kind)> = tree.outline().into_iter().map(|(d, k, _)| (d, k)).collect();
        let section = Kind::Section { level: 1 };
        assert_eq!(
            rows,
            [
                (0, Kind::Document),
                (1, section.clone()),
                (2, Kind::Title),
                (2, Kind::Paragraph),
                (2, Kind::Locked { format: "toy" }),
                (2, Kind::Paragraph),
                (1, section),
                (2, Kind::Title),
                (2, Kind::Paragraph),
            ]
        );
    }

    #[test]
    fn a_panic_on_the_document_locks_the_whole_file() {
        let source = "a\n\n!panic\n\nb\n\n";
        assert_eq!(locks(source), [source]);
    }

    #[test]
    fn a_panic_on_a_part_read_apart_does_not_escape() {
        // The whole document reads (and prints back wrong), and some stretches
        // read apart panic.
        let source = "!apart\n\nb\n\n!drop\n\nc\n";
        let found = locks(source);
        assert_eq!(found, ["!drop\n"]);
        let source = "x !drop\n\n!apart\n\nc\n";
        assert_eq!(locks(source), [source]);
    }

    #[test]
    fn a_definition_elsewhere_locks_no_more_than_having_none() {
        let with = "use[d]\n\nb\n\n!drop\n\nc\n\n[d]: x\n";
        let without = "plain\n\nb\n\n!drop\n\nc\n\nlast\n";
        assert_eq!(locks(with), ["!drop\n"]);
        assert_eq!(locks(without), ["!drop\n"]);
        // Even when the definition is in the locked text: here it has no
        // blank line before the failing heading, so both lock.
        assert_eq!(
            locks("use[d]\n\nb\n\n[d]: x\n# !swap\n\nc\n"),
            ["[d]: x\n# !swap\n"]
        );
    }

    #[test]
    fn too_many_failures_to_search_lock_the_whole_file() {
        let source = "ok\n\n!drop here\n\n".repeat(400);
        assert_eq!(locks(&source), [source.as_str()]);
    }

    const WITH_LOCK: &str =
        "intro\n\n# A\n\none two\n\n!swap lock\n\nthree\n\nfour\n\n# B\n\nfive\n";

    /// A session on [`WITH_LOCK`] and the ID of the block whose text starts
    /// with `start` (a section's text starts with its heading).
    fn with_lock() -> Session<Flaky> {
        Session::open(Flaky, WITH_LOCK.to_owned())
    }

    fn block(s: &Session<Flaky>, start: &str) -> Id {
        let node = s
            .tree()
            .preorder()
            .into_iter()
            .skip(1)
            .find(|&n| s.flush()[s.tree().node(n).extent()].starts_with(start))
            .unwrap_or_else(|| panic!("no block starting {start:?}"));
        s.id(node)
    }

    struct NoProject;

    impl Project for NoProject {
        fn format(&self) -> &'static str {
            "toy"
        }
        fn project(&self, _: &Tree, _: &str) -> String {
            "new\n".to_owned()
        }
    }

    /// Run `write`, which must be refused as naming a lock and change nothing.
    fn refused(name: &str, write: impl FnOnce(&mut Session<Flaky>) -> Result<(), WriteError>) {
        let mut s = with_lock();
        let before = s.tree().outline();
        let ids: Vec<Id> = s.tree().preorder().into_iter().map(|n| s.id(n)).collect();
        let got = write(&mut s);
        assert!(matches!(got, Err(WriteError::Locked(_))), "{name}: {got:?}");
        assert_eq!(s.flush(), WITH_LOCK, "{name}");
        assert_eq!(s.tree().outline(), before, "{name}");
        let after: Vec<Id> = s.tree().preorder().into_iter().map(|n| s.id(n)).collect();
        assert_eq!(after, ids, "{name}");
    }

    #[test]
    fn every_write_on_or_into_a_lock_is_refused() {
        let lock = |s: &Session<Flaky>| block(s, "!swap");
        let doc = |s: &Session<Flaky>| s.id(s.tree().root());
        refused("replace", |s| s.replace(lock(s), "x\n"));
        refused("delete", |s| s.delete(lock(s)));
        refused("move_block", |s| {
            let (l, d) = (lock(s), doc(s));
            s.move_block(l, d, 0)
        });
        refused("move_block into", |s| {
            let (l, p) = (lock(s), block(s, "four"));
            s.move_block(p, l, 0)
        });
        refused("insert_source", |s| {
            s.insert_source(lock(s), 0, "x").map(drop)
        });
        refused("insert_node", |s| {
            s.insert_node(lock(s), 0, &Spec::paragraph("new"), &NoProject)
                .map(drop)
        });
        refused("insert_section", |s| {
            s.insert_section(lock(s), 0, "T").map(drop)
        });
        refused("split", |s| s.split(lock(s), 2).map(drop));
        refused("merge first", |s| {
            let (l, n) = (lock(s), block(s, "three"));
            s.merge(l, n)
        });
        refused("merge second", |s| {
            let (p, l) = (block(s, "one"), lock(s));
            s.merge(p, l)
        });
        refused("retype", |s| {
            s.retype(lock(s), Retype::Heading { level: 1 }).map(drop)
        });
        refused("shift_heading", |s| s.shift_heading(lock(s), 1));
        refused("dissolve", |s| s.dissolve(lock(s)));
        for with in [Enclose::Quote, Enclose::Item, Enclose::List] {
            refused("enclose", |s| s.enclose(&[lock(s)], with).map(drop));
            refused("enclose beside", |s| {
                let ids = [block(s, "one"), lock(s)];
                s.enclose(&ids, with).map(drop)
            });
        }
        refused("enclose_section", |s| {
            let ids = [lock(s), block(s, "three"), block(s, "four")];
            s.enclose_section(&ids, "T").map(drop)
        });
        refused("nest_item", |s| s.nest_item(lock(s)));
        refused("unnest_item", |s| s.unnest_item(lock(s)));
        refused("section_in", |s| s.section_in(lock(s)));
        refused("section_out", |s| s.section_out(lock(s)));
    }

    #[test]
    fn a_section_holding_a_lock_is_not_moved_or_deleted() {
        let a = |s: &Session<Flaky>| block(s, "# A");
        refused("delete", |s| s.delete(a(s)));
        refused("move_block", |s| {
            let (a, d) = (a(s), s.id(s.tree().root()));
            s.move_block(a, d, 2)
        });
        refused("section_in", |s| s.section_in(a(s)));
        refused("section_out", |s| s.section_out(a(s)));
    }

    #[test]
    fn writes_elsewhere_still_work_and_leave_the_lock_alone() {
        let check = |s: &Session<Flaky>| {
            assert_eq!(
                locks_in(s.tree(), s.flush()),
                ["!swap lock\n"],
                "{:?}",
                s.flush()
            );
        };
        let mut s = with_lock();
        let (three, lock) = (block(&s, "three"), block(&s, "!swap"));
        s.delete(three).unwrap();
        check(&s);
        assert!(!s.flush().contains("three"));
        assert_eq!(s.text(lock), Ok("!swap lock\n"));

        let mut s = with_lock();
        let (a, lock) = (block(&s, "# A"), block(&s, "!swap"));
        s.insert_source(a, 2, "new").unwrap();
        check(&s);
        assert!(s.node(lock).is_some());
    }

    #[test]
    fn a_trial_or_a_piece_that_fails_the_checks_is_discarded() {
        for piece in ["!drop", "!panic", "!swap more"] {
            for source in ["a\n\nb\n", WITH_LOCK] {
                let mut s = Session::open(Flaky, source.to_owned());
                let root = s.id(s.tree().root());
                let got = s.insert_source(root, 1, piece);
                assert_eq!(got, Err(WriteError::Inexpressible(root)), "{piece}");
                assert_eq!(s.flush(), source);
            }
        }
        // A candidate text, not only a piece: the split's second half reads
        // alone, and the text with it in place does not.
        let mut s = Session::open(Flaky, "a !apart\n".to_owned() + "\nb\n");
        let a = block(&s, "a");
        let before = s.flush().to_owned();
        assert_eq!(s.split(a, 2), Err(WriteError::Inexpressible(a)));
        assert_eq!(s.flush(), before);
    }

    #[test]
    fn replacing_the_whole_document_repairs_a_lock_or_makes_one() {
        let mut s = with_lock();
        let root = s.id(s.tree().root());
        s.replace(root, &WITH_LOCK.replace("!swap", "fixed"))
            .unwrap();
        assert_eq!(locks_in(s.tree(), s.flush()), Vec::<String>::new());
        let root = s.id(s.tree().root());
        s.replace(root, "a\n\n!panic\n").unwrap();
        assert_eq!(s.flush(), "a\n\n!panic\n");
        assert_eq!(locks_in(s.tree(), s.flush()), ["a\n\n!panic\n"]);
    }
}
