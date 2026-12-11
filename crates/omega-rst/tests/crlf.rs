//! Structured writes on CRLF rST (README, "Line endings").

use std::path::Path;

use omega_core::laws;
use omega_rst::Rst;

const SAMPLE: &str = "Title\n=====\n\nOne two\nthree.\n\nFour five.\n\n* a b\n* c\n  d\n\n  * e\n\n1. f\n2. g\n\n   h\n\nQuoted next.\n\n   q one\n   two\n\n.. code:: py\n\n   x = 1\n\n   y = 2\n\nLiteral::\n\n   lit\n   eral\n\n.. note::\n\n   Raw.\n\nSub\n---\n\nSix and *em\nphasis* and ``co\nde``.\n\n----\n\n.. math::\n\n   a\n\nDeep\n~~~~\n\nSeven.\n";

const SNIPPETS: &[&str] = &[
    "New words\nover two lines.\n",
    "* x\n* y\n",
    "::\n\n   code\n\n   more\n",
    ".. note::\n\n   More raw.\n",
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
