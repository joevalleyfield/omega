//! `--write` on the editing commands (README, "Writing the file").

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn omega() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_omega"));
    command.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    command
}

fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("omega-write-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn run(args: &[&str]) -> Output {
    omega().args(args).output().unwrap()
}

const DOC: &[u8] = b"# Title\n\nFirst.\n\nSecond.\n";

fn rows(path: &Path) -> String {
    String::from_utf8(run(&["sem", path.to_str().unwrap()]).stdout).unwrap()
}

#[test]
fn write_equals_what_would_have_printed() {
    let path = scratch("a.md", DOC);
    let p = path.to_str().unwrap();
    let printed = run(&["delete", p, "4"]);
    assert_eq!(printed.status.code(), Some(0));
    assert_eq!(std::fs::read(&path).unwrap(), DOC, "default writes nothing");
    let written = run(&["delete", "--write", p, "4"]);
    assert_eq!(written.status.code(), Some(0));
    assert!(
        written.stdout.is_empty(),
        "nothing of the document on stdout"
    );
    let note = String::from_utf8_lossy(&written.stderr);
    assert!(note.contains("wrote"), "{note}");
    assert_eq!(std::fs::read(&path).unwrap(), printed.stdout);
    assert_ne!(printed.stdout, DOC);
}

#[test]
fn short_flag_and_flavor_in_either_order() {
    let path = scratch("b.md", DOC);
    let p = path.to_str().unwrap();
    let out = run(&["insert", "-w", "--flavor", "gfm", p, "1", "1", "New.\n\n"]);
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
    assert!(std::fs::read_to_string(&path).unwrap().contains("New."));
    let out = run(&["delete", "--flavor", "gfm", "--write", p, "4"]);
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
}

#[test]
fn refused_write_changes_nothing() {
    let path = scratch("c.md", DOC);
    let p = path.to_str().unwrap();
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    let out = run(&["delete", "--write", p, "99"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), DOC);
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        before
    );
    // No stray temporary file either.
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        1
    );
}

#[test]
fn unchanged_result_leaves_the_file_alone() {
    let path = scratch("d.md", DOC);
    let p = path.to_str().unwrap();
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    // A put of the same text says the block already says it.
    let mut child = omega()
        .args(["put", "-w", p, "4", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"First.\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
    assert_eq!(std::fs::read(&path).unwrap(), DOC);
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        before
    );
}

#[cfg(unix)]
#[test]
fn permissions_are_kept() {
    use std::os::unix::fs::PermissionsExt;
    let path = scratch("e.md", DOC);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    let out = run(&["delete", "-w", path.to_str().unwrap(), "4"]);
    assert_eq!(out.status.code(), Some(0));
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o640);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_kept_and_its_target_replaced() {
    let target = scratch("target.md", DOC);
    let link = target.parent().unwrap().join("link.md");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let out = run(&["delete", "-w", link.to_str().unwrap(), "4"]);
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_ne!(std::fs::read(&target).unwrap(), DOC);
}

#[test]
fn crlf_bytes_outside_the_edit_survive() {
    let crlf = b"# T\r\n\r\nOne.\r\n\r\nTwo.\r\n";
    let path = scratch("f.md", crlf);
    let p = path.to_str().unwrap();
    let printed = run(&["delete", p, "4"]);
    let out = run(&["delete", "-w", p, "4"]);
    assert_eq!(out.status.code(), Some(0));
    let now = std::fs::read(&path).unwrap();
    assert_eq!(now, printed.stdout);
    assert!(now.starts_with(b"# T\r\n\r\n"));
    assert!(now.windows(2).filter(|w| w == b"\r\n").count() >= 3);
}

#[test]
fn a_file_that_changed_since_it_was_read_is_refused() {
    let path = scratch("g.md", DOC);
    let p = path.to_str().unwrap();
    let mut child = omega()
        .args(["put", "-w", p, "4", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The file is read before standard input is.
    std::thread::sleep(std::time::Duration::from_millis(700));
    let other = b"# Title\n\nSomeone else wrote this.\n";
    std::fs::write(&path, other).unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"Changed.\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{:?}", out);
    assert!(String::from_utf8_lossy(&out.stderr).contains("changed"));
    assert_eq!(std::fs::read(&path).unwrap(), other);
}

#[test]
fn write_on_a_command_that_does_not_edit_is_a_usage_error() {
    let path = scratch("h.md", DOC);
    let p = path.to_str().unwrap();
    for args in [["sem", "--write", p], ["view", "-w", p]] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), DOC);
    let _ = rows(&path);
}

#[test]
fn save_view_writes_and_a_refused_save_does_not() {
    let path = scratch("i.md", b"# T\n\nOne paragraph.\n");
    let p = path.to_str().unwrap();
    let view = run(&["view", "--as", "rst", p]).stdout;
    let edited = String::from_utf8(view).unwrap().replace("One", "Another");
    let edited_file = path.parent().unwrap().join("edited.rst");
    std::fs::write(&edited_file, &edited).unwrap();
    let out = run(&["save-view", "-w", p, edited_file.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
    assert!(out.stdout.is_empty());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "# T\n\nAnother paragraph.\n"
    );
    let before = std::fs::read(&path).unwrap();
    std::fs::write(&edited_file, "T\n===\n\nAn *unclosed paragraph.\n").unwrap();
    let out = run(&["save-view", "-w", p, edited_file.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1), "{:?}", out);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
