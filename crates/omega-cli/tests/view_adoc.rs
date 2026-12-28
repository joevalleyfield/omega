//! AsciiDoc viewed as Markdown and rST (README, "AsciiDoc in a view").

use std::path::PathBuf;
use std::process::{Command, Output};

use omega_adoc::Adoc;
use omega_core::{Embed, Kind, Project, Session};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};
use proptest::prelude::*;

type Rows = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

/// The Markdown view of `text`, read from the format of `embedder`.
fn view(embedder: impl Embed, text: &str, writer: &dyn Project) -> String {
    Session::open(embedder, text.to_owned()).view(writer)
}

fn md(source: &str) -> String {
    view(Adoc, source, &CommonMark)
}

fn rst(source: &str) -> String {
    view(Adoc, source, &RstProjector)
}

fn means(embedder: impl Embed, text: &str) -> Rows {
    embedder.embed(text).semantic(text)
}

/// Each view of `source`, read by its own front end: (its name, its text, its
/// meaning).
fn views(source: &str) -> Vec<(&'static str, String, Rows)> {
    let mut out = Vec::new();
    for (name, writer, flavor) in [
        (
            "commonmark",
            &CommonMark as &dyn Project,
            Flavor::CommonMark,
        ),
        ("gfm", &Gfm, Flavor::Gfm),
        ("pandoc", &Pandoc, Flavor::Pandoc),
    ] {
        let text = view(Adoc, source, writer);
        let read = means(Panache::new(flavor), &text);
        out.push((name, text, read));
    }
    let text = rst(source);
    let read = means(Rst, &text);
    out.push(("rst", text, read));
    out
}

fn assert_kept(source: &str) {
    let meant = means(Adoc, source);
    for (name, text, read) in views(source) {
        assert_eq!(read, meant, "{name} view of {source:?}:\n{text}");
    }
}

#[test]
fn what_omega_reads_is_native_in_both_views() {
    let source = "= Notes\n\nA *bold* _word_, `code` and\nhttps://x.test[a link]. +\nNext.\n\n\
                  == Lists\n\n* [x] done\n* [ ] open\n** deeper\n\nThen:\n\n. one\n. two\n\n\
                  [source,rust]\n----\nfn x() {}\n----\n\n____\nQuoted.\n____\n\n'''\n\nend\n";
    assert_eq!(
        md(source),
        "# Notes\n\nA **bold** *word*, `code` and\n[a link](https://x.test).\\\nNext.\n\n\
         ## Lists\n\n- [x] done\n- [ ] open\n  - deeper\n\nThen:\n\n1. one\n2. two\n\n\
         ```rust\nfn x() {}\n```\n\n> Quoted.\n\n---\n\nend\n"
    );
    assert_eq!(
        rst(source),
        "Notes\n=====\n\n.. omega:hard-breaks 1\n\nA **bold** *word*, ``code`` and\n\
         `a link <https://x.test>`__.\nNext.\n\nLists\n-----\n\n.. omega:tasks\n\n\
         - [x] done\n- [ ] open\n\n  - deeper\n\nThen:\n\n1. one\n2. two\n\n\
         .. code:: rust\n\n   fn x() {}\n\n..\n\n    Quoted.\n\n----\n\nend\n"
    );
    assert_kept(source);
}

#[test]
fn an_opaque_in_a_sentence_reads_as_its_source() {
    let source = "See linkgit:git-log[1], {attr} and\n<<id,over\ntwo lines>>.\n";
    assert_eq!(
        md(source),
        "See [linkgit:git-log\\[1\\]](omega:adoc:MACRO), \
         [\\{attr\\}](omega:adoc:ATTRIBUTE_REFERENCE) and\n\
         [\\<\\<id,over\ntwo lines>>](omega:adoc:XREF).\n"
    );
    assert_eq!(
        rst(source),
        ".. role:: omega-adoc\n\nSee :omega-adoc:`MACRO linkgit:git-log[1]`, \
         :omega-adoc:`ATTRIBUTE_REFERENCE {attr}` and\n\
         :omega-adoc:`XREF <<id,over\\ntwo lines>>`.\n"
    );
    assert_kept(source);
    // Inside other markup, rST's nesting carrier holds it.
    assert_kept("a *b linkgit:x[1] c* and _{attr}_\n");
}

#[test]
fn a_block_asciidoc_shows_is_shown() {
    let source =
        "== Options\n\n[horizontal]\n`-n`::\n\tDry run.\n\n.Titled\n----\n```\n-->\n----\n";
    assert_eq!(
        md(source),
        "## Options\n\n```omega:adoc:LIST\n[horizontal]\n`-n`::\n\tDry run.\n```\n\n\
         ````omega:adoc:LISTING_BLOCK\n.Titled\n----\n```\n-->\n----\n````\n"
    );
    assert_eq!(
        rst(source),
        ".. omega:level 2\n\nOptions\n=======\n\n\
         .. omega:shown adoc LIST\n\n::\n\n   [horizontal]\n   `-n`::\n   \tDry run.\n\n\
         .. omega:shown adoc LISTING_BLOCK\n\n::\n\n   .Titled\n   ----\n   ```\n   -->\n   ----\n"
    );
    assert_kept(source);
}

