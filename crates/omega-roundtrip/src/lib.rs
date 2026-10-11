//! Byte-exact round-trip harness.
//!
//! Runs any parse → print pair (a [`RoundTrip`] adapter) over the corpus and
//! reports, per document, whether the output is byte-identical to the input
//! and, if not, where the first difference is.
//!
//! The harness compares raw bytes and never normalizes anything: a harness
//! that quietly fixed line endings or trailing newlines would report false
//! passes. The built-in [`adapters::Lossy`] adapter exists to prove that.

pub mod adapters;
mod compare;
mod corpus;
mod report;

pub use compare::{Mismatch, compare};
pub use corpus::{ALL, CORPUS, DOGFOOD, Document, Format, Source, discover};
pub use report::{FileResult, Outcome, Report};

use std::fs;
use std::io;
use std::path::Path;

/// A parse → print pair under test.
///
/// Adapters hide their parser's tree type: the harness only sees text in and
/// text out, so adapters for very different parsers compare on equal terms.
pub trait RoundTrip {
    /// Short name used in reports, e.g. `panache` or `identity`.
    fn name(&self) -> &str;

    /// Whether this adapter handles `format`. Documents in other formats are
    /// reported as skipped rather than failed.
    fn handles(&self, format: Format) -> bool {
        let _ = format;
        true
    }

    /// Parse `source` and print it back.
    ///
    /// # Errors
    ///
    /// Returns a message when the adapter can't produce output, e.g. a parse
    /// error or a failed external command.
    fn round_trip(&self, source: &str, format: Format) -> Result<String, String>;
}

/// Run `adapter` over `documents`, reading each from `root`.
///
/// # Errors
///
/// Returns an I/O error if a document can't be read.
pub fn run(adapter: &dyn RoundTrip, root: &Path, documents: &[Document]) -> io::Result<Report> {
    let mut results = Vec::with_capacity(documents.len());
    for document in documents {
        let outcome = if adapter.handles(document.format) {
            let bytes = fs::read(root.join(&document.path))?;
            check(adapter, &bytes, document.format)
        } else {
            Outcome::Skipped
        };
        results.push(FileResult {
            path: document.path.clone(),
            format: document.format,
            outcome,
        });
    }
    Ok(Report {
        adapter: adapter.name().to_owned(),
        results,
    })
}

/// Round-trip one document's bytes through `adapter` and classify the result.
pub fn check(adapter: &dyn RoundTrip, bytes: &[u8], format: Format) -> Outcome {
    let source = match std::str::from_utf8(bytes) {
        Ok(source) => source,
        Err(error) => {
            return Outcome::Failed(format!("not UTF-8 at byte {}", error.valid_up_to()));
        }
    };
    match adapter.round_trip(source, format) {
        Ok(output) => match compare(bytes, output.as_bytes()) {
            None => Outcome::Exact,
            Some(mismatch) => Outcome::Mismatch(mismatch),
        },
        Err(message) => Outcome::Failed(message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::Identity;

    struct Refuses;

    impl RoundTrip for Refuses {
        fn name(&self) -> &str {
            "refuses"
        }
        fn round_trip(&self, _source: &str, _format: Format) -> Result<String, String> {
            Err("parse error at 3:1".to_owned())
        }
    }

    #[test]
    fn invalid_utf8_fails_without_calling_the_adapter() {
        let outcome = check(&Refuses, b"ok \xff bad", Format::Markdown);
        assert_eq!(outcome, Outcome::Failed("not UTF-8 at byte 3".to_owned()));
    }

    #[test]
    fn adapter_errors_are_failures_not_mismatches() {
        let outcome = check(&Refuses, b"text\n", Format::Rst);
        assert_eq!(outcome, Outcome::Failed("parse error at 3:1".to_owned()));
    }

    #[test]
    fn exact_round_trip() {
        assert_eq!(
            check(&Identity, b"a\r\nb", Format::Markdown),
            Outcome::Exact
        );
    }
}
