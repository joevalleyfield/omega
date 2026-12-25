//! Merging two edits of one document (README, "Merging two edits of one
//! document").
//!
//! Over the corpus, with what a merge should give worked out by splicing
//! both edits into the base's bytes, not by the merge:
//! - **identity**: a side that changed nothing gives the other side back, for
//!   every pair of corpus documents in one format, related or not;
//! - **separate edits**: edits to different blocks give the text with both,
//!   whichever side is OURS, or are refused; the refusals are counted.
//!
//! `cargo test -p omega-cli --test merge -- --nocapture` prints the counts.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use omega_core::{Clash, Embed, Kind, Merged, Unmerged, merge3};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{CORPUS, Format, discover};
use omega_rst::Rst;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn documents(format: Format) -> Vec<(String, String)> {
    discover(&root(), CORPUS)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == format)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path.to_string_lossy().into_owned(), text)
        })
        .collect()
}

fn md() -> Panache {
    Panache::new(Flavor::CommonMark)
}

fn merged(result: Result<Merged, Unmerged>) -> String {
    result.unwrap_or_else(|e| panic!("{:?}", e.conflicts)).text
}

fn clashes(result: Result<Merged, Unmerged>) -> Vec<Clash> {
    let unmerged = result.expect_err("this conflicts");
    unmerged.conflicts.iter().map(|c| c.clash).collect()
}

fn identity<E: Embed>(reader: &E, format: Format) {
    let documents = documents(format);
    assert!(documents.len() > 10);
    for (name, base) in &documents {
        for (other, text) in &documents {
            let got = merged(merge3(reader, base, base, text));
            assert!(got == *text, "{name} + {other} as THEIRS");
            let got = merged(merge3(reader, base, text, base));
            assert!(got == *text, "{name} + {other} as OURS");
        }
        let changed = format!("{base}\nzq\n");
        let got = merged(merge3(reader, base, &changed, &changed));
        assert!(got == changed, "{name}: the same edit twice");
    }
}

#[test]
fn an_unchanged_side_gives_the_other_back_markdown() {
    identity(&md(), Format::Markdown);
}

#[test]
fn an_unchanged_side_gives_the_other_back_rst() {
    identity(&Rst, Format::Rst);
}

/// A replacement of bytes of the base.
#[derive(Clone)]
struct Splice(std::ops::Range<usize>, String);

fn spliced(text: &str, splices: &[&Splice]) -> String {
    let mut sorted = splices.to_vec();
    sorted.sort_by_key(|s| s.0.start);
    let mut out = text.to_owned();
    for Splice(range, new) in sorted.into_iter().rev() {
        out.replace_range(range.clone(), new);
    }
    out
}

/// One edit for each paragraph that starts with text, wherever it is: a word
/// put before it, and for one directly in the document or a section, in
/// turn, that, a paragraph added after it, or its deletion.
fn splices<E: Embed>(reader: &E, text: &str) -> Vec<Splice> {
    let tree = reader.embed(text);
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = Vec::new();
    for parent in tree.preorder() {
        let outer = matches!(
            tree.node(parent).kind,
            Kind::Document | Kind::Section { .. }
        );
        for (at, &child) in tree.node(parent).children.iter().enumerate() {
            let node = tree.node(child);
            let Some(&first) = node.children.first() else {
                continue;
            };
            if node.kind != Kind::Paragraph || tree.node(first).kind != Kind::Text {
                continue;
            }
            let (start, end) = (node.extent().start, node.extent().end);
            let n = out.len();
            // A paragraph that introduces a literal block (`::`) can't be
            // parted from it: that edits both.
            let outer = outer && !text[..end].trim_end().ends_with("::");
            let next = tree.node(parent).children.get(at + 1);
            out.push(match n % 3 {
                1 if outer => {
                    let end = text[..end].trim_end().len();
                    Splice(end..end, format!("{eol}{eol}zq{n} added"))
                }
                2 if outer && next.is_some() => {
                    let to = tree.node(*next.unwrap()).extent().start;
                    Splice(start..to, String::new())
                }
                _ => {
                    let at = tree.node(first).extent().start;
                    let at = at + (text[at..].len() - text[at..].trim_start().len());
                    Splice(at..at, format!("zq{n} "))
                }
            });
        }
    }
    out
}

