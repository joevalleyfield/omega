//! `sem --text`: rows with their text (README, "Listing rows with text").

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_omega"))
        .current_dir(root())
        .args(args)
        .output()
        .unwrap()
}

fn out(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("omega-semtext-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn listing(bytes: &[u8], name: &str) -> String {
    let path = scratch(name, bytes);
    let mut command = Command::new(env!("CARGO_BIN_EXE_omega"));
    // The tests of locked blocks fail the front end by a mark (AGENTS.md).
    command.env(
        omega_md::FAILURES_ENVIRONMENT,
        omega_md::encode_failures(&["- - \n", "- - \r\n"], &[]),
    );
    let output = command
        .current_dir(root())
        .args(["sem", "--text", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    out(&output)
}

#[test]
fn rows_carry_their_number_depth_kind_spans_and_text() {
    let text = listing(b"# Title\n\nFirst *one*.\n\n- a\n- b\n", "a.md");
    let rows: Vec<&str> = text.lines().collect();
    assert_eq!(rows[0], "0 0 Document 0..31");
    assert_eq!(rows[1], "1 1 Section:1 0..31");
    assert_eq!(rows[2], "2 2 Title 0..8 \"Title\"");
    assert_eq!(rows[4], "4 2 Paragraph 9..22 \"First *one*.\"");
    assert!(rows.iter().any(|r| r.ends_with("BulletList 23..31")));
    assert!(rows.iter().any(|r| r.contains("Paragraph 25..27 \"a\"")));
}

#[test]
fn without_the_flag_sem_is_unchanged() {
    let path = scratch("a.md", b"# Title\n\nFirst.\n");
    let output = run(&["sem", path.to_str().unwrap()]);
    assert_eq!(
        out(&output),
        "0 Document 0..16\n1 Section:1 0..16\n2 Title 0..8\n3 Text 2..7\n2 Paragraph 9..16\n3 Text 9..16\n"
    );
}

#[test]
fn a_heading_shows_its_text_in_both_formats() {
    let md = listing(b"## Two words\n", "h.md");
    assert!(md.contains("Title 0..13 \"Two words\""), "{md}");
    let rst = listing(b"Two words\n=========\n\nbody\n", "h.rst");
    assert!(rst.contains(" Title 0..20 \"Two words\""), "{rst}");
}

#[test]
fn control_characters_stay_on_one_line() {
    let text = listing(b"one\r\ntwo\tthree\x1b\r\n\r\nnext\r\n", "crlf.md");
    assert!(text.contains("\"one\\r\\ntwo\\tthree\\u001b\""), "{text}");
    for line in text.lines() {
        assert!(!line.contains('\r'), "{line:?}");
    }
    assert_eq!(text.lines().count(), 5);
}

#[test]
fn long_text_is_cut_and_quotes_are_escaped() {
    let long = format!("say \"hi\" \\ {}\n", "x".repeat(100));
    let text = listing(long.as_bytes(), "long.md");
    let row = text.lines().find(|l| l.contains("Paragraph")).unwrap();
    assert!(row.contains("say \\\"hi\\\" \\\\ xxx"), "{row}");
    assert!(row.ends_with("x…\""), "{row}");
}

#[test]
fn locked_and_opaque_rows_show_a_marker_never_content() {
    let md = listing(b"Before.\n\n- - \n  quoted text\n\nAfter.\n", "l.md");
    assert!(md.contains("Locked:md 9..28 <locked>\n"), "{md}");
    assert!(!md.contains("quoted"), "{md}");
    let rst = listing(b"Para.\n\n.. topic:: secret words\n", "o.rst");
    assert!(
        rst.contains("Opaque:rst:DIRECTIVE 7..31 <opaque>\n"),
        "{rst}"
    );
    assert!(!rst.contains("secret"), "{rst}");
}

#[test]
fn flags_combine_and_usage_errors_stay() {
    let path = scratch("v.md", b"[a](b)\n");
    let p = path.to_str().unwrap();
    let both = out(&run(&["sem", "--text", "--values", "--flavor", "gfm", p]));
    assert!(both.contains("\"a\"") || both.contains("[a](b)"), "{both}");
    assert!(both.contains('='), "--values attributes stay: {both}");
    assert_eq!(
        run(&["sem", "--text", "--flavor", "nope", p]).status.code(),
        Some(2)
    );
    assert_eq!(run(&["sem", "--text"]).status.code(), Some(2));
}

/// Every row of every corpus and dogfood document appears once, numbered as
/// `sem` numbers it, in each flavor for Markdown; the excerpt is one line.
#[test]
fn every_row_of_the_corpus_appears_once_with_sems_numbering() {
    let documents = omega_roundtrip::discover(&root(), omega_roundtrip::ALL).unwrap();
    assert!(documents.len() > 100);
    for document in documents {
        let path = document.path.to_str().unwrap().to_owned();
        let flavors: &[&str] = if path.ends_with(".rst") {
            &["commonmark"]
        } else {
            &["commonmark", "gfm", "pandoc"]
        };
        for flavor in flavors {
            let plain = run(&["sem", "--flavor", flavor, &path]);
            let text = run(&["sem", "--text", "--flavor", flavor, &path]);
            assert_eq!(plain.status.code(), text.status.code(), "{path} {flavor}");
            assert!(text.status.code() != Some(101), "panic on {path} {flavor}");
            if plain.status.code() != Some(0) {
                continue;
            }
            let plain = out(&plain);
            let text = out(&text);
            assert_eq!(
                plain.lines().count(),
                text.lines().count(),
                "{path} {flavor}"
            );
            for (row, (a, b)) in plain.lines().zip(text.lines()).enumerate() {
                let prefix = format!("{row} {a}");
                assert!(
                    b == prefix || b.starts_with(&format!("{prefix} ")),
                    "{path} {flavor} row {row}: {b:?} vs {a:?}"
                );
            }
        }
    }
}
