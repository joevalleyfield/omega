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

/// The UTF-8 byte order mark, which some editors put at the start of a file.
/// It is no part of the markup (README, "Byte order mark"): the front end reads
/// what follows it, and the positions move past it.
pub(crate) const BYTE_ORDER_MARK: &str = "\u{feff}";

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

/// What the checks found wrong with a locked block's text (README, "Cause
/// codes"; the set is proposed). It names a symptom, not why a parser did it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cause {
    /// The concrete syntax tree, printed, differs from the text.
    PrintBack,
    /// The tree prints back, and the semantic tree is not well formed.
    TreeShape,
    /// A position the tree reports falls inside a character.
    SplitCharacter,
    /// The parser panicked.
    ParserPanic,
    /// The text passes the checks read on its own, and could not be confirmed
    /// to read the same way in the whole file.
    Unconfirmed,
}

impl Cause {
    /// The cause's code. Proposed: it may change until the set is accepted.
    pub fn code(self) -> &'static str {
        match self {
            Cause::PrintBack => "lock-print-back",
            Cause::TreeShape => "lock-tree-shape",
            Cause::SplitCharacter => "lock-split-character",
            Cause::ParserPanic => "lock-parser-panic",
            Cause::Unconfirmed => "lock-unconfirmed",
        }
    }
}

/// Why one locked block is there, as far as the checks can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Diagnosis {
    pub cause: Cause,
    /// The byte of the source where a mismatch first appears, if that is
    /// known. Where it appears need not be where its cause lies.
    pub mismatch: Option<usize>,
}

impl Diagnosis {
    fn new(cause: Cause, mismatch: Option<usize>) -> Self {
        Self { cause, mismatch }
    }
}

/// The byte of `source` where the texts `printed`, joined, first differ from
/// it (the start of the character it is in), or `None` if they are `source`.
fn first_difference<'a>(printed: impl IntoIterator<Item = &'a str>, source: &str) -> Option<usize> {
    let mut at = 0;
    for text in printed {
        let rest = &source[at..];
        if !rest.starts_with(text) {
            let mut same = text
                .bytes()
                .zip(rest.bytes())
                .take_while(|(a, b)| a == b)
                .count();
            while !rest.is_char_boundary(same) {
                same -= 1;
            }
            return Some(at + same);
        }
        at += text.len();
    }
    (at < source.len()).then_some(at)
}

/// The checks, in order: the concrete tree prints back as `source`, the
/// semantic tree is well formed ([`Tree::check_reading`]), and every span
/// begins and ends between characters. The first that fails, if one does.
fn failure(reading: &Reading, source: &str) -> Option<Diagnosis> {
    let printed = reading.blocks.iter().map(|b| b.text.as_str());
    if let Some(at) = first_difference(printed, source) {
        return Some(Diagnosis::new(Cause::PrintBack, Some(at)));
    }
    let tree = &reading.tree;
    if tree.check_reading(source.len()).is_err() {
        return Some(Diagnosis::new(Cause::TreeShape, None));
    }
    let split = tree
        .preorder()
        .into_iter()
        .flat_map(|n| tree.node(n).spans.iter().flat_map(|s| [s.start, s.end]))
        .filter(|&at| !source.is_char_boundary(at))
        .min();
    split.map(|mut at| {
        while !source.is_char_boundary(at) {
            at -= 1;
        }
        Diagnosis::new(Cause::SplitCharacter, Some(at))
    })
}

fn faithful(reading: &Reading, source: &str) -> bool {
    failure(reading, source).is_none()
}

/// The cause of each of `locks`, the extents of the locked blocks that reading
/// `source` gives (README, "Cause codes").
pub(crate) fn diagnose<E: Embed + ?Sized>(
    embedder: &E,
    source: &str,
    locks: &[Range<usize>],
) -> Vec<Diagnosis> {
    if let Some(rest) = source.strip_prefix(BYTE_ORDER_MARK) {
        let len = BYTE_ORDER_MARK.len();
        let locks: Vec<Range<usize>> = locks
            .iter()
            .map(|l| l.start.saturating_sub(len)..l.end.saturating_sub(len))
            .collect();
        let mut found = diagnose(embedder, rest, &locks);
        for diagnosis in &mut found {
            diagnosis.mismatch = diagnosis.mismatch.map(|at| at + len);
        }
        return found;
    }
    if locks.is_empty() {
        return Vec::new();
    }
    let panicked = Diagnosis::new(Cause::ParserPanic, None);
    let Some(reading) = attempt(embedder, source) else {
        return vec![panicked; locks.len()];
    };
    let whole = failure(&reading, source);
    locks
        .iter()
        .map(|lock| {
            let inside = |at: usize| (lock.start..=lock.end).contains(&at);
            if let Some(found) = whole
                && found.mismatch.is_some_and(inside)
            {
                return found;
            }
            // The lock's text on its own, placed as the search places it.
            let lead = if lock.start > 0 { LEAD } else { "" };
            let apart = format!("{lead}{}", &source[lock.clone()]);
            let Some(reading) = attempt(embedder, &apart) else {
                return panicked;
            };
            if let Some(found) = failure(&reading, &apart) {
                let mismatch = found
                    .mismatch
                    .and_then(|at| at.checked_sub(lead.len()))
                    .map(|at| lock.start + at);
                return Diagnosis::new(found.cause, mismatch);
            }
            match whole {
                Some(found) if locks.len() == 1 && found.mismatch.is_none() => found,
                _ => Diagnosis::new(Cause::Unconfirmed, None),
            }
        })
        .collect()
}

