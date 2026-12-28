//! Structured writes on CRLF rST (README, "Line endings").

use std::path::Path;

use omega_core::laws;
use omega_rst::Rst;

const SAMPLE: &str = "Title\n=====\n\nOne two\nthree.\n\nFour five.\n\n* a b\n* c\n  d\n\n  * e\n\n1. f\n2. g\n\n   h\n\nQuoted next.\n\n   q one\n   two\n\n.. code:: py\n\n   x = 1\n\n   y = 2\n\nLiteral::\n\n   lit\n   eral\n\n.. container::\n\n   Raw.\n\nSub\n---\n\nSix and *em\nphasis* and ``co\nde``.\n\n----\n\n.. math::\n\n   a\n\nDeep\n~~~~\n\nSeven.\n";

const SNIPPETS: &[&str] = &[
    "New words\nover two lines.\n",
    "* x\n* y\n",
    "::\n\n   code\n\n   more\n",
    ".. container::\n\n   More raw.\n",
];

#[test]
fn writes_on_a_crlf_document_match_writes_on_the_same_lf_one() {
    let done = laws::line_endings(&Rst, SAMPLE, SNIPPETS, 40).unwrap_or_else(|e| panic!("{e}"));
    println!("rst: {done:?}");
    assert!(done.written > 150, "{done:?}");
}

#[test]
fn the_line_ending_law_holds_on_the_corpus() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut folders = vec![corpus];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rst") {
                files.push(path);
            }
        }
    }
    files.sort();
    let (mut documents, mut written) = (0, 0);
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        if text.contains('\r') {
            continue;
        }
        let done = laws::line_endings(&Rst, &text, &SNIPPETS[..2], 4)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        documents += 1;
        written += done.written;
    }
    println!("rst corpus: {documents} documents, {written} writes");
    assert!(
        documents > 5 && written > 100,
        "{documents} documents, {written} writes"
    );
}

/// A lone CR ends a line, as it does in docutils (checked by the oracle on
/// 2026-12-10): the document reads as the same text in LF, and prints back.
#[test]
fn a_lone_cr_ends_a_line_as_an_lf_does() {
    let lf = "Title\n=====\n\npara one\npara two\n\n- a\n- b\n\n.. code:: py\n\n   x = 1\n\nend\n";
    let cr = lf.replace('\n', "\r");
    let lone = omega_rst::parse(&cr);
    assert_eq!(lone.to_string(), cr);
    let same = format!("{:#?}", omega_rst::parse(lf)).replace("\\n", "\\r");
    assert_eq!(format!("{lone:#?}"), same);
}

const MIXED: &str =
    "One\r\n===\r\n\r\nalpha\r\nbeta gamma\r\n\r\n- x\r\n\r\nTwo\n===\n\ndelta\nepsilon\n";

fn paragraph(session: &omega_core::Session<Rst>, nth: usize) -> omega_core::Id {
    let tree = session.tree();
    let node = tree
        .preorder()
        .into_iter()
        .filter(|&n| matches!(tree.node(n).kind, omega_core::Kind::Paragraph))
        .nth(nth)
        .unwrap();
    session.id(node)
}

/// A write in a CRLF section of a mixed document leaves the lines it doesn't
/// touch with their own endings (README, "Line endings"; task
/// `261201-line-ending-dialects`, finding 1).
#[test]
fn split_in_a_crlf_section_of_a_mixed_document_keeps_the_ending_of_the_cut_line() {
    let mut session = omega_core::Session::open(Rst, MIXED.to_owned());
    let id = paragraph(&session, 0);
    session.split(id, 7).unwrap();
    assert_eq!(
        session.flush(),
        "One\r\n===\r\n\r\nalpha\r\n\r\nbeta gamma\r\n\r\n- x\r\n\r\nTwo\n===\n\ndelta\nepsilon\n"
    );
}

#[test]
fn split_in_an_lf_section_of_a_mixed_document_stays_lf() {
    let mut session = omega_core::Session::open(Rst, MIXED.to_owned());
    let id = paragraph(&session, 2);
    session.split(id, 6).unwrap();
    assert!(session.flush().ends_with("Two\n===\n\ndelta\n\nepsilon\n"));
}

