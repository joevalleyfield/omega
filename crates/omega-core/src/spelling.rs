//! The spelling inventory: how a document spells a set of choices (README,
//! "Spelling inventory"). It is a read-only report over a semantic tree and
//! its source. It names no style and stores nothing. Some writes consult it
//! to copy what the document does ([`Inventory::usual`]).
//!
//! This module walks the tree and tallies; each front end says which choices
//! a node makes and reads them from the node's source ([`inventory`]).

use std::fmt;

use crate::tree::{Kind, NodeId, Tree};

/// One thing a document can spell in more than one way, at one place in its
/// structure: the bullet at nesting depth 2, say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub name: &'static str,
    /// What splits the choice, if anything, and its value: `("level", 2)`.
    pub at: Option<(&'static str, usize)>,
}

impl fmt::Display for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.at {
            Some((what, n)) => write!(f, "{}, {what} {n}", self.name),
            None => f.write_str(self.name),
        }
    }
}

/// One spelling a document uses for a choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spelling {
    /// `None` where the front end couldn't tell the spelling from the source.
    pub value: Option<String>,
    pub count: usize,
    /// The first line, counted from 1, that has it.
    pub first_line: usize,
}

/// A node as a front end's reader sees it.
#[derive(Debug, Clone, Copy)]
pub struct Site<'a> {
    pub kind: &'a Kind,
    pub parent: Option<&'a Kind>,
    /// The level of the innermost section holding the node, or 0.
    pub section_level: usize,
    /// How many bullet lists the node is in.
    pub bullet_depth: usize,
    /// The source from the start of the node to its end.
    pub text: &'a str,
}

/// What [`inventory`] found. [`fmt::Display`] gives the text `omega
/// spellings` prints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    choices: Vec<(Choice, Vec<Spelling>)>,
    opaque: usize,
    locked: usize,
}

impl Inventory {
    /// Each choice the document makes, in the order the front end declares
    /// them, with its spellings in the order they first appear.
    pub fn choices(&self) -> impl Iterator<Item = (Choice, Vec<Spelling>)> + '_ {
        self.choices.iter().cloned()
    }

    /// The spelling the document uses consistently for the choice `name` at
    /// the place `at` (README, "Writes copy the document"): the only one used
    /// there, or, where the document doesn't use the choice there, the only
    /// one used at any place. `None` if there are several, none, or one that
    /// is unread.
    pub fn usual(&self, name: &str, at: Option<(&str, usize)>) -> Option<&str> {
        let named = || self.choices.iter().filter(|(c, _)| c.name == name);
        let here = named().any(|(c, _)| c.at == at);
        let mut seen = named()
            .filter(|(c, _)| !here || c.at == at)
            .flat_map(|(_, spellings)| spellings)
            .map(|s| s.value.as_deref());
        let first = seen.next()??;
        seen.all(|value| value == Some(first)).then_some(first)
    }

    /// How many opaque nodes, blocks and inline, were not looked inside.
    pub fn opaque(&self) -> usize {
        self.opaque
    }

    /// How many locked blocks were not looked inside.
    pub fn locked(&self) -> usize {
        self.locked
    }
}

impl fmt::Display for Inventory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.choices.is_empty() {
            writeln!(f, "No counted choice is used.")?;
        }
        for (choice, spellings) in &self.choices {
            write!(f, "{choice}: ")?;
            if spellings.iter().filter(|s| s.value.is_some()).count() > 1 {
                write!(f, "mixed; ")?;
            }
            let each: Vec<String> = spellings
                .iter()
                .map(|s| {
                    format!(
                        "{} ({}, first on line {})",
                        s.value.as_deref().unwrap_or("unread"),
                        s.count,
                        s.first_line
                    )
                })
                .collect();
            writeln!(f, "{}", each.join(", "))?;
        }
        writeln!(
            f,
            "Not looked inside: {} opaque, {} locked.",
            self.opaque, self.locked
        )
    }
}

