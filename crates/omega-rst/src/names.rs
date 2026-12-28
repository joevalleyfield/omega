//! The names of links and what defines them (README, "Named links"): what a
//! hyperlink target says, and which names of a document lead to an address.
//!
//! Ω reads a reference as a link by name only where docutils resolves the name
//! to a target with an address that Ω reads too, and nothing else in the
//! document claims the name. Anything less certain stays opaque.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use omega_core::{collapsed, link_key};

use crate::carrier;
use crate::explicit::{simplename_len, target_name_end};
use crate::image::{self, Picture};
use crate::text::{dedented, unescape};
use crate::{BLANKS, SyntaxKind, SyntaxNode};

/// Where a hyperlink target leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Leads {
    /// To an address (an external target).
    To(String),
    /// To where another name does (an indirect target).
    As(String),
    /// To the block after it (an internal target).
    Here,
}

/// What a hyperlink target says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    /// Its name, as written, or `None` for an anonymous one.
    pub(crate) name: Option<String>,
    pub(crate) leads: Leads,
}

/// Read the text of a target, unindented and with `\n` line endings, as
/// docutils does (`hyperlink_target`, `parse_target`). `None` if its name
/// isn't on its first line, or says nothing.
pub(crate) fn target(raw: &str) -> Option<Target> {
    let (first, more) = raw.split_once('\n').unwrap_or((raw, ""));
    let (name, rest) = if let Some(rest) = first.strip_prefix("__") {
        (None, rest)
    } else {
        let head = first.strip_prefix("..")?.trim_start_matches(BLANKS);
        let head = head.strip_prefix('_')?;
        let end = target_name_end(head)?;
        let name = head[..end].strip_suffix(':')?;
        let name = name.strip_suffix(' ').unwrap_or(name);
        let quoted = name.strip_prefix('`').and_then(|n| n.strip_suffix('`'));
        let anonymous = name == "_";
        let name = collapsed(&unescape(quoted.unwrap_or(name)));
        if name.is_empty() {
            return None;
        }
        ((!anonymous).then_some(name), &head[end..])
    };
    let block = format!("{}\n{more}", rest.trim());
    let block = block.trim();
    let leads = if block.is_empty() {
        Leads::Here
    } else if let Some(name) = named(block) {
        Leads::As(name)
    } else {
        Leads::To(address(block))
    };
    Some(Target { name, leads })
}

/// The name that `text`, all of it, is a reference to.
fn named(text: &str) -> Option<String> {
    let text = collapsed(text);
    let body = text.strip_suffix('_')?;
    if let Some(phrase) = body.strip_prefix('`') {
        let phrase = phrase.strip_suffix('`')?;
        return (!phrase.is_empty() && !phrase.ends_with('\\')).then(|| unescape(phrase));
    }
    (simplename_len(body) == Some(body.len())).then(|| body.to_owned())
}

/// An address as docutils computes it: unescaped white space is removed,
/// escaped white space becomes one space, then escapes are resolved, and a
/// bare email address gets `mailto:`.
pub(crate) fn address(text: &str) -> String {
    let target = plain_address(text);
    if is_email(&target) {
        format!("mailto:{target}")
    } else {
        target
    }
}

/// [`address`] as a directive has it, an email address left as it is.
pub(crate) fn plain_address(text: &str) -> String {
    let mut parts = vec![String::new()];
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        let last = parts.last_mut().expect("one part");
        if c != '\\' {
            last.push(c);
            continue;
        }
        match chars.next() {
            Some(' ' | '\n') => parts.push(String::new()),
            Some(other) => {
                last.push('\\');
                last.push(other);
            }
            None => {}
        }
    }
    let joined: Vec<String> = parts
        .iter()
        .map(|p| p.chars().filter(|c| !c.is_whitespace()).collect())
        .collect();
    unescape(&joined.join(" "))
}

/// docutils' bare-email test, approximately: a local part, `@` and a domain with a dot, with no
/// scheme or path.
fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    let plain = |s: &str| !s.is_empty() && !s.contains([':', '@', '/', ' ']);
    plain(local) && plain(domain) && domain.contains('.')
}

/// A name as docutils compares them: case and runs of white space aside.
pub(crate) fn normalized(name: &str) -> String {
    collapsed(name).to_lowercase()
}

