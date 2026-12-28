//! Images (README, "Images"): what docutils' `image` directive says, as a block
//! and in a substitution definition, and how Ω writes them.
//!
//! The directives are leaves to the parser, so this reads their text, as
//! docutils' `parse_directive_block` and `directives/images.py` do. A directive
//! that docutils reports an error for, or that says more than Ω reads, is none.

use std::collections::BTreeMap;

use omega_core::{Kind, NodeId, Tree, collapsed};

use crate::block::list::field_marker;
use crate::carrier;
use crate::explicit::{simplename_len, substitution_name_end};
use crate::names::{Leads, plain_address, target};
use crate::{SyntaxKind, SyntaxNode};

/// The line before the definitions of images in text that Ω wrote. They say
/// nothing in the tree.
pub(crate) const LIST: &str = ".. omega:images";

/// The options of rST that an image's node holds under their own names, in the
/// order they are written in.
const OPTIONS: [&str; 6] = ["width", "height", "scale", "align", "loading", "class"];

/// The directive Ω writes, by what it stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Block,
    /// A block that shows the image's text under it: a figure whose caption is
    /// that text.
    Figure,
    Definition,
}

/// An image, and the link that it is all of, if there is one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Picture {
    /// The attributes of the image's node.
    pub(crate) attrs: BTreeMap<String, String>,
    pub(crate) link: Option<Leads>,
}

