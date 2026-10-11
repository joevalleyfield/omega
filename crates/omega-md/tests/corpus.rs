//! The Markdown front end against the real corpus, plus pinned findings from
//! the Panache evaluation.

use std::path::{Path, PathBuf};

use omega_md::{Flavor, Panache, SyntaxNode, parse};
use omega_roundtrip::{ALL, Format, discover, run};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn top_level(tree: &SyntaxNode, kind: &str) -> usize {
    tree.children()
        .filter(|n| format!("{:?}", n.kind()) == kind)
        .count()
}

#[test]
fn every_markdown_document_round_trips_exactly_in_every_flavor() {
    let docs = discover(&root(), ALL).unwrap();
    let markdown = docs.iter().filter(|d| d.format == Format::Markdown).count();
    assert!(markdown >= 30, "only {markdown} Markdown documents found");
    for flavor in Flavor::ALL {
        let report = run(&Panache::new(flavor), &root(), &docs).unwrap();
        assert!(report.is_clean(), "{report}");
        assert_eq!(report.exact(), markdown);
    }
}

#[test]
fn mixed_bullets_are_separate_lists_in_commonmark_only() {
    let source =
        std::fs::read_to_string(root().join("corpus/md/adversarial/mixed-style-crlf.md")).unwrap();
    // `*`, `-`, `+` bullets plus `1)` and `7.` ordered lists.
    assert_eq!(top_level(&parse(&source, Flavor::CommonMark), "LIST"), 5);
    assert_eq!(top_level(&parse(&source, Flavor::Pandoc), "LIST"), 3);
}

#[test]
fn stylistic_choices_are_their_own_tokens() {
    let tree = parse("*a* _b_ **c** __d__\n", Flavor::CommonMark);
    let dump = format!("{tree:#?}");
    for token in [
        r#"EMPHASIS_MARKER@0..1 "*""#,
        r#"EMPHASIS_MARKER@4..5 "_""#,
        r#"STRONG_MARKER@8..10 "**""#,
        r#"STRONG_MARKER@14..16 "__""#,
    ] {
        assert!(dump.contains(token), "missing {token} in:\n{dump}");
    }
}

/// Known deviation from CommonMark, pinned so a change upstream is noticed:
/// a backslash hard break before CRLF parses as text, though it works before
/// LF. The user is triaging whether it's a bug or a deliberate choice.
#[test]
fn known_deviation_backslash_break_before_crlf_is_text() {
    let lf = format!("{:#?}", parse("one\\\ntwo\n", Flavor::CommonMark));
    let crlf = format!("{:#?}", parse("one\\\r\ntwo\r\n", Flavor::CommonMark));
    assert!(lf.contains("HARD_LINE_BREAK"), "{lf}");
    assert!(
        !crlf.contains("HARD_LINE_BREAK"),
        "deviation fixed upstream? update docs:\n{crlf}"
    );
}
