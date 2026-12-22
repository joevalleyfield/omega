//! `omega show` prints one row's own text in the form `replace` takes (README,
//! "Reading a block").

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use omega_core::{Embed, Id, Kind, Session};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{ALL, Format, discover};
use omega_rst::Rst;

fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("omega-show-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_omega"))
        .args(args)
        .output()
        .unwrap()
}

/// What `omega show FILE ROW` prints, `row` being the first line of
/// `sem --text` that holds `needle`.
fn shown(path: &Path, needle: &str) -> String {
    let path = path.to_str().unwrap();
    let listing = String::from_utf8(run(&["sem", "--text", path]).stdout).unwrap();
    let line = listing
        .lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no row with {needle} in\n{listing}"));
    let out = run(&["show", path, line.split(' ').next().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

const DOC: &str = concat!(
    "# Title\n\n",
    "First line of a paragraph\nand its second line, which is long enough to be cut off by the ",
    "listing of rows.\n\n",
    "## Sub ##\n\n",
    "> quoted\n> on two lines\n>\n>     code\n>     more\n\n",
    "- item\n  wrapped\n\n      indented\n      code\n",
    "- [ ] task\n  - nested\n\n    after it\n",
);

#[test]
fn a_block_is_shown_whole_without_its_containers_prefixes() {
    let md = scratch("a.md", DOC.as_bytes());
    assert_eq!(
        shown(&md, "Paragraph"),
        "First line of a paragraph\nand its second line, which is long enough to be cut off by \
         the listing of rows.\n"
    );
    assert_eq!(shown(&md, "\"quoted"), "quoted\non two lines\n");
}

#[test]
fn containers_items_and_sections_are_shown() {
    let md = scratch("a.md", DOC.as_bytes());
    let listing = String::from_utf8(run(&["sem", "--text", md.to_str().unwrap()]).stdout).unwrap();
    let show_kind = |kind: &str, nth: usize| {
        let row = listing
            .lines()
            .filter(|l| l.split(' ').nth(2).is_some_and(|k| k == kind))
            .nth(nth)
            .unwrap_or_else(|| panic!("no {kind} {nth} in\n{listing}"))
            .split(' ')
            .next()
            .unwrap();
        String::from_utf8(run(&["show", md.to_str().unwrap(), row]).stdout).unwrap()
    };
    assert_eq!(show_kind("Document", 0), DOC);
    assert_eq!(show_kind("Section:1", 0), DOC);
    assert_eq!(
        show_kind("Section:2", 0),
        &DOC[DOC.find("## Sub").unwrap()..]
    );
    assert_eq!(show_kind("Title", 1), "Sub");
    assert_eq!(
        show_kind("BlockQuote", 0),
        "> quoted\n> on two lines\n>\n>     code\n>     more\n"
    );
    assert_eq!(show_kind("CodeBlock", 0), "    code\n    more\n");
    assert_eq!(show_kind("CodeBlock", 1), "    indented\n    code\n");
    assert_eq!(
        show_kind("ListItem", 1),
        "- [ ] task\n  - nested\n\n    after it\n"
    );
    assert_eq!(show_kind("BulletList", 1), "- nested\n\n  after it\n");
}

#[test]
fn line_endings_are_the_files() {
    let md = scratch("c.md", b"- one\r\n  two\r\n\r\nlast");
    assert_eq!(shown(&md, "Paragraph 2"), "one\r\ntwo\r\n");
    assert_eq!(shown(&md, "\"last"), "last");
}

#[test]
fn rst_rows_are_shown_and_a_locked_block_is_printed_as_held() {
    let rst = scratch("b.rst", b"T\n=\n\n  quoted\n  more\n\n* item\n  wrapped\n");
    assert_eq!(shown(&rst, "4 2 BlockQuote"), "  quoted\n  more\n");
    assert_eq!(shown(&rst, "5 3 Paragraph"), "quoted\nmore\n");
    assert_eq!(shown(&rst, "\"item"), "item\nwrapped\n");
    let out = run(&["show", rst.to_str().unwrap(), "99"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}

/// What became of the rows fed back.
#[derive(Default)]
struct Tally {
    rows: usize,
    /// `replace` takes the shown text back and the file is as it was.
    same: usize,
    /// `replace` refuses its own shown text; the file is untouched.
    refused: Vec<String>,
    /// Accepted, and the file differs.
    changed: Vec<String>,
    /// Rows written with other text and then with the shown text again.
    rewritten: usize,
    /// ... that gave it back but for a blank line, which `replace` may add
    /// beside a block.
    spaced: usize,
    /// ... that did not give the first file back.
    not_restored: Vec<String>,
}

/// Show every row `replace` could take, and feed the text back: as it is, and
/// after writing something else there first.
fn check<E: Embed + Clone>(embedder: E, name: &str, source: &str, tally: &mut Tally) {
    let session = Session::open(embedder, source.to_owned());
    let nodes = session.tree().preorder();
    for (row, &node) in nodes.iter().enumerate() {
        let kind = session.tree().node(node).kind.clone();
        let parent = session.tree().parent(node);
        let block = matches!(
            kind,
            Kind::Paragraph
                | Kind::BlockQuote
                | Kind::BulletList
                | Kind::OrderedList
                | Kind::CodeBlock
                | Kind::ThematicBreak
                | Kind::Title
                | Kind::Opaque { .. }
        ) && !(matches!(kind, Kind::Opaque { .. })
            && parent.is_some_and(|p| {
                matches!(
                    session.tree().node(p).kind,
                    Kind::Paragraph | Kind::Title | Kind::Emphasis | Kind::Strong | Kind::Link
                )
            }));
        if !block {
            continue;
        }
        let id: Id = session.id(node);
        let text = session.own_text(id).expect("a live node");
        let at = format!("{name} row {row} {kind:?}");
        tally.rows += 1;
        let mut again = session.clone();
        match again.replace_block(id, &text) {
            Ok(_) if again.flush() == source => tally.same += 1,
            Ok(_) => tally.changed.push(at.clone()),
            Err(error) => tally.refused.push(format!("{at}: {error:?}")),
        }
        let mut other = session.clone();
        let Ok(ids) = other.replace_block(id, "zz") else {
            continue;
        };
        tally.rewritten += 1;
        let back = matches!(ids.as_slice(), [new] if other.replace_block(*new, &text).is_ok());
        if back && other.flush() == source {
        } else if back && filled(other.flush()) == filled(source) {
            tally.spaced += 1;
        } else {
            tally.not_restored.push(at);
        }
    }
}

/// A text's lines that hold more than blank space and quote markers.
fn filled(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.trim_matches([' ', '\t', '>']).is_empty())
        .collect()
}

fn check_file(path: &Path, format: Format, source: &str, tally: &mut Tally) {
    let name = path.display().to_string();
    match format {
        Format::Markdown => check(Panache::new(Flavor::default()), &name, source, tally),
        Format::Rst => check(Rst, &name, source, tally),
        Format::AsciiDoc => {}
    }
}

#[test]
fn replacing_a_row_with_its_shown_text_changes_nothing() {
    let mut tally = Tally::default();
    for doc in [
        DOC.to_owned(),
        DOC.replace('\n', "\r\n"),
        format!("\u{feff}{DOC}"),
    ] {
        check(Panache::new(Flavor::default()), "doc", &doc, &mut tally);
    }
    assert!(tally.changed.is_empty(), "{:#?}", tally.changed);
    assert!(tally.refused.is_empty(), "{:#?}", tally.refused);
    assert!(tally.not_restored.is_empty(), "{:#?}", tally.not_restored);
    assert!(tally.rewritten > 20, "{}", tally.rewritten);
}

/// The same over every corpus and project document. It reads each file again
/// for each row, so it takes minutes: run it with
/// `cargo test --release -p omega-cli --test show -- --ignored --nocapture`.
#[test]
#[ignore = "a sweep over every document; see the doc comment"]
fn sweep_the_corpus_and_project_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut tally = Tally::default();
    let limit = std::env::var("SHOW_SWEEP_MAX_BYTES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(usize::MAX);
    let mut skipped = 0;
    for doc in discover(&root, ALL).unwrap() {
        let Ok(source) = std::fs::read_to_string(root.join(&doc.path)) else {
            continue;
        };
        if source.len() > limit {
            skipped += 1;
            continue;
        }
        check_file(&doc.path, doc.format, &source, &mut tally);
    }
    println!(
        "rows {} same {} refused {} changed {} rewritten {} (blank line added {}) not restored {} (files over the \
         limit: {skipped})",
        tally.rows,
        tally.same,
        tally.refused.len(),
        tally.changed.len(),
        tally.rewritten,
        tally.spaced,
        tally.not_restored.len()
    );
    for (title, list) in [
        ("refused", &tally.refused),
        ("changed", &tally.changed),
        ("not restored", &tally.not_restored),
    ] {
        let mut by_kind: BTreeMap<String, Vec<&String>> = BTreeMap::new();
        for item in list {
            let kind = item.split(" row ").nth(1).unwrap_or("");
            let kind = kind.split_once(' ').map_or(kind, |(_, k)| k);
            by_kind.entry(kind.to_owned()).or_default().push(item);
        }
        for (kind, items) in by_kind {
            println!("{title} {kind}: {} e.g. {}", items.len(), items[0]);
            if std::env::var_os("SHOW_SWEEP_ALL").is_some() {
                for item in items {
                    println!("  {item}");
                }
            }
        }
    }
    assert!(tally.changed.is_empty());
}
