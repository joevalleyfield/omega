//! Slice 5e (`tasks/closed/261218-residual-entry-owners.md`, README "The
//! residual", "Pinning the rules"): the writer's own rules are named and
//! pinned. A residual means what it means under these rules, so a change to
//! what the writer predicts has to change [`RULES`], and this test is what
//! notices.

use std::path::PathBuf;

use omega_md::residual::{RULES, Residual, residual, write};
use omega_style::Config;
use omega_style::residual::fingerprint;

/// Documents that between them use each construct the walk writes.
const PROBES: &[&str] = &[
    "# Title\n\nA paragraph with *emphasis*, **strong** and `code`.\n",
    "Setext\n======\n\nSub\n---\n\nText.\n",
    "* One\n* Two\n  * Nested\n\n- Other\n\n1. First\n2. Second\n",
    "```rust\nfn main() {}\n```\n\n    indented\n",
    "> A quote\n> over two lines\n\n---\n\nAfter.\n",
    "A [link](https://example.com), <https://example.com> and a\\* star.\n",
    "An \\`escape\\`, snake_case, \\_x\\_ and 2 * 3.\n\\# not a heading\n\n- \\- not a list\n",
    // Added 2026-12-26; what the writer gives for the others is as it was.
    "<!-- omega:definitions -->\n\n* One : <!-- omega:classifier -->*kind*\n\n  Text.\n\n* Two\\\n  \
     Three\n\n  a\n\n  <!-- omega:definition -->\n\n  b\n\n- list\n",
];

fn style() -> Config {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/styles/drafts/community-commonmark.toml");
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
        ("commonmark-2", "c39b9a79fdcc54f1"),
        "the writer's predictions changed: give RULES a new value and pin the new print"
    );
}
