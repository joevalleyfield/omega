//! `omega replace`: a block, or a section's title, written in the file's own
//! format (README, "Replacing a block in the file's own format").

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("omega-replace-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn run(args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_omega"))
        .current_dir(root())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(text) = stdin {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// The row of `sem --text` whose line holds `needle`.
fn row_of(path: &Path, needle: &str) -> String {
    let listing = run(&["sem", "--text", path.to_str().unwrap()], None);
    stdout(&listing)
        .lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no row with {needle}"))
        .split(' ')
        .next()
        .unwrap()
        .to_owned()
}

/// Replaces the row holding `needle` and returns the printed document.
fn replaced(name: &str, bytes: &[u8], needle: &str, text: &str) -> String {
    let path = scratch(name, bytes);
    let row = row_of(&path, needle);
    let out = run(&["replace", path.to_str().unwrap(), &row, text], None);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "no file is changed");
    stdout(&out)
}

/// A refused replace: its message, with the file untouched even with `-w`.
fn refused(name: &str, bytes: &[u8], needle: &str, text: &str) -> String {
    let path = scratch(name, bytes);
    let row = row_of(&path, needle);
    let out = run(&["replace", "-w", path.to_str().unwrap(), &row, text], None);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    stderr(&out)
}

#[test]
fn a_markdown_paragraph_is_replaced_and_nothing_else_moves() {
    let got = replaced(
        "a.md",
        b"# Title\n\nFirst one.\n\nSecond one.\n\n- a\n- b\n",
        "\"First one.\"",
        "Changed *text*.",
    );
    assert_eq!(
        got,
        "# Title\n\nChanged *text*.\n\nSecond one.\n\n- a\n- b\n"
    );
}

#[test]
fn an_rst_paragraph_is_replaced() {
    let got = replaced(
        "a.rst",
        b"Title\n=====\n\nFirst one.\n\nSecond one.\n",
        "\"First one.\"",
        "Changed ``code``.",
    );
    assert_eq!(got, "Title\n=====\n\nChanged ``code``.\n\nSecond one.\n");
}

#[test]
fn the_text_of_one_list_item_is_replaced_in_place() {
    let got = replaced("l.md", b"- a\n- b\n- c\n", "\"b\"", "second\ncontinued");
    assert_eq!(got, "- a\n- second\n  continued\n- c\n");
}

#[test]
fn a_paragraph_in_a_quote_keeps_the_quote_prefix() {
    let got = replaced(
        "q.md",
        b"> one\n> two\n\nafter\n",
        "\"one\\n> two\"",
        "new\nlines",
    );
    assert_eq!(got, "> new\n> lines\n\nafter\n");
}

#[test]
fn a_paragraph_may_become_several_blocks() {
    let got = replaced(
        "m.md",
        b"before\n\ntarget\n\nafter\n",
        "\"target\"",
        "one\n\n- x\n- y\n",
    );
    assert_eq!(got, "before\n\none\n\n- x\n- y\n\nafter\n");
}

#[test]
fn a_code_block_is_replaced() {
    let got = replaced(
        "c.md",
        b"intro\n\n```\nold\n```\n\nafter\n",
        "CodeBlock",
        "```\nnew\n```",
    );
    assert_eq!(got, "intro\n\n```\nnew\n```\n\nafter\n");
}

#[test]
fn the_text_comes_from_standard_input_with_a_dash() {
    let path = scratch("s.md", b"one\n\ntwo\n");
    let row = row_of(&path, "\"one\"");
    let out = run(
        &["replace", path.to_str().unwrap(), &row, "-"],
        Some("from stdin\n"),
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), "from stdin\n\ntwo\n");
}

