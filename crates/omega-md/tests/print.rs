//! Printing a document in a style (README, "Printing a document in a style";
//! `tasks/closed/261224-print-in-style.md`, criteria P1 to P5).

use std::path::PathBuf;

use omega_md::print::print;
use omega_roundtrip::{ALL, Format, discover};
use omega_style::Config;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn style() -> Config {
    let path = root().join("docs/styles/drafts/community-commonmark.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn printed(source: &str) -> String {
    print(source, &style())
        .unwrap_or_else(|why| panic!("{source:?}: {why}"))
        .text
}

#[test]
fn departures_are_rewritten_and_counted() {
    let result = print(
        "Title\n=====\nText __bold__ and _soft_.   \n\n\n\n+ a\n+ b\n~~~\nx\n~~~",
        &style(),
    )
    .unwrap();
    assert_eq!(
        result.text,
        "# Title\n\nText **bold** and *soft*.\n\n- a\n- b\n\n```\nx\n```\n"
    );
    assert_eq!(result.rewritten["heading-form"], 1);
    assert_eq!(result.rewritten["bullet"], 1);
    assert!(result.rewritten["blank-lines-between-blocks"] >= 2);
}

/// P4: what no style has a say in stays as written.
#[test]
fn the_documents_own_choices_stay() {
    for source in [
        "wrapped\nby hand\n",
        "a \\$ b \\_ c &nbsp; &copy;\n",
        "1. a\n1. b\n1. c\n",
        "3. a\n7. b\n",
        "`` a ` b `` and ```` ``` ````\n",
        "`` x ``\n",
        "[a][r]\n\n[r]: /u\n[s]: /v\n",
        "text <!-- c -->\n\n<!-- d -->\n",
    ] {
        assert_eq!(printed(source), source);
    }
}

/// P2: a blank line inside a list is what makes it loose.
#[test]
fn a_list_stays_tight_or_loose() {
    for source in [
        "- a\n- b\n",
        "- a\n\n- b\n",
        "- a\n  - n\n- b\n",
        "- a:\n  ```\n  code\n  ```\n- b\n",
        "- a:\n\n  more\n",
    ] {
        assert_eq!(printed(source), source);
    }
    assert_eq!(printed("- a\n\n\n\n- b\n"), "- a\n\n- b\n");
    assert_eq!(printed("intro\n+ a\n+ b\n"), "intro\n\n- a\n- b\n");
}

#[test]
fn front_matter_is_left_as_it_is() {
    let source = "---\ntitle:  x\n---\n\nTitle\n=====\n";
    assert_eq!(printed(source), "---\ntitle:  x\n---\n\n# Title\n");
    assert_eq!(printed("---\n\na\n"), "---\n\na\n");
}

/// P1: a cell may be spelled in the style, and the table stays a GFM table.
#[test]
fn a_table_keeps_its_cells() {
    assert_eq!(
        printed("| _a_ \\| b | c |\n|---|---|\n| 1 | `x` |\n"),
        "| *a* \\| b | c |\n|---|---|\n| 1 | `x` |\n"
    );
}

/// P1: where the result would be read otherwise, nothing is printed. A
/// footnote's indented second paragraph is indented code to CommonMark, which
/// the style writes as a fence.
#[test]
fn a_change_of_meaning_is_refused() {
    let why = print("a[^1]\n\n[^1]: one\n\n    two\n", &style()).unwrap_err();
    assert!(why.contains("read differently"), "{why}");
}

#[test]
fn what_the_walk_does_not_write_is_refused() {
    let why = print("a\rb\r", &style()).unwrap_err();
    assert!(why.contains("line "), "{why}");
}

#[test]
fn line_endings_and_marks_follow_the_style() {
    assert_eq!(printed("\u{feff}a\r\nb\r\n"), "a\nb\n");
    assert_eq!(printed(""), "");
}

/// P1 and P3 over the corpus and the project's own documents: whatever is
/// printed is a fixed point, and most documents are printed.
#[test]
fn corpus_and_dogfood_print_to_a_fixed_point() {
    let style = style();
    let (mut done, mut refused) = (0, Vec::new());
    for d in discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == Format::Markdown)
    {
        let source = std::fs::read_to_string(root().join(&d.path)).unwrap();
        match print(&source, &style) {
            Ok(first) => {
                let again = print(&first.text, &style).unwrap();
                assert_eq!(again.text, first.text, "{}", d.path.display());
                assert!(again.rewritten.is_empty(), "{}", d.path.display());
                done += 1;
            }
            Err(why) => refused.push(format!("{}: {why}", d.path.display())),
        }
    }
    assert!(done >= 150, "only {done} printed; refused: {refused:#?}");
}
