//! The residual of a Markdown document under a style (README, "The
//! residual"; `tasks/closed/261217-residual-commonmark.md`, criteria R1 to R5).

use std::path::PathBuf;

use omega_core::{Embed, Kind};
use omega_md::residual::{Choice, Reading, Value, residual, write};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{ALL, Format, discover};
use omega_style::Config;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn style() -> Config {
    let path = root().join("docs/styles/drafts/community-commonmark.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Each Markdown file of the corpus and dogfood, with its text.
fn documents() -> Vec<(String, String)> {
    discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == Format::Markdown)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path.display().to_string(), text)
        })
        .collect()
}

/// Read `source`, and check that the meaning, the style and the residual give
/// it back.
#[track_caller]
fn read(source: &str) -> Reading {
    let style = style();
    let reading = residual(source, &style).unwrap_or_else(|why| panic!("{source:?}: {why}"));
    let back = write(&reading.meaning, &style, &reading.residual);
    assert_eq!(back.as_deref(), Ok(source));
    reading
}

/// The entries of `source`, as `(line, choice, value)`.
#[track_caller]
fn entries(source: &str) -> Vec<(usize, Choice, Value)> {
    read(source).entries
}

type Entry = (usize, Choice, Value);

fn name(value: &'static str) -> Value {
    Value::Name(value)
}

fn layout(value: &str) -> Value {
    Value::Layout(value.to_owned())
}

/// R1: every corpus document is given back. A dogfood
/// document may hold something not yet covered, and is then refused; one that
/// is read must be given back.
#[test]
fn corpus_and_dogfood_documents_come_back_or_are_refused() {
    let style = style();
    let mut refused = Vec::new();
    let mut covered = 0;
    let documents = documents();
    for (path, source) in &documents {
        match residual(source, &style) {
            Ok(reading) => {
                let back = write(&reading.meaning, &style, &reading.residual);
                assert_eq!(back.as_deref(), Ok(source.as_str()), "{path}");
                covered += 1;
            }
            Err(why) => refused.push((path.clone(), why.reason)),
        }
    }
    let in_corpus: Vec<_> = refused
        .iter()
        .filter(|(path, _)| path.starts_with("corpus/"))
        .collect();
    assert!(in_corpus.is_empty(), "{in_corpus:?}");
    // A floor, so that coverage can't quietly fall away.
    assert!(
        covered * 10 >= documents.len() * 9,
        "{covered} of {}: {refused:?}",
        documents.len()
    );
}

/// R2: text that follows the style and Ω's writing rules keeps nothing.
#[test]
fn canonical_text_keeps_nothing() {
    let canonical = "\
# Title

A *word*, a **strong** one, `code`, [a link](url \"t\") and <http://a.org>.
A second line\\
after a hard break.

## Part

- one
- two
  - nested
  - [ ] a task

* an adjacent list

1. first
2. second

3) an adjacent numbered list

> quoted
> over two lines
>
> - and a list

```sh
ls

pwd
```

---

<!-- a comment -->

| a | b |
";
    assert_eq!(entries(canonical), []);
    let sample = std::fs::read_to_string(root().join("docs/styles/drafts/sample-commonmark.md"));
    assert_eq!(entries(&sample.unwrap()), []);
}

/// R3: for each choice the style fixes, a departure keeps one entry, where it
/// departs, and nothing else.
#[test]
fn each_departure_from_a_fixed_choice_keeps_one_entry_where_it_is() {
    use Choice as C;
    let cases: &[(&str, usize, Choice, Value)] = &[
        ("# T\n\nU\n---\n", 3, C::HeadingForm, name("setext")),
        ("# T\n\n## U ##\n", 3, C::ClosingHashes, name("yes")),
        ("a\n\n+ one\n+ two\n", 3, C::Bullet, name("+")),
        ("- one\n\n+ two\n", 3, C::Bullet, name("+")),
        ("a\n\n1) one\n2) two\n", 3, C::OrderedDelimiter, name(")")),
        ("*a* and _b_\n", 1, C::Emphasis, name("_")),
        ("**a** and __b__\n", 1, C::Strong, name("__")),
        (
            "a\n\n~~~\nx\n~~~\n",
            3,
            C::CodeBlockForm,
            name("tilde-fence"),
        ),
        ("a\n\n***\n", 3, C::ThematicBreak, Value::Rule("***".into())),
        ("a  \nb\n", 1, C::HardBreak, name("spaces")),
        ("- one\n-  two\n", 2, C::MarkerSpaces, Value::Count(2)),
        ("a\n\n\nb\n", 2, C::BlankLines, Value::Count(2)),
        ("a\n- b\n", 2, C::BlankLines, Value::Count(0)),
        ("a\r\nb\n", 1, C::LineEnding, name("crlf")),
        ("a\nb", 2, C::LineEnding, name("none")),
    ];
    for (source, line, choice, value) in cases {
        assert_eq!(
            entries(source),
            [(*line, *choice, value.clone())],
            "{source:?}"
        );
    }
}