/// The lines of a directive's block after its `::`, as docutils gives them to
/// it: later lines without the indentation they share.
fn block_of(after: &str) -> Vec<String> {
    let mut lines = after.split('\n').map(str::trim_end);
    let first = lines.next().unwrap_or_default().trim_start().to_owned();
    let rest: Vec<&str> = lines.collect();
    let width = |line: &&&str| line.len() - line.trim_start_matches(' ').len();
    let shared = rest
        .iter()
        .filter(|l| !l.is_empty())
        .map(|l| width(&l))
        .min();
    let mut out = vec![first];
    out.extend(
        rest.iter()
            .map(|l| l.get(shared.unwrap_or(0)..).unwrap_or("").to_owned()),
    );
    if out[0].is_empty() {
        out.remove(0);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// What docutils' `get_measure` takes: a number that isn't negative and a unit.
fn is_measure(value: &str, percent: bool) -> bool {
    const UNITS: [&str; 16] = [
        "", "em", "ex", "ch", "rem", "vw", "vh", "vmin", "vmax", "cm", "mm", "Q", "in", "pt", "pc",
        "px",
    ];
    let end = value
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(value.len());
    let unit = value[end..].trim_start_matches(' ');
    value[..end].parse::<f64>().is_ok() && (UNITS.contains(&unit) || (percent && unit == "%"))
}

/// The value of the option `name` as the node holds it, if docutils takes it.
fn option(name: &str, value: &str, place: Place) -> Option<String> {
    let value = collapsed(value);
    let fits = match name {
        "width" => is_measure(&value, true),
        "height" => is_measure(&value, false),
        "scale" => {
            let number = value.trim_end_matches([' ', '%']);
            !number.is_empty() && number.len() < 9 && number.bytes().all(|b| b.is_ascii_digit())
        }
        "align" => return aligns(&value.to_lowercase(), place).then(|| value.to_lowercase()),
        "loading" => {
            let value = value.to_lowercase();
            return ["embed", "link", "lazy"]
                .contains(&&*value)
                .then_some(value);
        }
        // Others are changed to such a name, or refused.
        "class" => value.split(' ').all(|class| {
            class.starts_with(|c: char| c.is_ascii_lowercase())
                && !class.ends_with('-')
                && !class.contains("--")
                && class
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        }),
        _ => false,
    };
    fits.then_some(value)
}

fn aligns(value: &str, place: Place) -> bool {
    match place {
        Place::Definition => ["top", "middle", "bottom"].contains(&value),
        _ => ["left", "center", "right"].contains(&value),
    }
}

/// The image that `after`, the text of the directive `name` from after its
/// `::` on, is; `alt` is its text where it says none.
fn read(name: &str, after: &str, alt: Option<&str>, place: Place) -> Option<Picture> {
    let figure = match (name.to_ascii_lowercase().as_str(), place) {
        ("image", _) => false,
        ("figure", Place::Block) => true,
        _ => return None,
    };
    // docutils expands tabs before it reads anything. Where they aren't
    // indentation, how wide they are says nothing here.
    let lines = block_of(&after.replace('\t', "        "));
    let blank = lines
        .iter()
        .position(String::is_empty)
        .unwrap_or(lines.len());
    let (head, content) = lines.split_at(blank);
    let first = head
        .iter()
        .position(|line| field_marker(line).is_some())
        .unwrap_or(head.len());
    let (address, options) = head.split_at(first);
    let address = plain_address(&address.join("\n"));
    if address.is_empty() {
        return None;
    }
    let mut picture = Picture::default();
    let mut said: Vec<(String, String)> = Vec::new();
    for line in options {
        if let Some((colon, end)) = field_marker(line) {
            let name = line[1..colon].to_lowercase();
            if said.iter().any(|(other, _)| *other == name) {
                return None;
            }
            said.push((name, line[end..].trim().to_owned()));
        } else if line.starts_with(' ') {
            let (_, value) = said.last_mut()?;
            value.push('\n');
            value.push_str(line.trim());
        } else {
            return None;
        }
    }
    let mut text = alt.map(collapsed);
    for (name, value) in said {
        match name.as_str() {
            "alt" => text = Some(collapsed(&value)),
            "target" => {
                // As the text of a hyperlink target after its name.
                let leads = target(&format!(".. _x: {}", value.replace('\n', "\n   ")))?.leads;
                picture.link = Some(match leads {
                    Leads::To(_) => Leads::To(plain_address(&value)),
                    Leads::As(name) => Leads::As(collapsed(&name)),
                    Leads::Here => return None,
                });
            }
            _ => {
                let value = option(&name, &value, if figure { return None } else { place })?;
                picture.attrs.insert(name, value);
            }
        }
    }
    if let Some(text) = text.filter(|text| !text.is_empty()) {
        picture.attrs.insert("alt".to_owned(), text);
    }
    if figure {
        // Only one whose caption is its text again, with no markup in it.
        let caption = content.join("\n");
        let caption = caption.trim_matches('\n');
        let alt = picture.attrs.get("alt")?;
        if caption != caption_of(alt)? || picture.link.is_some() {
            return None;
        }
        picture.attrs.insert("caption".to_owned(), "alt".to_owned());
    } else if !content.is_empty() {
        return None;
    }
    picture.attrs.insert("target".to_owned(), address);
    Some(picture)
}

/// The text `alt` as the paragraph under a figure, if that needs no escape.
fn caption_of(alt: &str) -> Option<&str> {
    let plain = |c: char| {
        c.is_alphanumeric() && !matches!(c, '\u{0}'..='\u{8}') || " ,;'()!?%/&=".contains(c)
    };
    let mut chars = alt.chars();
    // Marks at an end could begin a list or make a literal block; a point or a
    // hyphen between letters can't.
    let inside: Vec<char> = alt.chars().collect();
    let joins = |i: usize| {
        i > 0
            && matches!(inside[i], '.' | '-')
            && inside[i - 1].is_alphanumeric()
            && (i + 1 == inside.len() || inside[i + 1].is_alphanumeric())
            && i > 2
    };
    let fits = chars.next().is_some_and(char::is_alphanumeric)
        && inside
            .iter()
            .enumerate()
            .all(|(i, &c)| plain(c) || joins(i))
        && !alt.contains("://");
    // An enumerator, a quotation mark that pairs, a doctest and the like are
    // left to the parser.
    let one = || {
        let cst = crate::parse(alt);
        let mut blocks = cst.children();
        let paragraph = blocks.next()?;
        (blocks.next().is_none()
            && paragraph.kind() == crate::SyntaxKind::PARAGRAPH
            && paragraph.children().next().is_none())
        .then_some(())
    };
    (fits && one().is_some()).then_some(alt)
}

/// The image that a directive's text is: one that stands as a block.
pub(crate) fn block(raw: &str) -> Option<Picture> {
    let head = raw.strip_prefix("..")?.trim_start_matches(' ');
    let (name, after) = head.split_once("::")?;
    if !(after.is_empty() || after.starts_with([' ', '\n'])) {
        return None;
    }
    let name = name.strip_suffix(' ').unwrap_or(name);
    read(name, after, None, Place::Block)
}

/// The comment right before the definition `node` that adds to its image, if
/// the definition is in a list Ω wrote.
pub(crate) fn comment_before(
    node: &SyntaxNode,
    raw: &impl Fn(&SyntaxNode) -> String,
) -> Option<String> {
    let comment = node.prev_sibling()?;
    let text = (comment.kind() == SyntaxKind::COMMENT).then(|| raw(&comment))?;
    carrier::decode_image(&text)?;
    let mut before = std::iter::successors(comment.prev_sibling(), SyntaxNode::prev_sibling)
        .filter(|n| n.kind() != SyntaxKind::BLANK_LINE)
        .filter(|n| n.kind() != SyntaxKind::SUBSTITUTION_DEFINITION)
        .filter(|n| n.kind() != SyntaxKind::COMMENT || carrier::decode_image(&raw(n)).is_none());
    before
        .next()
        .is_some_and(|n| n.kind() == SyntaxKind::COMMENT && raw(&n) == LIST)
        .then_some(text)
}

/// The definitions of images, and the comments on them, that follow `comment`
/// if that begins a list of them.
pub(crate) fn listed(
    comment: &SyntaxNode,
    raw: &impl Fn(&SyntaxNode) -> String,
) -> Vec<SyntaxNode> {
    if comment.kind() != SyntaxKind::COMMENT || raw(comment) != LIST {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut held = None;
    for node in std::iter::successors(comment.next_sibling(), SyntaxNode::next_sibling) {
        match node.kind() {
            SyntaxKind::BLANK_LINE => {}
            SyntaxKind::COMMENT if carrier::decode_image(&raw(&node)).is_some() => {
                held = Some(node);
            }
            SyntaxKind::SUBSTITUTION_DEFINITION if definition(&raw(&node)).is_some() => {
                out.extend(held.take());
                out.push(node);
            }
            _ => break,
        }
    }
    out
}

/// The directive `new`, as Ω writes it, with the lines of `old`, the directive it
/// replaces, wherever those say the same. `None` if either is no plain `image`
/// directive.
pub(crate) fn respelled(old: &str, new: &str) -> Option<String> {
    /// The comment, the text to after the `::`, the address, and the options:
    /// each name as written, and its lines.
    type Parts<'t> = (&'t str, &'t str, &'t str, Vec<(&'t str, &'t str)>);
    fn parts(text: &str) -> Option<Parts<'_>> {
        let begin = match text.split_once('\n') {
            Some((first, _)) if carrier::decode_image(first).is_some() => first.len() + 1,
            _ => 0,
        };
        let (comment, text) = text.split_at(begin);
        let after = text.find("::")? + 2;
        let blanks = text[after..].len() - text[after..].trim_start_matches(' ').len();
        let (head, rest) = text.split_at(after + blanks);
        let mut options: Vec<(usize, &str)> = Vec::new();
        let mut at = 0;
        for line in rest.split_inclusive('\n') {
            let body = line.trim_start_matches(' ');
            if at > 0
                && let Some((colon, _)) = field_marker(body.trim_end())
            {
                options.push((at, &body[1..colon]));
            }
            at += line.len();
        }
        let ends = options
            .iter()
            .skip(1)
            .map(|(at, _)| *at)
            .chain([rest.len()]);
        let lines = options
            .iter()
            .zip(ends)
            .map(|(&(at, name), end)| (name, &rest[at..end]));
        let address = &rest[..options.first().map_or(rest.len(), |(at, _)| *at)];
        Some((comment, head, address, lines.collect()))
    }
    let (old, new) = (old.replace("\r\n", "\n"), new.trim_end());
    // A block in a list item starts with its line.
    let old = old.trim_end().trim_start_matches(' ');
    let (old_parts, new_parts) = (parts(old)?, parts(new)?);
    let of = |comment: &str, text: &str| block(&text[comment.len()..]);
    let (was, is) = (of(old_parts.0, old)?, of(new_parts.0, new)?);
    let captioned = |p: &Picture| p.attrs.contains_key("caption");
    if captioned(&was) || captioned(&is) {
        return None;
    }
    let same = |name: &str| match name {
        "target" => was.link == is.link,
        name => was.attrs.get(name) == is.attrs.get(name),
    };
    let mut out = format!("{}{}", new_parts.0, old_parts.1);
    let line = |text: &str| format!("{}\n", text.trim_end_matches('\n'));
    out.push_str(&line(if was.attrs["target"] == is.attrs["target"] {
        old_parts.2
    } else {
        new_parts.2
    }));
    let find = |name: &str| {
        let mut options = new_parts.3.iter();
        options
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, text)| *text)
    };
    let mut indent = "   ";
    for (name, text) in &old_parts.3 {
        indent = &text[..text.len() - text.trim_start_matches(' ').len()];
        if same(&name.to_lowercase()) {
            out.push_str(&line(text));
        } else if let Some(text) = find(name) {
            let text = &text.trim_start()[name.len() + 1..];
            out.push_str(&format!("{indent}:{name}{}", line(text)));
        }
    }
    let had = |name: &str| {
        old_parts
            .3
            .iter()
            .any(|(n, _)| n.eq_ignore_ascii_case(name))
    };
    for (_, text) in new_parts.3.iter().filter(|(name, _)| !had(name)) {
        out.push_str(&format!("{indent}{}", line(text.trim_start())));
    }
    Some(out)
}

