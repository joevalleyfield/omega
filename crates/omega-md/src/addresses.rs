//! The addresses of a document's headings, and the links by address in it
//! (README, "Addresses of headings in Markdown").

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;

use omega_core::{Address, Addresses, Embed, Kind, NodeId, Tree, link_key};
use panache_parser::syntax::SyntaxKind as Md;

use crate::embed::{listed_headings, span};
use crate::project::{Anchors, title_text};
use crate::{Flavor, Panache, SyntaxNode, decode, parse};

/// Whether `source` has a `#` that isn't a heading's marker.
pub(crate) fn may_have(source: &str) -> bool {
    source.match_indices('#').any(|(at, _)| {
        let next = source[at + 1..].chars().next();
        next.is_some_and(|c| c != '#' && !c.is_whitespace())
    })
}

/// `source` with the text that the tree has locked blanked out: the parser
/// can't be relied on there.
fn readable<'s>(tree: &Tree, source: &'s str) -> Cow<'s, str> {
    let locked: Vec<Range<usize>> = tree
        .preorder()
        .into_iter()
        .filter(|&n| matches!(tree.node(n).kind, Kind::Locked { .. }))
        .flat_map(|n| tree.node(n).spans.clone())
        .collect();
    if locked.is_empty() {
        return source.into();
    }
    let mut out = source.to_owned();
    for at in locked {
        let blank: String = source[at.clone()]
            .bytes()
            .map(|b| if b == b'\n' { '\n' } else { ' ' })
            .collect();
        out.replace_range(at, &blank);
    }
    out.into()
}

pub(crate) fn addresses(reader: &Panache, tree: &Tree, source: &str) -> Addresses {
    let source = &*readable(tree, source);
    let flavor = reader.flavor;
    let pandoc = flavor == Flavor::Pandoc;
    let cst = parse(source, flavor);
    let titles: HashMap<usize, NodeId> = tree
        .preorder()
        .into_iter()
        .filter(|&n| tree.node(n).kind == Kind::Title)
        .map(|n| (tree.node(n).extent().start, n))
        .collect();
    let listed: HashSet<usize> = listed_headings(&cst)
        .into_iter()
        .map(|(_, at)| at.start)
        .collect();
    let mut anchors = Anchors::new(pandoc);
    let mut out = Addresses::default();
    for node in cst.descendants() {
        match node.kind() {
            Md::HEADING => {
                let at = span(&node).start;
                let place = if let Some(id) = own_identifier(&node) {
                    anchors.given(&id);
                    id
                } else if let Some(&title) = titles.get(&at) {
                    anchors.next(&title_text(tree, source, title, pandoc))
                } else {
                    anchors.next(&nested_text(reader, tree, &node, pandoc))
                };
                out.headings.push((at, place));
            }
            Md::LINK => {
                let dest = node.children().find(|c| c.kind() == Md::LINK_DEST);
                let url = dest.and_then(|d| d.children().find(|c| c.kind() == Md::LINK_DEST_URL));
                out.links.extend(url.and_then(|url| address(&url, source)));
            }
            Md::REFERENCE_DEFINITION => {
                let url = node.children().find(|c| c.kind() == Md::REFERENCE_URL);
                out.links.extend(
                    url.and_then(|url| address(&url, source))
                        .map(|link| Address {
                            listed: listed.contains(&span(&node).start),
                            ..link
                        }),
                );
            }
            kind if is_html(kind) && !node.parent().is_some_and(|p| is_html(p.kind())) => {
                claimed(&node.text().to_string(), &mut out.claimed);
            }
            _ => {}
        }
    }
    let tokens = cst.descendants_with_tokens();
    for token in tokens.filter_map(|e| e.into_token()) {
        if token.kind() != Md::ATTR_ID {
            continue;
        }
        let of = token.parent().and_then(|attribute| attribute.parent());
        if of.is_none_or(|p| p.kind() != Md::HEADING) {
            let id = token.text().trim_start_matches('#');
            out.claimed.insert(id.to_owned());
        }
    }
    out
}

fn is_html(kind: Md) -> bool {
    matches!(kind, Md::INLINE_HTML | Md::HTML_BLOCK | Md::HTML_BLOCK_RAW)
}