/// Tally the spellings of `tree`, whose spans index into `source`. `read`
/// gives each choice a node makes and its spelling, or `None` if the source
/// doesn't show which. `order` lists the choice names in report order. Opaque
/// and locked nodes have nothing inside them to visit.
pub fn inventory(
    tree: &Tree,
    source: &str,
    order: &[&str],
    read: impl Fn(&Site) -> Vec<(Choice, Option<String>)>,
) -> Inventory {
    let lines = line_starts(source);
    let mut out = Inventory {
        choices: Vec::new(),
        opaque: 0,
        locked: 0,
    };
    // Preorder is source order, so a spelling's first sighting is its first
    // line. Each entry carries what its ancestors say about it:
    // [`Tree::parent`] searches the whole tree, which is too slow to ask of
    // every node.
    let mut stack: Vec<(NodeId, Option<NodeId>, usize, usize)> = vec![(tree.root(), None, 0, 0)];
    while let Some((node, parent, section_level, bullet_depth)) = stack.pop() {
        let here = tree.node(node);
        let (inside_section, inside_bullets) = match here.kind {
            Kind::Section { level } => (level, bullet_depth),
            Kind::BulletList => (section_level, bullet_depth + 1),
            _ => (section_level, bullet_depth),
        };
        stack.extend(
            here.children
                .iter()
                .rev()
                .map(|&child| (child, Some(node), inside_section, inside_bullets)),
        );
        match here.kind {
            Kind::Opaque { .. } => out.opaque += 1,
            Kind::Locked { .. } => out.locked += 1,
            _ => {}
        }
        let extent = here.extent();
        let site = Site {
            kind: &here.kind,
            parent: parent.map(|p| &tree.node(p).kind),
            section_level,
            bullet_depth,
            text: &source[extent.clone()],
        };
        for (choice, value) in read(&site) {
            let at = match out.choices.iter().position(|(c, _)| *c == choice) {
                Some(at) => at,
                None => {
                    out.choices.push((choice, Vec::new()));
                    out.choices.len() - 1
                }
            };
            let spellings = &mut out.choices[at].1;
            match spellings.iter_mut().find(|s| s.value == value) {
                Some(seen) => seen.count += 1,
                None => spellings.push(Spelling {
                    value,
                    count: 1,
                    first_line: lines.partition_point(|&start| start <= extent.start),
                }),
            }
        }
    }
    out.choices.sort_by_key(|(c, _)| {
        let rank = order.iter().position(|&name| name == c.name);
        (rank.unwrap_or(order.len()), c.at.map(|(_, n)| n))
    });
    out
}

/// Where each line begins. A line ends in `\n`, `\r\n` or a lone `\r`.
fn line_starts(source: &str) -> Vec<usize> {
    let bytes = source.as_bytes();
    let ends = (0..bytes.len())
        .filter(|&i| bytes[i] == b'\n' || (bytes[i] == b'\r' && bytes.get(i + 1) != Some(&b'\n')));
    std::iter::once(0).chain(ends.map(|i| i + 1)).collect()
}

/// The ordered-list delimiter of an item's marker, written with `1` for the
/// number: `1.`, `1)` or `(1)`. For front ends' readers.
pub fn ordered_delimiter(marker: &str) -> Option<&'static str> {
    let (open, rest) = match marker.strip_prefix('(') {
        Some(rest) => (true, rest),
        None => (false, marker),
    };
    let word = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
        .filter(|&end| end > 0)?;
    match (open, &rest[word..]) {
        (false, ".") => Some("1."),
        (false, ")") => Some("1)"),
        (true, ")") => Some("(1)"),
        _ => None,
    }
}

/// A list item's marker: the first thing in its source. For front ends'
/// readers.
pub fn item_marker(text: &str) -> &str {
    text.split_whitespace().next().unwrap_or("")
}