/// The options of a manual page: two terms of one text, and an attached block.
#[test]
fn a_description_list_is_a_list_in_every_view() {
    let source = "`-n`::\n`--dry-run`::\n\tDo nothing.\n+\n----\nx\n----\n\nlinkgit:a[1]:: See.\n";
    assert_eq!(
        md(source),
        "<!-- omega:definitions -->\n\n- `-n`\\\n  `--dry-run`\n\n  Do nothing.\n\n  ```\n  x\n  ```\n\n\
         - [linkgit:a\\[1\\]](omega:adoc:MACRO)\n\n  See.\n"
    );
    assert_eq!(
        view(Adoc, source, &Pandoc),
        "`-n`, <!-- omega:term -->`--dry-run`\n:   Do nothing.\n\n    ```\n    x\n    ```\n\n\
         [linkgit:a\\[1\\]](omega:adoc:MACRO)\n:   See.\n"
    );
    assert_eq!(
        rst(source),
        ".. role:: omega-adoc\n\n``-n``\n    .. omega:same-as-next\n\n``--dry-run``\n    \
         Do nothing. ::\n\n        x\n\n:omega-adoc:`MACRO linkgit:a[1]`\n    See.\n"
    );
    assert_kept(source);
}

#[test]
fn a_block_asciidoc_does_not_show_stays_in_a_comment() {
    let source = "= T\nAda\n:toc:\n\n// note\n\n[[a]]\n== A\n\nifdef::x[]\n\ninclude::b.adoc[]\n";
    assert_eq!(
        md(source),
        "# T\n\n<!-- omega:adoc HEADER\nAda\n:toc:\n-->\n\n<!-- omega:adoc COMMENT\n// note\n-->\n\n\
         <!-- omega:adoc BLOCK_ATTRIBUTES\n[[a]]\n-->\n\n## A\n\n\
         <!-- omega:adoc DIRECTIVE\nifdef::x[]\n-->\n\n\
         ```omega:adoc:DIRECTIVE\ninclude::b.adoc[]\n```\n"
    );
    let text = rst(source);
    assert!(
        text.contains(".. omega:adoc:BLOCK_ATTRIBUTES tail=-\n   [[a]]\n"),
        "{text}"
    );
    assert_kept(source);
}

#[test]
fn a_shown_block_keeps_its_line_endings() {
    let source = "[horizontal]\r\na::\r\n  b\r\n\r\nx\r\n";
    let text = md(source);
    assert!(
        text.starts_with("```omega:adoc:LIST:crlf\n[horizontal]\na::\n  b\n```\n"),
        "{text:?}"
    );
    assert!(rst(source).starts_with(".. omega:shown adoc LIST crlf\n"));
    assert_kept(source);
    // Mixed endings: the comment in Markdown, escapes in rST.
    let source = "[horizontal]\r\na::\r\n  b\n  c\n\nx\n";
    assert!(md(source).starts_with("<!-- omega:adoc LIST\n"));
    assert_kept(source);
}

/// Pandoc reads a comment right after text as part of the text, so in a tight
/// list one has a blank line before it.
#[test]
fn a_comment_after_text_in_a_tight_list_is_a_block() {
    assert_kept("* one\n* two\n** three\n\nifdef::x[]\n\n  literal\n");
    assert_kept("* one\n+\n// note\n* two\n");
}

/// What looks like a shown block but isn't one stays what it is.
#[test]
fn other_labels_are_code() {
    for label in [
        "omega:tex:X",
        "omega:adoc",
        "omega:adoc:",
        "omega:math:X",
        "omega:adoc:a-b",
    ] {
        let text = format!("```{label}\nx\n```\n");
        let read = means(Panache::new(Flavor::CommonMark), &text);
        assert_eq!(read[1].1, Kind::CodeBlock, "{label}");
    }
    let read = means(Rst, ".. omega:shown md X\n\n::\n\n   x\n");
    assert!(
        matches!(&read[1].1, Kind::Opaque { format: "rst", .. }),
        "{read:?}"
    );
}

/// The view is a document of its own: viewed again in the third format, it
/// still says what the AsciiDoc said.
#[test]
fn a_view_of_a_view_keeps_the_meaning() {
    let source = std::fs::read_to_string(corpus("constructs.adoc")).unwrap();
    let meant = means(Adoc, &source);
    let commonmark = || Panache::new(Flavor::CommonMark);
    let through = view(commonmark(), &md(&source), &RstProjector);
    assert_eq!(means(Rst, &through), meant);
    let through = view(Rst, &rst(&source), &CommonMark);
    assert_eq!(means(commonmark(), &through), meant);
}

