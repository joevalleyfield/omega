//! `omega format [--style NAME] FILE`: the document printed in a style
//! (README, "Printing a document in a style"). It reads and changes no file.

use std::path::Path;
use std::process::ExitCode;

use omega_roundtrip::Format;
use omega_style::project::{chosen, user_styles};
use omega_style::{Config, Format as StyleFormat, unnameable};

use crate::emit;
use crate::style::store_for;

fn usage() -> ExitCode {
    crate::usage_error(Some("format takes [--style NAME] FILE.md|FILE.rst"))
}

/// The style to print `path` in, with its name, or the status to end with.
fn style_of(
    path: &str,
    named: Option<&str>,
    format: StyleFormat,
) -> Result<(String, Config), ExitCode> {
    let failed = |why: String| {
        note!("omega: {why}");
        ExitCode::from(2)
    };
    let Some(name) = named else {
        return match chosen(Path::new(path), format, user_styles()).map_err(failed)? {
            Some(chosen) => Ok((chosen.name, chosen.config)),
            None => {
                note!(
                    "omega: {path}: not printed: no style is chosen for it. Name one with --style \
                     NAME, or choose one in .omega/config.toml (`omega style {path}` says which \
                     is closest)."
                );
                Err(ExitCode::FAILURE)
            }
        };
    };
    let found = store_for(path)
        .resolve(name)
        .map_err(|why| failed(format!("{name}: {why}")))?;
    let reasons = unnameable(&found.config);
    if !reasons.is_empty() {
        return Err(failed(format!(
            "{name}: the style can't be used to write: {}",
            reasons.join("; ")
        )));
    }
    if found.config.format() != format {
        return Err(failed(format!(
            "{name} is a style for another format than {path}"
        )));
    }
    Ok((name.to_owned(), found.config))
}

/// Exit 0 where the document was printed, 1 where it wasn't, 2 on usage, file
/// or project errors.
pub fn run(args: &[String]) -> ExitCode {
    let mut named = None;
    let mut files = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--style" => match args.next() {
                Some(name) => named = Some(name.as_str()),
                None => return usage(),
            },
            flag if flag.starts_with('-') => return usage(),
            _ => files.push(arg),
        }
    }
    let [path] = files[..] else { return usage() };
    let format = match Format::from_path(Path::new(path)) {
        Some(Format::Markdown) => StyleFormat::Markdown,
        Some(Format::Rst) => StyleFormat::Rst,
        _ => {
            note!("omega: {path}: Ω has styles for .md and .rst files only");
            return ExitCode::from(2);
        }
    };
    let (name, style) = match style_of(path, named, format) {
        Ok(style) => style,
        Err(status) => return status,
    };
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            note!("omega: {path}: {error}");
            return ExitCode::from(2);
        }
    };
    let printed = match format {
        StyleFormat::Markdown => omega_md::print::print(&source, &style),
        StyleFormat::Rst => omega_rst::print::print(&source, &style),
    };
    let printed = match printed {
        Ok(printed) => printed,
        Err(why) => {
            note!("omega: {path}: not printed in {name}: {why}.");
            return ExitCode::FAILURE;
        }
    };
    out!("{}", printed.text);
    let total: usize = printed.rewritten.values().sum();
    if total == 0 {
        note!("omega: {path}: already in {name} form, nothing rewritten.");
    } else {
        let mut counts: Vec<_> = printed.rewritten.iter().collect();
        counts.sort_by_key(|&(choice, &count)| (std::cmp::Reverse(count), *choice));
        let counts: Vec<String> = counts
            .iter()
            .map(|(choice, count)| format!("{choice} {count}"))
            .collect();
        let places = if total == 1 { "place" } else { "places" };
        note!(
            "omega: {path}: printed in {name}, {total} {places} rewritten ({}). The file is \
             unchanged.",
            counts.join(", ")
        );
    }
    ExitCode::SUCCESS
}
