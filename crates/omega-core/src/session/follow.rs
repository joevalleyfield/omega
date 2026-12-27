//! Links that lead to a heading by its address, `[text](#getting-started)`
//! (README, "Addresses of headings in Markdown"). A format makes a heading's
//! address of its words, so a write to one heading can change where links
//! lead. [`Session::keeping_links`] wraps a write, follows each address to its
//! heading before and after it, and has those that would no longer lead there
//! say the heading's new address, or refuses the write.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::ops::Range;

use super::{Embed, Id, Session, WriteError, edited_raw};
use crate::lock;
use crate::tree::{Kind, NodeId, Tree, link_key};

/// The addresses inside a document, as its reader's flavor gives them.
#[derive(Debug, Clone, Default)]
pub struct Addresses {
    /// Every heading in order, those in quotes and the like included: where
    /// it starts, and its address without the `#`.
    pub headings: Vec<(usize, String)>,
    /// Names that something else than a heading has, such as an HTML tag.
    pub claimed: BTreeSet<String>,
    /// The links by an address in this document, in order.
    pub links: Vec<Address>,
}

/// A link's address, `#place`.
#[derive(Debug, Clone)]
pub struct Address {
    /// The address as written, the `#` included, and no delimiters.
    pub at: Range<usize>,
    /// Where it leads, decoded, without the `#`.
    pub place: String,
    /// Whether it is in a view's list of headings, which is no part of the
    /// document (README, "Links to a heading").
    pub listed: bool,
}

/// Why a write was refused for the links that lead to a heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Astray {
    /// The heading goes, and links outside it lead to it.
    Gone {
        heading: String,
        place: String,
        links: usize,
    },
    /// The heading's new address is empty, or something else has it.
    Taken {
        heading: String,
        place: String,
        links: usize,
    },
    /// The links' text can't be written with the new address.
    Unwritable { place: String },
}

impl fmt::Display for Astray {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lead = |links: &usize| match links {
            1 => "1 link leads".to_owned(),
            n => format!("{n} links lead"),
        };
        match self {
            Self::Gone {
                heading,
                place,
                links,
            } => write!(
                f,
                "{} to the heading {heading:?} (#{place}), which would be gone; change or \
                 remove them first, or in the same edited view",
                lead(links)
            ),
            Self::Taken {
                heading,
                place,
                links,
            } if place.is_empty() => write!(
                f,
                "{} to this heading, and {heading:?} gives it no address",
                lead(links)
            ),
            Self::Taken {
                heading,
                place,
                links,
            } => write!(
                f,
                "{} to the heading {heading:?}, whose address would be #{place}, and something \
                 else in the document has that address",
                lead(links)
            ),
            Self::Unwritable { place } => {
                write!(
                    f,
                    "the links to #{place} can't be written with that address"
                )
            }
        }
    }
}

/// A place in the document that outlives a write: the node that holds it, and
/// which of the places in that node it is.
type Key = (Id, usize);

/// The document before a write.
struct Before {
    source: String,
    tree: Tree,
    nodes: HashMap<Id, NodeId>,
    ids: HashMap<NodeId, Id>,
    next: u64,
}

/// A link, and the heading it leads to.
struct Led {
    key: Key,
    address: Address,
    to: Option<usize>,
}

/// Where the links of a document lead.
struct Leads {
    /// Each heading's key, address and start.
    headings: Vec<(Key, String, usize)>,
    by_key: HashMap<Key, usize>,
    /// The first heading of each address, which is where a reader goes.
    by_place: HashMap<String, usize>,
    claimed: BTreeSet<String>,
    links: Vec<Led>,
    /// How many addresses each node holds.
    held: HashMap<Id, usize>,
}

/// The innermost node over `at`, not going into text, or into a title if
/// `heading`.
fn holder(tree: &Tree, at: usize, heading: bool) -> NodeId {
    let mut node = tree.root();
    loop {
        let inner = tree.node(node).children.iter().copied().find(|&child| {
            let child = tree.node(child);
            child.kind != Kind::Text && child.spans.iter().any(|s| s.contains(&at))
        });
        match inner {
            Some(child) => node = child,
            None => return node,
        }
        if heading && tree.node(node).kind == Kind::Title {
            return node;
        }
    }
}