fn corpus(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/adoc/handwritten")
        .join(name)
}

#[test]
fn an_admonition_is_one_in_every_view() {
    let source = "= T\n\nNOTE: See *this*.\n\n[WARNING]\n.Mind it\n====\nOne.\n\n* two\n====\n";
    assert_kept(source);
    assert_eq!(
        md(source),
        "# T\n\n<!-- omega:admonition note -->\n\n> **Note**\n>\n> See **this**.\n\n\
         <!-- omega:admonition warning -->\n\n> **Mind it**\n>\n> One.\n>\n> - two\n"
    );
    let rst = Session::open(Adoc, source.to_owned()).view(&RstProjector);
    assert_eq!(
        rst,
        "T\n====\n\n.. note::\n\n   See **this**.\n\n.. admonition:: Mind it\n   \
         :class: warning\n\n   One.\n\n   - two\n"
    );
}

/// Found by the generated documents below (2026-12-26): in a tight list item
/// that holds a list, Ω's Pandoc reader took a comment right after code for a
/// paragraph.
#[test]
fn a_comment_after_code_in_a_list_item_stays_a_comment() {
    assert_kept("* one\n** two\n\n  code\n\nifdef::x[]\n");
}

#[test]
fn every_corpus_document_keeps_its_meaning() {
    for entry in std::fs::read_dir(corpus("")).unwrap() {
        let path = entry.unwrap().path();
        assert_kept(&std::fs::read_to_string(&path).unwrap());
    }
}

fn omega(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_omega"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn the_command_prints_reports_and_never_writes() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("view.adoc");
    // An ideographic space at a line's end is text to AsciiDoc and layout to
    // rST.
    let source = "= T\n\none\u{3000}\ntwo *b*\n";
    std::fs::write(&path, source).unwrap();
    let file = path.to_str().unwrap();
    let out = omega(&["view", "--as", "md", file]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, md(source).as_bytes());
    assert!(out.stderr.is_empty(), "{out:?}");
    let out = omega(&["view", "--as", "rst", file]);
    assert_eq!(out.status.code(), Some(0));
    let said = String::from_utf8(out.stderr).unwrap();
    assert!(
        said.contains("view.adoc:3: rst/meaning-changed: "),
        "{said}"
    );
    for args in [
        &["view", "--as", "adoc", file][..],
        &["view", "--as", "md", "--write", file],
        &["save-view", "--write", file, file],
    ] {
        let out = omega(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
}

const BLOCKS: &[&str] = &[
    "= Title",
    "== Section",
    "=== Sub *b*",
    "Two\n---",
    "plain text",
    "a *b* `c` _d_ +\nnext",
    "ends in a break +",
    "see {x}[y] and https://x.test/a_-_b?c=1&d=2[X]",
    "http://<u>@<h>/r and \"http://u@h/r\" x",
    "*in linkgit:a[1] it*",
    "x <<id,a\nb>> -- (C)",
    "* one\n* two\n** three",
    "* one\n\n* two\n+\n----\ncode\n----",
    "* a\n+\nterm:: x",
    ". one\n.. deep\n. two",
    "* [x] done\n* [ ] open",
    "term:: definition\n  more",
    "a::\n b : c::\n  def\n+\n  literal\n+\n* x\n\nd;;",
    "a:: x\nb::: y\nc:::\n\nd::\n+\n|===\n| t\n|===",
    "[horizontal]\nh:: x",
    "[[i]]\na:: b\nifdef::x[]\nc:: d",
    "[source,sh]\n----\nx\n----",
    ".T\n----\nx\n\ny\n----",
    "====\n* x\n====",
    "____\nquote\n\nterm:: x\n____",
    "  literal\n    deeper",
    "|===\n| a | b\n|===",
    "NOTE: note",
    "TIP: a *b*\n  :::\n[!NOTE]",
    "[WARNING]\n.Mind the *gap*\n====\n* x\n\nNOTE: y\n====",
    ".Titled\n[CAUTION]\nx\n. y",
    "* a\n+\nIMPORTANT: b",
    "[[i]]\nNOTE: anchored",
    "[[id]]",
    "[[id]]\n== Anchored",
    ":attr: value",
    "// comment",
    "include::a.adoc[]",
    "ifdef::x[]",
    "endif::[]",
    "'''",
    "<<<",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn generated_documents_keep_their_meaning(
        blocks in prop::collection::vec(0..BLOCKS.len(), 0..10),
        crlf in any::<bool>(),
    ) {
        let blocks: Vec<&str> = blocks.into_iter().map(|b| BLOCKS[b]).collect();
        let mut source = blocks.join("\n\n") + "\n";
        if crlf {
            source = source.replace('\n', "\r\n");
        }
        assert_kept(&source);
    }
}
