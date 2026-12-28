//! Structured writes on CRLF Markdown (README, "Line endings").

use std::path::Path;

use omega_core::{Kind, Session, laws};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{ALL, Format, discover};

/// Every kind of block a write moves or spells.
const SAMPLE: &str = "# T\n\nOne two\nthree.\n\nFour five.\n\n- a b\n- c\n  d\n\n  - e\n\n1. f\n2. g\n\n> q one\n> two\n>\n> - h\n\n```py\nx = 1\n\ny = 2\n```\n\n    indented\n    code\n\n<div>\nraw\n</div>\n\nhard\\\nbreak and *em\nphasis* and `co\nde`.\n\n$$\na\n$$\n\n***\n\nSetext\n------\n\nSix.\n\n### Deep\n\nSeven.\n";

const SNIPPETS: &[&str] = &[
    "New words\nover two lines.\n",
    "- x\n- y\n",
    "> quoted\n> more\n",
    "```\ncode\n\nmore\n```\n",
    "<div>\nraw\n</div>\n",
    "$$\nb\n$$\n",
    "*a\nb* c\\\nd\n",
];

const FLAVORS: [Flavor; 3] = [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc];

#[test]
fn writes_on_a_crlf_document_match_writes_on_the_same_lf_one() {
    for flavor in FLAVORS {
        let done = laws::line_endings(&Panache::new(flavor), SAMPLE, SNIPPETS, 40)
            .unwrap_or_else(|e| panic!("{flavor:?}: {e}"));
        println!("{flavor:?}: {done:?}");
        assert!(done.written > 300, "{flavor:?}: {done:?}");
    }
}

#[test]
fn the_line_ending_law_holds_on_the_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut documents, mut written) = (0, 0);
    for found in discover(&root, ALL).unwrap() {
        let path = found.path.to_string_lossy().replace('\\', "/");
        if found.format != Format::Markdown || !path.starts_with("corpus/") {
            continue;
        }
        let text = std::fs::read_to_string(root.join(&found.path)).unwrap();
        if text.contains('\r') {
            continue;
        }
        let done = laws::line_endings(&Panache::default(), &text, &SNIPPETS[..2], 4)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        documents += 1;
        written += done.written;
    }
    println!("corpus: {documents} documents, {written} writes");
    assert!(
        documents > 10 && written > 500,
        "{documents} documents, {written} writes"
    );
}

/// A locked block keeps its bytes, which already end in CRLF, and the writes
/// around it end their lines the same way.
#[test]
fn the_line_ending_law_holds_beside_a_lock() {
    let source = "# T\n\nBefore.\n\n- - \n  quoted text\n\nAfter\nit.\n\n## S\n\nLast.\n";
    for flavor in FLAVORS {
        // The block `- - ` is marked, in either line ending, to fail.
        let panache = Panache::new(flavor)
            .failing_on("- - \n")
            .failing_on("- - \r\n");
        let session = Session::open(panache.clone(), source.replace('\n', "\r\n"));
        let tree = session.tree();
        assert!(
            tree.preorder()
                .into_iter()
                .any(|n| matches!(tree.node(n).kind, Kind::Locked { .. })),
            "{flavor:?}: the input no longer locks"
        );
        let done = laws::line_endings(&panache, source, &SNIPPETS[..3], 12)
            .unwrap_or_else(|e| panic!("{flavor:?}: {e}"));
        println!("{flavor:?} beside a lock: {done:?}");
        assert!(done.written > 40, "{flavor:?}: {done:?}");
    }
}

/// What the law leaves alone: `replace` writes what it is given, and a
/// document with mixed endings gets `\n` on new lines, as before.
#[test]
fn replace_and_mixed_documents_are_written_as_before() {
    let mut session = Session::open(Panache::default(), "One.\r\n\r\nTwo.\r\n".to_owned());
    let first = session.id(session.tree().preorder()[1]);
    session.replace(first, "1.\n").unwrap();
    assert!(session.flush().starts_with("1.\n"), "{:?}", session.flush());

    let mixed = "One.\r\n\nTwo.\n";
    let mut session = Session::open(Panache::default(), mixed.to_owned());
    let root = session.id(session.tree().root());
    session.insert_source(root, 2, "New.\n").unwrap();
    assert_eq!(session.flush(), format!("{mixed}\nNew.\n"));
}

