//! A task item's checkbox is part of what it says, `omega task` sets it, and
//! the rST view carries it (README, "Task items").

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("omega-task-{}-{n}", std::process::id()));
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

/// The row of `sem --text` whose line holds `needle`.
fn row_of(path: &Path, needle: &str) -> String {
    let listing = stdout(&run(&["sem", "--text", path_str(path)]));
    listing
        .lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no row with {needle} in\n{listing}"))
        .split(' ')
        .next()
        .unwrap()
        .to_owned()
}

/// `sem --values` without the byte ranges: what a document means.
fn meaning(path: &Path, flavor: &str) -> Vec<String> {
    stdout(&run(&[
        "sem",
        "--flavor",
        flavor,
        "--values",
        path_str(path),
    ]))
    .lines()
    .map(|line| {
        let mut parts = line.splitn(4, ' ');
        let (depth, kind) = (parts.next().unwrap(), parts.next().unwrap());
        let _spans = parts.next();
        format!("{depth} {kind} {}", parts.next().unwrap_or(""))
    })
    .collect()
}

const FLAVORS: [&str; 3] = ["commonmark", "gfm", "pandoc"];

#[test]
fn the_state_of_a_box_is_part_of_the_meaning() {
    let open = scratch("open.md", b"- [ ] one\n");
    let done = scratch("done.md", b"- [x] one\n");
    let upper = scratch("upper.md", b"- [X] one\n");
    let plain = scratch("plain.md", b"- one\n");
    for flavor in FLAVORS {
        let meanings: Vec<_> = [&open, &done, &plain]
            .iter()
            .map(|p| meaning(p, flavor))
            .collect();
        assert_ne!(meanings[0], meanings[1], "{flavor}");
        assert_ne!(meanings[0], meanings[2], "{flavor}");
        assert_eq!(meaning(&upper, flavor), meanings[1], "{flavor}");
        assert!(meanings[0].iter().any(|r| r == r#"2 ListItem task="open""#));
    }
}

#[test]
fn replacing_a_list_to_tick_a_box_writes_it() {
    let file = scratch("t.md", b"- [ ] one\n- [ ] two\n");
    let out = run(&[
        "replace",
        "-w",
        path_str(&file),
        "1",
        "- [x] one\n- [ ] two",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(read(&file), "- [x] one\n- [ ] two\n");
}

#[test]
fn task_changes_the_byte_in_the_box_from_the_item_or_its_paragraph() {
    let before = "# T\r\n\r\n> - [ ] one\r\n>   more\r\n>   - [x] in\r\n\r\ntail  \r\n";
    let file = scratch("t.md", before.as_bytes());
    let item = row_of(&file, r#"ListItem 9"#);
    let out = run(&["task", "-w", path_str(&file), &item, "done"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(read(&file), before.replacen("[ ]", "[x]", 1));
    let inner = row_of(&file, r#"in""#);
    let out = run(&["task", "-w", path_str(&file), &inner, "open"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        read(&file),
        before.replacen("[x]", "[ ]", 1).replacen("[ ]", "[x]", 1)
    );
}

#[test]
fn a_tick_is_spelled_as_the_documents_others_are() {
    let file = scratch("t.md", b"- [X] a\n- [ ] b\n");
    let row = row_of(&file, r#"b""#);
    let out = run(&["task", path_str(&file), &row, "done"]);
    assert_eq!(stdout(&out), "- [X] a\n- [X] b\n");
}

#[test]
fn a_box_that_already_says_so_writes_nothing() {
    let file = scratch("t.md", b"- [X] a\n");
    let out = run(&["task", "-w", path_str(&file), "2", "done"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        stderr(&out).contains("unchanged, not written"),
        "{}",
        stderr(&out)
    );
    assert_eq!(read(&file), "- [X] a\n");
}

#[test]
fn a_row_without_a_box_is_refused_in_words() {
    let before = "- [ ] a\n\n  second\n- plain\n\n[ ] para\n";
    let file = scratch("t.md", before.as_bytes());
    for needle in [r#"plain""#, r#"second""#, "[ ] para", "BulletList"] {
        let row = row_of(&file, needle);
        let out = run(&["task", "-w", path_str(&file), &row, "done"]);
        assert_eq!(out.status.code(), Some(1), "{needle}");
        assert!(stderr(&out).contains("has no checkbox"), "{}", stderr(&out));
    }
    assert_eq!(read(&file), before);
}

#[test]
fn sem_text_shows_the_box_on_the_item_row() {
    let file = scratch("t.md", b"- [ ] a\n- [x] b\n- c\n");
    let listing = stdout(&run(&["sem", "--text", path_str(&file)]));
    let items: Vec<&str> = listing.lines().filter(|l| l.contains("ListItem")).collect();
    assert_eq!(
        items,
        [
            r#"2 2 ListItem 0..8 "[ ]""#,
            r#"5 2 ListItem 8..16 "[x]""#,
            "8 2 ListItem 16..20",
        ]
    );
}

#[test]
fn a_second_box_in_the_text_of_a_task_item_is_pointed_out() {
    let file = scratch("t.md", b"- [ ] a\n");
    let row = row_of(&file, r#"Paragraph"#);
    let out = run(&["replace", path_str(&file), &row, "[x] a"]);
    assert_eq!(stdout(&out), "- [ ] [x] a\n");
    assert!(stderr(&out).contains("omega task"), "{}", stderr(&out));
    let out = run(&["replace", path_str(&file), &row, "b"]);
    assert_eq!(stderr(&out), "");
}

/// Shapes a task item can take, each sent to rST and back.
const SHAPES: [&str; 14] = [
    "- [ ] a\n- [x] b\n- plain\n- \\[ \\] literal\n",
    "1. [x] a\n2. b\n",
    "- [ ] a\n  - [x] in\n- [ ] b\n",
    "> - [ ] q\n> - [x] r\n",
    "- - [ ] deep\n",
    "- [ ] a\\\n  b\n- [x] c\n",
    "- [ ] # h\n",
    "- [ ] - a\n",
    "- [ ] a\n  ===\n",
    "- [ ] [x] two boxes\n",
    "- [ ] *e* `c` [l](u)\n- [x]\n",
    "- [ ] a::\n\n      code\n",
    "intro::\n\n- [ ] a\n\n- [ ] ```\n  x\n  ```\n",
    "# T\n\n- [ ] a\n\n- [x] b\n\n  second\n",
];

fn across(source: &Path, flavor: &str) -> (PathBuf, PathBuf) {
    let view = |from: &Path, to: &str, name: &str| {
        let out = run(&["view", "--as", to, "--flavor", flavor, path_str(from)]);
        assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
        scratch(name, &out.stdout)
    };
    let rst = view(source, "rst", "v.rst");
    let back = view(&rst, "md", "back.md");
    (rst, back)
}

#[test]
fn the_rst_view_keeps_every_box() {
    for shape in SHAPES {
        let source = scratch("s.md", shape.as_bytes());
        for flavor in FLAVORS {
            let (rst, back) = across(&source, flavor);
            assert_eq!(
                meaning(&back, flavor),
                meaning(&source, flavor),
                "{flavor} {shape:?} as\n{}",
                read(&rst)
            );
        }
    }
}

#[test]
fn the_projects_own_task_lists_survive_the_rst_view() {
    let mut files = 0;
    for folder in ["tasks/open", "tasks/closed"] {
        for entry in std::fs::read_dir(root().join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if !path.is_file() {
                continue;
            }
            let text = read(&path);
            if !text
                .lines()
                .any(|l| l.starts_with("- [ ] ") || l.starts_with("- [x] "))
            {
                continue;
            }
            let (_, back) = across(&path, "gfm");
            assert_eq!(
                meaning(&back, "gfm"),
                meaning(&path, "gfm"),
                "{}",
                path.display()
            );
            files += 1;
        }
    }
    assert!(files > 0);
}

#[test]
fn rst_without_the_comment_reads_brackets_as_text() {
    let file = scratch("t.rst", b"- [ ] a\n- [x] b\n");
    assert!(
        meaning(&file, "commonmark")
            .iter()
            .all(|r| !r.contains("task="))
    );
    let out = run(&["task", path_str(&file), "2", "done"]);
    assert_eq!(out.status.code(), Some(1));
    let view = run(&["view", "--as", "md", path_str(&file)]);
    assert_eq!(stdout(&view), "- \\[ \\] a\n- \\[x\\] b\n");
}

#[test]
fn the_rst_view_can_be_ticked_and_saved() {
    let file = scratch("t.md", b"# T\n\n- [ ] one\n- [ ] two\n\ntail\n");
    let view = stdout(&run(&["view", "--as", "rst", path_str(&file)]));
    assert!(view.contains(".. omega:tasks\n\n- [ ] one\n"), "{view}");
    let edited = scratch("e.rst", view.replace("[ ] two", "[x] two").as_bytes());
    let out = run(&["save-view", "-w", path_str(&file), path_str(&edited)]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(read(&file), "# T\n\n- [ ] one\n- [x] two\n\ntail\n");
}

#[test]
fn task_sets_a_box_in_an_rst_file_that_has_the_comment() {
    let before = ".. omega:tasks\n\n- [ ] one\n- [ ] two\n";
    let file = scratch("t.rst", before.as_bytes());
    let row = row_of(&file, r#"two""#);
    let out = run(&["task", path_str(&file), &row, "done"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), ".. omega:tasks\n\n- [ ] one\n- [x] two\n");
}
