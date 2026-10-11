//! Per-document outcomes and the summary used as task evidence.

use std::fmt;
use std::path::PathBuf;

use crate::{Format, Mismatch};

/// What happened to one document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Output was byte-identical to input.
    Exact,
    /// Output differed; the first difference is described.
    Mismatch(Mismatch),
    /// The adapter produced no output (parse error, bad UTF-8, command failure).
    Failed(String),
    /// The adapter doesn't handle this document's format.
    Skipped,
}

/// One document's result.
#[derive(Debug, Clone)]
pub struct FileResult {
    pub path: PathBuf,
    pub format: Format,
    pub outcome: Outcome,
}

/// All results for one adapter.
#[derive(Debug, Clone)]
pub struct Report {
    pub adapter: String,
    pub results: Vec<FileResult>,
}

impl Report {
    fn count(&self, pred: impl Fn(&Outcome) -> bool) -> usize {
        self.results.iter().filter(|r| pred(&r.outcome)).count()
    }

    pub fn exact(&self) -> usize {
        self.count(|o| matches!(o, Outcome::Exact))
    }

    pub fn mismatched(&self) -> usize {
        self.count(|o| matches!(o, Outcome::Mismatch(_)))
    }

    pub fn failed(&self) -> usize {
        self.count(|o| matches!(o, Outcome::Failed(_)))
    }

    pub fn skipped(&self) -> usize {
        self.count(|o| matches!(o, Outcome::Skipped))
    }

    /// Documents the adapter was asked to handle.
    pub fn attempted(&self) -> usize {
        self.results.len() - self.skipped()
    }

    /// True when every attempted document round-tripped exactly.
    pub fn is_clean(&self) -> bool {
        self.exact() == self.attempted()
    }

    /// One line, usable as task evidence, e.g.
    /// `identity: 31/31 exact (0 mismatched, 0 failed, 0 skipped)`.
    pub fn summary(&self) -> String {
        format!(
            "{}: {}/{} exact ({} mismatched, {} failed, {} skipped)",
            self.adapter,
            self.exact(),
            self.attempted(),
            self.mismatched(),
            self.failed(),
            self.skipped(),
        )
    }

    /// Report text: one line per non-exact document (every document when
    /// `verbose`), then the summary.
    pub fn render(&self, verbose: bool) -> String {
        let mut out = String::new();
        for result in &self.results {
            let path = result.path.display();
            match &result.outcome {
                Outcome::Exact if verbose => out.push_str(&format!("exact     {path}\n")),
                Outcome::Skipped if verbose => out.push_str(&format!("skipped   {path}\n")),
                Outcome::Exact | Outcome::Skipped => {}
                Outcome::Failed(message) => {
                    out.push_str(&format!("FAILED    {path}: {message}\n"));
                }
                Outcome::Mismatch(m) => {
                    out.push_str(&format!(
                        "MISMATCH  {path}:{}:{} (byte {}; lengths {} → {})\n  expected: {}\n  actual:   {}\n",
                        m.line, m.column, m.offset, m.expected_len, m.actual_len, m.expected, m.actual,
                    ));
                }
            }
        }
        out.push_str(&self.summary());
        out.push('\n');
        out
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render(false))
    }
}