/// A lone CR ends a line, as CommonMark's references read it (observed
/// 2026-12-10: `md_parse_check.py` had called two harness traces misread, and
/// the cause was its own line numbering). In CommonMark and GFM each block of
/// the document is the block of the same text in LF. Pandoc's reader doesn't
/// end a line at a lone CR (it reads this document as one heading, and so
/// does Ω's Pandoc flavor), so there the text only has to print back.
#[test]
fn a_lone_cr_ends_a_line_as_an_lf_does() {
    let lf = "# H\npara\nmore\n\n- a\n- b\n\n> q\n> r\n\n```\ncode\n```\n\n    ind\n\ntail\n";
    let cr = lf.replace('\n', "\r");
    for flavor in FLAVORS {
        let lone = omega_md::parse(&cr, flavor);
        assert_eq!(lone.to_string(), cr, "{flavor:?}");
        if flavor == Flavor::Pandoc {
            continue;
        }
        let same = format!("{:#?}", omega_md::parse(lf, flavor)).replace("\\n", "\\r");
        assert_eq!(format!("{lone:#?}"), same, "{flavor:?}");
    }
}

/// A write in a CRLF section of a mixed document leaves the lines it doesn't
/// touch with their own endings (README, "Line endings"; task
/// `261201-line-ending-dialects`, finding 1).
fn first_paragraph(session: &Session<Panache>) -> omega_core::Id {
    let tree = session.tree();
    let node = tree
        .preorder()
        .into_iter()
        .find(|&n| matches!(tree.node(n).kind, Kind::Paragraph))
        .unwrap();
    session.id(node)
}

const MIXED: &str = "# One\r\n\r\nalpha\r\nbeta gamma\r\n\r\n- x\r\n\r\n# Two\n\ndelta\nepsilon\n";

#[test]
fn split_in_a_crlf_section_of_a_mixed_document_keeps_the_ending_of_the_cut_line() {
    for flavor in FLAVORS {
        let mut session = Session::open(Panache::new(flavor), MIXED.to_owned());
        let id = first_paragraph(&session);
        session.split(id, 7).unwrap();
        assert_eq!(
            session.flush(),
            "# One\r\n\r\nalpha\r\n\r\nbeta gamma\r\n\r\n- x\r\n\r\n# Two\n\ndelta\nepsilon\n",
            "{flavor:?}"
        );
    }
}

/// The LF section is unchanged, and a cut mid-line gives the first half the
/// ending of the line it was cut from.
#[test]
fn split_in_an_lf_section_of_a_mixed_document_stays_lf() {
    let mut session = Session::open(Panache::default(), MIXED.to_owned());
    let tree = session.tree();
    let node = tree
        .preorder()
        .into_iter()
        .filter(|&n| matches!(tree.node(n).kind, Kind::Paragraph))
        .nth(2)
        .unwrap();
    let id = session.id(node);
    session.split(id, 6).unwrap();
    assert!(session.flush().ends_with("# Two\n\ndelta\n\nepsilon\n"));
}

#[test]
fn retype_in_a_crlf_section_of_a_mixed_document_ends_the_heading_like_the_paragraph() {
    for flavor in FLAVORS {
        let mut session = Session::open(Panache::new(flavor), MIXED.to_owned());
        let id = first_paragraph(&session);
        session
            .retype(id, omega_core::Retype::Heading { level: 2 })
            .unwrap();
        assert_eq!(
            session.flush(),
            "# One\r\n\r\n## alpha beta gamma\r\n\r\n- x\r\n\r\n# Two\n\ndelta\nepsilon\n",
            "{flavor:?}"
        );
    }
}

// A line a write only adds takes the ending of the line before it (README,
// "Line endings"; decided (cycle) 2026-12-13, task
// `261201-line-ending-dialects`), so each section of a mixed document is
// written in its own dialect.

/// The `nth` block of kind `want` (by preorder).
fn nth_of(session: &Session<Panache>, nth: usize, want: fn(&Kind) -> bool) -> omega_core::Id {
    let tree = session.tree();
    let node = tree
        .preorder()
        .into_iter()
        .filter(|&n| want(&tree.node(n).kind))
        .nth(nth)
        .unwrap();
    session.id(node)
}

fn is_section(k: &Kind) -> bool {
    matches!(k, Kind::Section { .. })
}

fn is_paragraph(k: &Kind) -> bool {
    matches!(k, Kind::Paragraph)
}

const MIXED_LF_FIRST: &str =
    "# Two\n\ndelta\nepsilon\n\n# One\r\n\r\nalpha\r\nbeta gamma\r\n\r\n- x\r\n";

