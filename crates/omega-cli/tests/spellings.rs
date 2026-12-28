//! The spelling inventory (README, "Spelling inventory"): what each front end
//! counts, what `omega spellings` prints, and that no counted node is left
//! out over the corpus and the dogfood files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use omega_core::{Embed, Inventory, Kind, Tree};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{ALL, Format, discover};
use omega_rst::Rst;

fn markdown(source: &str) -> Inventory {
    let tree = Panache::new(Flavor::Gfm).embed(source);
    omega_md::spellings(&tree, source)
}

fn rst(source: &str) -> Inventory {
    omega_rst::spellings(&Rst.embed(source), source)
}

/// `(choice, spelling, count, first line)` for every spelling found.
fn rows(inventory: &Inventory) -> Vec<(String, String, usize, usize)> {
    inventory
        .choices()
        .flat_map(|(choice, spellings)| {
            spellings.into_iter().map(move |s| {
                (
                    choice.to_string(),
                    s.value.unwrap_or_else(|| "unread".to_owned()),
                    s.count,
                    s.first_line,
                )
            })
        })
        .collect()
}

fn row(choice: &str, spelling: &str, count: usize, line: usize) -> (String, String, usize, usize) {
    (choice.to_owned(), spelling.to_owned(), count, line)
}

#[test]
fn markdown_choices_are_read_from_the_source() {
    let source = "One\n===\n\n## Two ##\n\n### Three\n\n* a _b_ __c__\n* *d* **e**\n\n  + f\n\n\
                  text\n\n1) g\n\ntext\n\n1. h\n\n~~~\nx\n~~~\n\n```\ny\n```\n\n    z\n\n\
                  * * *\n\na\\\nb  \nc\n";
    assert_eq!(
        rows(&markdown(source)),
        [
            row("heading form, level 1", "setext", 1, 1),
            row("heading form, level 2", "ATX", 1, 4),
            row("heading form, level 3", "ATX", 1, 6),
            row("ATX closing hashes", "yes", 1, 4),
            row("ATX closing hashes", "no", 1, 6),
            row("bullet, depth 1", "*", 2, 8),
            row("bullet, depth 2", "+", 1, 11),
            row("ordered delimiter", "1)", 1, 15),
            row("ordered delimiter", "1.", 1, 19),
            row("emphasis marker", "_", 1, 8),
            row("emphasis marker", "*", 1, 9),
            row("strong marker", "__", 1, 8),
            row("strong marker", "**", 1, 9),
            row("code block form", "tilde fence", 1, 21),
            row("code block form", "backtick fence", 1, 25),
            row("code block form", "indented", 1, 29),
            row("thematic break", "* * *", 1, 31),
            row("hard break", "backslash", 1, 33),
            row("hard break", "spaces", 1, 34),
        ]
    );
}

#[test]
fn a_setext_title_that_starts_with_a_hash_is_not_atx() {
    assert_eq!(
        rows(&markdown("#tag\n----\n")),
        [row("heading form, level 2", "setext", 1, 1)]
    );
}

#[test]
fn markers_inside_quotes_and_crlf_documents_are_read() {
    assert_eq!(
        rows(&markdown("> - a\r\n> - b\r\n\r\nc\\\r\nd\r\n\r\n***\r\n")),
        [
            row("bullet, depth 1", "-", 2, 1),
            row("thematic break", "***", 1, 7),
            row("hard break", "backslash", 1, 4),
        ]
    );
}

#[test]
fn bullet_depth_counts_bullet_lists_only() {
    assert_eq!(
        rows(&markdown("1. a\n\n   - b\n\n     * c\n")),
        [
            row("bullet, depth 1", "-", 1, 3),
            row("bullet, depth 2", "*", 1, 5),
            row("ordered delimiter", "1.", 1, 1),
        ]
    );
}

#[test]
fn rst_choices_are_read_from_the_source() {
    let source = "=====\n One\n=====\n\nTwo\n---\n\n* a\n\n  - b\n\n(1) c\n\ntext\n\n\
                  a) d\n\ntext\n\n#. e\n\n*f* **g**\n\n----------\n\nh\n\nThree\n-----\n\ni\n";
    assert_eq!(
        rows(&rst(source)),
        [
            row("section adornment, level 1", "= with overline", 1, 1),
            row("section adornment, level 2", "-", 2, 5),
            row("bullet, depth 1", "*", 1, 8),
            row("bullet, depth 2", "-", 1, 10),
            row("ordered delimiter", "(1)", 1, 12),
            row("ordered delimiter", "1)", 1, 16),
            row("ordered delimiter", "1.", 1, 20),
            row("transition", "----------", 1, 24),
        ]
    );
}