/// The name of the substitution that `raw` defines, and what follows it.
pub(crate) fn defined(raw: &str) -> Option<(String, &str)> {
    let head = raw.strip_prefix("..")?.trim_start_matches(' ');
    let text = head.strip_prefix('|')?;
    let line = text.split('\n').next().unwrap_or_default();
    let end = substitution_name_end(line)?;
    let name = &text[..end - 1];
    (!name.contains('\\')).then(|| (collapsed(name), &text[end..]))
}

/// The name and the image of the substitution definition `raw`, a
/// [`carrier::image_comment`] before it included.
pub(crate) fn definition(raw: &str) -> Option<(String, Picture)> {
    let (comment, raw) = match raw.split_once('\n') {
        Some((first, rest)) if carrier::decode_image(first).is_some() => (Some(first), rest),
        _ => (None, raw),
    };
    let (name, rest) = defined(raw)?;
    let (directive, after) = rest.trim_start_matches(' ').split_once("::")?;
    if !(after.is_empty() || after.starts_with([' ', '\n'])) {
        return None;
    }
    let mut picture = read(directive, after, Some(&name), Place::Definition)?;
    if let Some(comment) = comment {
        picture.annotate(&carrier::decode_image(comment)?);
    }
    Some((name, picture))
}

impl Picture {
    /// What the image `id` of `tree` says, `link` being the link that shows it
    /// and nothing else.
    pub(crate) fn of(tree: &Tree, id: NodeId, link: Option<NodeId>) -> Option<Self> {
        let link = match link.map(|link| &tree.node(link).attrs) {
            None => None,
            // docutils' `:target:` has no title and no attributes.
            Some(attrs) if attrs.contains_key("title") || attrs.contains_key("attributes") => {
                return None;
            }
            Some(attrs) => Some(match attrs.get("reference") {
                Some(name) => Leads::As(name.clone()),
                None => Leads::To(attrs.get("target")?.clone()),
            }),
        };
        let attrs = tree.node(id).attrs.clone();
        Some(Self { attrs, link })
    }