#[test]
fn retype_in_a_crlf_section_of_a_mixed_document_ends_the_heading_like_the_paragraph() {
    let mut session = omega_core::Session::open(Rst, MIXED.to_owned());
    let id = paragraph(&session, 0);
    session
        .retype(id, omega_core::Retype::Heading { level: 2 })
        .unwrap();
    let out = session.flush();
    assert!(
        out.starts_with("One\r\n===\r\n\r\nalpha beta gamma\r\n----------------\r\n\r\n- x"),
        "{out:?}"
    );
}

// A line a write only adds takes the ending of the line before it (README,
// "Line endings"; decided (cycle) 2026-12-13, task
// `261201-line-ending-dialects`).

fn section(session: &omega_core::Session<Rst>, nth: usize) -> omega_core::Id {
    let tree = session.tree();
    let node = tree
        .preorder()
        .into_iter()
        .filter(|&n| matches!(tree.node(n).kind, omega_core::Kind::Section { .. }))
        .nth(nth)
        .unwrap();
    session.id(node)
}

const MIXED_LF_FIRST: &str =
    "Two\n===\n\ndelta\nepsilon\n\nOne\r\n===\r\n\r\nalpha\r\nbeta gamma\r\n\r\n- x\r\n";

#[test]
fn insert_in_each_section_of_a_mixed_document_takes_that_sections_ending() {
    let open = |text: &str| omega_core::Session::open(Rst, text.to_owned());
    let mut session = open(MIXED);
    let one = section(&session, 0);
    session
        .insert_source(one, 2, "New one\nover two.\n")
        .unwrap();
    assert_eq!(
        session.flush(),
        "One\r\n===\r\n\r\nalpha\r\nbeta gamma\r\n\r\nNew one\r\nover two.\r\n\r\n- x\r\n\r\nTwo\n===\n\ndelta\nepsilon\n"
    );
    let mut session = open(MIXED);
    let two = section(&session, 1);
    session
        .insert_source(two, 2, "New two\nover two.\n")
        .unwrap();
    assert_eq!(session.flush(), format!("{MIXED}\nNew two\nover two.\n"));
    let mut session = open(MIXED_LF_FIRST);
    let one = section(&session, 1);
    session.insert_source(one, 3, "New one\n").unwrap();
    assert_eq!(session.flush(), format!("{MIXED_LF_FIRST}\r\nNew one\r\n"));
}

#[test]
fn move_adds_its_blank_line_in_the_dialect_of_the_place() {
    let mut session = omega_core::Session::open(Rst, MIXED.to_owned());
    let delta = paragraph(&session, 2);
    let one = section(&session, 0);
    session.move_block(delta, one, 1).unwrap();
    assert_eq!(
        session.flush(),
        "One\r\n===\r\n\r\ndelta\nepsilon\n\r\nalpha\r\nbeta gamma\r\n\r\n- x\r\n\r\nTwo\n===\n"
    );
    let mut session = omega_core::Session::open(Rst, MIXED.to_owned());
    let alpha = paragraph(&session, 0);
    let two = section(&session, 1);
    session.move_block(alpha, two, 1).unwrap();
    let out = session.flush();
    assert!(
        out.ends_with("Two\n===\n\nalpha\r\nbeta gamma\r\n\ndelta\nepsilon\n"),
        "{out:?}"
    );
}

#[test]
fn the_added_line_rule_changes_nothing_in_a_document_that_does_not_mix() {
    for (text, ending) in [
        ("One.\n\nTwo.\n", "\n"),
        ("One.\r\n\r\nTwo.\r\n", "\r\n"),
        ("One.", "\n"),
    ] {
        let mut session = omega_core::Session::open(Rst, text.to_owned());
        let root = session.id(session.tree().root());
        session.insert_source(root, 1, "New\nline.\n").unwrap();
        let out = session.flush();
        let new = format!("New{ending}line.{ending}");
        assert!(out.contains(&new), "{text:?} -> {out:?}");
        let first = paragraph(&session, 0);
        session.split(first, 2).ok();
        let out = session.flush();
        assert_eq!(
            out.matches("\r\n").count() == out.matches('\n').count(),
            text.contains('\r'),
            "{out:?}"
        );
    }
}
