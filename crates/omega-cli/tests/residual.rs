//! `omega residual` (README, "The residual").

use std::process::Command;

fn omega(args: &[&str]) -> (Option<i32>, String) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let out = Command::new(env!("CARGO_BIN_EXE_omega"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    (out.status.code(), String::from_utf8(out.stdout).unwrap())
}

const STYLE: &str = "docs/styles/drafts/community-commonmark.toml";

#[test]
fn a_document_lists_its_entries_and_what_the_style_has() {
    let (code, out) = omega(&[
        "residual",
        STYLE,
        "corpus/md/adversarial/mixed-style-crlf.md",
    ]);
    assert_eq!(code, Some(0), "{out}");
    assert!(
        out.contains("line 6: bullet \"*\" (the style: \"-\")\n"),
        "{out}"
    );
    assert!(out.contains("Gave back from meaning, style and residual: 1 of 1 documents."));
}

#[test]
fn an_uncovered_document_is_named_and_counted() {
    let (code, out) = omega(&[
        "residual",
        STYLE,
        "corpus/md/adversarial/fence-in-quoted-list.md",
        "docs/styles/drafts/sample-commonmark.md",
    ]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("1 of 2 documents"), "{out}");
    assert!(
        out.contains("fence-in-quoted-list.md: line 18: math"),
        "{out}"
    );
}