/// What of a document its headings' addresses are made of. Where this is the
/// same, so are they.
fn outline<'s>(
    tree: &'s Tree,
    source: &'s str,
    ids: &HashMap<NodeId, Id>,
) -> Vec<(Id, Cow<'s, str>)> {
    let nodes = tree.preorder().into_iter();
    nodes
        .filter_map(|n| {
            let node = tree.node(n);
            let text = match node.kind {
                Kind::Title => source[node.extent()].into(),
                Kind::Opaque { .. } | Kind::Locked { .. } => tree.raw(n, source),
                Kind::Link => node.attrs.get("attributes")?.as_str().into(),
                _ => return None,
            };
            Some((ids[&n], text))
        })
        .collect()
}

/// How often `text` says `#place`, and not a longer address.
fn mentions(text: &str, place: &str) -> usize {
    let whole = format!("#{place}");
    let ends = |at: usize| {
        let next = text[at + whole.len()..].chars().next();
        next.is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '-' | '_')))
    };
    text.match_indices(&whole)
        .filter(|(at, _)| ends(*at))
        .count()
}

/// `#place`, percent-encoded where the address it replaces was.
fn written(place: &str, was: &str) -> String {
    let mut out = "#".to_owned();
    for c in place.chars() {
        if c.is_ascii() || !was.contains('%') {
            out.push(c);
        } else {
            let mut bytes = [0; 4];
            for byte in c.encode_utf8(&mut bytes).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}

/// The addresses of `source`, read as the document it is, past a byte order
/// mark.
fn addresses<E: Embed + ?Sized>(embedder: &E, tree: &Tree, source: &str) -> Option<Addresses> {
    let Some(bare) = source.strip_prefix(lock::BYTE_ORDER_MARK) else {
        return embedder.addresses(tree, source);
    };
    let len = lock::BYTE_ORDER_MARK.len();
    let mut tree = tree.clone();
    tree.unshift(len);
    let mut found = embedder.addresses(&tree, bare)?;
    for (at, _) in &mut found.headings {
        *at += len;
    }
    for link in &mut found.links {
        link.at = link.at.start + len..link.at.end + len;
    }
    Some(found)
}

impl Addresses {
    /// For each link, the heading it leads to: the first of that address,
    /// unless something else claims it.
    pub(super) fn leads(&self) -> Vec<Option<usize>> {
        let by_place = first_of(self.headings.iter().map(|(_, place)| place));
        let to = |link: &Address| {
            let claimed = self.claimed.contains(&link.place);
            by_place.get(&link.place).copied().filter(|_| !claimed)
        };
        self.links.iter().map(to).collect()
    }
}

fn first_of<'a>(places: impl Iterator<Item = &'a String>) -> HashMap<String, usize> {
    let mut first = HashMap::new();
    for (i, place) in places.enumerate() {
        // An empty address is the top of the page.
        if !place.is_empty() {
            first.entry(place.clone()).or_insert(i);
        }
    }
    first
}

impl Leads {
    fn of<E: Embed + ?Sized>(
        embedder: &E,
        tree: &Tree,
        source: &str,
        ids: &HashMap<NodeId, Id>,
    ) -> Option<Self> {
        let found = addresses(embedder, tree, source)?;
        let to = found.leads();
        let mut seen = HashMap::new();
        let mut heading = |at: usize| {
            let id = ids[&holder(tree, at, true)];
            let n = seen.entry(id).or_insert(0);
            *n += 1;
            (id, *n)
        };
        let headings: Vec<(Key, String, usize)> = found
            .headings
            .into_iter()
            .map(|(at, place)| (heading(at), place, at))
            .collect();
        let mut held = HashMap::new();
        let links = found.links.into_iter().zip(to).map(|(address, to)| {
            let id = ids[&holder(tree, address.at.start, false)];
            let n = held.entry(id).or_insert(0);
            *n += 1;
            Led {
                key: (id, *n),
                address,
                to,
            }
        });
        Some(Self {
            links: links.collect(),
            by_key: headings.iter().enumerate().map(|(i, h)| (h.0, i)).collect(),
            by_place: first_of(headings.iter().map(|h| &h.1)),
            headings,
            claimed: found.claimed,
            held,
        })
    }

    /// The heading that `#place` leads to.
    fn to(&self, place: &str) -> Option<usize> {
        let heading = self.by_place.get(place).copied();
        heading.filter(|_| !self.claimed.contains(place))
    }

    fn leads_nowhere(&self, place: &str) -> bool {
        !self.by_place.contains_key(place) && !self.claimed.contains(place)
    }
}

/// The places of `links`, sorted.
fn places(links: &[&Led]) -> Vec<String> {
    let mut all: Vec<String> = links.iter().map(|l| l.address.place.clone()).collect();
    all.sort_unstable();
    all
}

impl<E: Embed> Session<E> {
    /// A checked write that keeps where links lead ([`Self::keeping_links`]).
    /// One that can't is refused as one that can't be written at `id`.
    pub(super) fn checked<T, X: From<WriteError>>(
        &mut self,
        id: Id,
        write: impl FnOnce(&mut Self) -> Result<T, X>,
    ) -> Result<T, X> {
        self.past_mark(|s| s.keeping_links(write, |_| WriteError::Inexpressible(id).into()))
    }

    /// Run `write`, and then have each address that led to a heading before
    /// it and still would, had the heading's address not changed, say the
    /// new one. Where that can't be done the document is as it was, and
    /// `refuse` makes the error. A write inside such a write is left to the
    /// outer one.
    pub(super) fn keeping_links<T, X>(
        &mut self,
        write: impl FnOnce(&mut Self) -> Result<T, X>,
        refuse: impl FnOnce(Astray) -> X,
    ) -> Result<T, X> {
        if self.keeping || !self.embedder.has_addresses(&self.source) {
            return write(self);
        }
        let before = Before {
            source: self.source.clone(),
            tree: self.tree.clone(),
            nodes: self.nodes.clone(),
            ids: self.ids.clone(),
            next: self.next,
        };
        let said = self.style_notes.len();
        self.keeping = true;
        let result = write(self);
        self.keeping = false;
        let done = result?;
        if let Err(astray) = self.follow(&before) {
            (self.source, self.tree) = (before.source, before.tree);
            (self.nodes, self.ids, self.next) = (before.nodes, before.ids, before.next);
            self.style_notes.truncate(said);
            return Err(refuse(astray));
        }
        Ok(done)
    }

    fn follow(&mut self, before: &Before) -> Result<(), Astray> {
        let unchanged = outline(&before.tree, &before.source, &before.ids)
            == outline(&self.tree, &self.source, &self.ids);
        if unchanged {
            return Ok(());
        }
        let old = Leads::of(&self.embedder, &before.tree, &before.source, &before.ids);
        let new = Leads::of(&self.embedder, &self.tree, &self.source, &self.ids);
        let (Some(old), Some(new)) = (old, new) else {
            return Ok(());
        };
        let words = |tree: &Tree, source: &str, at: usize| {
            let title = holder(tree, at, true);
            let words = tree.title_words(title);
            words.unwrap_or_else(|| {
                let lines = tree.raw(title, source).into_owned();
                let lines = lines.lines().map(|l| l.trim_matches(['#', '>', ' ']));
                lines
                    .into_iter()
                    .find(|l| !l.is_empty())
                    .unwrap_or("")
                    .to_owned()
            })
        };
        // Where each old heading is now.
        let now: Vec<Option<usize>> = old
            .headings
            .iter()
            .map(|(key, ..)| new.by_key.get(key).copied())
            .collect();
        let gone = |heading: usize| {
            let (_, place, at) = &old.headings[heading];
            let to_it = old.links.iter().filter(|l| l.to == Some(heading));
            Astray::Gone {
                heading: words(&before.tree, &before.source, *at),
                place: place.clone(),
                links: to_it
                    .filter(|l| self.nodes.contains_key(&l.key.0))
                    .count()
                    .max(1),
            }
        };
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        let mut lead = |link: &Led, heading: usize| -> Result<(), Astray> {
            let place = &new.headings[heading].1;
            if new.to(place) != Some(heading) {
                return Err(Astray::Taken {
                    heading: words(&self.tree, &self.source, new.headings[heading].2),
                    place: place.clone(),
                    links: old
                        .links
                        .iter()
                        .filter(|l| l.to.is_some_and(|to| now[to] == Some(heading)))
                        .count(),
                });
            }
            let at = link.address.at.clone();
            let address = written(place, &self.source[at.clone()]);
            edits.push((at, address));
            Ok(())
        };

        // The links that the write left where they were.
        let same_node = |l: &Led| old.held.get(&l.key.0) == new.held.get(&l.key.0);
        let was: HashMap<Key, &Led> = old.links.iter().map(|l| (l.key, l)).collect();
        let mut kept: HashSet<Key> = HashSet::new();
        for link in new.links.iter().filter(|l| same_node(l)) {
            let Some(was) = was.get(&link.key) else {
                continue;
            };
            kept.insert(link.key);
            // One that the write gave another address says what it says.
            let same = was.address.place == link.address.place;
            let Some(to) = was.to.filter(|_| same || link.address.listed) else {
                continue;
            };
            match now[to] {
                Some(heading) if link.to == Some(heading) => {}
                Some(heading) => lead(link, heading)?,
                // A new heading of that address took the old one's place.
                None if link
                    .to
                    .is_some_and(|h| !old.by_key.contains_key(&new.headings[h].0)) => {}
                None => return Err(gone(to)),
            }
        }

        // Those in text that was written over.
        let over = |links: &'_ [Led]| -> Vec<usize> {
            let all = links.iter().enumerate();
            all.filter(|(_, l)| !kept.contains(&l.key))
                .map(|(i, _)| i)
                .collect()
        };
        let lost: Vec<&Led> = over(&old.links).iter().map(|&i| &old.links[i]).collect();
        let fresh: Vec<&Led> = over(&new.links).iter().map(|&i| &new.links[i]).collect();
        // No address in it was changed by hand.
        let untouched = places(&lost) == places(&fresh);
        let mut left = Vec::new();
        for link in fresh {
            let place = &link.address.place;
            let nowhere = new.leads_nowhere(place);
            let Some(to) = old.to(place) else { continue };
            match now[to] {
                Some(heading) if link.to == Some(heading) => {}
                Some(heading) if nowhere || untouched => lead(link, heading)?,
                Some(_) => left.push(place.clone()),
                None if nowhere && lost.iter().any(|l| l.address.place == *place) => {
                    return Err(gone(to));
                }
                None => {}
            }
        }

        let notes = self.unfollowed(before, &old, &new, &now, &words);
        self.write_addresses(edits)?;
        for note in notes {
            self.style_note(note);
        }
        if let Some(place) = left.first() {
            let (count, one) = (left.len(), left.len() == 1);
            self.style_note(format!(
                "{count} link{} in the edited text {} left as written, though #{place} is \
                 another heading's address now: check where {} should lead",
                if one { "" } else { "s" },
                if one { "was" } else { "were" },
                if one { "it" } else { "they" },
            ));
        }
        Ok(())
    }

    /// What to say of the headings whose address changed, where text that
    /// isn't followed may still lead to the old one.
    fn unfollowed(
        &self,
        before: &Before,
        old: &Leads,
        new: &Leads,
        now: &[Option<usize>],
        words: &dyn Fn(&Tree, &str, usize) -> String,
    ) -> Vec<String> {
        let mut notes = Vec::new();
        let nodes = self.tree.preorder().into_iter();
        let whole: Vec<(NodeId, Cow<'_, str>)> = nodes
            .filter(|&n| {
                let kind = &self.tree.node(n).kind;
                matches!(kind, Kind::Opaque { .. } | Kind::Locked { .. })
            })
            .map(|n| (n, self.tree.raw(n, &self.source)))
            .collect();
        for ((_, place, at), heading) in old.headings.iter().zip(now) {
            let is = heading.map(|h| &new.headings[h]);
            let was_words = words(&before.tree, &before.source, *at);
            let renamed = is.is_none_or(|(.., at)| {
                link_key(&words(&self.tree, &self.source, *at)) != link_key(&was_words)
            });
            let mut count = 0;
            if renamed {
                count += self
                    .embedder
                    .unread_links(&self.tree, &self.source, &was_words);
            }
            let first = old.by_place.get(place).map(|&h| old.headings[h].2) == Some(*at);
            let moved = is.is_none_or(|(_, now, _)| now != place);
            if moved && first && !old.claimed.contains(place) {
                for (node, raw) in &whole {
                    let said = mentions(raw, place);
                    if said == 0 {
                        continue;
                    }
                    let spans = &self.tree.node(*node).spans;
                    let inside = |l: &&Led| {
                        l.address.place == *place
                            && spans.iter().any(|s| s.contains(&l.address.at.start))
                    };
                    let followed = new.links.iter().filter(inside).count();
                    count += usize::from(said > followed);
                }
                let folded = place.to_lowercase();
                count += new
                    .links
                    .iter()
                    .filter(|l| {
                        let says = &l.address.place;
                        says != place
                            && says.to_lowercase() == folded
                            && new.leads_nowhere(says)
                            && old.leads_nowhere(says)
                    })
                    .count();
            }
            if count > 0 {
                let places = if count == 1 { "place" } else { "places" };
                let became = match is {
                    Some((_, now, _)) if moved => format!(" is #{now} now"),
                    Some(_) => " has other words now".to_owned(),
                    None => " is gone".to_owned(),
                };
                notes.push(format!(
                    "the heading {was_words:?} (#{place}){became}, and {count} {places} that Ω \
                     doesn't follow may still lead to it (HTML, say, or a link by its words): \
                     look for the old address and words there"
                ));
            }
        }
        notes
    }

    /// Write each address over the one at its place.
    fn write_addresses(&mut self, mut edits: Vec<(Range<usize>, String)>) -> Result<(), Astray> {
        edits.sort_by_key(|(at, _)| at.start);
        let Some((_, first)) = edits.first() else {
            return Ok(());
        };
        let place = first.trim_start_matches('#').to_owned();
        let mut expected: Vec<_> = self
            .rows()
            .into_iter()
            .map(|(row, node)| (row, Some(node)))
            .collect();
        for (row, node) in &mut expected {
            let spans = &self.tree.node(node.expect("a row of the tree")).spans;
            let inside = |at: &Range<usize>| {
                let within = |s: &Range<usize>| s.start <= at.start && at.end <= s.end;
                spans.iter().any(within)
            };
            match row.1 {
                Kind::Link | Kind::LinkDefinition => {
                    // A link's own address, not one in a definition's place.
                    let own = edits.iter().find(|(at, _)| inside(at));
                    if let Some((_, address)) = own
                        && row.2.contains_key("target")
                    {
                        row.2.insert("target".to_owned(), address.clone());
                    }
                }
                Kind::Opaque { .. } => {
                    if let Some(raw) = row.2.get_mut("raw") {
                        *raw = edited_raw(raw, spans, &edits, &self.source);
                    }
                }
                _ => {}
            }
        }
        let mut text = self.source.clone();
        for (at, address) in edits.iter().rev() {
            text.replace_range(at.clone(), address);
        }
        let root = self.id(self.tree.root());
        self.realize(root, vec![text], expected)
            .map(|_| ())
            .map_err(|_| Astray::Unwritable { place })
    }

    /// How many links outside the block `id` lead to a heading in it by its
    /// address.
    pub(super) fn links_to(&self, id: Id) -> usize {
        let node = self.node(id).map(|node| self.tree.node(node).extent());
        let (Some(within), true) = (node, self.embedder.has_addresses(&self.source)) else {
            return 0;
        };
        let Some(leads) = Leads::of(&self.embedder, &self.tree, &self.source, &self.ids) else {
            return 0;
        };
        let into = |l: &&Led| {
            !within.contains(&l.address.at.start)
                && l.to.is_some_and(|h| within.contains(&leads.headings[h].2))
        };
        leads.links.iter().filter(into).count()
    }
}
