//! The tests a style with Ω-native rules passes to be nameable (README,
//! "Which styles can be named"), for rST. For every value
//! `omega_style::proven` lists for a choice: text that follows the style keeps
//! no entry, text that departs keeps one exactly where it departs, and the
//! bytes come back.

use std::collections::BTreeSet;
use std::path::PathBuf;

use omega_rst::residual::{Choice, Value, residual, write};
use omega_style::{Config, Format, Proven, proven, unnameable};

fn draft() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/styles/drafts/community-rst.toml");
    std::fs::read_to_string(path).unwrap()
}

/// The draft with `key` set to the TOML `value`, for each pair.
fn style(changes: &[(&str, &str)]) -> Config {
    let mut text = draft();
    for (key, value) in changes {
        let head = format!("\n{key} = ");
        let from = text.find(&head).expect(key) + 1;
        let to = if value.starts_with('[') {
            from + text[from..].find("\n]").unwrap() + 2
        } else {
            from + text[from..].find('\n').unwrap()
        };
        text.replace_range(from..to, &format!("{key} = {value}"));
    }
    let config = Config::parse(&text).unwrap();
    assert_eq!(unnameable(&config), Vec::<String>::new(), "{changes:?}");
    config
}

#[track_caller]
fn entries(style: &Config, source: &str) -> Vec<(usize, Choice, Value)> {
    let reading = residual(source, style).unwrap_or_else(|why| panic!("{source:?}: {why}"));
    let back = write(&reading.meaning, style, &reading.residual);
    assert_eq!(back.as_deref(), Ok(source));
    reading.entries
}

type Entry = (usize, Choice, Value);

/// A string as a TOML literal.
fn quoted(s: &str) -> String {
    if s.contains('\'') {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        format!("'{s}'")
    }
}

/// The style where `key` is `value` passes on `conforming` and `departure`.
#[track_caller]
fn passes(set: &[(&str, &str)], conforming: &str, departure: Option<(&str, &[Entry])>) {
    let style = style(set);
    assert_eq!(entries(&style, conforming), [], "{set:?}: {conforming:?}");
    if let Some((text, expected)) = departure {
        assert_eq!(entries(&style, text), expected, "{set:?}: {text:?}");
    }
}

fn name(v: &'static str) -> Value {
    Value::Name(v)
}

/// A title with its adornment.
fn title(text: &str, mark: char, overline: bool) -> String {
    let line = mark.to_string().repeat(text.len());
    let over = if overline {
        format!("{line}\n")
    } else {
        String::new()
    };
    format!("{over}{text}\n{line}\n")
}

/// Two levels, each with two titles, under a style listing `levels`.
fn adornments(levels: [(char, bool); 2]) {
    let toml: Vec<String> = levels
        .iter()
        .map(|(mark, overline)| {
            format!(
                "{{ char = {}, overline = {overline} }}",
                quoted(&mark.to_string())
            )
        })
        .collect();
    let toml = format!("[{}]", toml.join(", "));
    let text = |second: (char, bool)| {
        [
            title("Outer", levels[0].0, levels[0].1),
            title("Inner", second.0, second.1),
            title("Other", second.0, second.1),
            title("Again", levels[0].0, levels[0].1),
        ]
        .join("\n")
    };
    let conforming = text(levels[1]);
    // Another character at the second level: one entry for the level, at its
    // first title, which the later titles are predicted to match.
    let not = if levels.iter().any(|l| l.0 == '=') {
        if levels.iter().any(|l| l.0 == '~') {
            '+'
        } else {
            '~'
        }
    } else {
        '='
    };
    let departure = text((not, levels[1].1));
    // The line of the second level's first adornment line.
    let start = if levels[0].1 { 5 } else { 4 };
    let at = if levels[1].1 { start } else { start + 1 };
    passes(
        &[("section-adornment", &toml)],
        &conforming,
        Some((&departure, &[(at, Choice::SectionMark, Value::Mark(not))])),
    );
}

