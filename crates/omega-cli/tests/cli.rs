//! `omega roundtrip` exit codes and output, run against the real corpus.

use std::path::Path;
use std::process::{Command, Output};

/// The binary is built with `omega-md`'s `test-failures` feature, and reads
/// which Markdown to fail on from the environment: a nest of lists whose first
/// item is empty, as `- - `, which the parser once misread. So the tests of
/// locked blocks rest on a mark and not on a parser bug.
fn omega(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_omega"))
        .env(
            omega_md::FAILURES_ENVIRONMENT,
            omega_md::encode_failures(&["- - \n", "- - \r\n"], &[]),
        )
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn identity_exits_zero_with_summary() {
    let out = omega(&["roundtrip", "--only", "corpus", "identity"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).starts_with("identity: "), "{}", stdout(&out));
}

#[test]
fn lossy_exits_one_and_names_the_mismatches() {
    let out = omega(&["roundtrip", "--only", "corpus", "lossy"]);
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    assert!(
        text.contains("MISMATCH  corpus/md/adversarial/mixed-style-crlf.md:1:13"),
        "{text}"
    );
    // The adversarial and dirty files, two harvested messages that end a
    // line in a stray space (`corpus/md/harvested/`), which `lossy` trims,
    // and four AsciiDoc files (`corpus/adoc/handwritten/`: CRLF, mixed
    // endings, no final newline, a heading with trailing spaces).
    assert!(text.contains("11 mismatched"), "{text}");
}

#[test]
fn exec_passes_arguments_through() {
    let out = omega(&[
        "roundtrip",
        "--only",
        "corpus",
        "exec",
        "--",
        "sh",
        "-c",
        "cat",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    assert!(stdout(&out).starts_with("exec:sh: "));
}

#[test]
fn usage_errors_exit_two() {
    for args in [
        &["roundtrip"][..],
        &["roundtrip", "nope"],
        &["roundtrip", "exec", "cat"],
        &["bogus"],
    ] {
        assert_eq!(omega(args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn empty_root_exits_two() {
    let out = omega(&["roundtrip", "--root", "crates/omega-core/src", "identity"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn panache_adapter_is_exact_on_markdown_and_skips_the_rest() {
    for adapter in ["panache", "panache:gfm", "panache:pandoc"] {
        let out = omega(&["roundtrip", "--only", "corpus", adapter]);
        assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
        assert!(
            stdout(&out).contains("0 mismatched, 0 failed, 24 skipped"),
            "{}",
            stdout(&out)
        );
    }
}

#[test]
fn adoc_adapter_is_exact_on_asciidoc_and_skips_the_rest() {
    let out = omega(&["roundtrip", "--only", "corpus", "adoc"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    assert!(
        stdout(&out).starts_with("adoc: 6/6 exact (0 mismatched, 0 failed, 40 skipped)"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn tree_reads_asciidoc_and_other_commands_refuse_it() {
    let file = "corpus/adoc/handwritten/directives.adoc";
    let out = omega(&["tree", file]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(
        text.starts_with("DOCUMENT@0..584\n  HEADER@0..25\n"),
        "{text}"
    );
    assert!(text.contains("DIRECTIVE@"), "{text}");
    for args in [
        &["spellings", file][..],
        &["save-view", file, file],
        &["get", file, "1"],
        &["show", file, "1"],
        &["format", file],
        &["delete", file, "1"],
        &["replace", file, "1", "x"],
    ] {
        let out = omega(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(
            said.contains("doesn't read AsciiDoc yet"),
            "{args:?}: {said}"
        );
    }
}

#[test]
fn sem_reads_asciidoc() {
    let out = omega(&["sem", "--values", "corpus/adoc/handwritten/bom-crlf.adoc"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(
        text.starts_with(
            "0 Document 0..124\n1 Section:1 3..124\n2 Title 5..17\n3 Text 5..17 value=\"BOM and CRLF\"\n2 Opaque:adoc:HEADER 19..31\n2 Section:2 35..124\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("CodeBlock 103..124 value=\"listing\\u000a\""),
        "{text}"
    );
    assert!(out.stderr.is_empty());

    // Two-line headings (a man page): sections at their underline's level,
    // with nothing on stderr.
    let out = omega(&[
        "sem",
        "--values",
        "corpus/adoc/handwritten/two-line-headings.adoc",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    for row in [
        "1 Section:1 0..",
        "3 Text 0..14 value=\"git-example(1)\"",
        "2 Section:2 31..",
        "4 Text 31..35 value=\"NAME\"",
        "3 Section:3 ",
        "4 Section:4 ",
    ] {
        assert!(text.contains(row), "{row}\n{text}");
    }
    assert!(!text.contains("TWO_LINE_HEADING"), "{text}");
    assert!(out.stderr.is_empty());
}

#[test]
fn unknown_flavor_is_a_usage_error() {
    assert_eq!(
        omega(&["roundtrip", "panache:markdown"]).status.code(),
        Some(2)
    );
    assert_eq!(
        omega(&["tree", "--flavor", "x", "README.md"]).status.code(),
        Some(2)
    );
}

#[test]
fn tree_dumps_lossless_cst() {
    let out = omega(&["tree", "corpus/md/adversarial/mixed-style-crlf.md"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.starts_with("DOCUMENT@0..612"), "{text}");
    assert!(
        text.contains(r#"SETEXT_HEADING_UNDERLINE@14..26 "============""#),
        "{text}"
    );
}

#[test]
fn rst_adapter_is_exact_on_rst_and_skips_markdown() {
    let out = omega(&["roundtrip", "--only", "corpus", "rst"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    assert!(
        stdout(&out).starts_with("rst: 18/18 exact"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn tree_picks_the_parser_by_extension() {
    let out = omega(&["tree", "corpus/rst/adversarial/mixed-style.rst"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.starts_with("DOCUMENT@0..623"), "{text}");
    assert!(text.contains("SECTION_TITLE@0..53"), "{text}");
    assert!(
        text.contains(r#"ADORNMENT@0..17 "=================""#),
        "{text}"
    );
    assert_eq!(omega(&["tree", "Cargo.toml"]).status.code(), Some(2));
}

#[test]
fn tables_prints_each_tables_cell_structure_as_json() {
    let out = omega(&["tables", "corpus/rst/docutils/table_rowspan.rst"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert_eq!(text.lines().count(), 1, "{text}");
    // docutils' own table data for this file, as `tools/rst_oracle.py`
    // compares it.
    assert!(
        text.starts_with(
            r#"{"columns": [24, 12, 18], "head": [[[0, 0, 1, ["Header row, column 1", "(header rows optional)"]]"#
        ),
        "{text}"
    );
}

#[test]
fn tables_without_a_file_exits_two() {
    assert_eq!(omega(&["tables"]).status.code(), Some(2));
}

#[test]
fn sem_prints_the_semantic_tree_of_either_format() {
    let rst = omega(&["sem", "corpus/rst/docutils/section_titles.rst"]);
    assert_eq!(rst.status.code(), Some(0));
    let text = stdout(&rst);
    assert!(text.starts_with("0 Document 0.."), "{text}");
    assert!(
        text.lines().any(|l| l.starts_with("1 Section:1 ")),
        "{text}"
    );

    let md = omega(&["sem", "--flavor", "gfm", "README.md"]);
    assert_eq!(md.status.code(), Some(0));
    let text = stdout(&md);
    assert!(
        text.lines().any(|l| l.starts_with("1 Section:1 ")),
        "{text}"
    );
    assert!(
        text.lines().any(|l| l.contains(" Opaque:md:PIPE_TABLE ")),
        "{text}"
    );
}

#[test]
fn sem_rejects_other_files_and_flavors() {
    assert_eq!(omega(&["sem", "Cargo.toml"]).status.code(), Some(2));
    assert_eq!(
        omega(&["sem", "--flavor", "markdown", "README.md"])
            .status
            .code(),
        Some(2)
    );
}

/// A file the Markdown parser can't read faithfully: `sem` shows the locked
/// block as one; a write inside it is refused, and it is moved and deleted
/// whole (README, "Locked blocks").
#[test]
fn sem_shows_a_locked_block_which_moves_and_deletes_whole() {
    let path = std::env::temp_dir().join(format!("omega-cli-locked-{}.md", std::process::id()));
    std::fs::write(&path, "Before.\n\n- - \n  quoted text\n\nAfter.\n").unwrap();
    let file = path.to_str().unwrap();
    let out = omega(&["sem", file]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "0 Document 0..36\n1 Paragraph 0..8\n2 Text 0..8\n1 Locked:md 9..28\n\
         1 Paragraph 29..36\n2 Text 29..36\n"
    );
    let out = omega(&["split", file, "3", "4"]);
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(said.contains("row 3 (Locked) is locked text"), "{said}");
    assert_eq!(stdout(&out), "");
    let out = omega(&["move", file, "3", "0", "2"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "Before.\n\nAfter.\n\n- - \n  quoted text\n");
    let out = omega(&["delete", file, "3"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "Before.\n\nAfter.\n");
    std::fs::remove_file(path).unwrap();
}