    /// Add what a comment before the directive says that the directive can't.
    pub(crate) fn annotate(&mut self, said: &[(String, String)]) {
        let get = |key: &str| said.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        for key in ["title", "description", "attributes", "caption"] {
            // The text may have been changed since.
            let alt = self.attrs.get("alt").map_or("", String::as_str);
            let value = get(key).filter(|v| key != "description" || omega_core::may_say(v, alt));
            if let Some(value) = value {
                self.attrs.insert(key.to_owned(), value.clone());
            }
        }
        // An image by the name of a definition is that as long as it leads
        // where the definition did when this was written.
        if let (Some(name), true) = (get("reference"), get("address") == self.attrs.get("target")) {
            self.attrs.remove("target");
            self.attrs.insert("reference".to_owned(), name.clone());
        }
    }

    /// The image as rST text, with `address` for one that goes by a name:
    /// lines that are read back as it, or none.
    pub(crate) fn lines(
        &self,
        place: Place,
        name: &str,
        address: Option<&str>,
    ) -> Option<Vec<String>> {
        let get = |key: &str| self.attrs.get(key).map(String::as_str);
        let address = get("target").or(address)?;
        let mut said: Vec<(&str, &str)> = Vec::new();
        for key in ["title", "description", "attributes", "caption"] {
            if let Some(value) = get(key).filter(|_| key != "caption" || place != Place::Figure) {
                said.push((key, value));
            }
        }
        if let Some(name) = get("reference") {
            said.extend([("reference", name), ("address", address)]);
        }
        let mut out = Vec::new();
        if !said.is_empty() {
            out.push(carrier::image_comment(&said));
        }
        let mut uri = String::new();
        for c in address.chars() {
            if c == '\\' || c.is_whitespace() {
                uri.push('\\');
            }
            uri.push(if c.is_whitespace() { ' ' } else { c });
        }
        out.push(match place {
            Place::Block => format!(".. image:: {uri}"),
            Place::Figure => format!(".. figure:: {uri}"),
            Place::Definition => format!(".. |{name}| image:: {uri}"),
        });
        let alt = get("alt");
        match place {
            Place::Definition if alt == Some(name) => {}
            Place::Definition if alt.is_none() => out.push("   :alt:".to_owned()),
            _ => out.extend(alt.map(|alt| format!("   :alt: {alt}"))),
        }
        for key in OPTIONS {
            // `:align:` says other things of an image in a line of text.
            let value = get(key).filter(|v| key != "align" || aligns(v, place));
            out.extend(value.map(|value| format!("   :{key}: {value}")));
        }
        match &self.link {
            Some(Leads::To(address)) => {
                let mut to = String::new();
                for c in address.chars() {
                    if c == '\\' || c.is_whitespace() {
                        to.push('\\');
                    }
                    to.push(c);
                }
                if let Some(rest) = to.strip_suffix('_') {
                    to = format!("{rest}\\_");
                }
                out.push(format!("   :target: {to}"));
            }
            Some(Leads::As(name)) if simplename_len(name) == Some(name.len()) => {
                out.push(format!("   :target: {name}_"));
            }
            Some(Leads::As(name)) => {
                let name = name.replace('\\', "\\\\").replace('`', "\\`");
                out.push(format!("   :target: `{name}`_"));
            }
            Some(Leads::Here) => return None,
            None => {}
        }
        if place == Place::Figure {
            out.extend([String::new(), format!("   {}", caption_of(alt?)?)]);
        }
        let mut wanted = self.clone();
        if get("align").is_some_and(|value| !aligns(value, place)) {
            wanted.attrs.remove("align");
        }
        let text = out.join("\n");
        let read = match (place, said.is_empty()) {
            (Place::Definition, _) => definition(&text).filter(|(n, _)| n == name).map(|(_, p)| p),
            (_, true) => block(&text),
            (_, false) => block(text.split_once('\n')?.1).map(|mut picture| {
                picture.annotate(
                    &said
                        .iter()
                        .map(|&(k, v)| (k.into(), v.into()))
                        .collect::<Vec<_>>(),
                );
                picture
            }),
        };
        (read.as_ref() == Some(&wanted)).then_some(out)
    }

