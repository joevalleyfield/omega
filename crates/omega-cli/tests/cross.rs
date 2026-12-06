//! Law L3 for unedited documents: a document read into Ω, viewed in another
//! format and read back means the same thing (README, "Reading L3: views are
//! references"). Run over every corpus and dogfood document, both directions.

use std::path::{Path, PathBuf};

use omega_core::{Embed, Kind, Project};
use omega_md::{CommonMark, Panache};
use omega_roundtrip::{ALL, CORPUS, Format, discover};
use omega_rst::{Rst, RstProjector};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

type Semantic = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

/// One trip: (meaning before, meaning after, the projected text).
fn trip(
    source: &str,
    from: &dyn Embed,
    view: &dyn Project,
    back: &dyn Embed,
) -> (Semantic, Semantic, String) {
    let tree = from.embed(source);
    let projected = view.project(&tree, source);
    let again = back.embed(&projected);
    (tree.semantic(source), again.semantic(&projected), projected)
}

fn documents(format: Format) -> Vec<(PathBuf, String)> {
    documents_in(ALL, format)
}

fn documents_in(sources: &[omega_roundtrip::Source], format: Format) -> Vec<(PathBuf, String)> {
    discover(&root(), sources)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == format)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path, text)
        })
        .collect()
}

#[test]
#[ignore = "survey: prints every document's first difference"]
fn survey() {
    for (label, format) in [("md→rst→md", Format::Markdown), ("rst→md→rst", Format::Rst)] {
        let mut same = 0;
        let docs = documents(format);
        for (path, text) in &docs {
            let (a, b, _) = match format {
                Format::Markdown => trip(text, &Panache::default(), &RstProjector, &Rst),
                _ => trip(text, &Rst, &CommonMark, &Panache::default()),
            };
            if a == b {
                same += 1;
                continue;
            }
            let at = a
                .iter()
                .zip(&b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()));
            println!(
                "{label} {}: node {at}\n  before {:?}\n  after  {:?}",
                path.display(),
                a.get(at),
                b.get(at)
            );
        }
        println!(
            "{label}: {same}/{} documents keep their meaning",
            docs.len()
        );
    }
}

/// Corpus documents whose cross-format trip is known to change their
/// meaning, with the reason at their first difference. Every other corpus
/// document must keep its meaning, and these must still differ, so a fix
/// (or a regression) shows up here. The dogfood documents change too often
/// to list; `survey` covers them.
const KNOWN: &[(&str, &str, &str)] = &[
    (
        "md→rst→md",
        "corpus/md/adversarial/mixed-style-crlf.md",
        "hard line break: rST has none",
    ),
    (
        "md→rst→md",
        "corpus/md/toas/operator-spike-runbook.md",
        "code block language: an rST literal block has none",
    ),
    (
        "md→rst→md",
        "corpus/md/harvested/antigravity-01.md",
        "code block language: an rST literal block has none",
    ),
    (
        "md→rst→md",
        "corpus/md/harvested/antigravity-02.md",
        "code block language: an rST literal block has none",
    ),
    (
        "md→rst→md",
        "corpus/md/harvested/antigravity-03.md",
        "code block language: an rST literal block has none",
    ),
    (
        "md→rst→md",
        "corpus/md/harvested/antigravity-04.md",
        "code block language: an rST literal block has none",
    ),
    (
        "md→rst→md",
        "corpus/md/harvested/antigravity-05.md",
        "code block language: an rST literal block has none",
    ),
    (
        "md→rst→md",
        "corpus/md/harvested/antigravity-06.md",
        "code block language: an rST literal block has none",
    ),
    (
        "md→rst→md",
        "corpus/md/harvested/claude-01.md",
        "code block language: an rST literal block has none",
    ),
];

