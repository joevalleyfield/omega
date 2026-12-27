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
    let target = unescape(&joined.join(" "));
    if is_email(&target) {
        format!("mailto:{target}")
    } else {
        target
    }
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
        let mut names = Self::default();
        names
            .known
            .extend(given.iter().map(|name| normalized(name)));
        names.given = given.to_vec();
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

fn range(node: &SyntaxNode) -> Range<usize> {
    usize::from(node.text_range().start())..usize::from(node.text_range().end())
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