/// The names a document defines for links.
#[derive(Debug, Default)]
pub(crate) struct Names {
    /// The names links are read by, as docutils compares them.
    known: HashSet<String>,
    /// The definitions that are read as one: where each starts, its name, as
    /// written, and its address.
    definitions: HashMap<usize, (String, String)>,
    /// The names, as written, to read a part of the document by.
    pub(crate) given: Vec<String>,
    /// The keys of the names that something in the document claims, its
    /// section titles left out.
    claimed: HashSet<String>,
    /// The definitions of substitutions, by name: the image each is, if Ω reads
    /// it as one and nothing else has the name.
    substitutions: HashMap<String, Option<Picture>>,
    /// The definitions as [`Tree::substitutions`] has them.
    pub(crate) substitution_texts: Vec<String>,
}

/// What claims a name.
#[derive(Default)]
struct Claims {
    /// The spellings of the name that differ to docutils.
    spelled: HashSet<String>,
    addresses: HashSet<String>,
    /// How many times it is claimed, and whether a target with no address of
    /// its own does: two claims agree only if both have one.
    times: usize,
    chained: bool,
    /// Something claims it that isn't a target with an address, or that Ω
    /// doesn't look into.
    other: bool,
    /// The first definition Ω can read.
    first: Option<(usize, String)>,
}

impl Names {
    /// The names `cst` defines, the text being part of a document that also
    /// defines `given`.
    pub(crate) fn of(cst: &SyntaxNode, source: &str, given: &[String]) -> Self {
        let mut claims: HashMap<String, Claims> = HashMap::new();
        let mut chained_names = Vec::new();
        let mut claim = |name: &str, address: Option<String>, at: Option<(usize, String)>| {
            let claims = claims.entry(link_key(name)).or_default();
            claims.spelled.insert(normalized(name));
            claims.times += 1;
            match address {
                Some(address) => {
                    claims.addresses.insert(address);
                    if claims.first.is_none() {
                        claims.first = at;
                    }
                }
                None => claims.other = true,
            }
        };
        let raw = |node: &SyntaxNode| {
            let at = range(node);
            dedented(source, at.start, at.end, None)
        };
        for node in cst.descendants() {
            let at = range(&node).start;
            match node.kind() {
                SyntaxKind::TARGET => {
                    let Some(Target {
                        name: Some(name),
                        leads,
                    }) = target(&raw(&node))
                    else {
                        continue;
                    };
                    let here = leads == Leads::Here;
                    let address = match leads {
                        Leads::To(address) => Some(address),
                        Leads::Here => chained(&node, &raw),
                        Leads::As(_) => None,
                    };
                    let at = is_read(&node).then_some((at, name.clone()));
                    if here {
                        chained_names.push(link_key(&name));
                    }
                    claim(&name, address, at);
                }
                SyntaxKind::COMMENT => {
                    if let Some((name, address, _)) = carrier::decode_link_definition(&raw(&node)) {
                        let at = is_read(&node).then_some((at, name.clone()));
                        claim(&name, Some(address), at);
                    }
                }
                SyntaxKind::INLINE_TARGET => {
                    let text = node.text().to_string();
                    claim(&unescape(text.trim_matches(['_', '`'])), None, None);
                }
                SyntaxKind::FOOTNOTE | SyntaxKind::CITATION => {
                    let label = node
                        .children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .find(|t| t.kind() == SyntaxKind::LABEL);
                    if let Some(label) = label {
                        claim(label.text().trim_matches(['[', ']', '#']), None, None);
                    }
                }
                // What an admonition holds is among the nodes.
                SyntaxKind::DIRECTIVE if holds_blocks(&node) => {}
                SyntaxKind::DIRECTIVE | SyntaxKind::TABLE => {
                    for (name, address) in inside(&raw(&node)) {
                        claim(&name, address, None);
                    }
                }
                _ => {}
            }
        }
        for key in chained_names {
            claims.entry(key).or_default().chained = true;
        }
        let (images, given): (Vec<String>, Vec<String>) = given
            .iter()
            .cloned()
            .partition(|name| name.starts_with(".. "));
        let given = &given[..];
        let mut names = Self {
            claimed: claims.keys().cloned().collect(),
            ..Self::default()
        };
        names.add_substitutions(cst, &raw, images);
        names.claimed.extend(weak_claims(cst, source));
        names
            .known
            .extend(given.iter().map(|name| normalized(name)));
        names.given.extend(given.iter().cloned());
        for claims in claims.into_values() {
            let agree = !claims.chained || claims.times == 1;
            let one =
                agree && !claims.other && claims.addresses.len() == 1 && claims.spelled.len() == 1;
            match claims.first.filter(|_| one) {
                Some((at, name)) => {
                    let address = claims.addresses.into_iter().next().unwrap_or_default();
                    names.definitions.insert(at, (name, address));
                    names.given.extend(claims.spelled.iter().cloned());
                    names.known.extend(claims.spelled);
                }
                None => names.known.retain(|name| !claims.spelled.contains(name)),
            }
        }
        names
    }