fn check(key: &str, values: Proven) {
    use Choice as C;
    let strings = |values: &[&'static str]| values.to_vec();
    match (key, values) {
        ("section-adornment", Proven::Adornments(marks)) => {
            let partner = |c| if c == '=' { '-' } else { '=' };
            for mark in marks.chars() {
                for overline in [false, true] {
                    adornments([(mark, overline), (partner(mark), false)]);
                    adornments([(partner(mark), true), (mark, overline)]);
                }
            }
            // The same character, told apart by the overline.
            adornments([('#', true), ('#', false)]);
        }
        ("bullet" | "adjacent-bullet", Proven::Strings(values)) => {
            for &value in values {
                let all = strings(values);
                let other = |not: &[&str]| *all.iter().find(|v| !not.contains(v)).unwrap();
                let (first, second) = if key == "bullet" {
                    (value, other(&[value]))
                } else {
                    (other(&[value]), value)
                };
                let third = other(&[first, second]);
                let conforming = format!("{first} a\n{first} b\n\n{second} c\n");
                let (text, line) = if key == "bullet" {
                    (format!("{third} a\n{third} b\n"), 1)
                } else {
                    (format!("{first} a\n\n{third} c\n"), 3)
                };
                passes(
                    &[
                        ("bullet", &quoted(first)),
                        ("adjacent-bullet", &quoted(second)),
                    ],
                    &conforming,
                    Some((&text, &[(line, C::Bullet, name(third))])),
                );
            }
        }
        ("ordered-delimiter", Proven::Strings(values)) => {
            let item = |d: &str, n: u8| match d {
                "()" => format!("({n})"),
                d => format!("{n}{d}"),
            };
            for &value in values {
                let not = if value == "." { ")" } else { "." };
                let list = |d| format!("{} a\n{} b\n", item(d, 1), item(d, 2));
                passes(
                    &[(key, &quoted(value))],
                    &list(value),
                    Some((&list(not), &[(1, C::OrderedDelimiter, name(not))])),
                );
            }
        }
        ("transition", Proven::Transitions(marks)) => {
            for mark in marks.chars() {
                for length in [4, 10, 79] {
                    let rule = mark.to_string().repeat(length);
                    let not = if mark == '=' {
                        "----------"
                    } else {
                        "=========="
                    };
                    let text = |second: &str| format!("a\n\n{rule}\n\nb\n\n{second}\n\nc\n");
                    passes(
                        &[(key, &quoted(&rule))],
                        &text(&rule),
                        Some((&text(not), &[(7, C::Transition, Value::Rule(not.into()))])),
                    );
                }
            }
        }
        ("spaces-after-list-marker", Proven::Integers(values)) => {
            for &value in values {
                let n = usize::try_from(value).unwrap();
                let not = n % 4 + 1;
                let (s, t) = (" ".repeat(n), " ".repeat(not));
                passes(
                    &[(key, &value.to_string())],
                    &format!("*{s}a\n*{s}b\n"),
                    Some((
                        &format!("*{s}a\n*{t}b\n"),
                        &[(2, C::MarkerSpaces, Value::Count(not))],
                    )),
                );
            }
        }
        ("blank-lines-between-blocks", Proven::Integers(values)) => {
            for &value in values {
                let n = usize::try_from(value).unwrap();
                let gap = "\n".repeat(n);
                passes(
                    &[(key, &value.to_string())],
                    &format!("a\n{gap}b\n{gap}c\n"),
                    Some((
                        &format!("a\n{gap}b\n{gap}\nc\n"),
                        &[(n + 3, C::BlankLines, Value::Count(n + 1))],
                    )),
                );
            }
        }
        ("line-wrap", Proven::Strings(["preserve"])) => {
            passes(&[(key, "'preserve'")], "a b c\nd\ne f\n", None);
        }
        ("line-ending", Proven::Strings(values)) => {
            for &value in values {
                let (mine, theirs, seen) = if value == "lf" {
                    ("\n", "\r\n", "crlf")
                } else {
                    ("\r\n", "\n", "lf")
                };
                let text = "#####\nTitle\n#####\n\n* a\n* b\n\nc::\n\n    d\n\n    e\n\n\
                            .. note::\n\n   f\n";
                passes(
                    &[(key, &quoted(value))],
                    &text.replace('\n', mine),
                    Some((
                        &format!("a{mine}b{theirs}c{mine}"),
                        &[(2, C::LineEnding, name(seen))],
                    )),
                );
            }
        }
        ("final-newline", Proven::Bools([true])) => passes(
            &[(key, "true")],
            "a\n\nb\n",
            Some(("a\n\nb", &[(3, C::LineEnding, name("none"))])),
        ),
        _ => panic!("no case for {key} with {values:?}"),
    }
}

#[test]
fn every_proven_value_passes() {
    for &(key, values) in proven(Format::Rst) {
        check(key, values);
    }
}

#[test]
fn every_choice_the_draft_fixes_is_tested() {
    let tested: BTreeSet<&str> = proven(Format::Rst).iter().map(|p| p.0).collect();
    let config = style(&[]);
    let fixed: BTreeSet<&str> = config.fixed_choices().map(|c| c.0).collect();
    assert_eq!(fixed, tested);
}

/// Values are proven one at a time beside the draft's others. This is a
/// check, not a proof, that they also hold together.
#[test]
fn other_values_together_keep_nothing() {
    let style = style(&[
        (
            "section-adornment",
            "[{ char = '=', overline = false }, { char = '~', overline = false }]",
        ),
        ("bullet", "'+'"),
        ("adjacent-bullet", "'•'"),
        ("ordered-delimiter", "'()'"),
        ("transition", "'~~~~'"),
        ("spaces-after-list-marker", "2"),
        ("blank-lines-between-blocks", "2"),
        ("line-ending", "'crlf'"),
    ]);
    let text = "T\n=\n\n\nP\n~\n\n\n+  one\n+  two\n\n\n   +  nested\n\n\n\
                •  other\n\n\n(1)  first\n\n\n~~~~\n\n\nA paragraph.\n";
    assert_eq!(entries(&style, &text.replace('\n', "\r\n")), []);
}