/// R4: what the style doesn't name is kept only where it isn't what Ω writes,
/// and each entry says only what it is about.
#[test]
fn other_choices_are_kept_where_omega_would_write_otherwise() {
    use Choice as C;
    let cases: &[(&str, &[Entry])] = &[
        ("- a\nlazy\n", &[(2, C::LinePrefix, layout(""))]),
        ("> a\nlazy\n", &[(2, C::LinePrefix, layout(""))]),
        ("a \nb\n", &[(1, C::TrailingSpace, layout(" "))]),
        // An escape the writer would make is no entry; one it wouldn't, and
        // a character it would escape that is written plain, are.
        ("a\\#b\n", &[(1, C::Spelled, Value::Flag(true))]),
        ("\\*a\n", &[]),
        ("*a\n", &[(1, C::Spelled, Value::Flag(false))]),
        ("a * b\n", &[]),
        (
            "a &amp; b\n",
            &[(1, C::Spelled, Value::Reference("&amp;".into()))],
        ),
        ("- a\n\n- b\n", &[(2, C::ListGap, Value::Count(1))]),
        (
            "1. a\n1. b\n",
            &[(2, C::ItemNumber, Value::Number("1".into()))],
        ),
        ("````\na\n````\n", &[(1, C::FenceLength, Value::Count(4))]),
        (
            "`` a ``\n",
            &[
                (1, C::CodeTicks, Value::Count(2)),
                (1, C::CodePadding, Value::Flag(true)),
            ],
        ),
        (">a\n", &[(1, C::QuoteSpace, Value::Flag(false))]),
        // A code span's value holds a space where the source wraps it; the
        // break is an entry, and the next line's indentation is layout like
        // a text line's.
        ("a `p\nq` b\n", &[(1, C::CodeBreak, Value::Flag(true))]),
        (
            "a `p\n   q` b\n",
            &[
                (1, C::CodeBreak, Value::Flag(true)),
                (2, C::LinePrefix, layout("   ")),
            ],
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(entries(source), *expected, "{source:?}");
    }
}

/// Shapes that need the walk to look past a prefix or a marker.
#[test]
fn awkward_shapes_come_back() {
    for source in [
        "",
        "\n\n",
        "\u{feff}# T\n",
        "- - a\n  - b\n",
        "- 1. a\n- > b\n  > c\n",
        "> ```\n>   x\n>\n> ```\n",
        "- a\n\n  ```\n    x\n  ```\n",
        "- `a\n      b` c\n",
        "a `p  \n\t q` b\r\nc `x\r\ny`\r\n",
        "> - a ` p\n>   q `\n> `\n> foo\n> `\n",
        "> a `p\nq` lazy\n",
        "`  a`\n\n` a `\n\n` `\n",
        "-\n  a\n",
        "- \n\nb\n",
        "- <!-- c -->\n",
        "a\n\n    code\n\n      more\n",
        "## A *title* over\ntwo lines\n-----\n",
        "Title\n===\n",
        "```\nunclosed\n",
        "[x]: /u 't'\n\n[x] and [y](<a b> (t))\n",
    ] {
        let style = style();
        let reading = match residual(source, &style) {
            Ok(reading) => reading,
            Err(why) => panic!("{source:?}: {why}"),
        };
        let back = write(&reading.meaning, &style, &reading.residual);
        assert_eq!(back.as_deref(), Ok(source));
    }
}

/// A construct the walk doesn't write refuses the whole document: no part of
/// one is carried as text outside its meaning.
#[test]
fn an_uncovered_construct_refuses_the_document() {
    let source = "a\rb\n";
    let Err(why) = residual(source, &style()) else {
        let reading = read(source);
        panic!("{source:?} was read: {:?}", reading.entries);
    };
    assert_eq!(why.line, 1, "{source:?}: {why}");
}

/// Shapes that were refused until `tasks/closed/261222-residual-refused-shapes.md`.
#[test]
fn shapes_that_used_to_be_refused_come_back() {
    for source in [
        // Definition lists: terms, classifiers, several definitions or none.
        "<!-- omega:definitions -->\n\n- a\n\n  x\n\n- b  \n  *c*\n\n  y\n\n  - z\n",
        "<!-- omega:definitions -->\n* a : <!-- omega:classifier -->b\\\n  c\n* d\n\n- e\n",
        "> <!-- omega:definitions -->\n>\n> + a\n>\n>   <!-- omega:definition -->\n>\n>   \
         <!-- omega:definition -->\n>\n>   b\n",
        // Indented code whose first line is indented further, or is a fence.
        "a\n\n        x\n    y\n",
        "    ```\n    x\n\n        y\n",
        "- a\n\n          x\n",
        "> a\n>\n>         x\n",
        "1.      x\n",
        // Blanks and tabs after a marker.
        ">   a\n",
        ">>  a\n",
        "- >  a\n",
        ">   <!-- c -->\n",
        "-\titem\n-\ttwo\n",
        // Lines of quote marks at either end of a quote.
        "> a\n>\n",
        "> a\n>\n\nb\n",
        ">\n> a\n",
        "> - a\n>\n> b\n>\n",
        "> > a\n> >\n>\n> b\n",
        ">\n",
        "  >\n- x\n",
        // Around a hard break and a title.
        "a \\\nb\n",
        "[a](/u  \"t\")\n",
        // Math is a fence labelled `math`.
        "```math\nx = 1\n```\n",
        "> ```math\n> a\n> b\n> ```\n",
    ] {
        read(source);
    }
}

/// Text that used to be in no node of the meaning, so that the walk refused
/// the document (`tasks/closed/261222-md-text-missing-from-meaning.md`).
#[test]
fn text_that_is_now_in_the_meaning_comes_back() {
    for source in [
        "``` python {.numberLines}\nx\n```\n",
        "```python extra  \nx\n```\n",
        "~~~a`b\nx\n~~~\n",
        "```python a b\n```\n",
        "[a](u){width=1}\n",
        "[a](u){k=\"v w\" .c}\nx\n",
        "[a](u)<!-- omega:attributes {.c} -->\n",
        "&#9;foo\n",
        "&#32;foo\n",
        "foo&#32;\n",
        "&#32;\n",
        "a\n&#32;b\n",
        "a&#32;\\\nb\n",
        "# &#32;a\n",
        "- &#32;a\n",
        "*&#32;a*\n",
    ] {
        read(source);
    }
}

/// R5: no kept value can hold a stretch of the document.
#[test]
fn a_kept_value_is_layout_a_mark_or_a_number() {
    let style = style();
    for (path, source) in documents() {
        let Ok(reading) = residual(&source, &style) else {
            continue;
        };
        for (line, choice, value) in reading.entries {
            let allowed = match &value {
                Value::Flag(_) | Value::Count(_) | Value::Name(_) => true,
                Value::Layout(s) => s.chars().all(|c| matches!(c, ' ' | '\t' | '>')),
                Value::Rule(s) => s.chars().all(|c| matches!(c, ' ' | '\t' | '-' | '*' | '_')),
                Value::Reference(s) => s.len() <= 34 && s.starts_with('&') && s.ends_with(';'),
                Value::Number(s) => s.bytes().all(|b| b.is_ascii_digit()),
                // A section adornment's character: rST's, not Markdown's.
                Value::Mark(_) => false,
                // What stands around an rST table's cells.
                Value::Border(_) | Value::Word(_) => false,
            };
            assert!(allowed, "{path}:{line}: {choice:?} {value:?}");
        }
    }
}

/// R3 over real text: for the choices the spelling inventory counts one node
/// at a time, the entries are as many as the places it finds spelled another
/// way. The inventory reads the parser's tree and shares nothing with the
/// walk.
#[test]
fn entries_match_the_departures_the_inventory_counts() {
    let style = style();
    let checked = [
        ("heading form", Choice::HeadingForm, "ATX"),
        ("ATX closing hashes", Choice::ClosingHashes, "no"),
        ("emphasis marker", Choice::Emphasis, "*"),
        ("strong marker", Choice::Strong, "**"),
        ("code block form", Choice::CodeBlockForm, "backtick fence"),
        ("thematic break", Choice::ThematicBreak, "---"),
        ("hard break", Choice::HardBreak, "backslash"),
    ];
    let mut departures = 0;
    for (path, source) in documents() {
        let Ok(reading) = residual(&source, &style) else {
            continue;
        };
        let parser = Panache::new(Flavor::CommonMark);
        let tree = parser.embed(&source);
        // The inventory sees nothing inside an opaque node, and neither does
        // the walk.
        let inventory = parser.spellings(&tree, &source);
        for (counted, choice, fixed) in checked {
            let departing: usize = inventory
                .choices()
                .filter(|(c, _)| c.name == counted)
                .flat_map(|(_, spellings)| spellings)
                .filter(|s| s.value.as_deref() != Some(fixed))
                .map(|s| s.count)
                .sum();
            let kept = reading.entries.iter().filter(|e| e.1 == choice).count();
            assert_eq!(kept, departing, "{path}: {counted}");
            departures += departing;
        }
        assert!(
            tree.preorder()
                .iter()
                .all(|&n| !matches!(tree.node(n).kind, Kind::Locked { .. }))
        );
    }
    assert!(departures > 0, "nothing was checked");
}
