//! Which configs Ω may name (README, "Which styles can be named").
//!
//! A style with Ω-native rules is nameable once tests show, for every choice
//! it fixes, that conforming text keeps no residual entry, departing text
//! keeps one exactly where it departs, and the bytes come back. The tests are
//! per value: [`proven`] lists the values they cover, and
//! `tests/nameable.rs` of `omega-md` and of `omega-rst` go through that list.
//! A value that isn't listed is not thereby wrong. It is untested, or a test
//! of it failed, and either way a config that fixes it isn't named.

use std::collections::BTreeSet;

use crate::config::{Config, Format, Value};

/// The values of one choice that the tests cover.
#[derive(Debug, Clone, Copy)]
pub enum Proven {
    Strings(&'static [&'static str]),
    Bools(&'static [bool]),
    Integers(&'static [i64]),
    /// An rST transition: a run of four or more of one of these characters.
    Transitions(&'static str),
    /// Section adornments, by level: characters of this set, no two levels
    /// alike.
    Adornments(&'static str),
}

/// Every ASCII punctuation character.
const PUNCTUATION: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";

const MARKDOWN: &[(&str, Proven)] = &[
    // Not "setext": levels 3 and deeper have no setext form, so text that
    // follows such a style still keeps an entry at each of them.
    ("heading-form", Proven::Strings(&["atx"])),
    ("atx-closing-hashes", Proven::Bools(&[false, true])),
    ("bullet", Proven::Strings(&["-", "+", "*"])),
    ("adjacent-bullet", Proven::Strings(&["-", "+", "*"])),
    ("ordered-delimiter", Proven::Strings(&[".", ")"])),
    ("adjacent-ordered-delimiter", Proven::Strings(&[".", ")"])),
    ("emphasis-marker", Proven::Strings(&["*", "_"])),
    ("strong-marker", Proven::Strings(&["**", "__"])),
    // Not "indented": text that follows such a style keeps the indentation
    // of each code block.
    (
        "code-block-form",
        Proven::Strings(&["backtick-fence", "tilde-fence"]),
    ),
    (
        "thematic-break",
        Proven::Strings(&["---", "***", "___", "- - -", "* * *", "_ _ _"]),
    ),
    ("hard-break", Proven::Strings(&["backslash", "spaces"])),
    ("spaces-after-list-marker", Proven::Integers(&[1, 2, 3, 4])),
    ("blank-lines-between-blocks", Proven::Integers(&[1, 2])),
    ("line-wrap", Proven::Strings(&["preserve"])),
    ("line-ending", Proven::Strings(&["lf", "crlf"])),
    // Not `false`: the walk predicts a line ending at the end whatever this
    // says.
    ("final-newline", Proven::Bools(&[true])),
];

const RST: &[(&str, Proven)] = &[
    ("section-adornment", Proven::Adornments(PUNCTUATION)),
    ("bullet", Proven::Strings(&["-", "+", "*", "•", "‣", "⁃"])),
    (
        "adjacent-bullet",
        Proven::Strings(&["-", "+", "*", "•", "‣", "⁃"]),
    ),
    ("ordered-delimiter", Proven::Strings(&[".", ")", "()"])),
    // No `adjacent-ordered-delimiter`: the rST walk doesn't read it.
    ("transition", Proven::Transitions(PUNCTUATION)),
    ("spaces-after-list-marker", Proven::Integers(&[1, 2, 3, 4])),
    ("blank-lines-between-blocks", Proven::Integers(&[1, 2])),
    ("line-wrap", Proven::Strings(&["preserve"])),
    ("line-ending", Proven::Strings(&["lf", "crlf"])),
    ("final-newline", Proven::Bools(&[true])),
];

/// The proven values of each choice of `format`.
pub fn proven(format: Format) -> &'static [(&'static str, Proven)] {
    match format {
        Format::Markdown => MARKDOWN,
        Format::Rst => RST,
    }
}

impl Proven {
    fn covers(self, value: &Value) -> bool {
        match (self, value) {
            (Self::Strings(known), Value::String(s)) => known.contains(&s.as_str()),
            (Self::Bools(known), Value::Bool(b)) => known.contains(b),
            (Self::Integers(known), Value::Integer(n)) => known.contains(n),
            (Self::Transitions(marks), Value::String(s)) => s
                .chars()
                .next()
                .is_some_and(|c| marks.contains(c) && s.chars().all(|d| d == c)),
            (Self::Adornments(marks), Value::Array(levels)) => {
                let mut seen = BTreeSet::new();
                levels.iter().all(|level| {
                    let Value::Table(table) = level else {
                        return false;
                    };
                    let (Some(Value::String(mark)), Some(Value::Bool(overline))) =
                        (table.get("char"), table.get("overline"))
                    else {
                        return false;
                    };
                    marks.contains(mark.as_str()) && seen.insert((mark.clone(), *overline))
                })
            }
            _ => false,
        }
    }
}

/// Why `config` can't be named, or nothing if it can.
pub fn unnameable(config: &Config) -> Vec<String> {
    let mut reasons = Vec::new();
    let read = match config.format() {
        Format::Markdown => "commonmark",
        Format::Rst => "docutils",
    };
    if config.flavor() != read {
        reasons.push(format!(
            "Ω can't compare a file with a {} style yet, only with a {read} one",
            config.flavor()
        ));
    }
    if let Some(formatter) = config.formatter() {
        reasons.push(format!(
            "it names the formatter {} {}, and Ω has no proof that it agrees with it",
            formatter.name, formatter.version
        ));
    }
    for (name, value) in config.fixed_choices() {
        let covered = proven(config.format())
            .iter()
            .any(|(known, proven)| *known == name && proven.covers(value));
        if !covered {
            reasons.push(format!("no test covers its value of `{name}`"));
        }
    }
    for (list, other) in [
        ("bullet", "adjacent-bullet"),
        ("ordered-delimiter", "adjacent-ordered-delimiter"),
    ] {
        match (config.fixed(list), config.fixed(other)) {
            (None, Some(_)) => reasons.push(format!("`{other}` does nothing without `{list}`")),
            (Some(a), Some(b)) if a == b => reasons.push(format!(
                "`{other}` is the same as `{list}`, so two lists in a row can't follow both"
            )),
            _ => {}
        }
    }
    reasons
}