fn separate<E: Embed>(reader: &E, format: Format) {
    let (mut tried, mut refused) = (0, Vec::new());
    for (name, base) in documents(format) {
        let all = splices(reader, &base);
        // Sides that take turns, in runs of 1, 2 and 5 edits, so that edits of
        // the two sides are neighbours and are not.
        for run in [1, 2, 5] {
            for skip in 0..3 {
                let of = |side: usize| -> Vec<&Splice> {
                    all.iter()
                        .enumerate()
                        .filter(|(i, _)| i % 3 >= skip && i / run % 2 == side)
                        .map(|(_, s)| s)
                        .collect()
                };
                let (left, right) = (of(0), of(1));
                if left.is_empty() || right.is_empty() {
                    continue;
                }
                let both: Vec<&Splice> = left.iter().chain(&right).copied().collect();
                let (a, b) = (spliced(&base, &left), spliced(&base, &right));
                let want = spliced(&base, &both);
                for (ours, theirs) in [(&a, &b), (&b, &a)] {
                    tried += 1;
                    match merge3(reader, &base, ours, theirs) {
                        Ok(got) => assert!(
                            got.text == want,
                            "{name}, runs of {run}, from {skip}: merged to something else"
                        ),
                        Err(e) => {
                            let c = &e.conflicts[0];
                            refused.push(format!("{name} run {run} from {skip}: {c}"));
                        }
                    }
                }
            }
        }
    }
    println!("{format:?}: {tried} merges, {} refused", refused.len());
    for line in &refused {
        println!("  {line}");
    }
    assert!(tried > 50);
    assert!(refused.is_empty(), "{} refused", refused.len());
}

#[test]
fn edits_to_separate_blocks_merge_markdown() {
    separate(&md(), Format::Markdown);
}

#[test]
fn edits_to_separate_blocks_merge_rst() {
    separate(&Rst, Format::Rst);
}

const BASE: &str = "# Plan\n\nFirst.\n\n- one\n- two\n- three\n\nLast.\n";

#[test]
fn neighbouring_items_are_separate_places() {
    let ours = BASE.replace("- one", "- one, done");
    let theirs = BASE.replace("- two", "- two\n- two and a half");
    let want = "# Plan\n\nFirst.\n\n- one, done\n- two\n- two and a half\n- three\n\nLast.\n";
    assert_eq!(merged(merge3(&md(), BASE, &ours, &theirs)), want);
    assert_eq!(merged(merge3(&md(), BASE, &theirs, &ours)), want);
}

#[test]
fn headings_and_sections_merge() {
    let ours = BASE.replace("# Plan", "# The plan");
    let theirs = BASE.replace("Last.", "## More\n\nLast.");
    let got = merged(merge3(&md(), BASE, &ours, &theirs));
    assert_eq!(got, ours.replace("Last.", "## More\n\nLast."));
}

#[test]
fn a_respelling_and_a_change_are_both_kept() {
    let base = "1. a\n2. ship it\n";
    let ours = "1. new\n2. a\n3. ship it\n";
    let theirs = "1. a\n2. ship them\n";
    let got = merge3(&md(), base, ours, theirs).unwrap();
    assert_eq!(got.text, "1. new\n2. a\n3. ship them\n");
    assert!(got.dropped.is_empty());
    // Where they touch, the change of meaning wins, and that is said.
    let got = merge3(&md(), "a *b*\n", "a _b_\n", "a *c*\n").unwrap();
    assert_eq!(
        (got.text.as_str(), got.dropped.as_slice()),
        ("a *c*\n", &[1][..])
    );
}

#[test]
fn a_ticked_box_merges_beside_an_added_item() {
    let base = "- [ ] a\n- [ ] b\n";
    let gfm = Panache::new(Flavor::Gfm);
    let ours = "- [x] a\n- [ ] b\n";
    let theirs = "- [ ] z\n- [ ] a\n- [ ] b\n";
    let want = "- [ ] z\n- [x] a\n- [ ] b\n";
    assert_eq!(merged(merge3(&gfm, base, ours, theirs)), want);
    assert_eq!(merged(merge3(&gfm, base, theirs, ours)), want);
}

#[test]
fn edits_to_different_lines_of_one_block_merge_and_are_reported() {
    let base = "one\ntwo\nthree\n";
    let (ours, theirs) = ("uno\ntwo\nthree\n", "one\ntwo\ntres\n");
    let got = merge3(&md(), base, ours, theirs).unwrap();
    assert_eq!(
        (got.text.as_str(), got.woven),
        ("uno\ntwo\ntres\n", vec![1])
    );
    let touching = "one\ndos\nthree\n";
    assert_eq!(
        clashes(merge3(&md(), base, ours, touching)),
        [Clash::BothChanged]
    );
}

