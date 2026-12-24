//! Printing an rST document in a style (README, "Printing a document in a
//! style"; `tasks/closed/261224-print-in-style.md`, criteria P1 to P5).

use std::path::PathBuf;

use omega_rst::print::print;
use omega_style::Config;

fn style() -> Config {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/styles/drafts/community-rst.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn printed(source: &str) -> String {
    let first = print(source, &style()).unwrap_or_else(|why| panic!("{source:?}: {why}"));
    let again = print(&first.text, &style()).unwrap();
    assert_eq!(again.text, first.text, "{source:?}");
    first.text
}

#[test]
fn departures_are_rewritten() {
    assert_eq!(
        printed("Title\n-----\n\n\n- a\n- b\n"),
        "#####\nTitle\n#####\n\n* a\n* b\n"
    );
}

/// P2 and P4: what no style has a say in stays as written.
#[test]
fn the_documents_own_choices_stay() {
    for source in [
        "See `a <http://a.example>`__ and `b <http://b.example>`_.\n",
        "a::\n\n   three columns\n",
        "text\n\n  a quote two in\n",
        "a \\* b\n",
        "#. a\n#. b\n",
        "* a\n\n* b\n",
        "* a\n\n..\n\n- b\n",
    ] {
        assert_eq!(printed(source), source);
    }
}

/// P1: an ill-formed document isn't turned into a well-formed one.
#[test]
fn text_indented_against_a_paragraph_is_refused() {
    let why = print("one\ntwo,\n    three\n", &style()).unwrap_err();
    assert!(why.contains("docutils reports"), "{why}");
}

#[test]
fn what_the_walk_does_not_write_is_refused() {
    let why = print("a\tb\n", &style()).unwrap_err();
    assert!(why.contains("tab"), "{why}");
}
