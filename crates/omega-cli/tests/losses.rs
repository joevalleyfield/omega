//! Loss codes: `view --as` names on standard error what its printed text,
//! read on its own, loses (README, "Loss codes").

use std::path::PathBuf;
use std::process::Command;

/// `view --as other` of a document: (the view's text, what was reported).
fn view(name: &str, source: &str) -> (String, String) {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("losses-{name}"));
    std::fs::write(&path, source).unwrap();
    let other = if name.ends_with(".md") { "rst" } else { "md" };
    let out = Command::new(env!("CARGO_BIN_EXE_omega"))
        .args(["view", "--as", other])
        .arg(&path)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let shown = path.display().to_string();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr)
            .unwrap()
            .replace(&shown, "FILE"),
    )
}

/// The `line code` pairs reported for a Markdown document.
fn codes(name: &str, source: &str) -> Vec<String> {
    view(&format!("{name}.md"), source)
        .1
        .lines()
        .map(|line| {
            let rest = line.strip_prefix("omega: FILE:").expect(line);
            let mut parts = rest.splitn(3, ": ");
            format!("{} {}", parts.next().unwrap(), parts.next().unwrap())
        })
        .collect()
}

#[test]
fn a_view_that_keeps_the_meaning_reports_nothing() {
    for (name, source) in [
        (
            "plain.md",
            "# A\n\ntext *em* [a](/u) [b](/u \"T\")\n\n```python\nx\n```\n",
        ),
        // A tab and a break that rST's own spelling can hold are not losses.
        ("code.md", "```\n\tx\n```\n\n---\n\nafter\n"),
        // A tab in text rides the carrier (README, "Tab in text, in rST").
        ("tab.md", "a\tb *c\td*\n\n# H\tx\n"),
        ("plain.rst", "A\n=\n\ntext *em*\n"),
        ("empty.md", ""),
    ] {
        assert_eq!(view(name, source).1, "", "{name}");
    }
}

#[test]
fn each_known_cause_has_its_code_and_line() {
    for (name, source, expected) in [
        ("break", "- a\n- ***\n", "2 rst/transition-in-container"),
        ("nbsp", "[a](/u&#160;v)\n", "1 rst/link-destination-changed"),
        (
            "language",
            "```{r}\nx\n```\n",
            "1 rst/code-language-dropped",
        ),
    ] {
        assert_eq!(codes(name, source), [expected], "{name}");
    }
}

#[test]
fn a_heading_over_lines_reports_nothing() {
    // A line end in a heading, plain or hard, is carried by a comment.
    assert_eq!(codes("soft", "a\nb\n===\n"), Vec::<String>::new());
    assert_eq!(codes("hard", "a\\\nb\n===\n"), Vec::<String>::new());
}

#[test]
fn a_hard_break_in_a_paragraph_is_carried_and_reports_nothing() {
    assert_eq!(
        codes("carried", "x\n\na\\\nb\nc  \nd\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_cause_found_twice_is_one_line_with_a_count() {
    let (text, said) = view("twice.md", "- a\n\n  ***\n\n- b\n\n  ***\n");
    assert!(text.contains('a'), "{text}");
    assert_eq!(
        said,
        "omega: FILE:3: rst/transition-in-container: \
         a thematic break inside a list or quote becomes a paragraph of dashes (and 1 more)\n"
    );
}

#[test]
fn a_hard_break_beside_a_wrapped_code_span_reports_nothing() {
    // A code span's line ending is a space in its value, so the rST view
    // writes the literal on one line and the paragraph's comment counts the
    // hard break (until 2026-12-20 the literal kept the line end, and the
    // break was reported as dropped; `tasks/closed/261217-code-span-line-break.md`).
    let (text, said) = view("wrapped.md", "a\\\n`x\ny`\n\nb\\\n`x\ny`\n");
    assert!(text.contains("``x y``"), "{text}");
    assert_eq!(said, "");
}

#[test]
fn a_difference_with_no_known_cause_is_still_reported() {
    // Newlines written as character references: rST can't hold the blank line.
    assert_eq!(
        codes("unknown", "ok\n\na&#10;&#10;b\n"),
        ["3 rst/meaning-changed"]
    );
}

#[test]
fn a_locked_block_is_not_a_loss() {
    // The view keeps a locked block's text byte for byte (README, "Locked
    // blocks in rST"); the front end is made to fail on a mark.
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("losses-locked.md");
    std::fs::write(&path, "Before.\n\n- - \n  quoted text\n\nAfter.\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_omega"))
        .args(["view", "--as", "rst"])
        .arg(&path)
        .env(
            omega_md::FAILURES_ENVIRONMENT,
            omega_md::encode_failures(&["- - \n"], &[]),
        )
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("::"), "not shown as a literal block: {text}");
    assert_eq!(String::from_utf8(out.stderr).unwrap(), "");
}
