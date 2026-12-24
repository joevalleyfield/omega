//! A list's spacing and a link's name across views (README, "A list's spacing
//! across views" and "A link's name").

use std::path::PathBuf;
use std::process::Command;

/// Run `omega` with `args` and then a file holding `text`, and the standard
/// output of a run that succeeded.
fn omega(args: &[&str], name: &str, text: &str, rest: &[&str]) -> String {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("list_spacing");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_omega"))
        .args(args)
        .arg(&path)
        .args(rest)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// `md` viewed as rST, and that viewed as Markdown again, under `name`.
fn there_and_back(name: &str, md: &str) -> (String, String) {
    let rst = omega(&["view", "--as", "rst"], &format!("{name}.md"), md, &[]);
    let back = omega(&["view", "--as", "md"], &format!("{name}.rst"), &rst, &[]);
    (rst, back)
}

#[test]
fn a_list_comes_back_as_tight_or_as_loose_as_it_was() {
    let cases = [
        "- a\n\n- b\n\n- c\n",
        "- a\n- b\n",
        "- a\n  - b\n  - c\n- d\n",
        "- a\n\n  - b\n  - c\n\n- d\n",
        "- a\n  - b\n",
        "- a\n\n  - b\n",
        "- a\n- b\n  - c\n",
        "- a\n\n  - x\n\n- b\n",
        "- a\n  ```\n  x\n  ```\n- b\n  ```\n  y\n  ```\n",
        "- a\n\n  ```\n  x\n  ```\n\n- b\n",
        "1. a\n\n   two\n\n2. b\n",
        "- a\n  > q\n- b\n",
        "> - a\n>\n> - b\n",
        "- [ ] a\n  - b\n- [x] c\n",
        "1. one\n   - x\n2. two\n",
        "- ```\n  x\n  ```\n- ```\n  y\n  ```\n",
    ];
    for (n, md) in cases.iter().enumerate() {
        let (rst, back) = there_and_back(&format!("case{n}"), md);
        assert_eq!(&back, md, "through {rst:?}");
    }
}

#[test]
fn a_comment_says_the_spacing_only_where_blank_lines_cannot() {
    let (tight, _) = there_and_back("nested", "- a\n  - b\n- c\n");
    assert_eq!(tight, "- a\n\n  - b\n\n- c\n");
    let (code, _) = there_and_back("steps", "- a\n  ```\n  x\n  ```\n- b\n");
    assert_eq!(code, ".. omega:tight\n\n- a ::\n\n      x\n\n- b\n");
    let (loose, _) = there_and_back("loose", "- a\n\n  - b\n");
    assert_eq!(loose, ".. omega:loose\n\n- a\n\n  - b\n");
}

#[test]
fn an_rst_list_is_loose_where_it_is_spaced_and_need_not_be() {
    let view = |rst| omega(&["view", "--as", "md"], "own.rst", rst, &[]);
    assert_eq!(view("- a\n\n- b\n"), "- a\n\n- b\n");
    assert_eq!(view("- a\n- b\n"), "- a\n- b\n");
    // Blank lines rST needs say nothing.
    assert_eq!(view("- a\n\n  - b\n\n- c\n"), "- a\n  - b\n- c\n");
}

#[test]
fn a_link_that_something_names_keeps_its_name_through_markdown() {
    let rst = "See `y <v>`_ and also y_.\n";
    let md = omega(&["view", "--as", "md"], "named.rst", rst, &[]);
    assert_eq!(
        omega(&["view", "--as", "rst"], "named.md", &md, &[]),
        "See `y <v>`_ and also y_.\n"
    );
    // A name nothing uses isn't kept, and one that has a target isn't taken.
    for (n, md) in [
        "See [y](v).\n",
        "[y](v) and [y\\_](omega:rst:REFERENCE).\n\n<!-- omega:rst TARGET\n.. _y: u\n-->\n",
    ]
    .iter()
    .enumerate()
    {
        let rst = omega(&["view", "--as", "rst"], &format!("un{n}.md"), md, &[]);
        assert!(rst.contains("`y <v>`__"), "{rst:?}");
    }
}

#[test]
fn a_write_through_the_markdown_view_keeps_a_links_name() {
    let rst = "See `y <v>`_ here.\n\nAlso y_.\n";
    let content = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("list_spacing_put.md");
    std::fs::write(&content, "See [y](v2) now.\n").unwrap();
    let out = omega(&["put"], "put.rst", rst, &["1", content.to_str().unwrap()]);
    assert_eq!(out, "See `y <v2>`_ now.\n\nAlso y_.\n");
}
