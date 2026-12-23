//! Markdown text that Ω's meaning used to leave out, so that a view in
//! another format dropped it with nothing reported (README, "Text that has to
//! be in the meaning"): the rest of a fence's info string, attributes after a
//! link, and a space or tab given by character reference at an edge of a line.

use std::path::{Path, PathBuf};
use std::process::Command;

fn omega(args: &[&str], path: &Path) -> (String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_omega"))
        .args(args)
        .arg(path)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn file(name: &str, text: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("md-text-{name}"));
    std::fs::write(&path, text).unwrap();
    path
}

/// The rST view of `source` read as `flavor`, which must report nothing, and
/// its Markdown view, which must be `source` again.
fn trips(name: &str, flavor: &str, source: &str) -> String {
    let md = file(&format!("{name}.md"), source);
    let (rst, said) = omega(&["view", "--as", "rst", "--flavor", flavor], &md);
    assert_eq!(said, "", "{source:?} as rST");
    let back = file(&format!("{name}.rst"), &rst);
    let (again, said) = omega(&["view", "--as", "md", "--flavor", flavor], &back);
    assert_eq!(said, "", "{source:?} back from {rst:?}");
    assert_eq!(again, source, "through {rst:?}");
    rst
}

#[test]
fn the_rest_of_an_info_string_crosses_rst() {
    for (n, source) in [
        "```python {.numberLines}\nx\n```\n",
        "```python extra\nx\n```\n",
        "```bash exec runtime=\"/bin/bash -cl\"\nx\n```\n",
        "```{r, echo=FALSE}\nx\n```\n",
        "```{.python .numberLines}\nx\n```\n",
        "```,rust\nx\n```\n",
        "```math extra\nx\n```\n",
        "```python a\\b\tc\nx\n```\n",
        "```python extra\n```\n",
        "```python extra\n   \n```\n",
        "- ```python extra\n  x\n  ```\n",
        "> ```python extra\n> x\n> ```\n",
        "text:\n\n```python extra\nx\n```\n",
    ]
    .into_iter()
    .enumerate()
    {
        let rst = trips(&format!("info-{n}"), "commonmark", source);
        assert!(rst.contains(".. omega:code-info "), "{rst}");
    }
    // Spaced after the fence is a choice of spelling; the view's own writes
    // none.
    let md = file("tilde.md", "~~~ python {.numberLines}\nx\n~~~\n");
    let (rst, said) = omega(&["view", "--as", "rst"], &md);
    assert_eq!(said, "");
    assert_eq!(
        rst,
        ".. omega:code-info python {.numberLines}\n\n.. code:: python\n\n   x\n"
    );
}

#[test]
fn a_language_alone_needs_no_comment() {
    for (n, source) in ["```python\nx\n```\n", "```rust,ignore\nx\n```\n"]
        .into_iter()
        .enumerate()
    {
        let rst = trips(&format!("plain-{n}"), "commonmark", source);
        assert!(!rst.contains("omega:"), "{rst}");
    }
}

#[test]
fn pandoc_attributes_on_a_fence_cross_rst() {
    for (n, source) in [
        "```{.python #i .numberLines startFrom=\"100\"}\nx\n```\n",
        "```{#mycode .haskell}\nx\n```\n",
        "```{=html}\n<b>\n```\n",
        "```{#only}\nx\n```\n",
    ]
    .into_iter()
    .enumerate()
    {
        trips(&format!("fence-{n}"), "pandoc", source);
    }
}

#[test]
fn a_hand_edited_argument_leaves_the_comment_alone() {
    // The comment names `python`; the directive no longer does.
    let rst = file(
        "stale.rst",
        ".. omega:code-info python {.a}\n\n.. code:: ruby\n\n   x\n",
    );
    let (md, _) = omega(&["view", "--as", "md"], &rst);
    assert!(md.contains("```ruby\nx\n```\n"), "{md}");
    assert!(md.contains("omega:code-info python {.a}"), "{md}");
}

#[test]
fn attributes_after_a_link_are_text_in_commonmark_and_gfm() {
    for flavor in ["commonmark", "gfm"] {
        for (n, source) in [
            "[a](u){width=1}\n",
            "[a](u){.external}\n",
            "**[a](u){.c}** and [b](u){#i k=\"v w\"} on\n",
            "# [a](u){.c}\n",
        ]
        .into_iter()
        .enumerate()
        {
            let md = file(&format!("{flavor}-literal-{n}.md"), source);
            let (sem, _) = omega(&["sem", "--values", "--flavor", flavor], &md);
            assert!(sem.contains('{'), "{source:?}: {sem}");
            trips(&format!("{flavor}-literal-{n}"), flavor, source);
        }
    }
}

#[test]
fn attributes_after_a_link_cross_rst_in_pandoc() {
    for (n, source) in [
        "[a](u){width=1}\n",
        "[a](u){.external}\n",
        "see [a](u \"t\"){#i .c k=\"v w\"} now\n",
    ]
    .into_iter()
    .enumerate()
    {
        trips(&format!("attr-{n}"), "pandoc", source);
    }
}

#[test]
fn attributes_after_a_link_reach_a_commonmark_view_as_a_comment() {
    let md = file("cross-flavor.md", "[a](u){.c} b\n");
    let (rst, _) = omega(&["view", "--as", "rst", "--flavor", "pandoc"], &md);
    let back = file("cross-flavor.rst", &rst);
    let (again, said) = omega(&["view", "--as", "md"], &back);
    assert_eq!(said, "");
    assert_eq!(again, "[a](u)<!-- omega:attributes {.c} --> b\n");
    let again = file("cross-flavor-again.md", &again);
    let (rst_again, _) = omega(&["view", "--as", "rst"], &again);
    assert_eq!(rst_again, rst);
}

#[test]
fn a_referenced_space_or_tab_at_an_edge_of_a_line_crosses_rst() {
    for (n, source) in [
        "&#9;foo\n",
        "&#32;foo\n",
        "foo&#32;\n",
        "foo&#9;\n",
        "&#32;\n",
        "&#32;  foo\n",
        "a\n&#32;b\n",
        "a&#32;\nb\n",
        "a\\\n&#32;b\n",
        "a&#32;\\\nb\n",
        "# &#32;a\n",
        "- &#32;a\n",
        "> &#9;a\n",
        "&#32;*b* and *c*&#32;\n",
    ]
    .into_iter()
    .enumerate()
    {
        let md = file(&format!("edge-{n}.md"), source);
        let (sem, _) = omega(&["sem", "--values"], &md);
        assert!(
            sem.contains("value=\" ")
                || sem.contains("value=\"\\u0009")
                || sem.contains(" \"")
                || sem.contains("\\u0009\"")
                || sem.contains(" \\u000a")
                || sem.contains("\\u000a "),
            "{source:?}: {sem}"
        );
        trips(&format!("edge-{n}"), "commonmark", source);
    }
}

#[test]
fn literal_indentation_is_still_layout() {
    let md = file("layout.md", "  foo  \nbar\n\t\n");
    let (sem, _) = omega(&["sem", "--values"], &md);
    assert!(sem.contains("value=\"foo\""), "{sem}");
    assert!(sem.contains("value=\"bar\""), "{sem}");
}