    /// Take in the substitutions that `cst` defines, those of the document it is
    /// part of being `given`.
    fn add_substitutions(
        &mut self,
        cst: &SyntaxNode,
        raw: &impl Fn(&SyntaxNode) -> String,
        given: Vec<String>,
    ) {
        let mut own: Vec<(String, String)> = Vec::new();
        for node in cst.descendants() {
            match node.kind() {
                SyntaxKind::SUBSTITUTION_DEFINITION => {
                    let mut text = raw(&node);
                    if let Some((name, _)) = image::defined(&text) {
                        if let Some(comment) = image::comment_before(&node, raw) {
                            text = format!("{comment}\n{text}");
                        }
                        own.push((name, text));
                    }
                }
                SyntaxKind::DIRECTIVE if holds_blocks(&node) => {}
                // One in what Ω doesn't look into has the name, too.
                SyntaxKind::DIRECTIVE | SyntaxKind::TABLE => {
                    for (at, _) in raw(&node).match_indices(".. |") {
                        let text = &raw(&node)[at..];
                        if let Some((name, _)) = image::defined(text) {
                            own.push((name.clone(), format!(".. |{name}|")));
                        }
                    }
                }
                _ => {}
            }
        }
        // A part of a document can hold one of the document's again.
        let news = given.into_iter().filter_map(|text| {
            let bare = text
                .rsplit_once("\n.. |")
                .map_or(&*text, |(_, t)| &text[text.len() - t.len() - 4..]);
            let (name, _) = image::defined(bare)?;
            own.iter().all(|(n, _)| *n != name).then_some((name, text))
        });
        let all: Vec<(String, String)> = news
            .collect::<Vec<_>>()
            .into_iter()
            .chain(own.clone())
            .collect();
        for (name, text) in all {
            let read = image::definition(&text).map(|(_, picture)| picture);
            self.substitutions
                .entry(name)
                .and_modify(|one| *one = None)
                .or_insert(read);
            self.substitution_texts.push(text);
        }
        self.given.extend(self.substitution_texts.iter().cloned());
    }

    /// The image that the substitution reference to `name` is. docutils looks
    /// for the name as it is, then whatever its letter case.
    pub(crate) fn picture(&self, name: &str) -> Option<&Picture> {
        let name = collapsed(name);
        let picture = match self.substitutions.get(&name) {
            Some(picture) => picture.as_ref()?,
            None => {
                let key = name.to_lowercase();
                let mut alike = self
                    .substitutions
                    .iter()
                    .filter(|(name, _)| name.to_lowercase() == key);
                let found = alike.next()?.1.as_ref()?;
                if alike.next().is_some() {
                    return None;
                }
                found
            }
        };
        self.reads(picture).then_some(picture)
    }

    /// Whether every name that `picture` goes by, or that its link does, is one
    /// the document defines.
    pub(crate) fn reads(&self, picture: &Picture) -> bool {
        let link = match &picture.link {
            Some(Leads::As(name)) => self.knows(name),
            _ => true,
        };
        link && picture
            .attrs
            .get("reference")
            .is_none_or(|name| self.knows_as(name))
    }

