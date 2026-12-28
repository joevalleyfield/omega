//! The residual of an rST document under a style (README, "The residual";
//! `tasks/open/261218-residual-rst.md`).

use std::path::PathBuf;

use omega_roundtrip::{ALL, Format, discover};
use omega_rst::residual::{Choice, Reading, Value, residual, write};
use omega_style::Config;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn style() -> Config {
    let path = root().join("docs/styles/drafts/community-rst.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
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

type Entry = (usize, Choice, Value);

#[track_caller]
fn entries(source: &str) -> Vec<Entry> {
    read(source).entries
}

fn name(value: &'static str) -> Value {
    Value::Name(value)
}

/// Each rST file of the corpus and dogfood, with its text.
fn documents() -> Vec<(String, String)> {
    discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == Format::Rst)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path.display().to_string(), text)
        })
        .collect()
}

// R1

#[test]
fn every_corpus_and_dogfood_document_is_given_back_or_refused_with_a_reason() {
    let style = style();
    let documents = documents();
    assert!(documents.len() >= 18, "{}", documents.len());
    let mut covered = 0;
    let mut refused = Vec::new();
    for (path, text) in &documents {
        match residual(text, &style) {
            Ok(reading) => {
                let back = write(&reading.meaning, &style, &reading.residual);
                assert_eq!(back.as_deref(), Ok(text.as_str()), "{path}");
                covered += 1;
            }
            Err(why) => refused.push((path.clone(), why.reason)),
        }
    }
    // The one tab: the meaning holds it as spaces.
    assert_eq!(covered, documents.len() - 1, "{refused:?}");
    assert_eq!(refused.len(), 1);
    assert!(refused[0].0.ends_with("mixed-style.rst"), "{refused:?}");
    assert!(refused[0].1.starts_with("a tab"), "{refused:?}");
}

// R2

#[test]
fn the_draft_sample_keeps_no_entry_for_a_choice_the_style_fixes() {
    let text = std::fs::read_to_string(root().join("docs/styles/drafts/sample-rst.rst")).unwrap();
    // The one entry is the literal block's indentation (3 here), which the
    // style doesn't name and Ω writes as 4.
    let found = entries(&text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].1, Choice::CodeIndent);
    assert_eq!(found[0].2, Value::Count(3));
}

#[test]
fn a_canonical_document_with_each_container_keeps_none() {
    let text = "\
#####
Title
#####

A paragraph that goes
on over two lines, with *emphasis*, **strong** and ``code``.

* One
* Two

  * Nested

    Its second paragraph::

        literal

- Another list

1. First
2. Second

----------

    A quote.

.. note::

   An opaque directive.
";
    assert_eq!(entries(text), []);
}

// R3

/// The entries of a canonical text and of a text that departs from it in one
/// choice.
#[track_caller]
fn departs(canonical: &str, departure: &str) -> Vec<Entry> {
    assert_eq!(entries(canonical), [], "{canonical:?}");
    entries(departure)
}

#[test]
fn a_section_adornment_that_differs_keeps_one_entry_per_departing_part() {
    let found = departs("#####\nTitle\n#####\n", "*****\nTitle\n*****\n");
    assert_eq!(found, [(1, Choice::SectionMark, Value::Mark('*'))]);
    let found = departs("#####\nTitle\n#####\n", "Title\n#####\n");
    assert_eq!(found, [(1, Choice::Overline, Value::Flag(false))]);
    // A longer underline than the title needs.
    let found = departs("#####\nTitle\n#####\n", "########\nTitle\n########\n");
    assert_eq!(
        found,
        [
            (1, Choice::OverlineLength, Value::Count(8)),
            (3, Choice::UnderlineLength, Value::Count(8)),
        ]
    );
    // A level the style doesn't list is kept at every title.
    let deep = "\
###
One
###

***
Two
***

Three
=====

Four
----

Five
^^^^

Six
\"\"\"

Seven
+++++
";
    let found = entries(deep);
    assert_eq!(
        found,
        [
            (21, Choice::Overline, Value::Flag(false)),
            (22, Choice::SectionMark, Value::Mark('+')),
        ]
    );
}

