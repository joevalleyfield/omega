//! An rST document printed in a style (README, "Printing a document in a
//! style"; `tasks/closed/261224-print-in-style.md`).

use std::collections::BTreeMap;

use omega_core::{Embed, Kind};
use omega_style::Config;
pub use omega_style::print::Printed;
use omega_style::print::{inside_items, list_gap};

use crate::Rst;
use crate::residual::{Choice, Entries, Reading, Residual, Value, residual, write};

/// `source` printed in `style`, with the same meaning, or why it can't be.
///
/// # Errors
///
/// A reason in words: the style isn't a docutils one, the document holds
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
    let reading = residual(source, style)
        .map_err(|why| format!("Ω can't rewrite it yet, line {}: {}", why.line, why.reason))?;
    if let Some(text) = indented_against_a_paragraph(&reading) {
        return Err(format!(
            "{text:?} is indented straight after other text, which docutils reports as an \
             error, and Ω won't guess what was meant"
        ));
    }
    let mut first_refusal = None;
    // The document's escapes and indentation, unless they don't suit the new
    // spelling: then Ω's indentation, and then its escapes too.
    for (keep_indents, keep_escapes) in [(true, true), (false, true), (false, false)] {
        let kept = kept(&reading, keep_indents, keep_escapes);
        let text = write(&reading.meaning, style, &kept)
            .map_err(|why| format!("Ω can't rewrite it yet: {}", why.reason))?;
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

/// The first text of the first block quote with no blank line before it, if
/// there is one. Printed with a blank line, an ill-formed document would come
/// out as a well-formed one that says something its author may not have meant.
fn indented_against_a_paragraph(reading: &Reading) -> Option<String> {
    let at = reading
        .residual
        .nodes()
        .iter()
        .zip(&reading.meaning)
        .position(|(entries, (_, kind, _))| {
            *kind == Kind::BlockQuote
                && entries.iter().any(|(&(choice, _), value)| {
                    choice == Choice::BlankLines && *value == Value::Count(0)
                })
        })?;
    let text = reading.meaning[at..]
        .iter()
        .find_map(|(_, _, attrs)| attrs.get("value").or_else(|| attrs.get("raw")));
    Some(text.map_or_else(String::new, |t| t.chars().take(40).collect()))
}

/// The entries printing keeps: the choices nothing predicts, and what of the
/// document a style has no say in.
fn kept(reading: &Reading, keep_indents: bool, keep_escapes: bool) -> Residual {
    let listed = inside_items(
        reading
            .meaning
            .iter()
            .map(|(depth, kind, _)| (*depth, matches!(kind, Kind::ListItem | Kind::Definition))),
    );
    let in_tables = inside_items(
        reading
            .meaning
            .iter()
            .map(|(depth, kind, _)| (*depth, matches!(kind, Kind::Table))),
    );
    let nodes = reading
        .residual
        .nodes()
        .iter()
        .zip(reading.free.nodes())
        .zip(listed.into_iter().zip(in_tables))
        .map(|((all, free), (listed, in_table))| {
            // A cell spelled another way wouldn't fit the borders around it.
            if in_table {
                return all.clone();
            }
            let mut kept: Entries = free.clone();
            for (&(choice, at), value) in all {
                let value = match choice {
                    Choice::Escape | Choice::EscapedSpace | Choice::EscapedBreak
                        if keep_escapes =>
                    {
                        Some(value.clone())
                    }
                    // No style names these, and authors choose them: how far
                    // literal blocks, quotes and definitions are indented, and how items
                    // are numbered.
                    Choice::CodeIndent
                    | Choice::QuoteIndent
                    | Choice::DefinitionIndent
                    | Choice::DirectiveIndent
                        if keep_indents =>
                    {
                        Some(value.clone())
                    }
                    Choice::ItemNumber => Some(value.clone()),
                    // Nor how a directive's first line is written.
                    Choice::DirectiveName | Choice::DirectiveSpace | Choice::DirectiveGap => {
                        Some(value.clone())
                    }
                    // `_` names a target and `__` doesn't, which the meaning
                    // leaves out.
                    Choice::LinkForm => Some(value.clone()),
                    // An empty comment separates two blocks; where the author
                    // wrote one, or none was needed, that stands.
                    Choice::EmptyComment | Choice::CommentSpace => Some(value.clone()),
                    Choice::ListGap => list_gap(true, value),
                    Choice::BlankLines if listed => list_gap(false, value),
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

/// The meaning of `source`, without what is trivia in the text of an opaque
/// node: which line ending it has, and the last one.
fn meaning(source: &str) -> Meaning {
    let mut meaning = Rst.embed(source).semantic(source);
    for (_, _, attrs) in &mut meaning {
        for value in attrs.values_mut() {
            if value.contains('\r') {
                *value = value.replace("\r\n", "\n");
            }
        }
        if let Some(raw) = attrs.get_mut("raw")
            && raw.ends_with('\n')
        {
            raw.pop();
        }
    }
    meaning
}

/// Where `text` would be read otherwise than `source`, in words.
fn differs(source: &str, text: &str) -> Option<String> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let was = meaning(source);
    let is = meaning(text);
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
    Some(format!("in the style it would read differently{near}"))
}