    /// Take in the section titles of the document, each the words of one.
    /// Returns those that links go by: docutils lets a title be a target only
    /// where nothing else has its name, another title included.
    pub(crate) fn add_titles(&mut self, titles: &[String]) -> Vec<String> {
        let mut times: HashMap<String, usize> = HashMap::new();
        for title in titles {
            *times.entry(link_key(title)).or_default() += 1;
        }
        let mut named = Vec::new();
        for title in titles {
            let key = link_key(title);
            if self.claimed.contains(&key) {
                continue;
            }
            if times[&key] > 1 {
                self.known.retain(|known| link_key(known) != key);
                continue;
            }
            self.known.insert(normalized(title));
            self.given.push(title.clone());
            named.push(title.clone());
        }
        named
    }

    /// Whether a link can be read by `name`.
    pub(crate) fn knows(&self, name: &str) -> bool {
        self.known.contains(&normalized(name))
    }

    /// Whether the document defines what every format takes for `name`, though
    /// docutils may compare names more strictly. A carrier may use one.
    pub(crate) fn knows_as(&self, name: &str) -> bool {
        let key = link_key(name);
        self.known.iter().any(|known| link_key(known) == key)
    }

    /// The name and address of the target or comment that starts at `at`, if it
    /// is read as a definition.
    pub(crate) fn definition(&self, at: usize) -> Option<&(String, String)> {
        self.definitions.get(&at)
    }
}

