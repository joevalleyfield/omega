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
    let uncovered = concat!(env!("CARGO_TARGET_TMPDIR"), "/uncovered.md");
    std::fs::write(uncovered, "a\n\nb\rc\n").unwrap();
    let (code, out) = omega(&[
        "residual",
        STYLE,
        uncovered,
        "docs/styles/drafts/sample-commonmark.md",
    ]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("1 of 2 documents"), "{out}");
    assert!(
        out.contains("uncovered.md: no residual, line 3: can't read the line-ending")
            || out.contains("uncovered.md: line 3: can't read the line-ending"),
        "{out}"
    );
}

const RST_STYLE: &str = "docs/styles/drafts/community-rst.toml";

#[test]
fn an_rst_document_lists_its_entries_and_what_the_style_has() {
    let (code, out) = omega(&[
        "residual",
        RST_STYLE,
        "corpus/rst/docutils/option_lists.rst",
        "docs/styles/drafts/sample-rst.rst",
    ]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("2 of 2 documents"), "{out}");
    assert!(out.contains("code-indent: 1 entries"), "{out}");

    let (code, out) = omega(&["residual", RST_STYLE, "docs/styles/drafts/sample-rst.rst"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("line 26: code-indent 3\n"), "{out}");
}

#[test]
fn an_rst_document_the_walk_cannot_write_is_named_and_counted() {
    let (code, out) = omega(&[
        "residual",
        RST_STYLE,
        "corpus/rst/adversarial/mixed-style.rst",
        "docs/styles/drafts/sample-rst.rst",
    ]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("1 of 2 documents"), "{out}");
    assert!(
        out.contains("mixed-style.rst: line 18: a tab, which the meaning holds as spaces"),
        "{out}"
    );
}

#[test]
fn a_style_of_the_other_format_refuses_the_document() {
    let (code, out) = omega(&["residual", STYLE, "docs/styles/drafts/sample-rst.rst"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("only docutils rST styles"), "{out}");
}