#[test]
fn insert_in_each_section_of_a_mixed_document_takes_that_sections_ending() {
    for flavor in FLAVORS {
        let open = |text: &str| Session::open(Panache::new(flavor), text.to_owned());
        // CRLF section first, in the middle of it.
        let mut session = open(MIXED);
        let one = nth_of(&session, 0, is_section);
        session
            .insert_source(one, 2, "New one\nover two.\n")
            .unwrap();
        assert_eq!(
            session.flush(),
            "# One\r\n\r\nalpha\r\nbeta gamma\r\n\r\nNew one\r\nover two.\r\n\r\n- x\r\n\r\n# Two\n\ndelta\nepsilon\n",
            "{flavor:?}"
        );
        // The LF section, at its end.
        let mut session = open(MIXED);
        let two = nth_of(&session, 1, is_section);
        session
            .insert_source(two, 2, "New two\nover two.\n")
            .unwrap();
        assert_eq!(
            session.flush(),
            format!("{MIXED}\nNew two\nover two.\n"),
            "{flavor:?}"
        );
        // The other order: LF section first, CRLF section at its end.
        let mut session = open(MIXED_LF_FIRST);
        let one = nth_of(&session, 1, is_section);
        session.insert_source(one, 3, "New one\n").unwrap();
        assert_eq!(
            session.flush(),
            format!("{MIXED_LF_FIRST}\r\nNew one\r\n"),
            "{flavor:?}"
        );
        // LF section first, in the middle of it.
        let mut session = open(MIXED_LF_FIRST);
        let two = nth_of(&session, 0, is_section);
        session.insert_source(two, 1, "New two\n").unwrap();
        assert!(
            session
                .flush()
                .starts_with("# Two\n\nNew two\n\ndelta\nepsilon\n\n# One\r\n"),
            "{flavor:?}: {:?}",
            session.flush()
        );
    }
}

#[test]
fn move_adds_its_blank_line_in_the_dialect_of_the_place() {
    for flavor in FLAVORS {
        let open = |text: &str| Session::open(Panache::new(flavor), text.to_owned());
        // An LF paragraph into the CRLF section: its lines keep `\n`, the
        // blank line the move adds ends as the line before it.
        let mut session = open(MIXED);
        let delta = nth_of(&session, 2, is_paragraph);
        let one = nth_of(&session, 0, is_section);
        session.move_block(delta, one, 1).unwrap();
        assert_eq!(
            session.flush(),
            "# One\r\n\r\ndelta\nepsilon\n\r\nalpha\r\nbeta gamma\r\n\r\n- x\r\n\r\n# Two\n",
            "{flavor:?}"
        );
        // A CRLF paragraph into the LF section.
        let mut session = open(MIXED);
        let alpha = nth_of(&session, 0, is_paragraph);
        let two = nth_of(&session, 1, is_section);
        session.move_block(alpha, two, 1).unwrap();
        let out = session.flush();
        assert!(
            out.ends_with("# Two\n\nalpha\r\nbeta gamma\r\n\ndelta\nepsilon\n"),
            "{flavor:?}: {out:?}"
        );
    }
}

/// Documents that don't mix are written as before: the rule gives them the
/// one ending they have, or `\n` when they have none yet.
#[test]
fn the_added_line_rule_changes_nothing_in_a_document_that_does_not_mix() {
    for flavor in FLAVORS {
        for (text, ending) in [
            ("One.\n\nTwo.\n", "\n"),
            ("One.\r\n\r\nTwo.\r\n", "\r\n"),
            ("One.", "\n"),
        ] {
            let mut session = Session::open(Panache::new(flavor), text.to_owned());
            let root = session.id(session.tree().root());
            session.insert_source(root, 1, "New\nline.\n").unwrap();
            let out = session.flush();
            let new = format!("New{ending}line.{ending}");
            assert!(out.contains(&new), "{flavor:?}: {text:?} -> {out:?}");
            if text.contains('\r') {
                assert_eq!(out.matches("\r\n").count(), out.matches('\n').count());
            } else {
                assert!(!out.contains('\r'));
            }
            let first = nth_of(&session, 0, is_paragraph);
            session.split(first, 2).ok();
            let out = session.flush();
            assert_eq!(
                out.matches("\r\n").count() == out.matches('\n').count(),
                text.contains('\r'),
                "{flavor:?}: {out:?}"
            );
        }
    }
}

/// A carrier comment in a CRLF line gives the carried text its own line
/// breaks back, as in the same document with `\n` endings (README, "Line
/// endings"; task 261129-foreign-view-writes).
#[test]
fn a_carrier_in_a_crlf_document_decodes_to_the_text_it_carries() {
    let lf = "A.\n\n<!-- omega:rst DIRECTIVE\n.. container::\n\n   one\n   two\n-->\n\nB.\n";
    let raw_of = |source: &str| {
        let session = Session::open(Panache::default(), source.to_owned());
        let tree = session.tree();
        tree.preorder()
            .into_iter()
            .find(|&n| matches!(tree.node(n).kind, Kind::Opaque { .. }))
            .map(|n| tree.raw(n, source).into_owned())
            .expect("a carried node")
    };
    let expected = ".. container::\n\n   one\n   two";
    assert_eq!(raw_of(lf), expected);
    assert_eq!(raw_of(&lf.replace('\n', "\r\n")), expected);
    // Retraction: the document prints back as it was.
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(
        Session::open(Panache::default(), crlf.clone()).flush(),
        crlf
    );
}
