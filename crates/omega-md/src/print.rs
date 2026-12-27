//! A CommonMark document printed in a style (README, "Printing a document in a
//! style"; `tasks/closed/261224-print-in-style.md`).

use std::collections::BTreeMap;

use omega_core::{Embed, Kind};
use omega_style::Config;
pub use omega_style::print::Printed;
use omega_style::print::{inside_items, list_gap};

use crate::residual::{Choice, Entries, Reading, Residual, residual, write};
use crate::{Flavor, Panache};

/// The readings the printed text has to agree with the document under. The
/// style is a CommonMark one, and most `.md` files are shown as GFM.
const READINGS: [(Flavor, &str); 2] = [(Flavor::CommonMark, "CommonMark"), (Flavor::Gfm, "GFM")];

/// `source` printed in `style`, with the same meaning, or why it can't be.
///
/// # Errors
///
/// A reason in words: the style isn't a CommonMark one, the document holds
/// something the writer doesn't write, or no text in the style would read as
/// the same document and be left alone when printed again.
pub fn print(source: &str, style: &Config) -> Result<Printed, String> {
    let printed = once(source, style)?;
    match once(&printed.text, style) {
        Ok(again) if again.text == printed.text => Ok(printed),
        Ok(_) => Err("printing the result again would change it, which is a bug in Ω".to_owned()),
        Err(why) => Err(format!("the result couldn't be printed again: {why}")),
    }
}

fn once(source: &str, style: &Config) -> Result<Printed, String> {
    let (head, body) = source.split_at(front_matter(source));
    let reading = residual(body, style).map_err(|why| {
        let line = why.line + head.matches('\n').count();
        format!("Ω can't rewrite it yet, line {line}: {}", why.reason)
    })?;
    let mut first_refusal = None;
    // The document's escapes, unless they don't suit the new spelling.
    for keep_escapes in [true, false] {
        let kept = kept(&reading, keep_escapes);
        let text = write(&reading.meaning, style, &kept)
            .map_err(|why| format!("Ω can't rewrite it yet: {}", why.reason))?;
        let text = format!("{head}{text}");
        match differs(source, &text) {
            None => {
                return Ok(Printed {
                    text,
                    rewritten: rewritten(&reading, &kept),
                });
            }
            Some(why) => {
                first_refusal.get_or_insert(why);
            }
        }
    }
    Err(first_refusal.unwrap_or_default())
}

/// The length of a YAML front matter block at the head of `source`, with the
/// blank lines after it, or 0. It isn't Markdown, so it is printed as it is.
fn front_matter(source: &str) -> usize {
    let mut lines = source.split_inclusive('\n');
    let bare = |line: &str| line.trim_end().to_owned();
    let Some(first) = lines.next().filter(|l| bare(l) == "---") else {
        return 0;
    };
    let mut length = first.len();
    for (at, line) in lines.by_ref().enumerate() {
        length += line.len();
        if at == 0 && bare(line).is_empty() {
            return 0;
        }
        if at > 0 && matches!(bare(line).as_str(), "---" | "...") {
            return length
                + lines
                    .take_while(|l| bare(l).is_empty())
                    .map(str::len)
                    .sum::<usize>();
        }
    }
    0
}

/// The entries printing keeps: the choices nothing predicts, and what of the
/// document a style has no say in.
fn kept(reading: &Reading, keep_escapes: bool) -> Residual {
    let listed = inside_items(
        reading
            .meaning
            .iter()
            .map(|(depth, kind, _)| (*depth, matches!(kind, Kind::ListItem | Kind::Definition))),
    );
    let packed = follows_a_definition(&reading.meaning);
    let nodes = reading
        .residual
        .nodes()
        .iter()
        .zip(reading.free.nodes())
        .zip(listed.iter().zip(packed))
        .map(|((all, free), (&listed, packed))| {
            let mut kept: Entries = free.clone();
            for (&(choice, at), value) in all {
                let value = match choice {
                    Choice::Spelled if keep_escapes => Some(value.clone()),
                    // No style names these: how inline code is fenced and
                    // wrapped, and how items are numbered.
                    Choice::CodeTicks
                    | Choice::CodePadding
                    | Choice::CodeBreak
                    | Choice::ItemNumber => Some(value.clone()),
                    Choice::ListGap => list_gap(true, value),
                    Choice::BlankLines if listed || packed => list_gap(false, value),
                    _ => None,
                };
                if let Some(value) = value {
                    kept.insert((choice, at), value);
                }
            }
            kept
        })
        .collect();
    Residual::of(nodes)
}

