//! The tests a style with Ω-native rules passes to be nameable (README,
//! "Which styles can be named"). For every value `omega_style::proven` lists
//! for a choice: text that follows the style keeps no entry, text that
//! departs keeps one exactly where it departs, and the bytes come back.
//!
//! Each value is put into the accepted CommonMark draft in turn, so the draft's
//! own values are covered too, with the other choices as the draft has them.

use std::collections::BTreeSet;
use std::path::PathBuf;

use omega_md::residual::{Choice, Value, residual, write};
use omega_style::{Config, Format, Proven, proven, unnameable};

fn draft() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/styles/drafts/community-commonmark.toml");
    std::fs::read_to_string(path).unwrap()
}

/// The draft with `key` set to the TOML `value`, for each pair.
fn style(changes: &[(&str, &str)]) -> Config {
    let mut text = draft();
    for (key, value) in changes {
        let head = format!("\n{key} = ");
        let from = text.find(&head).expect(key) + 1;
        let to = from + text[from..].find('\n').unwrap();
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

type Departure = (String, Vec<(usize, Choice, Value)>);

/// A text that follows the style where `key` is the TOML value `toml`, and
/// one that departs at known places, with what it should keep. The settings
/// the style needs are returned too.
fn case(key: &str, toml: &str) -> (Vec<(String, String)>, String, Option<Departure>) {
    use Choice as C;
    let bare = toml.trim_matches('"');
    let name = |v: &'static str| Value::Name(v);
    let leak = |s: &str| -> &'static str { s.to_owned().leak() };
    let other = |of: &[&'static str], not: &[&str]| -> &'static str {
        of.iter().copied().find(|v| !not.contains(v)).unwrap()
    };
    let mut set = vec![(key.to_owned(), toml.to_owned())];
    let mut with = |k: &str, v: &str| set.push((k.to_owned(), format!("\"{v}\"")));
    let (conforming, departure): (String, Option<Departure>) = match key {
        "heading-form" => (
            "# A\n\n## B\n\n### C\n".into(),
            Some((
                "# A\n\nB\n---\n\n### C\n\nD\n===\n".into(),
                vec![
                    (3, C::HeadingForm, name("setext")),
                    (8, C::HeadingForm, name("setext")),
                ],
            )),
        ),
        "atx-closing-hashes" => {
            let (yes, no) = ("# A #\n\n## B ##\n", "# A\n\n## B\n");
            let (mine, theirs, seen) = if toml == "true" {
                (yes, no, "no")
            } else {
                (no, yes, "yes")
            };
            (
                mine.into(),
                Some((
                    theirs.into(),
                    vec![
                        (1, C::ClosingHashes, name(seen)),
                        (3, C::ClosingHashes, name(seen)),
                    ],
                )),
            )
        }
        "bullet" | "adjacent-bullet" => {
            let all = ["-", "+", "*"];
            let (first, second) = if key == "bullet" {
                (leak(bare), other(&all, &[bare]))
            } else {
                (other(&all, &[bare]), leak(bare))
            };
            with("bullet", first);
            with("adjacent-bullet", second);
            let third = other(&all, &[first, second]);
            let conforming = format!("{first} a\n{first} b\n\n{second} c\n");
            let departure = if key == "bullet" {
                // The first list departs; the list after it then doesn't
                // follow the style's bullet, so is predicted to have it.
                (
                    format!("{third} a\n{third} b\n\n{first} c\n"),
                    vec![(1, C::Bullet, name(third))],
                )
            } else {
                (
                    format!("{first} a\n\n{third} c\n"),
                    vec![(3, C::Bullet, name(third))],
                )
            };
            (conforming, Some(departure))
        }
        "ordered-delimiter" | "adjacent-ordered-delimiter" => {
            let (first, second) = if (key == "ordered-delimiter") == (bare == ".") {
                (".", ")")
            } else {
                (")", ".")
            };
            with("ordered-delimiter", first);
            with("adjacent-ordered-delimiter", second);
            let conforming = format!("1{first} a\n2{first} b\n\n1{second} c\n");
            let departure = if key == "ordered-delimiter" {
                (
                    format!("p\n\n1{second} a\n2{second} b\n"),
                    vec![(3, C::OrderedDelimiter, name(second))],
                )
            } else {
                // Two lists in a row can't share a delimiter, so a document
                // that doesn't follow the adjacent one has another first.
                (
                    format!("1{second} a\n\n1{first} c\n\np\n\n1{second} d\n"),
                    vec![
                        (1, C::OrderedDelimiter, name(second)),
                        (7, C::OrderedDelimiter, name(second)),
                    ],
                )
            };
            (conforming, Some(departure))
        }
        "emphasis-marker" => {
            let not = if bare == "*" { "_" } else { "*" };
            (
                format!("{bare}a{bare} and {bare}b{bare}\n"),
                Some((
                    format!("{bare}a{bare}\nand {not}b{not}\n"),
                    vec![(2, C::Emphasis, name(not))],
                )),
            )
        }
        "strong-marker" => {
            let not = if bare == "**" { "__" } else { "**" };
            (
                format!("{bare}a{bare} and {bare}b{bare}\n"),
                Some((
                    format!("{bare}a{bare}\nand {not}b{not}\n"),
                    vec![(2, C::Strong, name(not))],
                )),
            )
        }
        "code-block-form" => {
            let block = |form: &str| match form {
                "backtick-fence" => "```\nx\n```\n",
                _ => "~~~\nx\n~~~\n",
            };
            let not = if bare == "tilde-fence" {
                "backtick-fence"
            } else {
                "tilde-fence"
            };
            (
                format!("a\n\n{}\nb\n\n{}", block(bare), block(bare)),
                Some((
                    format!("a\n\n{}\nb\n\n{}", block(bare), block(not)),
                    vec![(9, C::CodeBlockForm, name(not))],
                )),
            )
        }
        "thematic-break" => {
            let not = if bare == "---" { "***" } else { "---" };
            (
                format!("a\n\n{bare}\n\nb\n\n{bare}\n"),
                Some((
                    format!("a\n\n{bare}\n\nb\n\n{not}\n"),
                    vec![(7, C::ThematicBreak, Value::Rule(not.into()))],
                )),
            )
        }
        "hard-break" => {
            let (mine, theirs, seen) = if bare == "backslash" {
                ("\\", "  ", "spaces")
            } else {
                ("  ", "\\", "backslash")
            };
            (
                format!("a{mine}\nb{mine}\nc\n"),
                Some((
                    format!("a{mine}\nb{theirs}\nc\n"),
                    vec![(2, C::HardBreak, name(seen))],
                )),
            )
        }
        "spaces-after-list-marker" => {
            let n: usize = toml.parse().unwrap();
            let not = n % 4 + 1;
            let (s, t) = (" ".repeat(n), " ".repeat(not));
            (
                format!("-{s}a\n-{s}b\n"),
                Some((
                    format!("-{s}a\n-{t}b\n"),
                    vec![(2, C::MarkerSpaces, Value::Count(not))],
                )),
            )
        }
        "blank-lines-between-blocks" => {
            let n: usize = toml.parse().unwrap();
            let gap = "\n".repeat(n);
            (
                format!("a\n{gap}b\n{gap}c\n"),
                Some((
                    format!("a\n{gap}b\n{gap}\nc\n"),
                    vec![(n + 3, C::BlankLines, Value::Count(n + 1))],
                )),
            )
        }
        // Soft line breaks are part of the meaning, so no text departs.
        "line-wrap" => ("a b c\nd\ne f\n".into(), None),
        "line-ending" => {
            let (mine, theirs, seen) = if bare == "lf" {
                ("\n", "\r\n", "crlf")
            } else {
                ("\r\n", "\n", "lf")
            };
            let text = "# A\n\n- b\n- c\n\n> d\n> e\n\n```\nf\n\ng\n```\n\n<!-- h\ni -->\n";
            (
                text.replace('\n', mine),
                Some((
                    format!("a{mine}b{theirs}c{mine}"),
                    vec![(2, C::LineEnding, name(seen))],
                )),
            )
        }
        "final-newline" => (
            "a\n\nb\n".into(),
            Some(("a\n\nb".into(), vec![(3, C::LineEnding, name("none"))])),
        ),
        _ => panic!("no case for {key}"),
    };
    (set, conforming, departure)
}

fn toml_values(proven: Proven) -> Vec<String> {
    match proven {
        Proven::Strings(values) => values.iter().map(|v| format!("\"{v}\"")).collect(),
        Proven::Bools(values) => values.iter().map(ToString::to_string).collect(),
        Proven::Integers(values) => values.iter().map(ToString::to_string).collect(),
        Proven::Transitions(_) | Proven::Adornments(_) => panic!("an rST choice"),
    }
}

#[test]
fn every_proven_value_passes() {
    for &(key, values) in proven(Format::Markdown) {
        for value in toml_values(values) {
            let (set, conforming, departure) = case(key, &value);
            let set: Vec<(&str, &str)> =
                set.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            let style = style(&set);
            assert_eq!(entries(&style, &conforming), [], "{key} = {value}");
            if let Some((text, expected)) = departure {
                assert_eq!(
                    entries(&style, &text),
                    expected,
                    "{key} = {value}: {text:?}"
                );
            }
        }
    }
}

#[test]
fn every_choice_the_draft_fixes_is_tested() {
    let tested: BTreeSet<&str> = proven(Format::Markdown).iter().map(|p| p.0).collect();
    let config = style(&[]);
    let fixed: BTreeSet<&str> = config.fixed_choices().map(|c| c.0).collect();
    assert_eq!(fixed, tested);
}

/// Values are proven one at a time beside the draft's others. This is a
/// check, not a proof, that they also hold together: the draft's sample
/// respelled with many other values at once keeps nothing.
#[test]
fn other_values_together_keep_nothing() {
    let style = style(&[
        ("atx-closing-hashes", "true"),
        ("bullet", "\"*\""),
        ("adjacent-bullet", "\"+\""),
        ("ordered-delimiter", "\")\""),
        ("adjacent-ordered-delimiter", "\".\""),
        ("emphasis-marker", "\"_\""),
        ("strong-marker", "\"__\""),
        ("code-block-form", "\"tilde-fence\""),
        ("thematic-break", "\"* * *\""),
        ("hard-break", "\"spaces\""),
        ("spaces-after-list-marker", "2"),
        ("blank-lines-between-blocks", "2"),
        ("line-ending", "\"crlf\""),
    ]);
    let text = "# T #\n\n\nA _word_, a __strong__ one  \nand more.\n\n\n## P ##\n\n\n\
                *  one\n*  two\n   *  nested\n\n\n+  other\n\n\n1)  first\n\n\n1.  second\n\n\n\
                ~~~sh\nls\n~~~\n\n\n* * *\n\n\n> quoted\n>\n>\n> *  in a quote\n";
    assert_eq!(entries(&style, &text.replace('\n', "\r\n")), []);
}