/// The identifier a heading is given, `{#id}`.
fn own_identifier(heading: &SyntaxNode) -> Option<String> {
    let attributes = heading.children().find(|c| c.kind() == Md::ATTRIBUTE)?;
    let id = attributes
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == Md::ATTR_ID)?;
    Some(id.text().trim_start_matches('#').to_owned())
}

/// The text of a heading that opens no section, in a quote say, which the
/// tree keeps whole.
fn nested_text(reader: &Panache, tree: &Tree, heading: &SyntaxNode, pandoc: bool) -> String {
    let source = decode::unprefixed_text(heading);
    let read = omega_core::Among {
        embedder: reader,
        names: tree.link_names(),
    };
    let alone = read.embed(&source);
    let title = alone
        .preorder()
        .into_iter()
        .find(|&n| alone.node(n).kind == Kind::Title);
    title.map_or_else(String::new, |title| {
        title_text(&alone, &source, title, pandoc)
    })
}

/// The address that the destination `url` is, if it leads to a place in this
/// document.
fn address(url: &SyntaxNode, source: &str) -> Option<Address> {
    let delimiter = |kind| {
        matches!(
            kind,
            Md::LINK_DEST_URL_MARKER | Md::LINK_DEST_START | Md::LINK_DEST_END
        )
    };
    let mut tokens = url
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !delimiter(t.kind()) && !decode::is_prefix(t.kind()))
        .map(|t| usize::from(t.text_range().start())..usize::from(t.text_range().end()));
    let first = tokens.next()?;
    let end = tokens.last().map_or(first.end, |last| last.end);
    let all = &source[first.start..end];
    let text = all.trim();
    let start = first.start + (all.len() - all.trim_start().len());
    let place = decode::unescape(text);
    let place = unpercented(place.strip_prefix('#')?);
    (!place.is_empty() && !text.contains('\n')).then(|| Address {
        at: start..start + text.len(),
        place,
        listed: false,
    })
}

/// `text` with its percent-encoded bytes decoded, if they are UTF-8.
fn unpercented(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let digit = |i: usize| char::from(*after.get(i)?).to_digit(16);
        if let (b'%', Some(high), Some(low)) = (byte, digit(0), digit(1)) {
            bytes.push(u8::try_from(high * 16 + low).expect("two hexadecimal digits"));
            rest = &after[2..];
        } else {
            bytes.push(byte);
            rest = after;
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_owned())
}

/// The names that the tags in `html` have, by `id` or `name`.
fn claimed(html: &str, into: &mut BTreeSet<String>) {
    if html.starts_with("<!--") {
        return;
    }
    let lower = html.to_ascii_lowercase();
    for key in ["id", "name"] {
        for (at, _) in lower.match_indices(key) {
            let before = &lower[..at];
            let mut alone = before.ends_with(|c: char| c.is_whitespace() || c == '"' || c == '\'');
            // Only a link's `name` is a place; a form's field has one too.
            if key == "name" {
                let tag = before.rfind('<').map_or("", |open| &before[open..]);
                alone &= tag.starts_with("<a") && tag[2..].starts_with(char::is_whitespace);
            }
            let after = html[at + key.len()..].trim_start();
            let Some(value) = after.strip_prefix('=').filter(|_| alone) else {
                continue;
            };
            let value = value.trim_start();
            let name = match value.chars().next() {
                Some(quote @ ('"' | '\'')) => value[1..].split(quote).next(),
                _ => value.split(|c: char| c.is_whitespace() || c == '>').next(),
            };
            into.extend(name.filter(|n| !n.is_empty()).map(decode::unescape));
        }
    }
}

/// Pandoc's links by a heading's own text, `[Getting started]`, that go by
/// `name`.
pub(crate) fn unread_links(tree: &Tree, source: &str, name: &str) -> usize {
    let key = link_key(name);
    let nodes = tree.preorder().into_iter();
    nodes
        .filter(|&n| {
            matches!(&tree.node(n).kind, Kind::Opaque { format: "md", kind } if kind == "UNRESOLVED_REFERENCE")
        })
        .filter(|&n| {
            let raw = tree.raw(n, source);
            let raw = raw.strip_suffix("[]").unwrap_or(&raw);
            let label = raw.rfind('[').map(|at| &raw[at + 1..]);
            let label = label.and_then(|l| l.strip_suffix(']'));
            label.is_some_and(|l| link_key(&decode::unescape(l)) == key)
        })
        .count()
}