#[test]
fn corpus_documents_keep_their_meaning_across_formats() {
    let mut problems = Vec::new();
    let mut kept = 0;
    let mut total = 0;
    for (label, format) in [("md→rst→md", Format::Markdown), ("rst→md→rst", Format::Rst)] {
        for (path, text) in documents_in(CORPUS, format) {
            total += 1;
            let (a, b, _) = match format {
                Format::Markdown => trip(&text, &Panache::default(), &RstProjector, &Rst),
                _ => trip(&text, &Rst, &CommonMark, &Panache::default()),
            };
            let name = path.to_string_lossy().replace('\\', "/");
            let known = KNOWN.iter().any(|(l, p, _)| *l == label && *p == name);
            match (a == b, known) {
                (true, false) => kept += 1,
                (false, true) => {}
                (true, true) => problems.push(format!(
                    "{label} {name}: listed as a known mismatch but now keeps its meaning"
                )),
                (false, false) => problems.push(format!("{label} {name}: changed meaning")),
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert_eq!(kept + KNOWN.len(), total);
}

#[test]
fn an_unedited_view_changes_nothing() {
    // GetPut, stateful reading: viewing a document in another format leaves
    // the document itself untouched.
    for (_, text) in documents_in(CORPUS, Format::Rst).into_iter().take(5) {
        let session = omega_core::Session::open(Rst, text.clone());
        let _ = session.view(&CommonMark);
        assert_eq!(session.flush(), text);
        assert_eq!(
            session.view(&RstProjector),
            text,
            "own-format view is the source"
        );
    }
}

#[test]
fn heading_levels_cross_through_rst_as_a_comment() {
    // rST fixes levels by the order styles appear, so a document that starts
    // at ### or skips a level is written with `.. omega:level N` comments,
    // and only where the level is not the depth plus one.
    let markdown = "### A\n\ntext\n\n#### B\n\n## C\n\n# D\n\n## E\n";
    let (before, after, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
    assert_eq!(before, after, "{rst}");
    assert_eq!(rst.matches(".. omega:level").count(), 3, "{rst}");
    assert!(!rst.contains("omega:level 1\n"), "{rst}");
    // A plain document needs no comment.
    let plain = "# A\n\n## B\n\n# C\n";
    let (before, after, rst) = trip(plain, &Panache::default(), &RstProjector, &Rst);
    assert_eq!(before, after);
    assert!(!rst.contains("omega:level"), "{rst}");
}

#[test]
fn emphasis_in_emphasis_stays_emphasis_through_rst() {
    // Found by the spec examples (CommonMark 461, 463): `*_a_*` came back as
    // `**a**`, which is strong.
    for markdown in ["*_a_*\n", "_*a*_\n"] {
        let (before, after, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
        assert_eq!(before, after, "{rst}");
        let back = CommonMark.project(&Rst.embed(&rst), &rst);
        assert_eq!(back, "*_a_*\n");
    }
}

#[test]
fn nested_inline_markup_crosses_through_rst_as_a_carrier() {
    // docutils never nests inline markup, so code in strong, a link in
    // emphasis and code in a link travel as `omega-nest` roles.
    let markdown = "**bold `code` and more**, *see [the page](http://a.b/c)* and [`x`](http://d.e).\n\nPlain **strong** and *em* and [link](http://f.g) stay native.\n";
    let (before, after, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
    assert_eq!(before, after, "{rst}");
    assert_eq!(rst.matches(":omega-nest:").count(), 3, "{rst}");
    assert!(rst.contains("**strong** and *em*"), "{rst}");
    // A document without nesting declares no role.
    let (_, _, rst) = trip("**a** *b*\n", &Panache::default(), &RstProjector, &Rst);
    assert!(!rst.contains("omega-nest"), "{rst}");
}

#[test]
fn an_empty_block_quote_crosses_through_rst_as_a_carrier() {
    // Found by the spec examples (CommonMark 239, 240): the view wrote no
    // lines for a quote with nothing in it, and it vanished.
    for markdown in [
        ">\n",
        "a\n\n>\n\nb\n",
        ">\n\n> b\n",
        "> a\n\n>\n",
        "- >\n",
        "> >\n",
    ] {
        let (before, after, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
        assert_eq!(before, after, "{markdown:?} -> {rst}");
        assert!(rst.contains(".. omega:md:BLOCK_QUOTE"), "{rst}");
        let back = CommonMark.project(&Rst.embed(&rst), &rst);
        assert_eq!(
            back.matches('>').count(),
            markdown.matches('>').count(),
            "{markdown:?} -> {rst} -> {back:?}"
        );
    }
    // A quote with something in it stays indentation.
    let (_, _, rst) = trip("> a\n", &Panache::default(), &RstProjector, &Rst);
    assert!(!rst.contains("omega:md"), "{rst}");
}

#[test]
fn a_link_with_no_destination_crosses_through_rst_as_a_carrier() {
    // Found by the spec examples (CommonMark 484 to 487): `[a]()` came back
    // as the text `a`, and `[]()` as nothing, because rST has no such link.
    let markdown = "[a]() and [](), [*b*]() and [c](/d)\n";
    let (before, after, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
    assert_eq!(before, after, "{rst}");
    assert_eq!(rst.matches(":omega-nest:`").count(), 3, "{rst}");
    assert!(rst.contains("`c </d>`__"), "{rst}");
}

#[test]
fn a_code_span_rst_cannot_hold_crosses_as_a_carrier_and_not_as_text() {
    // Found by the spec examples (CommonMark 17, 121, 138, 330 to 338, 640):
    // a code span ending in a backslash, one with a space at the edge of a
    // line, one of backquotes alone came back as plain text.
    let held_natively = [
        "`a\\`\n",
        "`` a\\`b ``\n",
        "x `foo   bar\nbaz` y\n",
        "x `` a ` `` y\n",
    ];
    for markdown in held_natively {
        let (before, after, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
        assert_eq!(before, after, "{markdown:?} -> {rst}");
        assert!(!rst.contains("omega-nest"), "{markdown:?} -> {rst}");
        assert!(rst.contains("``"), "{rst}");
    }
    let carried = [
        "`` ` ``\n",
        "` `` `\n",
        "``  ``  ``\n",
        "`` a``\n",
        "`foo \nbar`\n",
        "`\u{a0}b\u{a0}`\n",
    ];
    for markdown in carried {
        let (before, after, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
        assert_eq!(before, after, "{markdown:?} -> {rst}");
        assert!(
            rst.contains(":omega-nest:`INLINE <code>"),
            "{markdown:?} -> {rst}"
        );
    }
}
