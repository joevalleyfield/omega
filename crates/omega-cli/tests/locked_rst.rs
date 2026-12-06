//! A locked Markdown block in an rST view and back (README, "Locked blocks in
//! rST"): the rST shows the text as a literal block under a hidden marker, and
//! the Markdown view of that rST has the locked text byte for byte.

use omega_core::{Embed, Kind, Session};
use omega_md::{CommonMark, Panache};
use omega_rst::{Rst, RstProjector};

/// The Markdown front end, made to fail on `- - ` (the shape the parser once
/// misread), so these tests rest on a mark and not on a parser bug.
fn md() -> Panache {
    Panache::default()
        .failing_on("- - \n")
        .failing_on("- - \r\n")
}

fn rst_of(markdown: &str) -> String {
    Session::open(md(), markdown.to_owned()).view(&RstProjector)
}

fn markdown_of(rst: &str) -> String {
    Session::open(Rst, rst.to_owned()).view(&CommonMark)
}

/// The text of each locked block of a Markdown document.
fn locks(markdown: &str) -> Vec<String> {
    let session = Session::open(md(), markdown.to_owned());
    let tree = session.tree();
    tree.preorder()
        .into_iter()
        .filter(|&n| matches!(tree.node(n).kind, Kind::Locked { .. }))
        .map(|n| tree.raw(n, markdown).into_owned())
        .collect()
}

/// The Markdown that the rST view's verbatim blocks stand for.
fn restored(rst: &str) -> Vec<String> {
    let tree = Rst.embed(rst);
    tree.preorder()
        .into_iter()
        .filter(|&n| {
            matches!(&tree.node(n).kind, Kind::Opaque { format: "md", kind } if kind == "LOCKED")
        })
        .map(|n| tree.raw(n, rst).into_owned())
        .collect()
}

/// Documents that lock, each with what is awkward about it.
fn locking_documents() -> Vec<(&'static str, String)> {
    let shape = "- - \n  quoted text";
    let docs = [
        (
            "between blocks",
            format!("# T\n\nBefore.\n\n{shape}\n\nAfter.\n"),
        ),
        ("CRLF", format!("Before.\r\n\r\n{shape}\r\n\r\nAfter.\r\n")),
        ("no final newline", format!("x\n\n{shape}")),
        ("CRLF, no final newline", format!("x\r\n\r\n{shape}")),
        ("blank lines at the end", format!("{shape}\n\n\n\n")),
        ("spaces at the end", format!("{shape}   \n  \n")),
        (
            "mixed endings",
            "- - \r\n  a\r\n\r\nb\n\n- - \n  c\n".to_owned(),
        ),
        (
            "backslashes and backquotes",
            "- - \n  a\\b `c` ``d``\\\n\ne\n".to_owned(),
        ),
        ("a form feed", "- - \n  a\u{c}b\n\nc\n".to_owned()),
        (
            "looks like rST",
            "- - \n  .. note:: no\n\n.. omega:locked md\n\n::\n\n   x\n".to_owned(),
        ),
        (
            "indented lines",
            "- - \n  a\n      b\n\t c\n\nd\n".to_owned(),
        ),
        ("before a quote", format!("{shape}\n\n> q\n")),
        ("before a list", format!("{shape}\n\ntext\n\n- a\n")),
        (
            "under a heading",
            format!("# A\n\n## B\n\n{shape}\n\n## C\n\nc\n"),
        ),
        (
            "in a section after code",
            format!("```\ncode\n```\n\n{shape}\n"),
        ),
    ];
    docs.into_iter().collect()
}

#[test]
fn a_locked_block_crosses_rst_and_back_byte_for_byte() {
    for (name, markdown) in locking_documents() {
        let locked = locks(&markdown);
        assert!(!locked.is_empty(), "{name}: the input no longer locks");
        let rst = rst_of(&markdown);
        assert_eq!(restored(&rst), locked, "{name}: {rst:?}");
        let back = markdown_of(&rst);
        for text in &locked {
            assert!(back.contains(text.as_str()), "{name}: {back:?}");
        }
        assert_eq!(
            locks(&back),
            locked,
            "{name}: restored text locks again: {back:?}"
        );
        // Nothing is added after a text that ended the file without a newline.
        if !markdown.ends_with('\n') {
            assert!(
                back.ends_with(locked.last().unwrap().as_str()),
                "{name}: {back:?}"
            );
        }
        // The rST file may be given CRLF endings by another program.
        if !rst.contains('\r') {
            assert_eq!(
                restored(&rst.replace('\n', "\r\n")),
                locked,
                "{name}: rST in CRLF"
            );
        }
    }
}

#[test]
fn a_document_that_is_all_locked_comes_back_whole() {
    for markdown in ["- - \n  quoted text", "- - \r\n  quoted text\r\n"] {
        let rst = rst_of(markdown);
        assert_eq!(markdown_of(&rst), markdown, "{rst:?}");
    }
}

#[test]
fn the_view_shows_the_text_as_a_literal_block_under_a_hidden_marker() {
    let rst = rst_of("Before.\n\n- - \n  quoted text\n\nAfter.\n");
    assert_eq!(
        rst,
        "Before.\n\n.. omega:locked md\n\n::\n\n   - - \n     quoted text\n\nAfter.\n"
    );
    let crlf = rst_of("Before.\r\n\r\n- - \r\n  quoted text\r\n\r\nAfter.\r\n");
    assert!(
        crlf.contains(".. omega:locked md crlf\n\n::\n\n   - - \n     quoted text\n"),
        "{crlf:?}"
    );
}

