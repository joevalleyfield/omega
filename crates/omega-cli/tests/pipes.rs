//! A reader that goes away is not an error to report (README, "Reading a
//! block"): no panic, no message, and the exit status the command would have.

use std::io::pipe;
use std::path::Path;
use std::process::{Command, Stdio};

fn omega(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_omega"));
    command
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(args)
        .stdin(Stdio::null());
    command
}

const MD: &str = "tasks/closed/261216-task-item-checkbox-state.md";
const RST: &str = "corpus/rst/docutils/custom_roles.rst";

#[test]
fn a_closed_standard_output_changes_nothing_but_what_is_read() {
    let commands: [&[&str]; 14] = [
        &["--version"],
        &["sem", "--text", MD],
        &["sem", "--values", RST],
        &["tree", MD],
        &["show", MD, "0"],
        &["view", "--as", "rst", MD],
        &["view", "--as", "md", RST],
        &["spellings", MD],
        &["get", MD, "1"],
        &["delete", MD, "1"],
        &["outline", RST],
        &["tables", "corpus/rst/docutils/table_complex.rst"],
        &["inlines", RST],
        &["roundtrip", "--only", "corpus", "-v", "identity"],
    ];
    for args in commands {
        let open = omega(args).output().unwrap();
        assert!(!open.stdout.is_empty(), "{args:?} printed nothing");
        // A pipe whose reading end is already gone: every write to it fails.
        let (reader, writer) = pipe().unwrap();
        drop(reader);
        let closed = omega(args).stdout(writer).output().unwrap();
        assert_eq!(closed.status.code(), open.status.code(), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&closed.stderr),
            String::from_utf8_lossy(&open.stderr),
            "{args:?}"
        );
    }
}

#[test]
fn a_closed_standard_error_changes_nothing_either() {
    let commands: [&[&str]; 3] = [&["bogus"], &["show", MD, "100000"], &["sem", "gone.md"]];
    for args in commands {
        let open = omega(args).output().unwrap();
        assert!(!open.stderr.is_empty(), "{args:?} said nothing");
        let (reader, writer) = pipe().unwrap();
        drop(reader);
        let closed = omega(args).stderr(writer).status().unwrap();
        assert_eq!(closed.code(), open.status.code(), "{args:?}");
    }
}