#[test]
fn a_bullet_and_an_adjacent_bullet_that_differ_keep_one_entry_each() {
    let found = departs("* a\n* b\n", "- a\n- b\n");
    assert_eq!(found, [(1, Choice::Bullet, name("-"))]);
    // The style gives the list after a list the other mark.
    assert_eq!(entries("* a\n\n- b\n"), []);
    let found = entries("* a\n\n+ b\n");
    assert_eq!(found, [(3, Choice::Bullet, name("+"))]);
}

#[test]
fn an_ordered_delimiter_that_differs_keeps_one_entry() {
    let found = departs("1. a\n2. b\n", "1) a\n2) b\n");
    assert_eq!(found, [(1, Choice::OrderedDelimiter, name(")"))]);
    // The numbers are a choice of each item.
    let found = entries("#. a\n#. b\n");
    assert_eq!(
        found,
        [
            (1, Choice::ItemNumber, Value::Number("#".into())),
            (2, Choice::ItemNumber, Value::Number("#".into())),
        ]
    );
    assert_eq!(entries("2. a\n3. b\n"), []);
}

#[test]
fn a_transition_that_differs_keeps_one_entry() {
    let found = departs("a\n\n----------\n\nb\n", "a\n\n==========\n\nb\n");
    assert_eq!(
        found,
        [(3, Choice::Transition, Value::Rule("==========".into()))]
    );
}

#[test]
fn spaces_after_a_marker_blank_lines_and_line_endings_that_differ_keep_one_entry() {
    let found = departs("* a\n", "*  a\n");
    assert_eq!(found, [(1, Choice::MarkerSpaces, Value::Count(2))]);
    let found = departs("a\n\nb\n", "a\n\n\nb\n");
    assert_eq!(found, [(2, Choice::BlankLines, Value::Count(2))]);
    let found = departs("a\n\nb\n", "a\n\nb");
    assert_eq!(found, [(3, Choice::LineEnding, name("none"))]);
    let found = departs("a\nb\n", "a\r\nb\r\n");
    assert_eq!(
        found,
        [
            (1, Choice::LineEnding, name("crlf")),
            (2, Choice::LineEnding, name("crlf")),
        ]
    );
}

#[test]
fn what_the_style_leaves_free_is_kept_where_ways_of_writing_it_differ() {
    // Ω writes a literal block 4 columns in, a quote 4, a list item with the
    // style's one space; wrapping is in the meaning, so it costs nothing.
    assert_eq!(entries("a::\n\n    b\n"), []);
    assert_eq!(
        entries("a::\n\n  b\n"),
        [(3, Choice::CodeIndent, Value::Count(2))]
    );
    assert_eq!(entries("    q\n"), []);
    assert_eq!(
        entries("      q\n"),
        [(1, Choice::QuoteIndent, Value::Count(6))]
    );
    assert_eq!(entries("a b\nc d\ne\n"), []);
    assert_eq!(
        entries("a   \nb\n"),
        [(1, Choice::TrailingSpace, Value::Layout("   ".into()))]
    );
}

#[test]
fn the_three_ways_a_literal_block_is_introduced_are_each_read() {
    assert_eq!(entries("Text::\n\n    code\n"), []);
    assert_eq!(entries("Text:\n\n    code\n"), []);
    // `Text ::` reads as `Text`, so predicted for text without a colon.
    assert_eq!(entries("Text ::\n\n    code\n"), []);
    // Its own line: predicted for a block with no paragraph before it.
    assert_eq!(entries("::\n\n    code\n"), []);
    let found = entries("Text.\n\n::\n\n    code\n");
    assert_eq!(found, [(1, Choice::LiteralMarker, name("expanded"))]);
}

#[test]
fn a_comment_of_nothing_but_two_dots_is_a_flag_not_text() {
    let found = entries("* a\n\n..\n\n- b\n");
    assert_eq!(found, [(3, Choice::EmptyComment, Value::Flag(true))]);
}

