//! `omega format` (README, "Printing a document in a style"), through the
//! command line.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// A project directory and an empty user configuration, removed on drop.
struct Fixture(PathBuf);

struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("format-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("proj/.omega")).unwrap();
        Self(root)
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Ran {
        let out = Command::new(env!("CARGO_BIN_EXE_omega"))
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        Ran {
            code: out.status.code(),
            out: String::from_utf8(out.stdout).unwrap(),
            err: String::from_utf8(out.stderr).unwrap(),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_named_style_prints_and_changes_no_file() {
    let fixture = Fixture::new("named");
    let source = "Title\n=====\n+ a\n";
    fixture.write("proj/a.md", source);
    let ran = fixture.run(&["format", "--style", "community-commonmark", "proj/a.md"]);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert_eq!(ran.out, "# Title\n\n- a\n");
    assert!(ran.err.contains("places rewritten ("), "{}", ran.err);
    assert!(ran.err.contains("bullet 1"), "{}", ran.err);
    assert_eq!(
        fs::read_to_string(fixture.0.join("proj/a.md")).unwrap(),
        source
    );
}

#[test]
fn the_projects_choice_is_used() {
    let fixture = Fixture::new("project");
    fixture.write(
        "proj/.omega/config.toml",
        "[[files]]\nmatch = \"*.rst\"\nstyle = \"community-rst\"\n",
    );
    fixture.write("proj/a.rst", "- a\n");
    let ran = fixture.run(&["format", "proj/a.rst"]);
    assert_eq!(
        (ran.code, ran.out.as_str()),
        (Some(0), "* a\n"),
        "{}",
        ran.err
    );
    let again = fixture.run(&["format", "proj/a.rst"]);
    assert_eq!(again.out, "* a\n");
    fixture.write("proj/b.rst", "* a\n");
    let ran = fixture.run(&["format", "proj/b.rst"]);
    assert!(
        ran.err.contains("already in community-rst form"),
        "{}",
        ran.err
    );
}

#[test]
fn nothing_is_printed_without_a_style_or_where_it_is_refused() {
    let fixture = Fixture::new("refused");
    fixture.write("proj/a.md", "a\n");
    let ran = fixture.run(&["format", "proj/a.md"]);
    assert_eq!((ran.code, ran.out.as_str()), (Some(1), ""));
    assert!(ran.err.contains("no style is chosen"), "{}", ran.err);

    fixture.write("proj/b.md", "a[^1]\n\n[^1]: one\n\n    two\n");
    let ran = fixture.run(&["format", "--style", "community-commonmark", "proj/b.md"]);
    assert_eq!((ran.code, ran.out.as_str()), (Some(1), ""));
    assert!(ran.err.contains("read differently"), "{}", ran.err);

    for args in [
        &["format", "--style", "community-rst", "proj/a.md"][..],
        &["format", "--style", "nowhere", "proj/a.md"],
        &[
            "format",
            "--style",
            "community-commonmark",
            "proj/absent.md",
        ],
        &["format", "--write", "proj/a.md"],
    ] {
        let ran = fixture.run(args);
        assert_eq!((ran.code, ran.out.as_str()), (Some(2), ""), "{args:?}");
    }
}