/// The keys of the names that docutils gives implicitly to things other than
/// section titles: the text of a link that says its address and is no
/// anonymous one (`` `text <uri>`_ ``), and the title of a table of contents.
/// A section title that shares one leads nowhere.
fn weak_claims(cst: &SyntaxNode, source: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    for node in cst.descendants() {
        match node.kind() {
            SyntaxKind::EMBEDDED_TARGET => {
                let Some(link) = node.parent() else { continue };
                let whole = &source[range(&link)];
                if whole.ends_with("`_") {
                    let text = &source[range(&link).start + 1..range(&node).start];
                    out.insert(link_key(&unescape(text)));
                }
            }
            SyntaxKind::DIRECTIVE => {
                for line in source[range(&node)].lines() {
                    if let Some((_, title)) = line.split_once("contents::") {
                        let title = title.trim();
                        let title = if title.is_empty() { "contents" } else { title };
                        out.insert(link_key(&unescape(title)));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The link `raw`, a reference by the words `old`, as one by `new`: its text
/// too where that was the words. `None` for a link that a carrier holds.
pub(crate) fn renamed(raw: &str, old: &str, new: &str) -> Option<String> {
    let body = raw.strip_suffix('_')?;
    let quoted = body
        .strip_prefix('`')
        .and_then(|b| b.trim_end_matches('_').strip_suffix('`'));
    let Some(quoted) = quoted else {
        let simple = simplename_len(new) == Some(new.len());
        return (simplename_len(body) == Some(body.len())).then(|| {
            if simple {
                format!("{new}_")
            } else {
                format!("`{}`_", quote(new))
            }
        });
    };
    if !quoted.ends_with("_>") {
        return Some(format!("`{}`_", quote(new)));
    }
    let (text, _) = quoted.rsplit_once('<')?;
    let end = &raw[raw.rfind('`')?..];
    if link_key(&unescape(text)) == link_key(old) {
        return Some(format!("`{}`_", quote(new)));
    }
    let name = quote(new).replace('>', "\\>");
    Some(format!("`{text}<{name}_>{end}"))
}

/// The directives whose content docutils reads as ordinary text and blocks.
const TEXTUAL: &[&str] = &[
    "admonition",
    "attention",
    "caution",
    "compound",
    "container",
    "danger",
    "epigraph",
    "error",
    "figure",
    "footer",
    "header",
    "highlights",
    "hint",
    "important",
    "list-table",
    "note",
    "pull-quote",
    "sidebar",
    "tip",
    "topic",
    "warning",
];

/// The directives whose content is no markup.
const LITERAL: &[&str] = &[
    "code",
    "code-block",
    "sourcecode",
    "raw",
    "math",
    "highlight",
];

/// The name of the directive `raw`, in lower case, and where the text after
/// its `::` begins.
fn directive(raw: &str) -> Option<(String, usize)> {
    let at = raw.find("::")?;
    let name = raw[..at].trim_start().strip_prefix("..")?.trim();
    Some((name.to_lowercase(), at + 2))
}

/// The edits that let every reference in `source` by the words `old` go by
/// `new`, wherever docutils reads one: in the constructs that Ω keeps whole
/// too, and in the targets that lead where the words do.
pub(crate) fn renamed_references(
    source: &str,
    old: &str,
    new: &str,
) -> Vec<(Range<usize>, String)> {
    let mut edits = Vec::new();
    // Parts of the source to read, with where each begins.
    let mut parts = vec![(0, source)];
    while let Some((from, part)) = parts.pop() {
        for node in crate::parse(part).descendants() {
            let at = range(&node);
            let raw = &part[at.clone()];
            let at = from + at.start..from + at.end;
            match node.kind() {
                SyntaxKind::REFERENCE if refers(raw).is_some_and(|name| same(&name, old)) => {
                    edits.extend(renamed(raw, old, new).map(|text| (at, text)));
                }
                SyntaxKind::TARGET => {
                    let words = |leads| matches!(leads, Leads::As(name) if same(&name, old));
                    let plain = dedented(part, at.start - from, at.end - from, None);
                    if !target(&plain).is_some_and(|t| words(t.leads)) {
                        continue;
                    }
                    let body = raw.trim_end();
                    let Some(start) = (match body.strip_suffix("`_") {
                        Some(quoted) => quoted.rfind('`'),
                        None => body.rfind(|c: char| c.is_whitespace()).map(|at| at + 1),
                    }) else {
                        continue;
                    };
                    let place = at.start + start..at.start + body.len();
                    edits.extend(renamed(&body[start..], old, new).map(|text| (place, text)));
                }
                SyntaxKind::DIRECTIVE if holds_blocks(&node) => {}
                SyntaxKind::DIRECTIVE => {
                    let Some((_, head)) =
                        directive(raw).filter(|(name, _)| TEXTUAL.contains(&name.as_str()))
                    else {
                        continue;
                    };
                    // The indented lines read as a quote, in their places.
                    let line = raw[head..].find('\n').map_or(raw.len(), |at| head + at + 1);
                    for (start, text) in [(head, &raw[head..line]), (line, &raw[line..])] {
                        parts.push((at.start + start, text));
                    }
                }
                _ => {}
            }
        }
    }
    edits
}

fn same(a: &str, b: &str) -> bool {
    link_key(a) == link_key(b)
}

/// The name that the reference `raw` goes by, if it goes by one.
fn refers(raw: &str) -> Option<String> {
    let Some(quoted) = raw.strip_prefix('`') else {
        return raw.strip_suffix('_').map(str::to_owned);
    };
    let (body, named) = match quoted.strip_suffix("`__") {
        Some(body) => (body, false),
        None => (quoted.strip_suffix("`_")?, true),
    };
    if let Some(alias) = body.strip_suffix("_>").filter(|b| !b.ends_with('\\')) {
        return Some(unescape(alias.rsplit_once('<')?.1));
    }
    named.then(|| unescape(body))
}

/// Whether `raw`, a construct Ω keeps whole, may hold a reference by `name`:
/// it has the text of one, and isn't code.
pub(crate) fn may_refer(raw: &str, name: &str) -> bool {
    if directive(raw).is_some_and(|(kind, _)| LITERAL.contains(&kind.as_str())) {
        return false;
    }
    let (raw, name) = (link_key(raw), link_key(&quote(name)));
    let quoted = [format!("`{name}`_"), format!("<{name}_>")];
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '`');
    quoted.iter().any(|text| {
        let mut found = raw.match_indices(text.as_str());
        found.any(|(at, _)| text.ends_with('>') || !raw[at + text.len()..].starts_with('_'))
    }) || (simplename_len(&name) == Some(name.len())
        && raw.match_indices(&format!("{name}_")).any(|(at, text)| {
            !raw[..at].ends_with(word) && !raw[at + text.len()..].starts_with(word)
        }))
}

/// Text between backquotes.
pub(crate) fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '`' | '<') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn range(node: &SyntaxNode) -> Range<usize> {
    usize::from(node.text_range().start())..usize::from(node.text_range().end())
}

/// Whether the content of `directive` is read as blocks: an admonition's is.
pub(crate) fn holds_blocks(directive: &SyntaxNode) -> bool {
    directive
        .children()
        .any(|n| n.kind() != SyntaxKind::BLANK_LINE)
}

/// Whether Ω reads the blocks that `node` stands among.
fn is_read(node: &SyntaxNode) -> bool {
    use SyntaxKind::*;
    node.ancestors().skip(1).all(|n| {
        matches!(
            n.kind(),
            DOCUMENT
                | BLOCK_QUOTE
                | BULLET_LIST
                | ENUMERATED_LIST
                | LIST_ITEM
                | DEFINITION_LIST
                | DEFINITION_LIST_ITEM
                | DEFINITION
                // Only one whose content is read has blocks.
                | DIRECTIVE
        )
    })
}

/// The address that the target `node`, which leads to what follows it, has from
/// a target right after it (docutils calls them chained).
fn chained(node: &SyntaxNode, raw: &impl Fn(&SyntaxNode) -> String) -> Option<String> {
    let mut next = std::iter::successors(node.next_sibling(), SyntaxNode::next_sibling)
        .filter(|n| n.kind() != SyntaxKind::BLANK_LINE);
    loop {
        let node = next.next().filter(|n| n.kind() == SyntaxKind::TARGET)?;
        match target(&raw(&node))?.leads {
            Leads::To(address) => return Some(address),
            Leads::As(_) => return None,
            Leads::Here => {}
        }
    }
}

/// The names that the text of a construct Ω doesn't look into may define, with
/// the address of each that has one.
fn inside(raw: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let lines: Vec<&str> = raw.split('\n').collect();
    let width = |line: &str| line.len() - line.trim_start_matches(BLANKS).len();
    for (n, line) in lines.iter().enumerate() {
        let text = line.trim_start_matches(BLANKS);
        if let Some(name) = text.strip_prefix(":name:") {
            out.push((name.to_owned(), None));
        }
        for (at, _) in text.match_indices("_`") {
            if let Some(end) = text[at + 2..].find('`') {
                out.push((unescape(&text[at + 2..at + 2 + end]), None));
            }
        }
        for (at, _) in text.match_indices(".. ") {
            let mut block = text[at..].to_owned();
            if at == 0 {
                let more = lines[n + 1..]
                    .iter()
                    .take_while(|next| !next.trim().is_empty() && width(next) > width(line));
                for next in more {
                    block.push('\n');
                    block.push_str(next);
                }
            }
            if let Some(Target {
                name: Some(name),
                leads,
            }) = target(&block)
            {
                let address = match leads {
                    Leads::To(address) if at == 0 => Some(address),
                    _ => None,
                };
                out.push((name, address));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets() {
        let to = |name: &str, address: &str| {
            Some(Target {
                name: Some(name.to_owned()),
                leads: Leads::To(address.to_owned()),
            })
        };
        assert_eq!(target(".. _a: http://b"), to("a", "http://b"));
        assert_eq!(target(".. _a\\: b: http://b"), to("a: b", "http://b"));
        assert_eq!(target(".. _`a:  b`: http://b"), to("a: b", "http://b"));
        assert_eq!(
            target(".. _a: http://b/\n   c\\ d"),
            to("a", "http://b/c d")
        );
        assert_eq!(target(".. _a:\n   http://b"), to("a", "http://b"));
        assert_eq!(
            target(".. _a: b@example.org"),
            to("a", "mailto:b@example.org")
        );
        assert_eq!(target(".. _a: b\\_"), to("a", "b_"));
        assert_eq!(target(".. _a: http://b/c_"), to("a", "http://b/c_"));
        let leads = |raw| target(raw).map(|t| (t.name.is_some(), t.leads));
        assert_eq!(leads(".. _a:"), Some((true, Leads::Here)));
        assert_eq!(leads(".. _a: b_"), Some((true, Leads::As("b".into()))));
        assert_eq!(
            leads(".. _a: `b\n   c`_"),
            Some((true, Leads::As("b c".into())))
        );
        assert_eq!(leads("__ u"), Some((false, Leads::To("u".into()))));
        assert_eq!(leads(".. __: u"), Some((false, Leads::To("u".into()))));
        assert_eq!(leads(".. comment"), None);
    }
}