#[test]
fn an_admonitions_own_line_is_kept_where_the_author_wrote_it_otherwise() {
    assert_eq!(entries(".. note::\n\n   a\n"), []);
    assert_eq!(entries(".. admonition:: T\n   :class: tip\n\n   a\n"), []);
    assert_eq!(
        entries(".. NOTE:: a\n"),
        [
            (1, Choice::DirectiveName, Value::Word("NOTE".into())),
            (1, Choice::DirectiveSpace, Value::Layout(" ".into())),
        ]
    );
    assert_eq!(
        entries(".. note::\n  a\n"),
        [
            (1, Choice::DirectiveIndent, Value::Count(2)),
            (2, Choice::DirectiveGap, Value::Count(0)),
        ]
    );
}

#[test]
fn escapes_are_kept_where_the_meaning_drops_or_changes_them() {
    let found = entries("a\\*b and\\ c\n");
    assert_eq!(
        found,
        [
            (1, Choice::Escape, Value::Flag(true)),
            (1, Choice::EscapedSpace, Value::Count(1)),
        ]
    );
    // A backslash is written with one, as predicted.
    assert_eq!(entries("a\\\\b\n"), []);
}

#[test]
fn links_are_written_as_an_address_or_as_a_phrase() {
    assert_eq!(entries("see https://example.com/x here\n"), []);
    assert_eq!(
        entries("see `the page <https://example.com/x>`_ here\n"),
        []
    );
    let found = entries("see `the page <https://example.com/x>`__ here\n");
    assert_eq!(found, [(1, Choice::LinkForm, name("anonymous"))]);
    let found = entries("see `the page\n<https://example.com/x>`_ here\n");
    assert_eq!(found, [(1, Choice::LinkSpace, name("break"))]);
}

// The refusals

#[test]
fn what_the_walk_cannot_write_refuses_the_document_with_a_line_and_a_reason() {
    let style = style();
    for (source, line, reason) in [
        ("a\n\n\tb\n", 3, "a tab"),
        ("a\rb\n", 1, "a bare carriage return"),
        (
            "a\n\n.. math:: \n\n   x^2\n\n.. omega:math:DISPLAY\n   x$\n",
            7,
            "an annotation comment",
        ),
    ] {
        let why = residual(source, &style).unwrap_err();
        assert_eq!(why.line, line, "{source:?}: {why}");
        assert!(why.reason.starts_with(reason), "{source:?}: {why}");
    }
}

/// Shapes that were refused until
/// `tasks/closed/261222-residual-refused-shapes.md`.
#[test]
fn shapes_that_used_to_be_refused_come_back() {
    for source in [
        "\u{feff}a\n",
        // A comment whose text starts on the next line.
        "a\n\n..\n   b\n",
        "..\n   .. class:: x\n\n   b\n",
        // docutils reads a form feed as a space.
        "a\n\n..\u{c} Emacs settings\n\n   x\n",
        // The same with nothing after it but, at most, more such space.
        "text\n\n..\u{c}\n",
        "- a\n\n..\u{c}\n",
        "text\n\n..\u{c}",
        "text\n\n..\u{b}\n\nb\n",
        "text\n\n..\n   \u{c}\n",
        "text\r\n\r\n..\u{c}\r\n",
        // Links: the address on the next line, or alone and anonymous.
        "The `notes\n<a.html>`__.\n",
        "* `W for\n  <h.html>`__\n",
        "`<a.html>`__\n",
        "Text  ::\n\n    x\n",
        // What a definition list's text shows, and any other text.
        "`a  <b.html>`__ and `c <sec: d e>`__\n",
        "a\n\n  - b\n\n  ::\n\n    x\n",
        "A term \\\n    its definition\n\nA term\\\n    its definition\n",
        ".. math::\n\n   a\n     b\n\nc\n\n  .. math::\n    x\n",
        // Definition lists: terms, classifiers, one to a line or spaced.
        "a : b  :  *c*\n  x\nd \\: e\n     deep\n\n   less\n\nf\n  ::\n\n    x\n",
        "a\n  .. omega:same-as-next\n\nb\n  .. omega:no-definition\n\nc\n  ..\n",
        "a\n  x\n\n  .. omega:definition\n\n  y\nb\n  .. omega:definition\n\n  .. omega:definition\n\n  z\n",
        "- a\n    b\n\n  c\n    - d\n",
        // Tables: cells of several lines, empty ones, borders between rows,
        // blanks around text, an alignment, escapes, containers.
        "=  ====\na  b\n=  ====\n1  one\n   `a\n   b <c>`_\n\\\n\n2  \\*x ``y\n   z``\n=  ====\n",
        "===  ===\n a    b\n===  ===\nc    d  \n---  ---\ne    long\n===  ===\n\ntext\n",
        "+----+---------+\n| a  |  *b     |\n|    |  c*     |\n+====+=========+\n| d  |         |\n|    | e       |\n+----+---------+\n",
        ".. omega:align left none\n\n=  =\na  b\n=  =\nc  \\- d\n=  =\n",
        "- =  =\n  a  b\n  =  =\n  c  d\n  =  =\n\n      =  =\n      a  b\n      =  =\n      c  d\n         e\n      =  =\n",
        "=  =\r\na  b\r\n=  =\r\nc  d\r\n   e\r\n=  =",
        // Admonitions: the name's case, text on the directive's line or below
        // it, close under it or not, titles, the option, and containers.
        ".. note:: a\n\n.. NOTE::\n   a\n\n..  Tip ::   a\n  b\n\n  c\n.. hint::\n\n\n     a\n",
        ".. admonition:: A *b* \\- c\n   d ``e\n   f``\n\n   g\n",
        ".. admonition::\n   T\n   :Class:  tip  \n\n\n   g\n\n\nh\n",
        ".. admonition:: Note\n   :class: note\n\n   g\n",
        "- .. note:: - a\n              b\n\n    c\n\n  d\n- .. tip::\n     .. note:: x\n        y\n",
        "  .. note:: ::\n\n       code\n\n     a\n",
        ".. note::\n\n      q\n\n   a\n\n   ..\n\n      q\n",
        ".. warning:: a\r\n   b\r\n\r\n   c",
    ] {
        read(source);
    }
}

