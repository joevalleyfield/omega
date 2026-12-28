//! Slice 5e (`tasks/closed/261218-residual-entry-owners.md`, README "The
//! residual", "Pinning the rules"): the writer's own rules are named and
//! pinned. A residual means what it means under these rules, so a change to
//! what the writer predicts has to change [`RULES`], and this test is what
//! notices.

use std::path::PathBuf;

use omega_rst::residual::{RULES, Residual, residual, write};
use omega_style::Config;
use omega_style::residual::fingerprint;

/// Documents that between them use each construct the walk writes.
const PROBES: &[&str] = &[
    "Title\n=====\n\nA paragraph with *emphasis*, **strong** and ``code``.\n",
    "#####\nTop\n#####\n\nSub\n===\n\nSubsub\n------\n\nText.\n",
    "* One\n* Two\n\n  * Nested\n\n- Other\n\n1. First\n2. Second\n\n(a) Alpha\n(b) Beta\n",
    "Intro::\n\n    literal\n\nText ::\n\n    more\n\n::\n\n    own line\n",
    "Before\n\n----------\n\n    A quote.\n\n.. topic:: opaque\n\n   body\n",
    "A `link <https://example.com>`_ and https://example.com and a\\ x.\n",
    "An \\*escape, \\|bars\\|, x\\ *y*, snake_case and a_\\ b.\n\n\\- not a bullet\n",
    // Added 2026-12-26; what the writer gives for the others is as it was.
    "One : *kind*\n  Its text.\n\n  - more\n\nTwo \\: too\n  .. omega:same-as-next\nThree\n  a\n\n  .. omega:definition\n\n  b\n",
    // Added 2026-12-27, when an admonition stopped being opaque. The probe with a
    // directive had one, and has another directive since; the rest is as it was.
    ".. NOTE:: a\n\n.. admonition:: A *b*\n  :class:  tip\n\n  c\n",
];

fn style() -> Config {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/styles/drafts/community-rst.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// What the writer gives for each probe's meaning when the residual holds
/// nothing: the rules themselves, with the style's values.
fn written() -> Vec<String> {
    let style = style();
    PROBES
        .iter()
        .map(|source| {
            let reading = residual(source, &style).unwrap();
            let empty = Residual::empty(reading.meaning.len());
            match write(&reading.meaning, &style, &empty) {
                Ok(text) => text,
                Err(why) => format!("refused: {why}"),
            }
        })
        .collect()
}

#[test]
fn the_writers_rules_are_pinned() {
    let written = written();
    // The probes are not all refused: they exercise the rules.
    assert!(
        written.iter().filter(|w| !w.starts_with("refused")).count() >= 4,
        "{written:#?}"
    );
    let print = fingerprint(written.iter().map(String::as_str));
    assert_eq!(
        (RULES, print.as_str()),
        ("rst-2", "ac618ea1ac96fb24"),
        "the writer's predictions changed: give RULES a new value and pin the new print"
    );
}