#[test]
fn conflicts_are_named() {
    let md = md();
    let with = |from: &str, to: &str| BASE.replace(from, to);
    let changed = merge3(&md, BASE, &with("First.", "One."), &with("First.", "Two."));
    let unmerged = changed.clone().unwrap_err();
    assert_eq!(unmerged.conflicts[0].line, 3);
    assert_eq!(clashes(changed), [Clash::BothChanged]);
    assert_eq!(
        clashes(merge3(
            &md,
            BASE,
            &with("First.\n\n", ""),
            &with("First.", "Two.")
        )),
        [Clash::ChangedAndDeleted]
    );
    let add = |new: &str| with("First.\n", &format!("First.\n\n{new}\n"));
    assert_eq!(
        clashes(merge3(&md, BASE, &add("X"), &add("Y"))),
        [Clash::BothAdded]
    );
    assert_eq!(
        clashes(merge3(&md, BASE, &with("First.\n\n", ""), &add("Y"))),
        [Clash::AddedAfterDeleted]
    );
    // The same addition, and more of it on one side.
    assert_eq!(
        merged(merge3(&md, BASE, &add("X"), &add("X\n\nY"))),
        add("X\n\nY")
    );
}

#[test]
fn a_list_that_would_split_is_refused() {
    let base = "- one\n- two\n";
    let result = merge3(&md(), base, "* one\n* two\n", "- one\n- two\n- three\n");
    assert_eq!(clashes(result), [Clash::ReadsDifferently]);
}

#[test]
fn an_addition_beside_a_block_replaced_by_another_kind_merges() {
    for reader in [&md() as &dyn Embed, &Rst] {
        for (base, ours, theirs, want) in [
            (
                "P.\n\n- a\n- b\n",
                "P.\n\nPara.\n",
                "P.\n\n- zero\n- a\n- b\n",
                "P.\n\n- zero\n\nPara.\n",
            ),
            (
                "P.\n\nalpha beta\n",
                "P.\n\n- mine\n",
                "P.\n\nX.\n\nalpha beta\n",
                "P.\n\nX.\n\n- mine\n",
            ),
        ] {
            assert_eq!(merged(merge3(reader, base, ours, theirs)), want);
            assert_eq!(merged(merge3(reader, base, theirs, ours)), want);
        }
    }
}

#[test]
fn an_edit_that_changes_how_the_next_block_reads_is_refused() {
    let base = "Like this::\n\n   code\n\nEnd.\n";
    let ours = base.replace("this::\n", "this::\n\nAnd more.\n");
    let theirs = base.replace("code", "other code");
    assert_eq!(clashes(merge3(&Rst, base, &ours, &theirs)).len(), 1);
}

#[test]
fn a_changed_link_target_is_not_lost_as_a_respelling() {
    let base = "See [x].\n\n[x]: http://a.example\n";
    let ours = base.replace("a.example", "b.example");
    let theirs = base.replace("a.example", "c.example");
    assert_eq!(
        clashes(merge3(&md(), base, &ours, &theirs)),
        [Clash::BothChanged]
    );
}

#[test]
fn byte_order_marks_and_line_endings_stay() {
    let base = "\u{feff}one\r\n\r\ntwo";
    let ours = "\u{feff}zero\r\n\r\none\r\n\r\ntwo";
    let theirs = "\u{feff}one\r\n\r\ntwo\r\n\r\nthree";
    assert_eq!(
        merged(merge3(&md(), base, ours, theirs)),
        "\u{feff}zero\r\n\r\none\r\n\r\ntwo\r\n\r\nthree"
    );
}

/// A new directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("merge-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn omega(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_omega"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

#[test]
fn a_stale_view_saved_with_its_base_keeps_the_files_changes() {
    let dir = scratch("stale");
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write("base.md", BASE);
    let view = stdout(&omega(&dir, &["view", "--as", "rst", "base.md"]));
    write("edited", &view.replace("Last.", "Last of all."));
    let changed = BASE.replace("First.", "Zeroth.").replace("- one", "- uno");
    write("doc.md", &changed);
    let args = [
        "save-view",
        "--write",
        "--base",
        "base.md",
        "doc.md",
        "edited",
    ];
    let out = omega(&dir, &args);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(
        std::fs::read_to_string(dir.join("doc.md")).unwrap(),
        changed.replace("Last.", "Last of all.")
    );
    // Every pairing of formats, in OURS's.
    write("doc.md", &changed);
    write("theirs.rst", &view.replace("Last.", "Last of all."));
    write("base.rst", &view);
    for base in ["base.md", "base.rst"] {
        let out = omega(&dir, &["merge3", base, "doc.md", "theirs.rst"]);
        assert_eq!(
            stdout(&out),
            changed.replace("Last.", "Last of all."),
            "{out:?}"
        );
        let out = omega(&dir, &["merge3", base, "theirs.rst", "doc.md"]);
        let want = view
            .replace("Last.", "Last of all.")
            .replace("First.", "Zeroth.")
            .replace("- one", "- uno");
        assert_eq!(stdout(&out), want, "{out:?}");
    }
}

