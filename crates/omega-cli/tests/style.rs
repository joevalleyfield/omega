//! `omega style` (README, "Inferring a document's style"): F1 to F3 of
//! `tasks/open/261129-stage-1-styles.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A directory with a project (`proj/.omega/styles`) and a user configuration
/// (`config/omega/styles`), removed on drop.
struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("style-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in ["proj/.omega/styles", "proj/docs", "config/omega/styles"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        Self(root)
    }

    fn write(&self, file: &str, text: &str) -> PathBuf {
        let path = self.0.join(file);
        fs::write(&path, text).unwrap();
        path
    }

    fn run(&self, args: &[&str], file: &Path) -> (Option<i32>, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_omega"))
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .args(args)
            .arg(file)
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    }

    fn style(&self, file: &Path) -> (Option<i32>, String) {
        self.run(&["style"], file)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The community CommonMark draft with its two bullets exchanged.
fn stars() -> String {
    let draft = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/styles/drafts/community-commonmark.toml");
    let text = fs::read_to_string(draft).unwrap();
    let stars = text
        .replace("\nbullet = \"-\"", "\nbullet = \"*\"")
        .replace("\nadjacent-bullet = \"*\"", "\nadjacent-bullet = \"-\"");
    assert_ne!(stars, text);
    stars
}

const DOCUMENT: &str = "# T\n\n* a\n* b\n\nText\nand _x_.\n";

#[test]
fn a_built_in_style_is_chosen_and_departures_have_lines() {
    let fixture = Fixture::new("built-in");
    let file = fixture.write("proj/docs/a.md", DOCUMENT);
    let (code, out) = fixture.style(&file);
    assert_eq!(code, Some(0), "{out}");
    assert!(
        out.contains("a.md: community-commonmark (built into Ω)"),
        "{out}"
    );
    assert!(
        out.contains("it is the only style that could be measured"),
        "{out}"
    );
    assert!(
        out.contains("list bullet \"*\" (the style: \"-\", or \"*\" for a list right after one)\n      line 3\n"),
        "{out}"
    );
    assert!(
        out.contains("emphasis written with \"_\" (the style: \"*\")\n      line 7\n"),
        "{out}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), DOCUMENT);
}

/// F1 and F2: the style with the fewest items is chosen, the same way each
/// time, and adding it leaves the file as it was.
#[test]
fn a_project_style_that_leaves_less_to_remember_is_chosen() {
    let fixture = Fixture::new("project");
    let file = fixture.write("proj/docs/a.md", DOCUMENT);
    fixture.write("proj/.omega/styles/stars.toml", &stars());
    let (code, out) = fixture.style(&file);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("a.md: stars (this project)"), "{out}");
    assert!(
        out.contains("it leaves 1 item to remember and the next, community-commonmark, 2"),
        "{out}"
    );
    assert_eq!(fixture.style(&file).1, out);
    assert_eq!(fs::read_to_string(&file).unwrap(), DOCUMENT);
}

#[test]
fn a_tie_goes_to_the_project_then_the_user_then_the_built_in() {
    let fixture = Fixture::new("tie");
    let file = fixture.write("proj/docs/a.md", "a\n");
    let same = stars();
    fixture.write("config/omega/styles/aaa.toml", &same);
    let (_, out) = fixture.style(&file);
    assert!(out.contains("a.md: aaa (your styles)"), "{out}");
    assert!(out.contains("it ties with community-commonmark"), "{out}");
    fixture.write("proj/.omega/styles/zzz.toml", &same);
    let (_, out) = fixture.style(&file);
    assert!(out.contains("a.md: zzz (this project)"), "{out}");
}

#[test]
fn a_config_that_cannot_be_named_is_listed_and_not_chosen() {
    let fixture = Fixture::new("unnameable");
    let file = fixture.write("proj/docs/a.md", DOCUMENT);
    let free = "schema = 0\nformat = \"md\"\nflavor = \"commonmark\"\n";
    fixture.write(
        "config/omega/styles/formatted.toml",
        &format!("{free}[formatter]\nname = \"panache\"\nversion = \"1\"\n"),
    );
    fixture.write(
        "config/omega/styles/untested.toml",
        &stars().replace("\nfinal-newline = true", "\nfinal-newline = false"),
    );
    fixture.write("config/omega/styles/broken.toml", "schema = 9\n");
    let (code, out) = fixture.style(&file);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("a.md: community-commonmark"), "{out}");
    let skipped = &out[out.find("Not considered:").unwrap()..];
    for expected in [
        "no proof that it agrees",
        "no test covers its value of `final-newline`",
        "the file can't be used: `schema`",
    ] {
        assert!(skipped.contains(expected), "{expected}: {out}");
    }
}

#[test]
fn a_document_no_style_can_handle_gets_a_reason() {
    let fixture = Fixture::new("none");
    for (name, text, reason) in [
        (
            "m.md",
            "```sh x\ny\n```\n",
            "at line 1: more in a fence's info",
        ),
        ("t.rst", "a\n\n\tb\n", "a tab"),
        ("d.adoc", "= T\n", "no styles for AsciiDoc"),
        ("x.txt", "a\n", ".md and .rst files only"),
    ] {
        let file = fixture.write(name, text);
        let (code, out) = fixture.style(&file);
        assert_eq!(code, Some(1), "{name}: {out}");
        assert!(out.contains("no style can be chosen"), "{name}: {out}");
        assert!(out.contains(reason), "{name}: {out}");
    }
    let file = fixture.write("g.md", "a\n");
    let (code, out) = fixture.run(&["style", "--flavor", "gfm"], &file);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("reads it as CommonMark"), "{out}");
}

#[test]
fn an_rst_document_gets_an_rst_style_and_v_lists_every_line() {
    let fixture = Fixture::new("rst");
    let text = "- a\n\n\n\nb\n".repeat(12);
    let file = fixture.write("a.rst", &text);
    let (code, out) = fixture.style(&file);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("a.rst: community-rst (built into Ω)"), "{out}");
    assert!(out.contains("more lines"), "{out}");
    let (_, all) = fixture.run(&["style", "-v"], &file);
    assert!(!all.contains("more lines"), "{all}");
}

#[test]
fn residual_takes_a_styles_name() {
    let fixture = Fixture::new("by-name");
    let file = fixture.write("proj/docs/a.md", DOCUMENT);
    fixture.write("proj/.omega/styles/stars.toml", &stars());
    let (code, out) = fixture.run(&["residual", "stars"], &file);
    assert_eq!(code, Some(0), "{out}");
    assert!(
        out.contains("line 7: emphasis-marker \"_\" (the style: \"*\")"),
        "{out}"
    );
    assert!(!out.contains("line 3"), "{out}");
}
