//! `omega style FILE`: which style a document is closest to, and where it
//! differs (README, "Inferring a document's style"). It reads and changes no
//! file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

use crate::emit;
use omega_core::Kind;
use omega_md::Flavor;
use omega_roundtrip::Format;
use omega_style::project::{Chosen, chosen, user_styles};
use omega_style::residual::Value;
use omega_style::{
    Candidate, Config, Format as StyleFormat, Layer, Store, Value as Set, known_choices, unnameable,
};

/// How many places of one difference are listed by number without `-v`.
const SHOWN_LINES: usize = 8;

/// The store a document at `file` is read with. The project's styles are in
/// `.omega/styles/` of the nearest directory, from the file's own upwards,
/// that has one; the user's in `omega/styles/` of `$XDG_CONFIG_HOME`, or of
/// `~/.config`.
pub fn store_for(file: &str) -> Store {
    let project = std::path::absolute(file).ok().and_then(|path| {
        path.ancestors()
            .skip(1)
            .map(|dir| dir.join(".omega").join("styles"))
            .find(|dir| dir.is_dir())
    });
    Store::new(project, user_styles())
}

/// What one document's residual under one style came to.
pub struct Digest {
    /// Whether meaning, style and residual gave the text back.
    pub exact: bool,
    /// Bytes of text in constructs Ω keeps as written.
    pub opaque: usize,
    pub entries: Vec<Entry>,
}

pub struct Entry {
    pub line: usize,
    pub choice: &'static str,
    pub value: Value,
    /// Nothing predicted the choice: the style leaves it open.
    pub open: bool,
}

impl Digest {
    fn value_bytes(&self) -> usize {
        self.entries.iter().map(|e| e.value.size()).sum()
    }
}

type Meaning = [(usize, Kind, BTreeMap<String, String>)];

fn opaque_bytes(meaning: &Meaning) -> usize {
    let after = meaning.iter().skip(1).map(|(_, kind, _)| Some(kind));
    meaning
        .iter()
        .zip(after.chain([None]))
        .filter(|((_, kind, _), next)| match kind {
            Kind::Opaque { .. } | Kind::Image => true,
            // An image's directive, and one in a link by its name (README,
            // "Images").
            Kind::Paragraph => true,
            Kind::Link => *next == Some(&Kind::Image),
            _ => false,
        })
        .map(|((_, _, attrs), _)| attrs.get("raw").map_or(0, String::len))
        .sum()
}

/// The residual of `source`, a `.rst` document if `rst` and Markdown if not.
/// `Err` says why there is none.
pub fn digest(rst: bool, source: &str, style: &Config) -> Result<Digest, String> {
    macro_rules! read {
        ($front:ident) => {{
            use $front::residual;
            let reading = residual::residual(source, style).map_err(|why| why.to_string())?;
            // Written from the meaning and the residual alone.
            let back = residual::write(&reading.meaning, style, &reading.residual);
            Digest {
                exact: back.as_deref() == Ok(source),
                opaque: opaque_bytes(&reading.meaning),
                entries: reading
                    .entries
                    .into_iter()
                    .zip(reading.open)
                    .map(|((line, choice, value), open)| Entry {
                        line,
                        choice: choice.name(),
                        value,
                        open,
                    })
                    .collect(),
            }
        }};
    }
    Ok(if rst {
        read!(omega_rst)
    } else {
        read!(omega_md)
    })
}

/// The config key an entry is measured against.
fn key_of(entry: &Entry) -> &'static str {
    match entry.choice {
        "section-adornment-character" | "section-overline" => "section-adornment",
        "line-ending" if entry.value == Value::Name("none") => "final-newline",
        other => other,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    /// The style fixes this and the file does otherwise.
    Departs,
    /// A choice a style can fix and this one doesn't.
    Open,
    /// Everything no style names: Ω's own way of writing is the reference.
    Detail,
}

fn class(entry: &Entry, style: &Config) -> Class {
    let key = key_of(entry);
    if style.fixed(key).is_some() && (!entry.open || key == "final-newline") {
        Class::Departs
    } else if known_choices(style.format()).any(|known| known == key) {
        Class::Open
    } else {
        Class::Detail
    }
}