/// For each node, whether it is a reference or footnote definition straight
/// after another, which authors write as one block.
fn follows_a_definition(meaning: &[(usize, Kind, BTreeMap<String, String>)]) -> Vec<bool> {
    let definition = |kind: &Kind| {
        matches!(kind, Kind::LinkDefinition)
            || matches!(kind, Kind::Opaque { kind, .. } if kind.ends_with("DEFINITION"))
    };
    let mut before = false;
    meaning
        .iter()
        .map(|(_, kind, _)| {
            let follows = before && definition(kind);
            before = definition(kind);
            follows
        })
        .collect()
}

fn rewritten(reading: &Reading, kept: &Residual) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for (all, kept) in reading.residual.nodes().iter().zip(kept.nodes()) {
        for (key, value) in all {
            if kept.get(key) != Some(value) {
                *counts.entry(key.0.name()).or_default() += 1;
            }
        }
    }
    counts
}

type Meaning = Vec<(usize, Kind, BTreeMap<String, String>)>;

/// The meaning of `source` as `flavor` reads it, without what is trivia in the
/// text of an opaque node: which line ending it has, and in a table everything
/// but what its cells say.
fn meaning(source: &str, flavor: Flavor) -> Meaning {
    let mut meaning = Panache::new(flavor).embed(source).semantic(source);
    for (_, kind, attrs) in &mut meaning {
        let table = matches!(kind, Kind::Opaque { kind, .. } if kind.contains("TABLE"));
        for value in attrs.values_mut() {
            if value.contains('\r') {
                *value = value.replace("\r\n", "\n");
            }
        }
        if let Some(raw) = attrs.get_mut("raw") {
            let kept = raw.strip_suffix('\n').unwrap_or(raw);
            *raw = if table {
                cells(kept, flavor)
            } else {
                kept.to_owned()
            };
        }
    }
    meaning
}

/// What each cell of a table says, so that a cell may be spelled another way
/// and the padding between cells doesn't count.
fn cells(table: &str, flavor: Flavor) -> String {
    let mut out = String::new();
    for row in table.split('\n') {
        let row = row.trim();
        let row = row.strip_prefix('|').unwrap_or(row);
        let mut from = 0;
        let mut escaped = false;
        let mut ends = Vec::new();
        for (at, c) in row.char_indices() {
            if c == '|' && !escaped {
                ends.push(at);
            }
            escaped = c == '\\' && !escaped;
        }
        if ends.last().is_none_or(|&at| at + 1 < row.len()) {
            ends.push(row.len());
        }
        for end in ends {
            let cell = row[from..end].trim();
            let read = Panache::new(flavor).embed(cell).semantic(cell);
            for (depth, kind, attrs) in read {
                out.push_str(&format!("{depth} {kind:?} {attrs:?};"));
            }
            out.push('|');
            from = end + 1;
        }
        out.push('\n');
    }
    out
}

/// Where `text` would be read otherwise than `source`, in words.
fn differs(source: &str, text: &str) -> Option<String> {
    let mark = '\u{feff}';
    let source = source.strip_prefix(mark).unwrap_or(source);
    READINGS.iter().find_map(|&(flavor, name)| {
        let was = meaning(source, flavor);
        let is = meaning(text, flavor);
        if was == is {
            return None;
        }
        let at = was
            .iter()
            .zip(&is)
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| was.len().min(is.len()));
        let near = was
            .iter()
            .skip(at)
            .find_map(|(_, _, attrs)| attrs.get("raw").or_else(|| attrs.get("value")))
            .map(|v| v.chars().take(40).collect::<String>());
        let near = near.map_or_else(String::new, |v| format!(", near {v:?}"));
        Some(format!(
            "in the style it would read differently as {name}{near}"
        ))
    })
}