#[test]
fn a_style_for_another_format_is_refused() {
    let path = root().join("docs/styles/drafts/community-commonmark.toml");
    let other = Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(residual("a\n", &other).is_err());
}

#[test]
fn no_kept_value_can_hold_a_stretch_of_the_document() {
    // Every value of every entry in the corpus is short and of a restricted
    // kind: a flag, a count, a name, spaces, a punctuation run, a number.
    let style = style();
    for (path, text) in documents() {
        let Ok(reading) = residual(&text, &style) else {
            continue;
        };
        for (line, choice, value) in reading.entries {
            let fine = match &value {
                Value::Flag(_) | Value::Count(_) | Value::Name(_) | Value::Mark(_) => true,
                Value::Layout(s) => s.chars().all(char::is_whitespace),
                Value::Rule(s) => {
                    s.chars().count() >= 4 && s.chars().all(|c| c.is_ascii_punctuation())
                }
                Value::Number(s) => s.chars().all(|c| c.is_ascii_alphanumeric() || c == '#'),
                Value::Reference(_) => false,
                Value::Word(s) => s.bytes().all(|b| b.is_ascii_alphabetic()),
                Value::Border(s) => s.chars().all(|c| " |+-=".contains(c)),
            };
            assert!(fine, "{path} line {line}: {} {value}", choice.name());
        }
    }
}

#[test]
fn a_cut_of_any_document_is_given_back_exactly_or_refused() {
    // Cuts at line ends and in the middle of lines make documents the corpus
    // doesn't hold; the writer must give back each it accepts.
    let style = style();
    let mut given = 0;
    let mut refused = 0;
    for (path, text) in documents() {
        let mut cuts: Vec<usize> = text.match_indices('\n').map(|(at, _)| at + 1).collect();
        cuts.extend(
            (0..text.len())
                .step_by(211)
                .filter(|&at| text.is_char_boundary(at)),
        );
        for at in cuts.into_iter().step_by(3) {
            let part = &text[..at];
            match residual(part, &style) {
                Ok(reading) => {
                    let back = write(&reading.meaning, &style, &reading.residual);
                    assert_eq!(back.as_deref(), Ok(part), "{path} cut at {at}");
                    given += 1;
                }
                Err(_) => refused += 1,
            }
        }
    }
    println!("{given} cuts given back, {refused} refused");
    assert!(given > 300, "{given} given back, {refused} refused");
}