const VIEW: &str = "Before.\n\n.. omega:locked md\n\n::\n\n   - - \n     quoted text\n\nAfter.\n";

#[test]
fn an_edit_to_the_literal_block_is_an_edit_to_the_text() {
    let edited = VIEW.replace("quoted text", "other words\n\n   and a line");
    assert_eq!(
        markdown_of(&edited),
        "Before.\n\n- - \n  other words\n\nand a line\n\nAfter.\n"
    );
    // A repair made there reads in Markdown.
    let repaired = VIEW.replace("- - \n     quoted text", "- quoted text");
    let back = markdown_of(&repaired);
    assert!(
        back.contains("- quoted text\n") && locks(&back).is_empty(),
        "{back:?}"
    );
}

/// A damaged pair is read as what it looks like, and no text is lost.
#[test]
fn a_damaged_pair_is_kept_as_written() {
    let damaged = [
        (
            "an unknown word",
            VIEW.replace("locked md", "locked md soon"),
        ),
        (
            "an unknown format",
            VIEW.replace("locked md", "locked adoc"),
        ),
        ("a bad flag", VIEW.replace("locked md", "locked md tail=q")),
        (
            "a line under the marker",
            VIEW.replace("locked md\n", "locked md\n   kept note\n"),
        ),
        (
            "text between",
            VIEW.replace("md\n\n::", "md\n\nBetween.\n\n::"),
        ),
        ("no `::`", VIEW.replace("::\n\n", "")),
        (
            "too little indentation",
            VIEW.replace("text\n", "text\n  short line\n"),
        ),
        (
            "a tab for indentation",
            VIEW.replace("text\n", "text\n\tshort line\n"),
        ),
        (
            "a bad escape",
            VIEW.replace("locked md", "locked md esc")
                .replace("quoted", "quo\\qted"),
        ),
        (
            "no block",
            "Before.\n\n.. omega:locked md\n\nAfter.\n".to_owned(),
        ),
    ];
    for (name, rst) in damaged {
        assert!(restored(&rst).is_empty(), "{name}: {rst:?}");
        let back = markdown_of(&rst);
        for line in rst
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && *l != "::")
        {
            let line = line.trim_start_matches(".. ");
            assert!(back.contains(line), "{name}: lost {line:?} from {back:?}");
        }
    }
}

/// In the rST file the pair is one block: it moves and is deleted whole.
#[test]
fn in_rst_the_pair_is_one_block() {
    let mut session = Session::open(Rst, VIEW.to_owned());
    let pair = |s: &Session<Rst>| {
        let tree = s.tree();
        let node = tree
            .preorder()
            .into_iter()
            .find(|&n| matches!(&tree.node(n).kind, Kind::Opaque { format: "md", .. }))
            .expect("the pair");
        s.id(node)
    };
    let root = session.id(session.tree().root());
    let id = pair(&session);
    session.move_block(id, root, 0).unwrap();
    assert!(
        session
            .flush()
            .starts_with(".. omega:locked md\n\n::\n\n   - - \n     quoted text\n")
    );
    assert_eq!(restored(session.flush()), ["- - \n  quoted text\n"]);
    let id = pair(&session);
    session.delete(id).unwrap();
    assert_eq!(
        session.flush().replace("\n\n\n", "\n\n").trim(),
        "Before.\n\nAfter."
    );
}

mod any_text {
    use omega_core::{Kind, Project, Tree};
    use omega_rst::RstProjector;
    use proptest::prelude::*;

    use super::restored;

    /// Pieces that are awkward in a literal block: blank characters and line
    /// endings of every kind, characters docutils splits lines at, escapes,
    /// and what rST would read as markup.
    fn piece() -> impl Strategy<Value = &'static str> {
        prop::sample::select(vec![
            "a",
            "é",
            " ",
            "   ",
            "\t",
            "\n",
            "\n\n",
            "\r\n",
            "\r",
            "\\",
            "\\u{41}",
            "`",
            "::",
            "..",
            ".. omega:locked md",
            "> ",
            "- ",
            "\u{c}",
            "\u{b}",
            "\u{85}",
            "\u{2028}",
            "\u{a0}",
            "\0",
        ])
    }

    /// A rST document that shows `raw` as a locked block, with what follows.
    fn shown(raw: &str, after: &str) -> String {
        let mut source = raw.to_owned();
        source.push_str(after);
        let mut tree = Tree::new(source.len());
        let root = tree.root();
        let whole = 0..raw.len();
        tree.push(root, Kind::Locked { format: "md" }, Vec::from([whole]));
        RstProjector.project(&tree, &source)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2000))]

        #[test]
        fn any_locked_text_is_restored_exactly(pieces in prop::collection::vec(piece(), 0..14)) {
            let raw = pieces.concat();
            let rst = shown(&raw, "");
            prop_assert_eq!(restored(&rst), vec![raw.clone()], "{:?}", rst);
            // As the last thing in a section, and with a block after it.
            let nested = format!("T\n=\n\n{rst}\nAfter.\n");
            prop_assert_eq!(restored(&nested), vec![raw], "{:?}", nested);
        }
    }
}