/// A style's value as a report writes it.
fn shown(value: &Set) -> Option<String> {
    match value {
        Set::String(s) => Some(format!("{s:?}")),
        Set::Integer(n) => Some(n.to_string()),
        Set::Bool(true) => Some("yes".to_owned()),
        Set::Bool(false) => Some("no".to_owned()),
        Set::Array(_) | Set::Table(_) => None,
    }
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// What the file does at an entry, in words.
fn found(entry: &Entry) -> String {
    let value = &entry.value;
    let flag = *value == Value::Flag(true);
    let number = match value {
        Value::Count(n) => *n,
        _ => 0,
    };
    let blank = |n: usize| match n {
        0 => "no blank line".to_owned(),
        n => count(n, "blank line"),
    };
    match entry.choice {
        "blank-lines-between-blocks" => match number {
            0 => "no blank line before a block".to_owned(),
            n => format!("{} before a block or at the end", blank(n)),
        },
        "blank-lines-in-lists" => format!("{} inside a list", blank(number)),
        "blank-line-content" => "a blank line that holds spaces or quote marks".to_owned(),
        "line-prefix" => "a line indented or quoted differently".to_owned(),
        "trailing-space" => "spaces at the end of a line".to_owned(),
        "line-ending" => match value {
            Value::Name("crlf") => "lines that end with CRLF".to_owned(),
            Value::Name("lf") => "lines that end with LF".to_owned(),
            _ => "no newline at the end of the file".to_owned(),
        },
        "spaces-after-list-marker" => format!("{} after a list marker", count(number, "space")),
        "bullet" => format!("list bullet {value}"),
        "ordered-delimiter" => format!("numbered list written with {value}"),
        "item-number" => format!("a list item numbered {value}, not counting up"),
        "emphasis-marker" => format!("emphasis written with {value}"),
        "strong-marker" => format!("strong text written with {value}"),
        "heading-form" => format!("heading written as {value}"),
        "atx-closing-hashes" if *value == Value::Name("yes") => {
            "a heading with closing # marks".to_owned()
        }
        "atx-closing-hashes" => "a heading without closing # marks".to_owned(),
        "setext-underline" => format!("a heading underline {number} characters long"),
        "code-block-form" => format!("code block written as {value}"),
        "thematic-break" | "transition" => format!("divider line written {value}"),
        "hard-break" => format!("forced line break written with {value}"),
        "fence-length" => format!("a code fence {number} characters long"),
        "code-span-ticks" => format!("inline code between runs of {number} backticks"),
        "code-span-padding" => "inline code with other spacing inside its backticks".to_owned(),
        "code-span-line-break" => "inline code wrapped onto the next line".to_owned(),
        "code-indent" if number == 0 => "a literal block that isn't indented".to_owned(),
        "code-indent" => format!("a literal block indented {number}"),
        "quote-indent" => format!("a block quote indented {number}"),
        "indent-after-quote-mark" => "extra spaces after a quote mark".to_owned(),
        "blank-lines-opening-quote" => "a quote that opens with a line of only >".to_owned(),
        "blank-lines-closing-quote" => "a quote that ends with a line of only >".to_owned(),
        "quote-mark-line-content" => "a line of only > marks spaced differently".to_owned(),
        "tab-after-list-marker" => "a tab after a list marker".to_owned(),
        "link-title-space" => "other spacing before a link title".to_owned(),
        "space-before-hard-break" => "a space before a forced line break".to_owned(),
        "empty-comment-space" => "a form feed or the like after an empty comment".to_owned(),
        "link-space" => "a link address on the line after its text".to_owned(),
        "byte-order-mark" => "a byte order mark".to_owned(),
        "literal-block-marker-space" => "other spacing before a ::".to_owned(),
        "section-adornment-character" => format!("section title underlined with {value}"),
        "section-overline" if flag => "section title with a line over it".to_owned(),
        "section-overline" => "section title without a line over it".to_owned(),
        "section-underline-length" => {
            "a title underline longer or shorter than the title".to_owned()
        }
        "section-overline-length" => "a title overline of another length".to_owned(),
        "escape" => match value {
            Value::Reference(_) => "a character written as an &...; reference".to_owned(),
            _ if flag => "a backslash that isn't needed".to_owned(),
            _ => "a character left bare where Ω would put a backslash".to_owned(),
        },
        "escaped-space" if number == 0 => "no escaped space where Ω would put one".to_owned(),
        "escaped-space" => "an escaped space".to_owned(),
        "escaped-line-ending" => "a backslash at the end of a line".to_owned(),
        "link-form" => format!("a link written in the {value} form"),
        // The rest, by the name `omega residual` gives them.
        other => match value {
            Value::Flag(_) => other.replace('-', " "),
            _ => format!("{} {value}", other.replace('-', " ")),
        },
    }
}

/// What the style has in the place of an entry that departs from it.
fn wanted(entry: &Entry, style: &Config) -> String {
    let key = key_of(entry);
    let fixed = |key: &str| style.fixed(key).and_then(shown);
    match key {
        "section-adornment" => "the style lists its own adornment for this level".to_owned(),
        "final-newline" => "the style ends a file with a newline".to_owned(),
        "blank-lines-between-blocks" if entry.value == Value::Count(0) => {
            format!("the style: {}", fixed(key).unwrap_or_default())
        }
        "blank-lines-between-blocks" => format!(
            "the style: {} between blocks, none at the start or end",
            fixed(key).unwrap_or_default()
        ),
        "bullet" | "ordered-delimiter" => {
            let usual = fixed(key).unwrap_or_default();
            match fixed(&format!("adjacent-{key}")) {
                Some(next) => format!("the style: {usual}, or {next} for a list right after one"),
                None => format!("the style: {usual}"),
            }
        }
        _ => format!("the style: {}", fixed(key).unwrap_or_default()),
    }
}

/// The entries of one class, grouped by what they say, in order of first line.
fn groups(digest: &Digest, style: &Config, of: Class) -> Vec<(String, Vec<usize>)> {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for entry in digest.entries.iter().filter(|e| class(e, style) == of) {
        let mut text = found(entry);
        if of == Class::Departs {
            text = format!("{text} ({})", wanted(entry, style));
        }
        match groups.iter_mut().find(|g| g.0 == text) {
            Some(group) => group.1.push(entry.line),
            None => groups.push((text, vec![entry.line])),
        }
    }
    groups
}

fn print_groups(heading: &str, groups: &[(String, Vec<usize>)], all: bool) {
    let total: usize = groups.iter().map(|g| g.1.len()).sum();
    if total == 0 {
        return;
    }
    outln!("\n{heading} ({}):", count(total, "place"));
    for (text, lines) in groups {
        let lines_once: BTreeSet<usize> = lines.iter().copied().collect();
        let shown = if all { usize::MAX } else { SHOWN_LINES };
        let mut list: Vec<String> = lines_once
            .iter()
            .take(shown)
            .map(ToString::to_string)
            .collect();
        if lines_once.len() > list.len() {
            list.push(format!("and {} more lines", lines_once.len() - list.len()));
        }
        let times = if lines.len() > 1 {
            format!(", {} times", lines.len())
        } else {
            String::new()
        };
        let word = if lines_once.len() == 1 {
            "line"
        } else {
            "lines"
        };
        outln!("  {text}{times}\n      {word} {}", list.join(", "));
    }
}

fn layer_name(layer: Layer) -> &'static str {
    match layer {
        Layer::Project => "this project",
        Layer::User => "your styles",
        Layer::BuiltIn => "built into Ω",
    }
}