/// The tree of `source` if the front end reads all of it faithfully.
pub(crate) fn strict<E: Embed + ?Sized>(embedder: &E, source: &str) -> Option<Tree> {
    if let Some(rest) = source.strip_prefix(BYTE_ORDER_MARK) {
        return strict(embedder, rest).map(shifted);
    }
    attempt(embedder, source)
        .filter(|r| faithful(r, source))
        .map(|r| r.tree)
}

/// [`Embed::embed`].
pub(crate) fn open<E: Embed + ?Sized>(embedder: &E, source: &str) -> Tree {
    if let Some(rest) = source.strip_prefix(BYTE_ORDER_MARK) {
        return shifted(open(embedder, rest));
    }
    trial(embedder, source).unwrap_or_else(|| only_lock(embedder.format(), source, 0..source.len()))
}

/// [`open`] for a text that a write is only trying: `None` if reading it
/// panicked, so that it is discarded instead of locked whole.
pub(crate) fn trial<E: Embed + ?Sized>(embedder: &E, source: &str) -> Option<Tree> {
    if let Some(rest) = source.strip_prefix(BYTE_ORDER_MARK) {
        return trial(embedder, rest).map(shifted);
    }
    let reading = attempt(embedder, source)?;
    if faithful(&reading, source) {
        return Some(reading.tree);
    }
    let tree = Search::new(embedder, source, &reading).tree();
    Some(tree.unwrap_or_else(|| {
        let extent = content(source);
        only_lock(embedder.format(), source, extent)
    }))
}

/// `tree`, read from the text after a byte order mark, as a tree of the file.
fn shifted(mut tree: Tree) -> Tree {
    tree.shift(BYTE_ORDER_MARK.len());
    tree
}

/// A document whose one block is a lock over `extent`.
fn only_lock(format: &'static str, source: &str, extent: Range<usize>) -> Tree {
    let mut tree = Tree::new(source.len());
    let root = tree.root();
    tree.push(root, Kind::Locked { format }, vec![extent]);
    tree
}