#[test]
fn write_replaces_the_file_and_prints_no_document() {
    let path = scratch("w.md", b"one\n\ntwo\n");
    let row = row_of(&path, "\"one\"");
    let out = run(
        &["replace", "-w", path.to_str().unwrap(), &row, "uno"],
        None,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
    assert!(stderr(&out).contains("wrote"), "{}", stderr(&out));
    assert_eq!(std::fs::read(&path).unwrap(), b"uno\n\ntwo\n");
    // The same text again: nothing to write.
    let again = run(
        &["replace", "-w", path.to_str().unwrap(), &row, "uno"],
        None,
    );
    assert_eq!(again.status.code(), Some(0));
    assert!(stderr(&again).contains("unchanged"), "{}", stderr(&again));
}

#[test]
fn a_crlf_file_stays_crlf() {
    let got = replaced(
        "d.md",
        b"# T\r\n\r\nfirst\r\nline\r\n\r\nafter\r\n",
        "\"first\\r\\nline\"",
        "new\nlines",
    );
    assert_eq!(got, "# T\r\n\r\nnew\r\nlines\r\n\r\nafter\r\n");
}

#[test]
fn a_mixed_file_takes_the_ending_of_the_block_it_replaces() {
    let got = replaced(
        "x.md",
        b"lf one\n\ncr one\r\ncr two\r\n\r\nlast\n",
        "\"cr one",
        "a\nb",
    );
    assert_eq!(got, "lf one\n\na\r\nb\r\n\r\nlast\n");
}

#[test]
fn a_markdown_heading_is_retitled_keeping_its_markers() {
    let got = replaced(
        "h.md",
        b"intro\n\n## Old *title* ##\n\nbody\n",
        "Title ",
        "New **title**",
    );
    assert_eq!(got, "intro\n\n## New **title** ##\n\nbody\n");
}

#[test]
fn a_setext_heading_grows_its_underline() {
    let got = replaced(
        "s.md",
        b"Old\n---\n\nbody\n",
        "Title ",
        "A much longer title",
    );
    assert_eq!(got, "A much longer title\n-------------------\n\nbody\n");
}

#[test]
fn a_shorter_title_leaves_the_underline_alone() {
    let got = replaced(
        "s2.rst",
        b"A long old title\n================\n\nbody\n",
        "Title ",
        "Short",
    );
    assert_eq!(got, "Short\n================\n\nbody\n");
}

#[test]
fn an_rst_heading_with_an_overline_grows_both() {
    let got = replaced(
        "o.rst",
        b"=====\nTitle\n=====\n\nbody\n\nSub\n---\n\nmore\n",
        "Title 0..",
        "A longer title",
    );
    assert_eq!(
        got,
        "==============\nA longer title\n==============\n\nbody\n\nSub\n---\n\nmore\n"
    );
}

#[test]
fn a_retitled_crlf_heading_keeps_its_endings() {
    let got = replaced(
        "t.rst",
        b"Old\r\n===\r\n\r\nbody\r\n",
        "Title ",
        "Longer one",
    );
    assert_eq!(got, "Longer one\r\n==========\r\n\r\nbody\r\n");
}

#[test]
fn a_subsection_title_is_retitled_without_touching_its_neighbours() {
    let bytes = b"Top\n===\n\nSub A\n-----\n\na\n\nSub B\n-----\n\nb\n";
    let got = replaced("sub.rst", bytes, "Title 9..", "Renamed A");
    assert_eq!(
        got,
        "Top\n===\n\nRenamed A\n---------\n\na\n\nSub B\n-----\n\nb\n"
    );
}

#[test]
fn refusals_name_their_reason_and_change_nothing() {
    let md = b"# T\n\nbody\n\n- item\n";
    let m = refused("r1.md", md, "Section", "x");
    assert!(m.contains("a section, a list item or the document"), "{m}");
    let m = refused("r2.md", md, "ListItem", "x");
    assert!(m.contains("a section, a list item or the document"), "{m}");
    let m = refused("r3.md", md, "Text 5..10", "x");
    assert!(m.contains("not a block"), "{m}");
    let m = refused("r4.md", md, "\"body\"", "# A heading\n");
    assert!(m.contains("heading"), "{m}");
    let m = refused("r5.md", md, "\"body\"", "");
    assert!(m.contains("no block"), "{m}");
    let m = refused("r6.md", md, "Title", "two\nlines");
    assert!(m.contains("one line"), "{m}");
    let m = refused("r7.md", md, "Title", "  ");
    assert!(m.contains("needs some text"), "{m}");
    let m = refused("r8.md", md, "Document", "x");
    assert!(m.contains("a section, a list item or the document"), "{m}");
}

#[test]
fn a_text_that_would_merge_into_its_neighbour_is_refused() {
    // A list put beside a list is read as one list, which is not the
    // document the replacement was meant to make.
    let m = refused("e.md", b"# T\n\nbody\n\n- item\n", "\"body\"", "- x");
    assert!(m.contains("reads back as the intended document"), "{m}");
}

#[test]
fn a_literal_introducer_added_to_a_paragraph_is_refused_in_rst() {
    // A paragraph that ends in `::` makes the next block literal.
    let m = refused("e.rst", b"one\n\ntwo\n\n  quoted\n", "\"two\"", "two::");
    assert!(m.contains("reads back as the intended document"), "{m}");
}

#[test]
fn text_that_means_what_the_block_means_leaves_the_file_alone() {
    let got = replaced("same.md", b"one\n\ntwo\n", "\"one\"", "one");
    assert_eq!(got, "one\n\ntwo\n");
}

#[test]
fn a_locked_block_is_refused() {
    let path = scratch("lk.md", b"fine\n\n- - \n\nafter\n");
    let mut command = Command::new(env!("CARGO_BIN_EXE_omega"));
    command.env(
        omega_md::FAILURES_ENVIRONMENT,
        omega_md::encode_failures(&["- - \n"], &[]),
    );
    let listing = command
        .current_dir(root())
        .args(["sem", "--text", path.to_str().unwrap()])
        .output()
        .unwrap();
    let rows = stdout(&listing);
    let row = rows
        .lines()
        .find(|l| l.contains("<locked>"))
        .expect("a locked row")
        .split(' ')
        .next()
        .unwrap()
        .to_owned();
    let out = Command::new(env!("CARGO_BIN_EXE_omega"))
        .env(
            omega_md::FAILURES_ENVIRONMENT,
            omega_md::encode_failures(&["- - \n"], &[]),
        )
        .current_dir(root())
        .args(["replace", path.to_str().unwrap(), &row, "plain"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("locked"), "{}", stderr(&out));
}

#[test]
fn usage_errors_exit_two() {
    for args in [
        vec!["replace"],
        vec!["replace", "f.md", "1"],
        vec!["replace", "f.md", "x", "t"],
        vec!["replace", "f.txt", "1", "t"],
    ] {
        let out = run(&args, None);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
    }
    let path = scratch("u.md", b"x\n");
    let out = run(&["replace", path.to_str().unwrap(), "99", "t"], None);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("no row 99"), "{}", stderr(&out));
}

// ---- over the corpus ----

use omega_core::{Embed, Kind, Session};
use omega_md::Panache;
use omega_roundtrip::{CORPUS, Format, discover};
use omega_rst::Rst;

/// Every paragraph directly under the document or a section has a word
/// added to its own text. Each replacement is accepted or refused; an
/// accepted one equals the document with only that block's bytes changed
/// (apart from the line breaks around it), and the rest of the tree is the
/// same.
fn exercise<E: Embed + Clone>(format: Format, embedder: E) -> (usize, usize) {
    let mut done = 0;
    let mut refused = 0;
    for doc in discover(&root(), CORPUS)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == format)
    {
        let Ok(text) = std::fs::read_to_string(root().join(&doc.path)) else {
            continue;
        };
        let session = Session::open(embedder.clone(), text.clone());
        let tree = session.tree();
        let mut blocks = Vec::new();
        for parent in tree.preorder() {
            if !matches!(
                tree.node(parent).kind,
                Kind::Document | Kind::Section { .. }
            ) {
                continue;
            }
            for &child in &tree.node(parent).children {
                if tree.node(child).kind == Kind::Paragraph {
                    blocks.push(child);
                }
            }
        }
        for block in blocks {
            let id = session.id(block);
            let old = session.text(id).unwrap().to_owned();
            let extent = tree.node(block).extent();
            let old = old.trim_end_matches(['\r', '\n']).to_owned();
            let new = format!("{old} ADDEDWORD");
            let mut edited = session.clone();
            match edited.replace_block(id, &new) {
                Ok(_) => {
                    done += 1;
                    let result = edited.flush();
                    let breaks = |s: &str| s.replace(['\r', '\n'], "");
                    let expected = format!(
                        "{}{}{}",
                        &text[..extent.start],
                        new,
                        &text[extent.start + old.len()..]
                    );
                    assert_eq!(
                        breaks(result),
                        breaks(&expected),
                        "{}: bytes outside the block moved",
                        doc.path.display()
                    );
                }
                // rST's `::` ends a paragraph that introduces a literal block: a
                // word after it changes the meaning, and the check says so.
                Err(_) => refused += 1,
            }
        }
    }
    (done, refused)
}

#[test]
fn a_word_added_to_each_paragraph_changes_only_that_paragraph_in_markdown() {
    let (done, refused) = exercise(Format::Markdown, Panache::default());
    eprintln!("markdown: {done} replaced, {refused} refused");
    assert!(done > 100, "{done}");
}

#[test]
fn a_word_added_to_each_paragraph_changes_only_that_paragraph_in_rst() {
    let (done, refused) = exercise(Format::Rst, Rst);
    eprintln!("rst: {done} replaced, {refused} refused");
    assert!(done > 100, "{done}");
}