    /// Names for the image in a line of text, best first: its own text, then
    /// that of its address; the caller numbers the first where all are taken.
    pub(crate) fn names(&self, address: Option<&str>) -> Vec<String> {
        let get = |key: &str| self.attrs.get(key).map(String::as_str);
        let address = get("target").or(address).unwrap_or_default();
        let file = address.split(['?', '#']).next().unwrap_or_default();
        let file = file
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default();
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        let mut out: Vec<String> = Vec::new();
        for text in [get("alt").unwrap_or_default(), stem] {
            let name = name_of(text);
            if !name.is_empty() && name.chars().count() <= 60 {
                out.push(name);
            }
        }
        if out.is_empty() {
            out.push("image".to_owned());
        }
        out
    }

    /// Put the image under `parent`, in its link if it has one, at `at`.
    pub(crate) fn place(&self, tree: &mut Tree, mut parent: NodeId, at: &std::ops::Range<usize>) {
        let spans = || vec![at.clone()];
        if let Some(leads) = &self.link {
            parent = tree.push(parent, Kind::Link, spans());
            match leads {
                Leads::To(address) => tree.set_attr(parent, "target", address.as_str()),
                Leads::As(name) => tree.set_attr(parent, "reference", name.as_str()),
                Leads::Here => {}
            }
        }
        let id = tree.push(parent, Kind::Image, spans());
        for (key, value) in &self.attrs {
            tree.set_attr(id, key, value.as_str());
        }
    }
}

