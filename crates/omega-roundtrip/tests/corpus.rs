//! The harness checked against the real corpus. The `lossy` expectations pin
//! down that the harness reports losses instead of hiding them.

use std::path::{Path, PathBuf};

use omega_roundtrip::adapters::{Exec, Identity, Lossy};
use omega_roundtrip::{CORPUS, DOGFOOD, Format, Outcome, RoundTrip, discover, run};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn corpus_has_both_formats() {
    let docs = discover(&root(), CORPUS).unwrap();
    assert!(docs.len() >= 19, "corpus shrank: {} documents", docs.len());
    assert!(docs.iter().any(|d| d.format == Format::Markdown));
    assert!(docs.iter().any(|d| d.format == Format::Rst));
}

#[test]
fn identity_is_exact_on_corpus_and_dogfood() {
    for sources in [CORPUS, DOGFOOD] {
        let docs = discover(&root(), sources).unwrap();
        let report = run(&Identity, &root(), &docs).unwrap();
        assert!(report.is_clean(), "{report}");
    }
}

#[test]
fn exec_cat_is_exact_on_corpus() {
    let docs = discover(&root(), CORPUS).unwrap();
    let report = run(&Exec::new("cat", Vec::<String>::new()), &root(), &docs).unwrap();
    assert!(report.is_clean(), "{report}");
}

#[test]
fn lossy_fails_exactly_the_dirty_files_at_the_right_bytes() {
    let docs = discover(&root(), CORPUS).unwrap();
    let report = run(&Lossy, &root(), &docs).unwrap();
    let mismatches: Vec<_> = report
        .results
        .iter()
        .filter_map(|r| match &r.outcome {
            Outcome::Mismatch(m) => Some((
                r.path.to_string_lossy().into_owned(),
                m.line,
                m.column,
                m.offset,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        mismatches,
        [
            // CRLF after the first line (after the byte order mark).
            (
                "corpus/adoc/handwritten/bom-crlf.adoc".to_owned(),
                1,
                18,
                17
            ),
            // Trailing spaces after a heading.
            (
                "corpus/adoc/handwritten/constructs.adoc".to_owned(),
                89,
                16,
                1012
            ),
            // CRLF after the first line.
            (
                "corpus/adoc/handwritten/mixed-endings.adoc".to_owned(),
                1,
                16,
                15
            ),
            // No final newline.
            (
                "corpus/adoc/handwritten/no-final-newline.adoc".to_owned(),
                6,
                21,
                80
            ),
            // The first CRLF, in the second half.
            (
                "corpus/md/adversarial/fence-in-quoted-list.md".to_owned(),
                36,
                22,
                358
            ),
            // CRLF after the first line.
            (
                "corpus/md/adversarial/mixed-style-crlf.md".to_owned(),
                1,
                13,
                12
            ),
            // CRLF after the title.
            (
                "corpus/md/dogfood-dirty/omega-one-pager.crlf.md".to_owned(),
                1,
                57,
                56
            ),
            // Single trailing space on the AKA line.
            (
                "corpus/md/dogfood-dirty/scaffold-task.setext.md".to_owned(),
                3,
                52,
                102
            ),
            // A trailing space, the way a model wrote it in chat.
            (
                "corpus/md/harvested/antigravity-03.md".to_owned(),
                61,
                186,
                2786
            ),
            (
                "corpus/md/harvested/antigravity-06.md".to_owned(),
                1,
                57,
                56
            ),
            // Two trailing spaces after ``literal``.
            (
                "corpus/rst/adversarial/mixed-style.rst".to_owned(),
                17,
                60,
                270
            ),
        ],
        "{report}"
    );
    assert_eq!(report.failed(), 0);
}

struct MarkdownOnly;

impl RoundTrip for MarkdownOnly {
    fn name(&self) -> &str {
        "markdown-only"
    }
    fn handles(&self, format: Format) -> bool {
        format == Format::Markdown
    }
    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        Ok(source.to_owned())
    }
}

#[test]
fn unhandled_formats_are_skipped_not_failed() {
    let docs = discover(&root(), CORPUS).unwrap();
    let others = docs.iter().filter(|d| d.format != Format::Markdown).count();
    assert!(docs.iter().any(|d| d.format == Format::AsciiDoc));
    let report = run(&MarkdownOnly, &root(), &docs).unwrap();
    assert_eq!(report.skipped(), others);
    assert!(report.is_clean(), "{report}");
}
