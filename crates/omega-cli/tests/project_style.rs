//! The project file (README, "Choosing a style for a project's files" and
//! "Writes follow a chosen style"), through the command line.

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
            .join(format!("project-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in ["proj/.omega/styles", "proj/docs", "config"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        Self(root)
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).unwrap();
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }

    fn project(&self, entries: &[(&str, &str)]) {
        let text: String = entries
            .iter()
            .map(|(pattern, style)| format!("[[files]]\nmatch = {pattern:?}\nstyle = {style:?}\n"))
            .collect();
        self.write("proj/.omega/config.toml", &text);
    }

    /// Run `omega`; an argument starting with `proj/` is a path here.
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

    /// The row `sem --text` gives the node of `kind` whose excerpt holds
    /// `words`.
    fn row(&self, file: &str, kind: &str, words: &str) -> String {
        let listing = self.run(&["sem", "--text", file]).out;
        listing
            .lines()
            .find(|line| line.split_whitespace().nth(2) == Some(kind) && line.contains(words))
            .and_then(|line| line.split_whitespace().next())
            .unwrap_or_else(|| panic!("no {kind} {words:?} in\n{listing}"))
            .to_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The community CommonMark draft with `from` replaced by `to`.
fn draft(changes: &[(&str, &str)]) -> String {
    let mut text = include_str!("../../../docs/styles/drafts/community-commonmark.toml").to_owned();
    for (from, to) in changes {
        assert!(text.contains(from), "{from:?}");
        text = text.replace(from, to);
    }
    text
}

fn stars() -> String {
    draft(&[
        ("\nbullet = \"-\"", "\nbullet = \"*\""),
        ("\nadjacent-bullet = \"*\"", "\nadjacent-bullet = \"-\""),
        ("\nordered-delimiter = \".\"", "\nordered-delimiter = \")\""),
        (
            "\nadjacent-ordered-delimiter = \")\"",
            "\nadjacent-ordered-delimiter = \".\"",
        ),
    ])
}

/// Setext headings, `-` bullets and `.` numbers.
const DOCUMENT: &str = "Top\n===\n\n1. one\n2. two\n\nmake me\n\nbody\n";

#[test]
fn writes_take_the_chosen_style_and_change_nothing_else() {
    let fixture = Fixture::new("writes");
    fixture.write("proj/.omega/styles/stars.toml", &stars());
    fixture.project(&[("*.md", "stars")]);
    let file = "proj/docs/a.md";

    fixture.write(file, DOCUMENT);
    let row = fixture.row(file, "Paragraph", "make me");
    let ran = fixture.run(&["retype", "-w", file, &row, "heading:2"]);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert_eq!(
        fixture.read(file),
        DOCUMENT.replace("make me", "## make me")
    );
    assert!(!ran.err.contains("note:"), "{}", ran.err);

    fixture.write(file, DOCUMENT);
    let top = fixture.row(file, "Section:1", "");
    let ran = fixture.run(&["insert-section", "-w", file, "0", "end", "More"]);
    assert_eq!(ran.code, Some(0), "{} {top}", ran.err);
    assert_eq!(fixture.read(file), format!("{DOCUMENT}\n# More\n"));

    fixture.write(file, DOCUMENT);
    let item = fixture.row(file, "Paragraph", "one");
    let item = (item.parse::<usize>().unwrap() - 1).to_string();
    let ran = fixture.run(&["insert", "-w", file, &item, "sub", "under"]);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert_eq!(
        fixture.read(file),
        DOCUMENT.replace("1. one\n", "1. one\n   1) under\n")
    );

    // Through the rST view: the projector's `-` becomes the style's `*`.
    fixture.write(file, DOCUMENT);
    fixture.write("new.rst", "- x\n- y\n\nand *this*\n");
    let ran = fixture.run(&["put-insert", "-w", file, "1", "4", "new.rst"]);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(
        fixture.read(file).contains("\n* x\n* y\n\nand *this*\n"),
        "{}",
        fixture.read(file)
    );
    assert!(!ran.err.contains("note:"), "{}", ran.err);
}

#[test]
fn a_view_write_says_which_choice_it_did_not_apply() {
    let fixture = Fixture::new("unapplied");
    fixture.write(
        "proj/.omega/styles/under.toml",
        &draft(&[("emphasis-marker = \"*\"", "emphasis-marker = \"_\"")]),
    );
    fixture.project(&[("*.md", "under")]);
    fixture.write("proj/docs/a.md", "text\n");
    fixture.write("new.rst", "and *this*\n");
    let ran = fixture.run(&["put-insert", "proj/docs/a.md", "0", "1", "new.rst"]);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert_eq!(ran.out, "text\n\nand *this*\n");
    assert!(
        ran.err
            .contains("note: wrote emphasis marker `*` where the style `under` says `_`"),
        "{}",
        ran.err
    );
}

#[test]
fn without_a_project_file_or_a_match_a_write_copies_the_document() {
    let fixture = Fixture::new("none");
    fixture.write("proj/.omega/styles/stars.toml", &stars());
    let file = "proj/docs/a.md";
    let copied = DOCUMENT.replace("make me", "make me\n-------");
    for project in [None, Some(("other/*.md", "stars")), Some(("*.md", "auto"))] {
        if let Some(entry) = project {
            fixture.project(&[entry]);
        }
        fixture.write(file, DOCUMENT);
        let row = fixture.row(file, "Paragraph", "make me");
        let ran = fixture.run(&["retype", file, &row, "heading:2"]);
        assert_eq!(ran.code, Some(0), "{}", ran.err);
        assert_eq!(ran.out, copied, "{project:?}");
        assert_eq!(ran.err, "");
    }
    // The last entry that matches decides.
    fixture.project(&[("*.md", "stars"), ("docs/*", "auto")]);
    let row = fixture.row(file, "Paragraph", "make me");
    assert_eq!(
        fixture.run(&["retype", file, &row, "heading:2"]).out,
        copied
    );
    fixture.project(&[("*.md", "auto"), ("docs/**/*.md", "stars")]);
    assert_eq!(
        fixture.run(&["retype", file, &row, "heading:2"]).out,
        DOCUMENT.replace("make me", "## make me")
    );
}

#[test]
fn a_project_file_that_cannot_be_used_stops_the_write_and_says_why() {
    let fixture = Fixture::new("broken");
    fixture.write("proj/.omega/styles/broken.toml", "schema = 0\nfmt = 1\n");
    fixture.write(
        "proj/.omega/styles/setext.toml",
        &draft(&[("heading-form = \"atx\"", "heading-form = \"setext\"")]),
    );
    let file = "proj/docs/a.md";
    fixture.write(file, DOCUMENT);
    let row = fixture.row(file, "Paragraph", "make me");
    let entry = "[[files]]\nmatch = \"*.md\"\nstyle = \"community-commonmark\"\n";
    for (text, said) in [
        ("files = 1\n".to_owned(), "`files` is a list of entries"),
        (format!("{entry}[other]\n"), "unknown key `other`"),
        (format!("{entry}styel = \"x\"\n"), "unknown key `styel`"),
        // A misspelt key is named, though `style` is then missing too.
        (entry.replace("style =", "styel ="), "unknown key `styel`"),
        (
            "[[files]]\nstyle = \"auto\"\n".to_owned(),
            "`match` is missing",
        ),
        ("[[files]\n".to_owned(), "not TOML"),
        (
            entry.replace("*.md", "*.{md,rst}"),
            "only `*`, `**` and `?`",
        ),
        (
            entry.replace("community-commonmark", "nope"),
            "unknown style `nope`",
        ),
        (
            entry.replace("community-commonmark", "broken"),
            "unusable config",
        ),
        (
            entry.replace("community-commonmark", "setext"),
            "no test covers its value of `heading-form`",
        ),
        (
            entry.replace("community-commonmark", "community-rst"),
            "a style for rST and not for Markdown",
        ),
        // An entry that doesn't match is checked too.
        (
            format!("{entry}[[files]]\nmatch = \"*.txt\"\nstyle = \"nope\"\n"),
            "unknown style `nope`",
        ),
    ] {
        fixture.write("proj/.omega/config.toml", &text);
        let ran = fixture.run(&["retype", "-w", file, &row, "heading:2"]);
        assert_eq!(ran.code, Some(2), "{text:?}: {}", ran.err);
        assert!(ran.err.contains(said), "{text:?}: {}", ran.err);
        assert!(ran.err.contains("config.toml"), "{}", ran.err);
        assert_eq!(fixture.read(file), DOCUMENT);
        let style = fixture.run(&["style", file]);
        assert_eq!(style.code, Some(2), "{}", style.out);
        assert!(style.err.contains(said), "{}", style.err);
    }
    // A command that spells nothing doesn't read the project file.
    let ran = fixture.run(&["delete", file, &row]);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
}

#[test]
fn style_says_what_is_chosen_and_how_far_the_file_is_from_it() {
    let fixture = Fixture::new("report");
    fixture.write("proj/.omega/styles/stars.toml", &stars());
    fixture.project(&[("docs/*.md", "stars")]);
    let file = "proj/docs/a.md";
    fixture.write(file, "# T\n\n- a\n- b\n");
    let ran = fixture.run(&["style", file]);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    for said in [
        "a.md: stars, chosen by ",
        "config.toml for \"docs/*.md\"\n",
        "The file differs from it in 1 place.",
        "Writes to this file take its choices",
        "Left to inference, it would be community-commonmark",
        "list bullet \"-\" (the style: \"*\", or \"-\" for a list right after one)\n      line 3\n",
        "Nothing was changed.\n",
    ] {
        assert!(ran.out.contains(said), "{said}\n{}", ran.out);
    }
    fixture.write(file, "# T\n\n* a\n* b\n");
    let ran = fixture.run(&["style", file]);
    assert!(
        ran.out
            .contains("The file follows it in every choice it fixes."),
        "{}",
        ran.out
    );
}
