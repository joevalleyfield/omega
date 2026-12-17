//! Adding an item to a list and a section to a document (README, "Adding
//! items and sections"), and refusals in words.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("omega-add-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_omega"))
        .current_dir(root())
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn path_str(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// Run `omega COMMAND FILE ARGS` on a copy holding `before`, and return what
/// it printed.
fn added(name: &str, before: &str, command: &str, args: &[&str]) -> String {
    let path = scratch(name, before.as_bytes());
    let mut all = vec![command, path_str(&path)];
    all.extend(args);
    let out = run(&all);
    assert!(
        out.status.success(),
        "{args:?} on {before:?}: {}",
        stderr(&out)
    );
    stdout(&out)
}

/// The same with `--write`, expecting a refusal that leaves the file alone.
fn refused(name: &str, before: &str, command: &str, args: &[&str]) -> String {
    let path = scratch(name, before.as_bytes());
    let mut all = vec![command, "-w", path_str(&path)];
    all.extend(args);
    let out = run(&all);
    assert_eq!(out.status.code(), Some(1), "{args:?} on {before:?}");
    assert_eq!(read(&path), before);
    assert!(out.stdout.is_empty());
    let said = stderr(&out);
    assert!(!said.contains("Id("), "{said}");
    said
}

fn check(name: &str, before: &str, args: &[&str], after: &str) {
    assert_eq!(
        added(name, before, "insert", args),
        after,
        "{args:?} on {before:?}"
    );
    // In CRLF it is the same edit.
    let crlf = |s: &str| s.replace('\n', "\r\n");
    assert_eq!(
        added(name, &crlf(before), "insert", args),
        crlf(after),
        "CRLF: {args:?} on {before:?}"
    );
}

#[test]
fn an_item_goes_at_the_start_middle_and_end_of_a_list() {
    let md = "# T\n\n- a\n- b\n\ntail\n";
    check(
        "a.md",
        md,
        &["4", "0", "x"],
        "# T\n\n- x\n- a\n- b\n\ntail\n",
    );
    check(
        "a.md",
        md,
        &["4", "1", "x"],
        "# T\n\n- a\n- x\n- b\n\ntail\n",
    );
    check(
        "a.md",
        md,
        &["4", "end", "x\nmore"],
        "# T\n\n- a\n- b\n- x\n  more\n\ntail\n",
    );
    check(
        "a.rst",
        "* a\n* b\n\ntail\n",
        &["1", "2", "x"],
        "* a\n* b\n* x\n\ntail\n",
    );
}

#[test]
fn a_list_that_is_set_apart_stays_so() {
    let md = "- a\n\n- b\n";
    check("a.md", md, &["1", "0", "x"], "- x\n\n- a\n\n- b\n");
    check("a.md", md, &["1", "1", "x"], "- a\n\n- x\n\n- b\n");
    check("a.md", md, &["1", "end", "x"], "- a\n\n- b\n\n- x\n");
}

#[test]
fn numbers_follow_the_list() {
    check(
        "a.md",
        "1. a\n2. b\n",
        &["1", "1", "x"],
        "1. a\n2. x\n3. b\n",
    );
    check(
        "a.md",
        "3) a\n4) b\n",
        &["1", "0", "x"],
        "3) x\n4) a\n5) b\n",
    );
    // One number throughout is copied; other numberings keep theirs.
    check(
        "a.md",
        "1. a\n1. b\n",
        &["1", "1", "x"],
        "1. a\n1. x\n1. b\n",
    );
    check(
        "a.md",
        "3) a\n5) b\n",
        &["1", "1", "x"],
        "3) a\n4) x\n5) b\n",
    );
    check(
        "a.rst",
        "#. a\n#. b\n",
        &["1", "end", "x"],
        "#. a\n#. b\n#. x\n",
    );
    check(
        "a.rst",
        "(a) a\n(b) b\n",
        &["1", "1", "x"],
        "(a) a\n(b) x\n(c) b\n",
    );
    // A marker that grows takes the item's later lines with it.
    check(
        "a.md",
        "8. a\n9. b\n\n   - sub\n10. c\n",
        &["1", "0", "x"],
        "8. x\n9. a\n10. b\n\n    - sub\n11. c\n",
    );
}

#[test]
fn a_task_list_takes_an_item_with_or_without_a_box() {
    let md = "- [ ] a\n- [x] b\n";
    check(
        "a.md",
        md,
        &["1", "end", "[ ] c"],
        "- [ ] a\n- [x] b\n- [ ] c\n",
    );
    check(
        "a.md",
        md,
        &["1", "1", "[x] c"],
        "- [ ] a\n- [x] c\n- [x] b\n",
    );
    check("a.md", md, &["1", "end", "c"], "- [ ] a\n- [x] b\n- c\n");
    let rst = ".. omega:tasks\n\n- [ ] a\n- [x] b\n\ntail\n";
    check(
        "a.rst",
        rst,
        &["1", "end", "[ ] c"],
        ".. omega:tasks\n\n- [ ] a\n- [x] b\n- [ ] c\n\ntail\n",
    );
    let path = scratch("a.md", md.as_bytes());
    let out = run(&["insert", path_str(&path), "1", "end", "c"]);
    assert!(stderr(&out).contains("has none"), "{}", stderr(&out));
    let path = scratch("p.rst", b"- a\n- b\n");
    let out = run(&["insert", path_str(&path), "1", "end", "[ ] c"]);
    assert!(stderr(&out).contains("plain text"), "{}", stderr(&out));
}

#[test]
fn nested_lists_and_lists_in_quotes_take_items() {
    let md = "- a\n  - n\n- b\n";
    let path = scratch("n.md", md.as_bytes());
    let listing = stdout(&run(&["sem", path_str(&path)]));
    let inner = listing
        .lines()
        .enumerate()
        .filter(|(_, l)| l.contains("BulletList"))
        .nth(1)
        .unwrap()
        .0
        .to_string();
    check(
        "n.md",
        md,
        &[&inner, "end", "x"],
        "- a\n  - n\n  - x\n- b\n",
    );
    check("n.md", md, &[&inner, "0", "x"], "- a\n  - x\n  - n\n- b\n");
    check(
        "q.md",
        "> - a\n> - b\n",
        &["2", "end", "x"],
        "> - a\n> - b\n> - x\n",
    );
}

#[test]
fn an_item_is_put_under_an_item() {
    // Row 2 is the first item.
    check(
        "a.md",
        "- a\n- b\n",
        &["2", "sub", "x"],
        "- a\n  - x\n- b\n",
    );
    check(
        "a.md",
        "- a\n  - n\n- b\n",
        &["2", "sub", "x"],
        "- a\n  - n\n  - x\n- b\n",
    );
    check(
        "a.md",
        "1. a\n2. b\n",
        &["2", "sub", "x"],
        "1. a\n   1. x\n2. b\n",
    );
    check(
        "a.md",
        "> - a\n> - b\n",
        &["3", "sub", "x"],
        "> - a\n>   - x\n> - b\n",
    );
    check(
        "a.rst",
        "- a\n- b\n",
        &["2", "sub", "x"],
        "- a\n\n  - x\n\n- b\n",
    );
    check(
        "a.rst",
        ".. omega:tasks\n\n- [ ] a\n",
        &["2", "sub", "[x] c"],
        ".. omega:tasks\n\n- [ ] a\n\n  .. omega:tasks\n\n  - [x] c\n",
    );
    // The blank line rST requires after a nested list doesn't make the
    // items set apart.
    check(
        "a.rst",
        "- a\n\n  - n\n\n- b\n",
        &["1", "end", "x"],
        "- a\n\n  - n\n\n- b\n- x\n",
    );
    // What `insert` did with a list on an item before is unchanged.
    check(
        "a.md",
        "- a\n- b\n",
        &["2", "1", "- x"],
        "- a\n\n  - x\n- b\n",
    );
}

#[test]
fn a_section_is_added_with_its_first_text() {
    let md = "# T\n\nintro\n\n## One\n\nbody\n";
    assert_eq!(
        added("s.md", md, "insert-section", &["1", "end", "Two"]),
        format!("{md}\n## Two\n")
    );
    assert_eq!(
        added(
            "s.md",
            md,
            "insert-section",
            &["1", "end", "Use `omega`", "First.\n\n- [ ] x"]
        ),
        format!("{md}\n## Use `omega`\n\nFirst.\n\n- [ ] x\n")
    );
    assert_eq!(
        added("s.md", md, "insert-section", &["1", "2", "Zero", "z"]),
        "# T\n\nintro\n\n## Zero\n\nz\n\n## One\n\nbody\n"
    );
    let rst = "T\n=\n\nintro\n\nOne\n---\n\nbody\n";
    assert_eq!(
        added(
            "s.rst",
            rst,
            "insert-section",
            &["1", "end", "Use ``omega``", "Body."]
        ),
        format!("{rst}\nUse ``omega``\n-------------\n\nBody.\n")
    );
    let crlf = md.replace('\n', "\r\n");
    assert_eq!(
        added("s.md", &crlf, "insert-section", &["1", "end", "Two", "b"]),
        format!("{crlf}\r\n## Two\r\n\r\nb\r\n")
    );
}

#[test]
fn an_addition_is_written_to_the_file() {
    let path = scratch("w.md", b"- a\n");
    let out = run(&["insert", "-w", path_str(&path), "1", "end", "b"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(read(&path), "- a\n- b\n");
    let out = run(&[
        "insert-section",
        "--write",
        path_str(&path),
        "0",
        "end",
        "H",
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(read(&path), "- a\n- b\n\n# H\n");
}

#[test]
fn refusals_say_why_and_change_nothing() {
    let md = "# T\n\n- a\n- b\n\n## One\n\nbody\n";
    let said = |command: &str, args: &[&str]| refused("r.md", md, command, args);
    assert!(said("insert", &["4", "7", "x"]).contains("row 4 (BulletList) has no such position"));
    assert!(said("insert", &["4", "end", "- x"]).contains("without a marker"));
    assert!(said("insert", &["4", "end", "# H"]).contains("heading"));
    assert!(said("insert", &["4", "end", ""]).contains("no block"));
    assert!(said("insert", &["2", "end", "x"]).contains("row 2 (Title) can't hold blocks"));
    assert!(said("insert", &["4", "sub", "x"]).contains("row 4 (BulletList) is not one"));
    assert!(said("insert", &["99", "end", "x"]).contains("no row 99"));
    assert!(said("insert", &["1", "end", "x"]).contains("belongs to it"));
    assert!(said("insert-section", &["1", "1", "H"]).contains("row 1 (Section)"));
    assert!(said("insert-section", &["4", "end", "H"]).contains("row 4 (BulletList) can't hold"));
    assert!(said("insert-section", &["1", "end", "H", "## no"]).contains("heading"));
    assert!(said("insert-section", &["1", "end", ""]).contains("one line"));
    assert!(said("delete", &["0"]).contains("row 0 (Document) is not a block"));
    assert!(said("retype", &["0", "paragraph"]).contains("row 0 (Document)"));
    assert!(said("move", &["4", "2", "0"]).contains("row 2 (Title)"));
}