struct Measured {
    candidate: Candidate,
    config: Config,
    digest: Digest,
}

impl Measured {
    /// Fewer entries, then fewer bytes of values, then project before user
    /// before built-in, then name.
    fn rank(&self) -> (usize, usize, u8, &str) {
        let layer = match self.candidate.layer {
            Layer::Project => 0,
            Layer::User => 1,
            Layer::BuiltIn => 2,
        };
        (
            self.digest.entries.len(),
            self.digest.value_bytes(),
            layer,
            &self.candidate.name,
        )
    }

    fn departures(&self) -> usize {
        self.digest
            .entries
            .iter()
            .filter(|e| class(e, &self.config) == Class::Departs)
            .count()
    }
}

/// Why the first of `ranked` was chosen over the second.
fn reason(ranked: &[Measured]) -> String {
    let [best, next, ..] = ranked else {
        return "it is the only style that could be measured".to_owned();
    };
    let (entries, bytes, layer, _) = best.rank();
    let (other_entries, other_bytes, other_layer, _) = next.rank();
    let name = &next.candidate.name;
    if entries != other_entries {
        format!(
            "it leaves {} to remember and the next, {name}, {other_entries}",
            count(entries, "item")
        )
    } else if bytes != other_bytes {
        format!("it ties with {name} on items and needs fewer bytes of detail")
    } else if layer != other_layer {
        format!(
            "it ties with {name}; a project's style is preferred to yours, and yours to a built-in one"
        )
    } else {
        format!("it ties with {name} and comes first by name")
    }
}