/// `text` as the name of a substitution: its letters, digits and spaces, with
/// points and hyphens between them.
fn name_of(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || ".-".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    collapsed(&kept)
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(raw: &str) -> Option<String> {
        let picture = block(raw)?;
        Some(format!("{:?} {:?}", picture.attrs, picture.link))
    }

    #[test]
    fn a_directive_as_docutils_reads_it() {
        let read = |raw| said(raw).unwrap_or_default();
        assert_eq!(read(".. image:: a.png"), r#"{"target": "a.png"} None"#);
        assert_eq!(
            read(".. Image:: a\n   b.png\n   :alt: A\n     long  text\n   :width: 50 %"),
            r#"{"alt": "A long text", "target": "ab.png", "width": "50 %"} None"#
        );
        assert_eq!(
            read(".. image::\n   my\\ pic.png\n   :target: `the guide`_"),
            r#"{"target": "my pic.png"} Some(As("the guide"))"#
        );
        assert_eq!(
            read(".. image:: a.png\n   :target: http://x\n      /y\n   :alt:"),
            r#"{"target": "a.png"} Some(To("http://x/y"))"#
        );
    }

    #[test]
    fn what_docutils_refuses_or_omega_does_not_read_is_none() {
        for raw in [
            ".. image::",
            ".. image:: a.png\n\n   content",
            ".. image:: a.png\n   :width: wide",
            ".. image:: a.png\n   :width:",
            ".. image:: a.png\n   :alt: a\n   :alt: b",
            ".. image:: a.png\n   :align: top",
            ".. image:: a.png\n   :name: x",
            ".. image:: a.png\n   :figwidth: 3",
            ".. image:: a.png\n   :target:",
            ".. figure:: a.png\n\n   Caption",
            ".. figure:: a.png\n   :alt: A\n\n   B",
            ".. imagery:: a.png",
        ] {
            assert_eq!(said(raw), None, "{raw}");
        }
    }

    #[test]
    fn a_definition_has_its_name_for_a_text() {
        let (name, picture) = definition(".. |A  pic| image:: a.png\n   :align: top").unwrap();
        assert_eq!(name, "A pic");
        assert_eq!(picture.attrs["alt"], "A pic");
        assert_eq!(picture.attrs["align"], "top");
        assert!(definition(".. |x| replace:: y").is_none());
        assert!(definition(".. |x| image:: a.png\n   :align: left").is_none());
    }

    #[test]
    fn a_changed_directive_keeps_its_other_lines() {
        let old = ".. Image::  a.png\n     :width: 50%\n     :ALT: A\n       b\n";
        let new = |alt, more| format!(".. image:: a.png\n   :alt: {alt}\n   :width: 50%{more}\n");
        assert_eq!(
            respelled(old, &new("C", "")).unwrap(),
            ".. Image::  a.png\n     :width: 50%\n     :ALT: C\n"
        );
        assert_eq!(
            respelled(old, &new("A b", "\n   :target: u")).unwrap(),
            ".. Image::  a.png\n     :width: 50%\n     :ALT: A\n       b\n     :target: u\n"
        );
        assert_eq!(
            respelled(old, ".. image:: c.png\n   :width: 50%").unwrap(),
            ".. Image::  c.png\n     :width: 50%\n"
        );
        assert_eq!(respelled(old, "text"), None);
    }

    #[test]
    fn what_is_written_is_read_back() {
        let attrs = |pairs: &[(&str, &str)]| Picture {
            attrs: pairs.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
            link: None,
        };
        let titled = attrs(&[
            ("target", "a b\\c.png"),
            ("alt", "x: *y* `z`"),
            ("title", "T \"q\""),
        ]);
        assert!(titled.lines(Place::Block, "", None).is_some());
        assert!(titled.lines(Place::Definition, "n", None).is_some());
        let captioned = attrs(&[("target", "a.png"), ("alt", "A pic"), ("caption", "alt")]);
        assert_eq!(
            captioned.lines(Place::Figure, "", None).unwrap().join("\n"),
            ".. figure:: a.png\n   :alt: A pic\n\n   A pic"
        );
        // An address of nothing can't be said.
        assert!(
            attrs(&[("target", "")])
                .lines(Place::Block, "", None)
                .is_none()
        );
    }
}