#[test]
fn a_conflict_changes_nothing_unless_markers_are_asked_for() {
    let dir = scratch("conflict");
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write("base.md", BASE);
    write("a.md", &BASE.replace("First.", "One."));
    write(
        "b.md",
        &BASE.replace("First.", "Two.").replace("Last.", "End."),
    );
    let out = omega(&dir, &["merge3", "-w", "base.md", "a.md", "b.md"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("a.md:3: merge/both-changed"));
    let kept = std::fs::read_to_string(dir.join("a.md")).unwrap();
    assert_eq!(kept, BASE.replace("First.", "One."));
    let args = [
        "merge3",
        "--markers",
        "--output",
        "c.md",
        "base.md",
        "a.md",
        "b.md",
    ];
    let out = omega(&dir, &args);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        std::fs::read_to_string(dir.join("c.md")).unwrap(),
        "# Plan\n\n<<<<<<< a.md\nOne.\n\n||||||| base.md\nFirst.\n\n=======\nTwo.\n\n\
         >>>>>>> b.md\n- one\n- two\n- three\n\nEnd.\n"
    );
}

/// `git merge` through the driver, in a repository of its own.
#[test]
fn git_merges_through_the_driver() {
    // Outside the project: some sandboxes keep a program from making a
    // repository inside another.
    let name = format!("omega-merge-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| {
        Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap()
    };
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let commit = || {
        assert!(git(&["add", "."]).status.success());
        assert!(git(&["commit", "-qm", "x"]).status.success());
    };
    assert!(
        git(&["init", "-q", "--template=", "-b", "main"])
            .status
            .success()
    );
    let driver = format!(
        "'{}' merge-driver %O %A %B %P %L",
        env!("CARGO_BIN_EXE_omega").replace('\\', "/")
    );
    assert!(
        git(&["config", "merge.omega.driver", &driver])
            .status
            .success()
    );
    write(
        ".gitattributes",
        "* -text\n*.md merge=omega\n*.txt merge=omega\n",
    );
    write("doc.md", BASE);
    write("clash.md", BASE);
    write("split.md", "- one\n- two\n");
    write("other.txt", "a\nb\nc\nd\ne\n");
    commit();
    assert!(git(&["checkout", "-qb", "side"]).status.success());
    write("doc.md", &BASE.replace("- one", "- uno"));
    write("clash.md", &BASE.replace("First.", "Two."));
    write("split.md", "- one\n- two\n\nend\n\n- three\n");
    write("other.txt", "A\nb\nc\nd\ne\n");
    commit();
    assert!(git(&["checkout", "-q", "main"]).status.success());
    write("doc.md", &BASE.replace("- two", "- dos"));
    write(
        "clash.md",
        &BASE.replace("First.", "One.").replace("Last.", "End."),
    );
    write("other.txt", "a\nb\nc\nd\nE\n");
    commit();
    let out = git(&["merge", "side"]);
    assert!(!out.status.success(), "{out:?}");
    // Neighbouring items, on which git alone conflicts.
    let want = BASE.replace("- one", "- uno").replace("- two", "- dos");
    assert_eq!(read("doc.md"), want, "{out:?}");
    assert_eq!(read("other.txt"), "A\nb\nc\nd\nE\n", "falls back to git");
    let clash = read("clash.md");
    assert!(clash.contains("<<<<<<< ours\nOne.\n") && clash.ends_with("\nEnd.\n"));
    let unmerged = git(&["diff", "--name-only", "--diff-filter=U"]);
    assert_eq!(stdout(&unmerged), "clash.md\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_save_and_a_merge_name_the_headings_that_moved() {
    let dir = scratch("shifted");
    let text = "# T\n\nIntro.\n\n## A\n\n### B\n\nEnd.\n";
    let at = |name: &str| dir.join(name);
    std::fs::write(at("base.md"), text).unwrap();
    std::fs::write(at("ours.md"), text.replace("End.", "The end.")).unwrap();
    let view = omega(&dir, &["view", "--as", "rst", "base.md"]).stdout;
    let view = String::from_utf8(view).unwrap();
    std::fs::write(at("v.rst"), &view[view.find("Intro.").unwrap()..]).unwrap();
    let note = "moved headings to another level: \"A\" (2 to 1), \"B\" (3 to 2);";
    for (args, end) in [
        (&["save-view", "base.md", "v.rst"][..], "End."),
        (
            &["save-view", "--base", "base.md", "ours.md", "v.rst"],
            "The end.",
        ),
        (&["merge3", "base.md", "ours.md", "v.rst"], "The end."),
    ] {
        let out = omega(&dir, args);
        let said = String::from_utf8(out.stderr).unwrap();
        assert!(out.status.success(), "{args:?}: {said}");
        assert_eq!(said.matches(note).count(), 1, "{args:?}: {said}");
        let got = String::from_utf8(out.stdout).unwrap();
        assert_eq!(got, format!("Intro.\n\n# A\n\n## B\n\n{end}\n"));
    }
}