#[test]
fn opaque_and_locked_text_is_not_looked_inside_and_is_counted() {
    let inventory = rst(".. container::\n\n   * hidden\n\n- seen\n");
    assert_eq!(rows(&inventory), [row("bullet, depth 1", "-", 1, 5)]);
    assert_eq!((inventory.opaque(), inventory.locked()), (1, 0));

    // A heading inside a quote is opaque in Markdown.
    let inventory = markdown("> # hidden\n\n# seen\n");
    assert_eq!(
        rows(&inventory),
        [
            row("heading form, level 1", "ATX", 1, 3),
            row("ATX closing hashes", "no", 1, 3)
        ]
    );
    assert_eq!(inventory.opaque(), 1);
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The choice every node of a counted kind must be listed under, counted
/// from the tree alone. Headings and adornments are one per title.
fn counted(tree: &Tree, format: Format) -> BTreeMap<&'static str, usize> {
    let mut out = BTreeMap::new();
    for n in tree.preorder() {
        let parent = tree.parent(n).map(|p| tree.node(p).kind.clone());
        let choice = match (&tree.node(n).kind, format) {
            (Kind::Title, Format::Markdown) => "heading form",
            (Kind::Title, Format::Rst) => "section adornment",
            (Kind::ListItem, _) if parent == Some(Kind::BulletList) => "bullet",
            (Kind::ListItem, _) => "ordered delimiter",
            (Kind::ThematicBreak, Format::Markdown) => "thematic break",
            (Kind::ThematicBreak, Format::Rst) => "transition",
            (Kind::Emphasis, Format::Markdown) => "emphasis marker",
            (Kind::Strong, Format::Markdown) => "strong marker",
            (Kind::CodeBlock, Format::Markdown) => "code block form",
            (Kind::HardBreak, Format::Markdown) => "hard break",
            _ => continue,
        };
        *out.entry(choice).or_default() += 1;
    }
    out
}

#[test]
fn every_counted_node_in_the_corpus_and_dogfood_is_listed() {
    let docs = discover(&root(), ALL).unwrap();
    let (mut places, mut unread) = (0, Vec::new());
    for doc in &docs {
        let source = std::fs::read_to_string(root().join(&doc.path)).unwrap();
        let (tree, inventory) = match doc.format {
            Format::Markdown => {
                let tree = Panache::new(Flavor::Gfm).embed(&source);
                let inventory = omega_md::spellings(&tree, &source);
                (tree, inventory)
            }
            Format::Rst => {
                let tree = Rst.embed(&source);
                let inventory = omega_rst::spellings(&tree, &source);
                (tree, inventory)
            }
            // No AsciiDoc spellings yet (stage 0: print-back and tree only).
            Format::AsciiDoc => continue,
        };
        let mut listed: BTreeMap<&str, usize> = BTreeMap::new();
        for (choice, spellings) in inventory.choices() {
            for spelling in spellings {
                if choice.name != "ATX closing hashes" {
                    *listed.entry(choice.name).or_default() += spelling.count;
                    places += spelling.count;
                }
                if spelling.value.is_none() {
                    unread.push(format!(
                        "{}:{} {choice}",
                        doc.path.display(),
                        spelling.first_line
                    ));
                }
            }
        }
        assert_eq!(listed, counted(&tree, doc.format), "{}", doc.path.display());
    }
    assert!(places > 1000, "only {places} places counted");
    // Every counted node of these documents has a spelling the inventory
    // knows. A new unread one should be looked at.
    assert_eq!(unread, Vec::<String>::new());
}

fn omega(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_omega"))
        .current_dir(root())
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn the_command_prints_each_choice_and_what_it_did_not_look_inside() {
    let out = omega(&["spellings", "corpus/rst/sphinx/basics.rst"]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines.contains(&"bullet, depth 1: * (37, first on line 41)"),
        "{text}"
    );
    assert!(
        lines.last().unwrap().starts_with("Not looked inside: "),
        "{text}"
    );
}

#[test]
fn the_command_marks_a_mixed_choice() {
    let out = omega(&["spellings", "corpus/md/adversarial/mixed-style-crlf.md"]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.lines()
            .any(|l| l.starts_with("hard break: mixed; ") && l.contains(", first on line ")),
        "{text}"
    );
}

#[test]
fn the_command_says_when_nothing_counted_is_used() {
    let out = omega(&["spellings", "corpus/rst/docutils/header_footer.rst"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .starts_with("No counted choice is used.\n")
    );
}

#[test]
fn spellings_usage_errors_exit_two() {
    for args in [
        &["spellings"][..],
        &["spellings", "README.txt"],
        &["spellings", "--flavor", "nope", "README.md"],
        &["spellings", "no-such-file.md"],
    ] {
        assert_eq!(omega(args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn a_locked_block_is_counted_and_nothing_in_it_is_listed() {
    // The front end, marked to fail on `- - `, can't read the first block
    // faithfully, so it is locked, and the bullets it starts with are not
    // listed.
    let source = "- - \n  quoted text\n\n# seen\n";
    let md = Panache::new(Flavor::Gfm).failing_on("- - \n");
    let inventory = omega_md::spellings(&md.embed(source), source);
    assert_eq!(inventory.locked(), 1);
    assert!(
        rows(&inventory)
            .iter()
            .all(|(choice, ..)| !choice.starts_with("bullet")),
        "{inventory}"
    );
    assert!(
        inventory
            .to_string()
            .ends_with("Not looked inside: 0 opaque, 1 locked.\n"),
        "{inventory}"
    );
}