/// From the start of the first line of `source` that isn't blank to the end of
/// the last one; all of it if every line is blank.
fn content(source: &str) -> Range<usize> {
    let mut found: Option<Range<usize>> = None;
    let mut at = 0;
    for line in source.split_inclusive('\n') {
        let start = at;
        at += line.len();
        if !blank(line) {
            found = Some(found.map_or(start, |f| f.start)..at);
        }
    }
    found.unwrap_or(0..source.len())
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
        tree.set_heading_names(from.heading_names().to_vec());
        tree.set_substitutions(from.substitutions().to_vec());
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
    use crate::canon::{Canon, HeadingSpellings};
    use crate::spec::Spec;
    use crate::{Enclose, Id, Project, Retype, Session, WriteError, laws};

    /// The level of the heading `line` is, if it is one: `#`s and a space.
    fn level(line: &str) -> Option<usize> {
        let n = line.len() - line.trim_start_matches('#').len();
        (n > 0 && line[n..].starts_with(' ')).then_some(n)
    }

    /// A toy front end that is unfaithful on request. A blank line is a block
    /// of its own; a heading (`#`s and a space, as many as its level) or a
    /// line starting `- ` or `> ` starts a block; other lines join the block
    /// above. `> ` makes a quote around one paragraph. A block holding one of
    /// these words is read badly:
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
                let starts =
                    level(line).is_some() || line.starts_with("- ") || line.starts_with("> ");
                if open && !blank && !starts {
                    texts.last_mut().unwrap().push_str(line);
                } else {
                    texts.push(line.to_owned());
                }
                open = !blank && level(line).is_none();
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
                } else if level(&text).is_some() {
                    "heading"
                } else if text.starts_with("> ") {
                    "quote"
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
            // The open sections and their levels, innermost last.
            let mut open: Vec<(usize, NodeId)> = Vec::new();
            for (k, (kind, span, i)) in placed.iter().enumerate() {
                if *kind == "heading" {
                    // The level as the source has it: the printed text may be
                    // damaged.
                    let own = level(&source[span.start.min(len)..]).unwrap_or(1);
                    while open.last().is_some_and(|&(l, _)| l >= own) {
                        open.pop();
                    }
                    let end = placed[k + 1..]
                        .iter()
                        .find(|p| {
                            p.0 == "heading"
                                && level(&source[p.1.start.min(len)..]).unwrap_or(1) <= own
                        })
                        .map_or(len.max(span.end), |p| p.1.start);
                    let parent = open.last().map_or(tree.root(), |&(_, n)| n);
                    let s = tree.push(parent, Kind::Section { level: own }, vec![span.start..end]);
                    let title = tree.push(s, Kind::Title, vec![span.clone()]);
                    if let Some(line) = source.get(span.clone()) {
                        let words = line.trim_start_matches('#').trim();
                        if !words.is_empty() {
                            let from = span.start + line.find(words).unwrap_or(0);
                            let run = tree.push(title, Kind::Text, vec![from..from + words.len()]);
                            tree.set_attr(run, "value", words);
                        }
                    }
                    open.push((own, s));
                    continue;
                }
                let parent = open.last().map_or(tree.root(), |&(_, n)| n);
                let mut span = span.clone();
                if cut == Some(*i) {
                    span.start += 1;
                }
                let kind = match *kind {
                    "definition" => Kind::Opaque {
                        format: "toy",
                        kind: "DEFINITION".into(),
                    },
                    "quote" => Kind::BlockQuote,
                    _ => Kind::Paragraph,
                };
                let id = tree.push(parent, kind, vec![span.clone()]);
                if tree.node(id).kind == Kind::BlockQuote {
                    let inner = span.start + 2..span.end;
                    let paragraph = tree.push(id, Kind::Paragraph, vec![inner.clone()]);
                    if let Some(words) = source.get(inner) {
                        tree.set_attr(paragraph, "value", words.trim_end());
                    }
                }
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

        fn heading_spellings(
            &self,
            _: &Tree,
            _: &str,
            level: usize,
            title: &str,
            _: &Canon,
        ) -> HeadingSpellings {
            HeadingSpellings::plain(vec![format!("{} {title}\n", "#".repeat(level))])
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
        // With nothing left open, the blank lines around it still stay out.
        assert_eq!(locks("\n\n!drop only\n\n\n"), ["!drop only\n"]);
        assert_eq!(locks("\r\n!drop only\r\n\r\n"), ["!drop only\r\n"]);
    }

    #[test]
    fn without_a_safe_boundary_the_whole_file_is_one_lock() {
        let source = "\na\n# H\n!drop\n# I\nb\n\n\n";
        assert_eq!(locks(source), ["a\n# H\n!drop\n# I\nb\n"]);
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
                (3, Kind::Text),
                (2, Kind::Paragraph),
                (2, Kind::Locked { format: "toy" }),
                (2, Kind::Paragraph),
                (1, section),
                (2, Kind::Title),
                (3, Kind::Text),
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
        assert_eq!(locks(&source), [source.strip_suffix('\n').unwrap()]);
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

    // Slice 2: writes (`tasks/closed/261126-locked-blocks.md`).

    fn open(source: &str) -> Session<Flaky> {
        Session::open(Flaky, source.to_owned())
    }

    fn root<E: Embed>(s: &Session<E>) -> Id {
        s.id(s.tree().root())
    }

    /// The one locked block's ID.
    fn lock_id<E: Embed>(s: &Session<E>) -> Id {
        let found: Vec<NodeId> = s
            .tree()
            .preorder()
            .into_iter()
            .filter(|&n| matches!(s.tree().node(n).kind, Kind::Locked { .. }))
            .collect();
        assert_eq!(found.len(), 1, "{:?}", s.flush());
        s.id(found[0])
    }

    /// The document is `text`, its locks hold `locked`, and its tree is what a
    /// fresh reading of the text gives.
    fn now<E: Embed>(s: &Session<E>, text: &str, locked: &[&str]) {
        assert_eq!(s.flush(), text);
        assert_eq!(locks_in(s.tree(), s.flush()), locked, "{text:?}");
        assert_eq!(
            s.tree().outline(),
            s.embedder().embed(s.flush()).outline(),
            "{text:?}"
        );
    }

    /// `write` is refused with `Inexpressible` and changes nothing.
    fn cannot<E: Embed, T: std::fmt::Debug>(
        s: &mut Session<E>,
        what: &str,
        write: impl FnOnce(&mut Session<E>) -> Result<T, WriteError>,
    ) {
        let (text, tree) = (s.flush().to_owned(), s.tree().clone());
        let ids: Vec<Id> = s.tree().preorder().into_iter().map(|n| s.id(n)).collect();
        let got = write(s);
        assert!(
            matches!(got, Err(WriteError::Inexpressible(_))),
            "{what}: {got:?}"
        );
        assert_eq!(s.flush(), text, "{what}");
        assert_eq!(s.tree(), &tree, "{what}");
        let after: Vec<Id> = s.tree().preorder().into_iter().map(|n| s.id(n)).collect();
        assert_eq!(after, ids, "{what}");
    }

    #[test]
    fn a_text_edit_that_makes_a_failing_shape_is_accepted_and_locks() {
        let mut s = open("a\n\nb\n\nc\n");
        let (a, b) = (block(&s, "a"), block(&s, "b"));
        s.replace(b, "!swap b\n").unwrap();
        now(&s, "a\n\n!swap b\n\nc\n", &["!swap b\n"]);
        assert_eq!(open_paragraphs(s.flush()), ["a", "c"]);
        assert_eq!(s.node(b), None, "the paragraph is gone");
        assert_eq!(s.text(a), Ok("a\n"));
        // Beside a lock that is there already.
        let mut s = with_lock();
        let four = block(&s, "four");
        s.replace(four, "!drop four\n").unwrap();
        now(
            &s,
            &WITH_LOCK.replace("four", "!drop four"),
            &["!swap lock\n", "!drop four\n"],
        );
        // A text the front end panics on locks the whole file.
        let mut s = open("a\n\nb\n");
        let b = block(&s, "b");
        s.replace(b, "!panic\n").unwrap();
        now(&s, "a\n\n!panic\n", &["a\n\n!panic\n"]);
    }

    #[test]
    fn editing_a_locked_blocks_raw_text_unlocks_it_once_it_passes() {
        let mut s = with_lock();
        let lock = lock_id(&s);
        // Still failing: it stays locked under the same ID.
        s.replace(lock, "!drop still\nlocked\n").unwrap();
        now(
            &s,
            &WITH_LOCK.replace("!swap lock\n", "!drop still\nlocked\n"),
            &["!drop still\nlocked\n"],
        );
        assert_eq!(s.text(lock), Ok("!drop still\nlocked\n"));
        // Passing: it unlocks with no other action.
        s.replace(lock, "fixed\n").unwrap();
        now(&s, &WITH_LOCK.replace("!swap lock", "fixed"), &[]);
        assert_eq!(s.node(lock), None, "the locked block is gone");
        let fixed = block(&s, "fixed");
        s.split(fixed, 2).unwrap();

        // Part of the new text may still fail; that part locks, as a new block.
        let mut s = with_lock();
        let lock = lock_id(&s);
        s.replace(lock, "mended\n\n!drop rest\n").unwrap();
        now(
            &s,
            &WITH_LOCK.replace("!swap lock\n", "mended\n\n!drop rest\n"),
            &["!drop rest\n"],
        );
        assert_eq!(s.node(lock), None);

        // One of two locks is repaired and the other stays.
        let mut s = open("a\n\n!drop one\n\nb\n\nc\n\n!swap two\n\nd\n");
        let two = block(&s, "!swap");
        s.replace(block(&s, "!drop"), "one\n").unwrap();
        now(
            &s,
            "a\n\none\n\nb\n\nc\n\n!swap two\n\nd\n",
            &["!swap two\n"],
        );
        assert_eq!(s.text(two), Ok("!swap two\n"));

        // Whole-file locks, from a failed reading and from a panic.
        for source in ["\n\n!drop only\n\n", "a\n\n!panic\n"] {
            let mut s = open(source);
            let lock = lock_id(&s);
            let expected = source.replace(s.text(lock).unwrap(), "a\n\nb\n");
            s.replace(lock, "a\n\nb\n").unwrap();
            now(&s, &expected, &[]);
        }
    }

    /// [`Flaky`], also failing on any text `on` picks: the way to make a
    /// write's candidate texts fail. `hits` counts the readings that did.
    struct Trap {
        on: fn(&str) -> bool,
        panics: bool,
        hits: std::cell::Cell<usize>,
    }

    impl Embed for Trap {
        fn format(&self) -> &'static str {
            "toy"
        }

        fn read(&self, source: &str) -> Reading {
            if !(self.on)(source) {
                return Flaky.read(source);
            }
            self.hits.set(self.hits.get() + 1);
            assert!(!self.panics, "the trap panics, as asked");
            let mut reading = Flaky.read(source);
            reading.blocks.pop();
            reading
        }

        fn heading_spellings(
            &self,
            t: &Tree,
            s: &str,
            level: usize,
            title: &str,
            canon: &Canon,
        ) -> HeadingSpellings {
            Flaky.heading_spellings(t, s, level, title, canon)
        }
    }

    fn trapped(source: &str, on: fn(&str) -> bool, panics: bool) -> Session<Trap> {
        let trap = Trap {
            on,
            panics,
            hits: Default::default(),
        };
        let s = Session::open(trap, source.to_owned());
        assert_eq!(s.embedder().hits.get(), 0, "the source itself reads");
        s
    }

    fn block_in<E: Embed>(s: &Session<E>, start: &str) -> Id {
        let node = s
            .tree()
            .preorder()
            .into_iter()
            .skip(1)
            .find(|&n| s.flush()[s.tree().node(n).extent()].starts_with(start))
            .unwrap_or_else(|| panic!("no block starting {start:?}"));
        s.id(node)
    }

    #[test]
    fn a_failing_trial_text_is_discarded_and_the_next_candidate_tried() {
        // Deleting `b` first tries the text that keeps two blank lines.
        let two_blank: fn(&str) -> bool = |s| s.contains("a\n\n\nc");
        for panics in [true, false] {
            for tail in ["", "\n!swap x\n\nd\n"] {
                let source = format!("a\n\n\nb\n\nc\n{tail}");
                let locked: &[&str] = if tail.is_empty() { &[] } else { &["!swap x\n"] };
                let mut s = trapped(&source, two_blank, panics);
                let b = block_in(&s, "b");
                s.delete(b).unwrap();
                assert!(s.embedder().hits.get() > 0, "the first candidate was tried");
                now(&s, &format!("a\n\nc\n{tail}"), locked);
            }
        }
    }

    #[test]
    fn a_write_whose_every_trial_text_fails_is_refused_and_locks_nothing() {
        // Every text with `b` deleted, and nothing else the open reads.
        let without_b: fn(&str) -> bool =
            |s| s.contains("a\n") && s.contains("c\n") && !s.contains('b');
        for panics in [true, false] {
            for tail in ["", "\n!swap x\n\nd\n"] {
                let mut s = trapped(&format!("a\n\nb\n\nc\n{tail}"), without_b, panics);
                cannot(&mut s, "delete", |s| s.delete(block_in(s, "b")));
                assert!(s.embedder().hits.get() > 0);
            }
        }
    }

    /// A write that expects a lock reads its trial through the checks, which
    /// lock a text that panics. Such a trial is still discarded, even where
    /// the whole-file lock it would give is what the write expects.
    #[test]
    fn a_trial_text_that_panics_is_discarded_even_if_a_whole_file_lock_is_expected() {
        // Every text without `after` panics, and so would be locked whole:
        // for the first candidate, the very lock the delete expects.
        let source = "!drop only\n\nafter\n";
        let mut s = trapped(source, |s| !s.contains("after"), true);
        assert_eq!(locks_in(s.tree(), source), ["!drop only\n"]);
        cannot(&mut s, "delete", |s| s.delete(block_in(s, "after")));
        assert!(s.embedder().hits.get() > 0, "a candidate was read");
    }

    /// Each write here promises a structure that only a failing text could
    /// give.
    #[test]
    fn a_write_that_cannot_produce_its_structure_is_refused() {
        // A real move: `!apart` reads only at the start of the file.
        let mut s = open("!apart\n\nb\n\nc\n");
        cannot(&mut s, "move before", |s| {
            let (c, d) = (block(s, "c"), root(s));
            s.move_block(c, d, 0)
        });
        cannot(&mut s, "move away", |s| {
            let (a, d) = (block(s, "!apart"), root(s));
            s.move_block(a, d, 2)
        });
        const SOURCE: &str = "one two\n\nthree\n\nfour\n\n!swap x\n\nlast\n";
        for panics in [true, false] {
            let refuse =
                |what: &str,
                 on: fn(&str) -> bool,
                 write: &dyn Fn(&mut Session<Trap>) -> Result<(), WriteError>| {
                    let mut s = trapped(SOURCE, on, panics);
                    cannot(&mut s, what, |s| write(s));
                    assert!(s.embedder().hits.get() > 0, "{what}: nothing was tried");
                };
            refuse("move", |s| s.starts_with("three"), &|s| {
                let (t, d) = (block_in(s, "three"), root(s));
                s.move_block(t, d, 0)
            });
            refuse("split", |s| s.contains("one\n\ntwo"), &|s| {
                s.split(block_in(s, "one"), 3).map(drop)
            });
            refuse("merge", |s| s.contains("three\nfour"), &|s| {
                let (a, b) = (block_in(s, "three"), block_in(s, "four"));
                s.merge(a, b)
            });
            refuse("insert", |s| s.contains("new\n\nthree"), &|s| {
                s.insert_source(root(s), 1, "new").map(drop)
            });
            refuse("retype", |s| s.contains("# three"), &|s| {
                let t = block_in(s, "three");
                s.retype(t, Retype::Heading { level: 1 }).map(drop)
            });
            refuse("enclose_section", |s| s.contains("# T"), &|s| {
                let ids = [block_in(s, "last")];
                s.enclose_section(&ids, "T").map(drop)
            });
            refuse("insert_section", |s| s.contains("# T"), &|s| {
                s.insert_section(root(s), 5, "T").map(drop)
            });
        }
    }

    #[test]
    fn a_locked_block_moves_whole_among_the_documents_and_sections_blocks() {
        let moved = |parent: &str, index: usize, text: &str| {
            let mut s = with_lock();
            let lock = lock_id(&s);
            let into = if parent.is_empty() {
                root(&s)
            } else {
                block(&s, parent)
            };
            s.move_block(lock, into, index)
                .unwrap_or_else(|e| panic!("to {index} of {parent:?}: {e:?}"));
            now(&s, text, &["!swap lock\n"]);
            assert_eq!(s.text(lock), Ok("!swap lock\n"), "it keeps its ID");
        };
        // Within its section, under another heading, and out of every section.
        moved(
            "# A",
            1,
            "intro\n\n# A\n\n!swap lock\n\none two\n\nthree\n\nfour\n\n# B\n\nfive\n",
        );
        moved(
            "# A",
            4,
            "intro\n\n# A\n\none two\n\nthree\n\nfour\n\n!swap lock\n\n# B\n\nfive\n",
        );
        moved(
            "# B",
            1,
            "intro\n\n# A\n\none two\n\nthree\n\nfour\n\n# B\n\n!swap lock\n\nfive\n",
        );
        moved(
            "# B",
            2,
            "intro\n\n# A\n\none two\n\nthree\n\nfour\n\n# B\n\nfive\n\n!swap lock\n",
        );
        moved(
            "",
            1,
            "intro\n\n!swap lock\n\n# A\n\none two\n\nthree\n\nfour\n\n# B\n\nfive\n",
        );
        moved(
            "",
            0,
            "!swap lock\n\nintro\n\n# A\n\none two\n\nthree\n\nfour\n\n# B\n\nfive\n",
        );

        // A stretch of several blocks, with CRLF and trailing spaces.
        let source = "a\r\n\r\n!drop one  \r\n\r\n\r\n!swap two\r\n\r\nb\r\n\r\nc\r\n";
        let mut s = open(source);
        let lock = lock_id(&s);
        let bytes = "!drop one  \r\n\r\n\r\n!swap two\r\n";
        assert_eq!(s.text(lock), Ok(bytes));
        s.move_block(lock, root(&s), 2).unwrap();
        assert_eq!(s.text(lock), Ok(bytes));
        assert_eq!(locks_in(s.tree(), s.flush()), [bytes]);
    }

    #[test]
    fn a_locked_block_does_not_move_into_a_quote() {
        let source = "> q\n\n!swap lock\n\nz\n\n# H\n\n> r\n\n!drop tail\n";
        let mut s = open(source);
        let (quote, lock) = (block(&s, "> q"), block(&s, "!swap"));
        for index in [0, 1] {
            assert_eq!(
                s.move_block(lock, quote, index),
                Err(WriteError::Locked(lock))
            );
        }
        // Nor does a section that carries one.
        let h = block(&s, "# H");
        assert_eq!(s.move_block(h, quote, 1), Err(WriteError::Locked(h)));
        assert_eq!(s.flush(), source);
    }

    const A: &str = "# A\n\none two\n\n!swap lock\n\nthree\n\nfour\n";

    #[test]
    fn moving_a_section_carries_its_locked_blocks() {
        let locked: &[&str] = &["!swap lock\n"];
        let mut s = with_lock();
        let (a, lock) = (block(&s, "# A"), lock_id(&s));
        s.move_block(a, root(&s), 2).unwrap();
        now(&s, &format!("intro\n\n# B\n\nfive\n\n{A}"), locked);
        assert_eq!(s.text(lock), Ok("!swap lock\n"));
        // And back. (A blank line stays at the end, as after any section
        // moved off it.)
        s.move_block(a, root(&s), 1).unwrap();
        now(&s, &format!("{WITH_LOCK}\n"), locked);

        // Into another section, taking a deeper level, and out again.
        let inside = format!("intro\n\n# B\n\nfive\n\n#{A}");
        let mut s = with_lock();
        let (a, lock) = (block(&s, "# A"), lock_id(&s));
        s.section_in(a).unwrap();
        now(&s, &inside, locked);
        assert_eq!(s.text(lock), Ok("!swap lock\n"));
        s.section_out(a).unwrap();
        now(&s, &format!("{WITH_LOCK}\n"), locked);

        let mut s = with_lock();
        let (a, b) = (block(&s, "# A"), block(&s, "# B"));
        s.move_block(a, b, 2).unwrap();
        now(&s, &inside, locked);
        s.move_block(a, root(&s), 1).unwrap();
        now(&s, WITH_LOCK, locked);

        let mut s = with_lock();
        let a = block(&s, "# A");
        s.delete(a).unwrap();
        now(&s, "intro\n\n# B\n\nfive\n", &[]);
    }

    type SectionWrite = fn(&mut Session<Flaky>, Id) -> Result<(), WriteError>;

    #[test]
    fn a_section_ending_in_a_lock_keeps_the_locks_last_bytes() {
        // Trailing spaces and CRLF are inside the lock's bytes.
        let source = "# A\r\n\r\n!swap lock  \r\n\r\n# B\r\n\r\nb\r\n";
        let bytes = "!swap lock  \r\n";
        let writes: [SectionWrite; 3] = [
            |s, a| s.move_block(a, root(s), 1),
            |s, a| s.section_in(a),
            |s, a| {
                let b = block(s, "# B");
                s.move_block(a, b, 2)
            },
        ];
        for write in writes {
            let mut s = open(source);
            let a = block(&s, "# A");
            write(&mut s, a).unwrap();
            assert_eq!(locks_in(s.tree(), s.flush()), [bytes], "{:?}", s.flush());
        }
    }

    /// The tentative rule: a heading inside a lock isn't one, so what follows
    /// stays in the section before it and travels with that section.
    #[test]
    fn a_section_carries_a_locked_heading_and_the_blocks_after_it() {
        let a = "# A\n\none\n\n# H !swap\n\ntwo\n";
        let source = format!("{a}\n# B\n\nthree\n");
        let mut s = open(&source);
        let id = block(&s, "# A");
        s.move_block(id, root(&s), 1).unwrap();
        now(&s, &format!("# B\n\nthree\n\n{a}"), &["# H !swap\n"]);
        // Deeper: the heading Ω reads changes level, the locked one doesn't.
        let mut s = open(&source);
        let id = block(&s, "# A");
        s.section_in(id).unwrap();
        now(&s, &format!("# B\n\nthree\n\n#{a}"), &["# H !swap\n"]);
        let mut s = open(&source);
        s.delete(block(&s, "# A")).unwrap();
        now(&s, "# B\n\nthree\n", &[]);
    }

    #[test]
    fn deleting_a_locked_block_removes_the_whole_stretch() {
        let two = "!drop one\n\n\n!swap two\n";
        for (source, rest) in [
            (format!("a\n\n{two}\nb\n"), "a\n\nb\n"),
            (format!("{two}\nb\n\nc\n"), "b\n\nc\n"),
            (format!("a\n\nb\n\n{two}"), "a\n\nb\n"),
            (two.to_owned(), ""),
            (format!("\n\n{two}\n\n"), ""),
        ] {
            let mut s = open(&source);
            let lock = lock_id(&s);
            s.delete(lock)
                .unwrap_or_else(|e| panic!("{source:?}: {e:?}"));
            now(&s, rest, &[]);
            assert_eq!(s.node(lock), None);
        }
        let mut s = open("a\n\n!panic\n");
        s.delete(lock_id(&s)).unwrap();
        now(&s, "", &[]);
    }

    #[test]
    fn a_move_or_delete_that_would_widen_a_lock_is_refused() {
        // The only open block between two locks: they would become one.
        let mut s = open("a\n\n!drop one\n\nb\n\n!swap two\n\nc\n\nd\n");
        cannot(&mut s, "delete between", |s| s.delete(block(s, "b")));
        cannot(&mut s, "move from between", |s| {
            let (b, d) = (block(s, "b"), root(s));
            s.move_block(b, d, 5)
        });
        cannot(&mut s, "move a lock beside a lock", |s| {
            let (l, d) = (block(s, "!drop"), root(s));
            s.move_block(l, d, 2)
        });
        // A lock that begins like a list item, put next to one.
        let mut s = open("- one\n\na\n\nb\n\n- !swap item\n\nc\n");
        cannot(&mut s, "move beside an item", |s| {
            let (l, d) = (block(s, "- !swap"), root(s));
            s.move_block(l, d, 1)
        });
        // A delete that would bring a list item to the lock's edge.
        let mut s = open("- one\n\na\n\n- !drop\n\nz\n");
        cannot(&mut s, "delete beside an item", |s| s.delete(block(s, "a")));
    }

    #[test]
    fn a_write_that_would_change_a_locks_bytes_is_refused() {
        // The lock ends the file without a newline, which is part of its
        // bytes: nothing may need to add one.
        let mut s = open("a\n\nb\n\n!swap x");
        cannot(&mut s, "move the lock earlier", |s| {
            let (l, d) = (lock_id(s), root(s));
            s.move_block(l, d, 1)
        });
        cannot(&mut s, "move a block after it", |s| {
            let (a, d) = (block(s, "a"), root(s));
            s.move_block(a, d, 2)
        });
        cannot(&mut s, "insert after it", |s| {
            s.insert_source(root(s), 3, "new")
        });
        s.delete(lock_id(&s)).unwrap();
        now(&s, "a\n\nb\n", &[]);
    }

    #[test]
    fn a_move_or_delete_that_would_change_how_a_neighbor_reads_is_refused() {
        // `!apart` reads only at the start of the file; the lock is elsewhere.
        let mut s = open("!apart\n\nb\n\nc\n\n!swap x\n\nd\n");
        cannot(&mut s, "move the lock before it", |s| {
            let (l, d) = (lock_id(s), root(s));
            s.move_block(l, d, 0)
        });
    }

    #[test]
    fn a_delete_may_leave_a_lock_as_the_only_block() {
        for (source, rest) in [
            ("!drop only\n\nafter\n", "!drop only\n"),
            ("!drop only\n\nafter\n\n\n\n", "!drop only\n\n\n\n"),
            (
                "!drop only\r\n\r\nafter\r\n\r\n\r\n",
                "!drop only\r\n\r\n\r\n",
            ),
            ("after\n\n!drop only\n", "!drop only\n"),
            ("!drop only\n\n# H\n\ntext\n\n\n", "!drop only\n"),
            // A blank line on the far side of the lock stays where it is.
            ("after\n\n!drop only\n\n", "!drop only\n\n"),
            ("\n!drop only\n\nafter\n", "\n!drop only\n"),
            ("\n\nafter\n\n!drop only\n\n", "\n\n!drop only\n\n"),
        ] {
            let mut s = open(source);
            let lock = lock_id(&s);
            let victim = if source.contains("# H") {
                "# H"
            } else {
                "after"
            };
            s.delete(block(&s, victim))
                .unwrap_or_else(|e| panic!("{source:?}: {e:?}"));
            let ending = if rest.contains('\r') { "\r\n" } else { "\n" };
            let locked = format!("!drop only{ending}");
            // The blank lines left over are those an ordinary delete leaves.
            now(&s, rest, &[&locked]);
            assert_eq!(s.text(lock), Ok(locked.as_str()));
        }
    }

    #[test]
    fn other_writes_beside_a_lock_leave_its_bytes_alone() {
        let check = |s: &Session<Flaky>| {
            assert_eq!(
                locks_in(s.tree(), s.flush()),
                ["!swap lock\n"],
                "{:?}",
                s.flush()
            );
        };
        let mut s = with_lock();
        s.insert_section(root(&s), 3, "C").unwrap();
        check(&s);
        // A section can't go ahead of the lock, which would become part of it.
        cannot(&mut s, "insert_section", |s| {
            s.insert_section(block(s, "# A"), 2, "C").map(drop)
        });
        // A heading crosses the lock, which changes the section holding it.
        let mut s = with_lock();
        s.shift_heading(block(&s, "# B"), -3).unwrap();
        now(
            &s,
            "intro\n\n# A\n\none two\n\n# B\n\n!swap lock\n\nthree\n\nfour\n\nfive\n",
            &["!swap lock\n"],
        );
        // So does dissolving the section that holds it.
        let mut s = with_lock();
        let lock = lock_id(&s);
        s.dissolve(block(&s, "# A")).unwrap();
        check(&s);
        assert_eq!(s.text(lock), Ok("!swap lock\n"));
    }

    #[test]
    fn the_lens_delete_insert_and_move_laws_hold_with_locks() {
        let documents = [
            WITH_LOCK,
            "a\n\n!drop one\n\nb\n\nc\n\n!swap two\n\nd\n",
            "!drop only\n\nafter\n\n\n",
            "\n!drop only\n\n",
            "a\n\n!panic\n",
            "> q\n\n!swap lock\n\nz\n\n# H\n\n## I\n\n!drop in\n\ny\n",
            "# A\n\none\n\n# H !swap\n\ntwo\n\n# B\n\nthree\n\n!drop last",
        ];
        let (mut deleted, mut moved, mut inserted) = (0, 0, 0);
        for source in documents {
            let nodes = open(source).tree().preorder().len();
            // A fresh session has the same IDs, so a node's place in preorder
            // names it in every one of them.
            let nth = |s: &Session<Flaky>, n: usize| s.id(s.tree().preorder()[n]);
            let is_lock = |n: usize| {
                let s = open(source);
                matches!(
                    s.tree().node(s.tree().preorder()[n]).kind,
                    Kind::Locked { .. }
                )
            };
            laws::get_put(&mut open(source)).unwrap_or_else(|e| panic!("{source:?}: {e}"));
            for n in 0..nodes {
                for new in ["new\n", "!swap new\n", "!panic\n", ""] {
                    let mut s = open(source);
                    let id = nth(&s, n);
                    laws::put_get(&mut s, id, new).unwrap_or_else(|e| panic!("{source:?}: {e}"));
                }
                for out in [true, false] {
                    let mut s = open(source);
                    let id = nth(&s, n);
                    let node = s.node(id).expect("a live node");
                    if matches!(s.tree().node(node).kind, Kind::Section { .. }) {
                        laws::section_move(&mut s, id, out)
                            .unwrap_or_else(|e| panic!("{source:?}: {e}"));
                    }
                }
                let mut s = open(source);
                let id = nth(&s, n);
                let done = laws::delete(&mut s, id).unwrap_or_else(|e| panic!("{source:?}: {e}"));
                deleted += usize::from(done && is_lock(n));
                for index in 0..6 {
                    let mut s = open(source);
                    let parent = nth(&s, n);
                    let done = laws::insert(&mut s, parent, index, "new")
                        .unwrap_or_else(|e| panic!("{source:?}: {e}"));
                    inserted += usize::from(done);
                    for block in 1..nodes {
                        let mut s = open(source);
                        let (block_id, parent) = (nth(&s, block), nth(&s, n));
                        // A section's level changes with its place, so it has
                        // its own law.
                        let node = s.node(block_id).expect("a live block");
                        let law = if matches!(s.tree().node(node).kind, Kind::Section { .. }) {
                            laws::section_place
                        } else {
                            laws::move_block
                        };
                        let done = law(&mut s, block_id, parent, index)
                            .unwrap_or_else(|e| panic!("{source:?}: {e}"));
                        moved += usize::from(done && is_lock(block));
                    }
                }
            }
        }
        // The laws must have been tried on writes that happened.
        assert!(
            deleted >= 6 && moved >= 10 && inserted >= 20,
            "deleted {deleted}, moved {moved}, inserted {inserted}"
        );
    }

    // Cause codes (README, "Cause codes").

    /// Each lock's text, code and mismatch position, in order.
    fn causes<E: Embed>(s: &Session<E>) -> Vec<(String, &'static str, Option<usize>)> {
        s.lock_causes()
            .into_iter()
            .map(|(id, d)| (s.text(id).unwrap().to_owned(), d.cause.code(), d.mismatch))
            .collect()
    }

    fn causes_of(source: &str) -> Vec<(&'static str, Option<usize>)> {
        causes(&open(source))
            .into_iter()
            .map(|(_, code, at)| (code, at))
            .collect()
    }

    #[test]
    fn a_tree_that_does_not_print_back_gives_where_it_first_differs() {
        for fault in ["!drop", "!grow", "!swap"] {
            let source = format!("one\n\ntwo {fault} two\n\nthree\n");
            assert_eq!(
                causes_of(&source),
                [("lock-print-back", Some(5))],
                "{fault}"
            );
        }
        // The bytes before the difference, in the same block, match.
        assert_eq!(first_difference(["ab", "cdXf"], "abcdef"), Some(4));
        // Inside a character: its start. Stopping early, or running on: there.
        assert_eq!(first_difference(["a\u{e9}"], "a\u{e8}"), Some(1));
        assert_eq!(first_difference(["ab"], "abc"), Some(2));
        assert_eq!(first_difference(["abcd"], "abc"), Some(3));
        assert_eq!(first_difference(["abc"], "abc"), None);
    }

    #[test]
    fn each_failed_check_has_its_own_code() {
        assert_eq!(
            causes_of("one\n\n!span\n\nthree\n"),
            [("lock-tree-shape", None)]
        );
        // The span starts one byte into the two-byte first character.
        assert_eq!(
            causes_of("one\n\n\u{e9} !cut\n\nthree\n"),
            [("lock-split-character", Some(5))]
        );
        assert_eq!(
            causes_of("a\n\n!panic\n\nb\n"),
            [("lock-parser-panic", None)]
        );
    }

    #[test]
    fn each_of_two_locks_gets_its_own_cause() {
        let source = "a\n\n!drop one\n\nb\n\nc\n\n!span\n\nd\n";
        assert_eq!(
            causes_of(source),
            [("lock-print-back", Some(3)), ("lock-tree-shape", None)]
        );
        // The second is read on its own, and its position is the file's.
        let source = "a\n\n!drop one\n\nb\n\nc\n\nsome !swap\n\nd\n";
        let at = source.find("some").unwrap();
        assert_eq!(
            causes_of(source),
            [("lock-print-back", Some(3)), ("lock-print-back", Some(at))]
        );
    }

    #[test]
    fn a_lock_whose_text_reads_on_its_own_is_unconfirmed() {
        // The extents are given by hand: the search rarely locks text that
        // reads apart and holds no mismatch, and the rule has to cover it.
        let found = |source: &str, texts: &[&str]| -> Vec<(&'static str, Option<usize>)> {
            let extents: Vec<Range<usize>> = texts
                .iter()
                .map(|t| {
                    let at = source.find(t).unwrap();
                    at..at + t.len()
                })
                .collect();
            diagnose(&Flaky, source, &extents)
                .into_iter()
                .map(|d| (d.cause.code(), d.mismatch))
                .collect()
        };
        let source = "!drop one\n\nb\n\nclean\n";
        assert_eq!(
            found(source, &["!drop one\n", "clean\n"]),
            [("lock-print-back", Some(0)), ("lock-unconfirmed", None)]
        );
        // One lock, but the file's mismatch is not in it.
        assert_eq!(found(source, &["clean\n"]), [("lock-unconfirmed", None)]);
        // A failure with no position goes to a file's only lock, and to
        // neither of two that read apart.
        let source = "a\n\n!span\n\nclean\n";
        assert_eq!(found(source, &["clean\n"]), [("lock-tree-shape", None)]);
        assert_eq!(
            found(source, &["a\n", "clean\n"]),
            [("lock-unconfirmed", None), ("lock-unconfirmed", None)]
        );
    }

    #[test]
    fn causes_name_the_locks_there_are_now_and_change_nothing() {
        assert_eq!(causes_of("a\n\nb\n"), []);
        let mut s = open("a\n\n!drop two\n\nb\n");
        let (tree, text) = (s.tree().clone(), s.flush().to_owned());
        let lock = lock_id(&s);
        assert_eq!(s.lock_causes()[0].0, lock);
        assert_eq!((s.tree(), s.flush()), (&tree, text.as_str()));
        // After a move the position is where the text is now.
        s.move_block(lock, root(&s), 2).unwrap();
        let at = s.flush().find("!drop").unwrap();
        assert_eq!(
            causes(&s),
            [("!drop two\n".to_owned(), "lock-print-back", Some(at))]
        );
        s.replace(lock_id(&s), "two\n").unwrap();
        assert_eq!(causes(&s), []);
    }
}
