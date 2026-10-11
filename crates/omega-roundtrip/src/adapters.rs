//! Built-in adapters: references for testing the harness itself, plus a
//! generic external-command adapter.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::thread;

use crate::{Format, RoundTrip};

/// Returns its input unchanged. Every document must come back exact.
#[derive(Debug, Default, Clone, Copy)]
pub struct Identity;

impl RoundTrip for Identity {
    fn name(&self) -> &str {
        "identity"
    }

    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        Ok(source.to_owned())
    }
}

/// Deliberately lossy: converts CRLF to LF, strips trailing spaces and tabs,
/// and ensures a final newline — the normalizations a careless parser or
/// harness might apply. Any document that has one of those features must be
/// reported as a mismatch; if it isn't, the harness is hiding losses.
#[derive(Debug, Default, Clone, Copy)]
pub struct Lossy;

impl RoundTrip for Lossy {
    fn name(&self) -> &str {
        "lossy"
    }

    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        let mut out: String = source
            .replace("\r\n", "\n")
            .split('\n')
            .map(|line| line.trim_end_matches([' ', '\t']))
            .collect::<Vec<_>>()
            .join("\n");
        if !out.ends_with('\n') {
            out.push('\n');
        }
        Ok(out)
    }
}

/// Runs an external program as a stdin → stdout filter. Lets tools in other
/// languages (e.g. a Python parser) be measured without a real bridge.
#[derive(Debug, Clone)]
pub struct Exec {
    name: String,
    program: String,
    args: Vec<String>,
}

impl Exec {
    /// `program` with `args`; the report name is the program's name.
    pub fn new(
        program: impl Into<String>,
        args: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let program = program.into();
        Self {
            name: format!("exec:{program}"),
            program,
            args: args.into_iter().map(Into::into).collect(),
        }
    }
}

impl RoundTrip for Exec {
    fn name(&self) -> &str {
        &self.name
    }

    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        let mut child = Command::new(&self.program)
            .args(&self.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("couldn't start {}: {e}", self.program))?;

        // Write stdin and drain stderr on their own threads, so no pipe can
        // fill up and deadlock against the stdout read.
        let mut stdin = child.stdin.take().ok_or("no stdin pipe")?;
        let input = source.to_owned();
        let writer = thread::spawn(move || stdin.write_all(input.as_bytes()));
        let mut stderr_pipe = child.stderr.take().ok_or("no stderr pipe")?;
        let stderr_reader = thread::spawn(move || {
            let mut stderr = String::new();
            let _ = stderr_pipe.read_to_string(&mut stderr);
            stderr
        });

        let mut stdout = Vec::new();
        child
            .stdout
            .take()
            .ok_or("no stdout pipe")?
            .read_to_end(&mut stdout)
            .map_err(|e| format!("reading output: {e}"))?;
        let status = child.wait().map_err(|e| format!("waiting: {e}"))?;
        let stderr = stderr_reader.join().unwrap_or_default();
        writer
            .join()
            .map_err(|_| "stdin writer panicked".to_owned())?
            .map_err(|e| format!("writing input: {e}"))?;

        if !status.success() {
            return Err(format!(
                "{} exited with {status}: {}",
                self.program,
                stderr.trim()
            ));
        }
        String::from_utf8(stdout)
            .map_err(|e| format!("output not UTF-8 at byte {}", e.utf8_error().valid_up_to()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossy_normalizes_what_it_claims() {
        let out = Lossy.round_trip("a  \r\nb\t\nc", Format::Markdown).unwrap();
        assert_eq!(out, "a\nb\nc\n");
    }

    #[test]
    fn lossy_leaves_tidy_text_alone() {
        let tidy = "tidy\ntext\n";
        assert_eq!(Lossy.round_trip(tidy, Format::Rst).unwrap(), tidy);
    }

    #[test]
    fn exec_cat_is_identity() {
        let cat = Exec::new("cat", Vec::<String>::new());
        let text = "line\r\nno final newline";
        assert_eq!(cat.round_trip(text, Format::Markdown).unwrap(), text);
    }

    #[test]
    fn exec_reports_nonzero_exit() {
        let fail = Exec::new("sh", ["-c", "echo boom >&2; exit 3"]);
        let err = fail.round_trip("x", Format::Markdown).unwrap_err();
        assert!(err.contains("boom"), "{err}");
    }

    #[test]
    fn exec_reports_missing_program() {
        let missing = Exec::new("omega-no-such-program", Vec::<String>::new());
        assert!(
            missing
                .round_trip("x", Format::Markdown)
                .unwrap_err()
                .contains("couldn't start")
        );
    }
}