/// The project's choice in words.
fn chosen_by(chosen: &Chosen) -> String {
    format!(
        "{}, chosen by {} for \"{}\"",
        chosen.name,
        chosen.file.display(),
        chosen.pattern
    )
}

fn usage() -> ExitCode {
    crate::usage_error(Some("style takes [-v] [--flavor FLAVOR] FILE.md|FILE.rst"))
}

/// `omega style [-v] [--flavor FLAVOR] FILE`. Exit 0 with a style selected, 1
/// if none applies, 2 on usage or I/O errors.
pub fn run(args: &[String]) -> ExitCode {
    let mut all = false;
    let mut flavor = Flavor::default();
    let mut files = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-v" => all = true,
            "--flavor" => match args.next().and_then(|name| Flavor::from_name(name)) {
                Some(named) => flavor = named,
                None => return usage(),
            },
            flag if flag.starts_with('-') => return usage(),
            _ => files.push(arg),
        }
    }
    let [path] = files[..] else { return usage() };
    let none = |why: &str| {
        outln!("{path}: no style can be chosen: {why}.");
        ExitCode::FAILURE
    };
    let rst = match Format::from_path(Path::new(path)) {
        Some(Format::Markdown) => false,
        Some(Format::Rst) => true,
        Some(Format::AsciiDoc) => return none("Ω has no styles for AsciiDoc yet"),
        None => return none("Ω has styles for .md and .rst files only"),
    };
    let format = if rst {
        StyleFormat::Rst
    } else {
        StyleFormat::Markdown
    };
    let project = match chosen(Path::new(path), format, user_styles()) {
        Ok(project) => project,
        Err(why) => {
            note!("omega: {why}");
            return ExitCode::from(2);
        }
    };
    if !rst && flavor != Flavor::default() {
        if let Some(project) = &project {
            outln!("{path}: {}\n", chosen_by(project));
        }
        return none(
            "Ω can compare a Markdown file with a style only when it reads it as CommonMark",
        );
    }
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            note!("omega: {path}: {error}");
            return ExitCode::from(2);
        }
    };
    let candidates = match store_for(path).candidates() {
        Ok(candidates) => candidates,
        Err(error) => {
            note!("omega: {error}");
            return ExitCode::from(2);
        }
    };
    let mut ranked = Vec::new();
    let mut skipped = Vec::new();
    for candidate in candidates {
        let at = format!("{} ({})", candidate.name, candidate.source);
        let config = match &candidate.config {
            Ok(config) => config.clone(),
            Err(error) => {
                skipped.push(format!("{at}: the file can't be used: {error}"));
                continue;
            }
        };
        if config.format() != format {
            continue;
        }
        let reasons = unnameable(&config);
        if !reasons.is_empty() {
            skipped.push(format!("{at}: {}", reasons.join("; ")));
            continue;
        }
        match digest(rst, &source, &config) {
            Ok(digest) if digest.exact => ranked.push(Measured {
                candidate,
                config,
                digest,
            }),
            Ok(_) => skipped.push(format!(
                "{at}: it did not give the file back byte for byte, which is a bug in Ω"
            )),
            Err(why) => skipped.push(format!(
                "{at}: Ω can't compare this file yet. It holds something Ω's comparison\n    \
                 doesn't handle, at {why}"
            )),
        }
    }
    ranked.sort_by(|a, b| a.rank().cmp(&b.rank()));
    let kind = if rst { "rST" } else { "CommonMark" };

    // The project's choice is measured whatever inference finds.
    let measured = project
        .as_ref()
        .map(|project| match digest(rst, &source, &project.config) {
            Ok(digest) if digest.exact => Ok((project, digest)),
            Ok(_) => {
                Err("it did not give the file back byte for byte, which is a bug in Ω".to_owned())
            }
            Err(why) => Err(format!(
                "it holds something Ω's comparison doesn't handle, at {why}"
            )),
        });
    if let Some(project) = &project {
        outln!("{path}: {}\n", chosen_by(project));
        match &measured {
            Some(Ok((project, digest))) => {
                let departures = digest
                    .entries
                    .iter()
                    .filter(|e| class(e, &project.config) == Class::Departs)
                    .count();
                match departures {
                    0 => outln!("The file follows it in every choice it fixes."),
                    n => outln!("The file differs from it in {}.", count(n, "place")),
                }
            }
            Some(Err(why)) => outln!("How far the file is from it can't be told: {why}."),
            None => {}
        }
        outln!("Writes to this file take its choices where they spell them.\n");
    }
    let Some(best) = ranked.first() else {
        if project.is_none() {
            outln!("{path}: no style can be chosen.");
        }
        print_skipped(&skipped);
        return ExitCode::FAILURE;
    };
    if project.is_none() {
        outln!(
            "{path}: {} ({})\n",
            best.candidate.name,
            layer_name(best.candidate.layer)
        );
    }
    outln!(
        "Read as {kind}. For each style Ω counts the items it would have to remember, besides\n\
         the style and the content, to give the file back byte for byte. The fewest wins.\n"
    );
    let width = ranked
        .iter()
        .map(|m| m.candidate.name.len())
        .max()
        .unwrap_or(0);
    for (at, measured) in ranked.iter().enumerate() {
        outln!(
            "{} {:width$}  {}, {} where the file differs from the style  [{}]",
            if at == 0 { "*" } else { " " },
            measured.candidate.name,
            count(measured.digest.entries.len(), "item"),
            measured.departures(),
            layer_name(measured.candidate.layer),
        );
    }
    if project.is_none() {
        outln!("\nChosen because {}.", reason(&ranked));
    } else {
        outln!(
            "\nLeft to inference, it would be {}, because {}.",
            best.candidate.name,
            reason(&ranked)
        );
    }
    print_skipped(&skipped);
    // What is listed is the file against the style that writes follow.
    let (digest, config) = match &measured {
        Some(Ok((project, digest))) => (digest, &project.config),
        Some(Err(_)) => return ExitCode::FAILURE,
        None => (&best.digest, &best.config),
    };

    for (heading, class) in [
        ("Where the file differs from the style", Class::Departs),
        (
            "Choices the style leaves open, remembered wherever they occur",
            Class::Open,
        ),
        (
            "Other details of this file that no style covers, against Ω's usual way of writing",
            Class::Detail,
        ),
    ] {
        print_groups(heading, &groups(digest, config, class), all);
    }
    if digest.entries.is_empty() {
        outln!("\nThe file follows the style everywhere; there is nothing else to remember.");
    }
    if digest.opaque > 0 {
        outln!(
            "\nNot compared: {} of {} bytes are in constructs Ω keeps exactly as written\n\
             (tables, HTML, directives and the like).",
            digest.opaque,
            source.len()
        );
    }
    if project.is_none() {
        outln!("\nNothing was changed. No write follows this choice yet.");
    } else {
        outln!("\nNothing was changed.");
    }
    ExitCode::SUCCESS
}

fn print_skipped(skipped: &[String]) {
    if !skipped.is_empty() {
        outln!("\nNot considered:");
        for line in skipped {
            outln!("  {line}");
        }
    }
}
