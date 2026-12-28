//! Law L3 for unedited documents: a document read into Ω, viewed in another
//! format and read back means the same thing (README, "Reading L3: views are
//! references"). Run over every corpus and dogfood document, both directions.

use std::path::{Path, PathBuf};

use omega_core::{Embed, Kind, Project};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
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
const KNOWN: &[(&str, &str, &str)] = &[];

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
fn images_references_and_math_inside_markup_cross_through_rst_as_a_carrier() {
    // Found by the spec examples (CommonMark 517, 533): rST can't nest, and
    // the carrier held no such thing, so a linked badge came back as text.
    for markdown in [
        "[![build](b.svg)](https://ci.example/x)\n",
        "*see ![i](u.png) here*\n",
        "**a [b][r] c**\n\n[r]: /u\n",
        "**note[^1]**\n\n[^1]: x\n",
        "*a $x<y$ b*\n",
        "[**![i](u)**](/v)\n",
        "# [![build](b.svg)](/ci) Title\n",
        "*a <span title=\"q\">`c`</span> & </md>*\n",
    ] {
        for flavor in FLAVORS {
            let (rst, _) = there_and_back(markdown, flavor);
            // Footnotes and dollar math aren't read in every flavor; where
            // the markup holds only text there is nothing to carry. An image
            // that is all of a link has rST's own form (README, "Images").
            if markdown.contains("![") {
                let native = markdown.contains("[![");
                let carried = rst.contains(":omega-nest:`INLINE ");
                assert_eq!(carried, !native, "{rst}");
            }
        }
    }
    let (rst, back) = there_and_back("[![build](b.svg)](/ci)\n", Flavor::Gfm);
    assert_eq!(rst, ".. image:: b.svg\n   :alt: build\n   :target: /ci\n");
    assert_eq!(back, "[![build](b.svg)](/ci)\n");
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
fn a_link_title_crosses_through_rst_as_a_carrier() {
    // Cause 10 of `261205-rst-view-silent-meaning-changes`: rST's hyperlink
    // has no title, so the view dropped it. A titled link takes the carrier,
    // and one without a title stays an rST hyperlink.
    for markdown in [
        "[a](/u \"T\") and [c](/d)\n",
        "[a](</u v> \"a \\\"q\\\" <&>\")\n",
        "[*a*](/u 'T')\n",
        "# A [h](/u \"T\")\n",
        "- [x](/u (T))\n",
    ] {
        for flavor in FLAVORS {
            let (rst, _) = there_and_back(markdown, flavor);
            assert!(rst.contains(":omega-nest:`INLINE <a href="), "{rst}");
            assert!(rst.contains(" title=\""), "{rst}");
        }
    }
    let (_, _, rst) = trip(
        "[a](/u \"T\") and [c](/d)\n",
        &Panache::default(),
        &RstProjector,
        &Rst,
    );
    assert!(rst.contains("`c </d>`__"), "{rst}");
}

#[test]
fn a_tab_in_text_crosses_through_rst_as_a_carrier() {
    // Cause 16 of `261205-rst-view-silent-meaning-changes`: docutils expands
    // a tab wherever it is, so the view's tab came back as spaces
    // (`rst/tab-expanded`). A tab in text now rides the `omega-nest` carrier.
    for markdown in [
        "a\tb\n",
        "100644 blob abc\tREADME.md\n100644 blob def\tsrc/main.rs\n",
        "x\t\ty z\n",
        "*a\tb* and **c\td** and [e\tf](/u)\n",
        "# A\tb\n",
        "- x\ty\n- > p\tq\n",
    ] {
        for flavor in FLAVORS {
            let (rst, _) = there_and_back(markdown, flavor);
            assert!(rst.contains("omega-nest"), "{markdown:?} -> {rst}");
            assert!(rst.contains("<tab/>") || rst.contains('\t'), "{rst}");
        }
    }
    let (_, _, rst) = trip("a\tb\n", &Panache::default(), &RstProjector, &Rst);
    assert!(
        rst.contains("a\\ :omega-nest:`INLINE <tab/>`\\ b"),
        "{rst:?}"
    );
    // A tab the rST text holds natively (code, a literal block) is no carrier.
    let (_, _, rst) = trip("```\n\tx\n```\n", &Panache::default(), &RstProjector, &Rst);
    assert!(!rst.contains("omega-nest"), "{rst:?}");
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
        // A line ending in a span is a space, so one after a space is not
        // at the edge of a line in the value.
        "`foo \nbar`\n",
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

/// The whole trip Markdown → rST view → Markdown view in one flavor: the
/// returned Markdown must mean what the input meant. Returns the rST text and
/// the returned Markdown.
fn there_and_back(markdown: &str, flavor: Flavor) -> (String, String) {
    let reader = Panache::new(flavor);
    let (before, _, rst) = trip(markdown, &reader, &RstProjector, &Rst);
    let back = markdown_view(&rst, flavor);
    let after = reader.embed(&back).semantic(&back);
    assert_eq!(
        after, before,
        "{flavor:?} {markdown:?} -> {rst:?} -> {back:?}"
    );
    (rst, back)
}

fn markdown_view(rst: &str, flavor: Flavor) -> String {
    let tree = Rst.embed(rst);
    match flavor {
        Flavor::CommonMark => CommonMark.project(&tree, rst),
        Flavor::Gfm => Gfm.project(&tree, rst),
        Flavor::Pandoc => Pandoc.project(&tree, rst),
    }
}

const FLAVORS: [Flavor; 3] = [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc];

#[test]
fn an_exclamation_mark_before_a_link_does_not_become_an_image() {
    // Found by the spec examples (CommonMark 593): the text `!` and a link
    // after it were written `![…]`, which is an image.
    for flavor in FLAVORS {
        for markdown in [
            "\\![a](/u)\n",
            "\\![a](/u \"t\")\n",
            "wow\\!![a](/u)\n",
            "\\\\\\![a](/u)\n",
            "*\\![a](/u)*\n",
            "# \\![a](/u)\n",
            "> - wow\\![a](/u)\n",
            "\\![foo]\n\n[foo]: /url\n",
        ] {
            there_and_back(markdown, flavor);
        }
    }
    // Written in rST, where `\ ` separates the mark from what follows. Each of
    // these is spelled as a link or as a carrier link in Markdown.
    for rst in [
        "Wow!\\ `a </u>`__\n",
        "Wow!\\ :ref:`x`\n",
        "Wow!\\ name_\n\n.. _name: http://a.b\n",
        "Wow!\\ [1]_\n\n.. [1] note\n",
        "- Wow!\\ :math:`x`\n",
    ] {
        for flavor in FLAVORS {
            let back = markdown_view(rst, flavor);
            let tree = Panache::new(flavor).embed(&back);
            assert_eq!(
                tree.semantic(&back),
                Rst.embed(rst).semantic(rst),
                "{flavor:?} {rst:?} -> {back:?}"
            );
        }
    }
    // An exclamation mark elsewhere is left as it is.
    let (_, back) = there_and_back("Wow! [a](/u)!\n", Flavor::CommonMark);
    assert_eq!(back, "Wow! [a](/u)!\n");
}

#[test]
fn text_after_a_bracket_form_does_not_join_it() {
    // The neighbours of the case above: text that follows a reference, a link
    // or a code span and would be read as part of it.
    for flavor in FLAVORS {
        there_and_back("[foo]\\(x)\n\n[foo]: /url\n", flavor);
        there_and_back("[foo]\\: x\n\n[foo]: /url\n", flavor);
    }
    for flavor in [Flavor::Gfm, Flavor::Pandoc] {
        there_and_back("[^1]\\: x\n\n[^1]: note\n", flavor);
    }
    // CommonMark spec examples 493 and 494 in the Pandoc flavor, and the
    // attributes only Pandoc reads.
    for markdown in [
        "[a]\\(<b>)\n",
        "[a]\\{.x}\n",
        "[a](/u)\\{.x}\n",
        "`a`\\{.x}\n",
    ] {
        there_and_back(markdown, Flavor::Pandoc);
    }
    // No escape where nothing would join. A label holding a bracket makes no
    // definition for Ω's readers (a wiki-style `[[page]]: note`).
    let (_, back) = there_and_back("- [[page]]: note\n", Flavor::Pandoc);
    assert_eq!(back, "- [[page]]: note\n");
    let (_, back) = there_and_back("`a`{x} and [b](/u): c\n", Flavor::CommonMark);
    assert_eq!(back, "`a`{x} and [b](/u): c\n");
    let (_, back) = there_and_back("see [foo]: it\n\n[foo]: /url\n", Flavor::CommonMark);
    assert!(back.starts_with("see [foo]: it\n"), "{back:?}");
}

#[test]
fn a_heading_ending_in_hashes_keeps_them() {
    // Found by the spec examples (CommonMark 76): the text `foo ###` was
    // written as `# foo ###`, where the hashes are a closing sequence.
    for flavor in FLAVORS {
        there_and_back(
            "### foo \\###\n\n## foo #\\##\n\n# foo \\#\n\n# \\#\n",
            flavor,
        );
        // Pandoc needs no space before a closing sequence.
        there_and_back("# foo#\\#\n", flavor);
    }
    there_and_back("# C\\#\n", Flavor::Pandoc);
    let (_, back) = there_and_back("# C#\n", Flavor::CommonMark);
    assert_eq!(back, "# C#\n");
}

#[test]
fn an_ordered_list_with_an_empty_item_stays_a_list_through_rst() {
    // Found by the spec examples (CommonMark 283): docutils takes `1. a`
    // followed by a bare `2.` for a paragraph, so the rST list is written
    // with blank lines between its items.
    for markdown in [
        "1. a\n2.\n3. b\n",
        "1. a\n2.\n",
        "1.\n2.\n3. c\n",
        "> 1. a\n> 2.\n",
        "- x\n\n  1. a\n  2.\n",
    ] {
        let (rst, _) = there_and_back(markdown, Flavor::CommonMark);
        assert!(!rst.contains("a\n2."), "{rst:?}");
    }
    // A list whose only empty item is the first reads as a list when tight,
    // and so does a bullet list.
    for (markdown, rst_text) in [("1.\n2. b\n", "1.\n2. b\n"), ("- a\n-\n", "- a\n-\n")] {
        let (rst, _) = there_and_back(markdown, Flavor::CommonMark);
        assert_eq!(rst, rst_text);
    }
}

#[test]
fn a_heading_over_several_lines_keeps_its_line_breaks_through_rst() {
    // Found by the spec examples (CommonMark 81, 82, 95): a title is one
    // line in rST, so the view writes the line and a comment that says which
    // spaces were line ends (README, "Heading over several lines in rST").
    // Before, the break became a space, and with markup across it the
    // heading became a paragraph.
    for markdown in [
        "a\nb\n===\n",
        "Foo *bar\nbaz*\n====\n",
        "Foo **bar\nbaz**\n====\n",
        "[bar\nbaz](/u)\n====\n",
        "a\n`x\ny`\nc\n---\n",
    ] {
        let (_, _, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
        assert!(rst.contains(".. omega:title-breaks"), "{rst:?}");
        let tree = Rst.embed(&rst);
        assert_eq!(
            tree.semantic(&rst),
            Panache::default().embed(markdown).semantic(markdown),
            "{markdown:?} -> {rst:?}"
        );
    }
}

#[test]
fn a_hard_break_in_a_paragraph_keeps_its_place_through_rst() {
    // rST has no hard break inside a paragraph, so the view writes plain line
    // ends and a comment that numbers the hard ones (README, "Hard line
    // breaks in rST"). Before, every one came back as a soft line end.
    for markdown in [
        "a\\\nb\n",
        "a  \nb\n",
        "a\\\nb\nc  \nd\ne\n",
        "*a\\\nb* c\n",
        "**a**\\\nb\n",
        "[a](/u)\\\nb\n",
        "x `c` y\\\nz\n",
        "- a\\\n  b\n\n> c\\\n> d\n",
        "1. a\\\n   b\n2. c\\\n   d\n",
        "# t\n\na\\\nb\n",
        "*a*\\\n**b**\n",
    ] {
        let (_, _, rst) = trip(markdown, &Panache::default(), &RstProjector, &Rst);
        assert!(rst.contains(".. omega:hard-breaks"), "{rst:?}");
        let tree = Rst.embed(&rst);
        assert_eq!(
            tree.semantic(&rst),
            Panache::default().embed(markdown).semantic(markdown),
            "{markdown:?} -> {rst:?}"
        );
        tree.check(rst.len()).unwrap();
    }
}

#[test]
fn a_hard_break_next_to_a_carried_line_end_keeps_its_place_through_rst() {
    // In the Pandoc flavor emphasis can end in a line end (a fence line that
    // opens a code span makes one). The view writes that emphasis as a
    // carrier, which escapes the line end, so it is not a line end of the
    // rST text and the comment that numbers a hard break is still written;
    // before, any such carrier dropped it.
    for markdown in [
        "In **a**, x.\n- The preview and ended with:  \n  ```yaml\n  - Identified `t`.",
        "a *b\n* c  \nd\n",
    ] {
        let flavor = Panache::new(Flavor::Pandoc);
        let (before, after, rst) = trip(markdown, &flavor, &RstProjector, &Rst);
        assert!(rst.contains(".. omega:hard-breaks"), "{rst:?}");
        assert_eq!(before, after, "{rst:?}");
    }
}

#[test]
fn space_at_the_inner_edge_of_emphasis_crosses_through_rst_as_a_carrier() {
    // The Pandoc flavor reads `*x * y` as emphasis holding `x ` (so does
    // `pandoc`), but rST markup can't begin or end with whitespace. The view
    // moved the space outside the markup, or dropped it at a paragraph's
    // end; now the span is a carrier (README, "Space at the inner edge of
    // emphasis in rST").
    for markdown in [
        "a *x * y\n",
        "**(a or {}), **b\n",
        "**z **\n",
        "# t *a *\n",
        "- *a * b\n",
    ] {
        let (rst, _) = there_and_back(markdown, Flavor::Pandoc);
        assert!(rst.contains("omega-nest"), "{markdown:?} -> {rst:?}");
    }
}

#[test]
fn spaces_after_a_hard_break_are_not_text() {
    // CommonMark spec 636 and 637: the next line's leading spaces are
    // ignored, as after a soft break. The reader kept them, and rST, which
    // can't hold them, trimmed them.
    for flavor in FLAVORS {
        for markdown in ["foo\\\n     bar\n", "foo  \n     bar\n", "*foo\\\n  bar*\n"] {
            let tree = Panache::new(flavor).embed(markdown);
            assert!(
                tree.semantic(markdown)
                    .iter()
                    .all(|(_, _, a)| !a.get("value").is_some_and(|v| v.starts_with(' '))),
                "{flavor:?} {markdown:?}"
            );
            there_and_back(markdown, flavor);
        }
    }
}

#[test]
fn a_hard_break_in_a_heading_keeps_its_place_through_rst() {
    // The title-breaks comment names a hard break by its position and an `h`
    // (README, "Heading over several lines in rST").
    // (Pandoc has no heading over several lines.)
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        for markdown in [
            "a\\\nb\n===\n",
            "a  \nb\n---\n",
            "x\\\ny c\nz\n===\n",
            "*e\\\nf* `c\nd` g\\\nh\n===\n",
            "a\\\nb \\* c\n===\n",
        ] {
            let (rst, _) = there_and_back(markdown, flavor);
            assert!(rst.contains("title-breaks"), "{markdown:?} -> {rst:?}");
        }
    }
}

#[test]
fn an_edited_hard_break_comment_ignores_a_line_end_that_is_not_there() {
    let rst = ".. omega:hard-breaks 0 5\n\nab\ncd\n";
    let tree = Rst.embed(rst);
    let kinds: Vec<Kind> = tree
        .preorder()
        .iter()
        .map(|&id| tree.node(id).kind.clone())
        .collect();
    assert_eq!(kinds.iter().filter(|k| **k == Kind::HardBreak).count(), 1);
    tree.check(rst.len()).unwrap();
}

#[test]
fn an_edited_title_ignores_a_break_that_no_longer_names_a_space() {
    let rst = ".. omega:title-breaks 1 2\n\nab\n==\n";
    let tree = Rst.embed(rst);
    let plain = Rst.embed("ab\n==\n");
    assert_eq!(tree.semantic(rst), plain.semantic("ab\n==\n"));
}

#[test]
fn a_link_with_no_text_crosses_through_rst_natively() {
    // Found by the spec examples (CommonMark 484): `[](./t.md)` came back
    // with the address as its text. docutils reads `` `\ <./t.md>`__ `` as a
    // link with no text.
    for flavor in FLAVORS {
        let (rst, _) = there_and_back("[](./t.md) and [](http://a.b)\n", flavor);
        assert!(rst.contains("`\\ <./t.md>`__"), "{rst:?}");
        assert!(!rst.contains("omega"), "{rst:?}");
    }
    // `<uri>` alone still shows the address.
    let rst = "`<./t.md>`__\n";
    assert_eq!(markdown_view(rst, Flavor::CommonMark), "[./t.md](./t.md)\n");
}

#[test]
fn an_rst_role_carried_to_markdown_is_read_back_in_every_flavor() {
    // GFM reads `:ref:` as an emoji shortcode, so the carrier link was taken
    // for an ordinary link and the role was gone on the way back.
    for rst in [
        "a :ref:`x` and :class:`Foo`\n",
        ":x:`a:smile:b` :py:func:`f`\n",
    ] {
        for flavor in FLAVORS {
            let back = markdown_view(rst, flavor);
            let tree = Panache::new(flavor).embed(&back);
            assert_eq!(
                tree.semantic(&back),
                Rst.embed(rst).semantic(rst),
                "{flavor:?} {rst:?} -> {back:?}"
            );
        }
    }
}

/// Markdown → rST → Markdown keeps the meaning in `flavor`; returns the rST.
fn keeps_meaning_through_rst(markdown: &str, flavor: Flavor) -> String {
    let (rst, back) = there_and_back(markdown, flavor);
    let read = Panache::new(flavor);
    assert_eq!(
        read.embed(&back).semantic(&back),
        read.embed(markdown).semantic(markdown),
        "{flavor:?} {markdown:?} -> {rst:?} -> {back:?}"
    );
    rst
}

#[test]
fn a_block_quote_is_not_taken_by_the_role_declaration() {
    // Found over harvested documents. The view declares its roles at the top,
    // and an indented quote right after was the directive's content: docutils
    // reports "no content permitted", and the quote came back as a comment.
    for markdown in [
        "> <i>q</i>\n",
        "> q\n\n<i>a</i>\n",
        "> `a` **`b`**\n\ntext\n",
        "> > <i>q</i>\n",
    ] {
        for flavor in FLAVORS {
            let rst = keeps_meaning_through_rst(markdown, flavor);
            let after_roles = RstProjector.declarations(&rst).1;
            // The separator goes with the declarations: a write through a
            // view puts the quote alone in place.
            assert!(after_roles.starts_with("    "), "{rst:?}");
            assert!(rst.contains("\n\n..\n\n    "), "{rst:?}");
        }
    }
}

#[test]
fn text_beginning_like_a_role_does_not_join_a_carried_role() {
    // Found over harvested documents (tracebacks: `<stdin>:1: …`). rST reads
    // `:a:`x`:b:` as one text with two roles, which docutils reports.
    for markdown in [
        "<i>:1: x\n",
        "File <stdin>:12: y\n",
        "<i>:a.b:c\n",
        "*<i>:1:*\n",
    ] {
        for flavor in FLAVORS {
            keeps_meaning_through_rst(markdown, flavor);
        }
    }
    keeps_meaning_through_rst("$x$:b: y\n", Flavor::Pandoc);
    // An rST default role's text, followed by the same.
    let rst = "`a`\\ :b: c\n";
    let tree = Rst.embed(rst);
    let view = RstProjector.project(&tree, rst);
    assert_eq!(
        Rst.embed(&view).semantic(&view),
        tree.semantic(rst),
        "{view:?}"
    );
    // A colon that begins no role stays as it was.
    let (rst, _) = there_and_back("<i>: x and <i>:b c\n", Flavor::CommonMark);
    assert!(!rst.contains("\\ :"), "{rst:?}");
}

#[test]
fn text_a_flavor_would_read_as_its_own_markup_is_escaped() {
    // Found over docutils' own documents: `:name:` in text came back as an
    // emoji from the GFM view, and `@name` as a citation from the Pandoc one.
    for rst in [
        "a :a: b\n",
        "\":a:\" and ::b::\n",
        "std::vector::x at 10:30: now\n",
        "see @name, \"@x\", -@y and @@z\n",
        "@{a b} and *x*\\ @y\n",
    ] {
        for flavor in FLAVORS {
            let back = markdown_view(rst, flavor);
            assert_eq!(
                Panache::new(flavor).embed(&back).semantic(&back),
                Rst.embed(rst).semantic(rst),
                "{flavor:?} {rst:?} -> {back:?}"
            );
        }
    }
    // No backslash where the flavor reads plain text anyway.
    for flavor in FLAVORS {
        let rst = "a:b:c at 10:30:00, x.@y\n";
        assert_eq!(markdown_view(rst, flavor), rst, "{flavor:?}");
    }
    // Nor in a flavor that has no such markup.
    let rst = "a :a: @b\n";
    assert_eq!(markdown_view(rst, Flavor::CommonMark), rst);
}

#[test]
fn nested_emphasis_is_respelled_where_one_delimiter_would_be_misread() {
    // Found over real documents: the view wrote `*` for the outer and the
    // inner emphasis alike, and the runs paired otherwise on the way back.
    for markdown in [
        "_(_a_)_\n",
        "__,__a____\n",
        "_a _a_._\n",
        "_*a*\\b_\n",
        "_____<_>______\n",
        "x _(_a_)_ y, _(_b_)_ z\n",
        "# _(_a_)_\n",
        "> - [_(_a_)_](/u)\n",
        "_*a*\\b_ and plain *c*\n",
        // Two side by side: their delimiters make one run.
        "*)*_a_\n",
        "_*)*_a__\n",
    ] {
        for flavor in FLAVORS {
            keeps_meaning_through_rst(markdown, flavor);
        }
    }
    // Pandoc reads this one otherwise (a space inside emphasis, a known
    // mismatch), so it is a case for the other two.
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        keeps_meaning_through_rst("_a _|___\n", flavor);
    }
    // Inside a word `_` neither opens nor closes, so there the outer one takes
    // the underscores.
    keeps_meaning_through_rst("_a*,*_\n", Flavor::Pandoc);
    // A spelling the flavor already reads right stays as it was.
    let (_, back) = there_and_back("**a *b* c** and *d **e** f*\n", Flavor::Pandoc);
    assert_eq!(back, "**a *b* c** and *d **e** f*\n");
    let (_, back) = there_and_back("_(_a_)_\n", Flavor::CommonMark);
    assert_eq!(back, "*(*a*)*\n");
}

#[test]
fn a_code_span_over_lines_does_not_open_a_fence() {
    // Found over real documents (Pandoc): the delimiter, one longer than the
    // longest run in the code, began a line with three backquotes.
    for markdown in [
        ":\n ````\n``\n````\n",
        "````\n``\n````\n",
        "a ```` b\n`` ```` c\n",
        "- ````\n  ``\n  ````\n",
    ] {
        keeps_meaning_through_rst(markdown, Flavor::Pandoc);
    }
    // A span on one line keeps the longer delimiter.
    let (_, back) = there_and_back("```` `` ````\n", Flavor::Pandoc);
    assert_eq!(back, "``` `` ```\n");
}

#[test]
fn a_continuation_line_of_an_inline_does_not_open_a_block() {
    // Found over real documents (an indented caret line of a traceback): the
    // text of a strikethrough over several lines is kept without the lines'
    // indentation, and a line of tildes then opened a fence.
    for markdown in [
        "~~**a**\n    ~~~\n",
        "~~a\n    ~~~^^^\nb\n",
        "> - ~~**a**\n>     ~~~\n",
    ] {
        for flavor in [Flavor::Gfm, Flavor::Pandoc] {
            keeps_meaning_through_rst(markdown, flavor);
        }
    }
}

#[test]
fn text_pandoc_would_take_for_a_list_marker_is_escaped() {
    // Pandoc numbers lists with letters, Roman numerals and parentheses too,
    // and the view wrote such text bare.
    for marker in [
        "(1)", "(a)", "a)", "a.", "A)", "(A)", "i.", "iv)", "mix.", "(@)", "@)",
    ] {
        let delimiter = marker.len() - 1;
        let text = if marker.starts_with('(') {
            format!("\\{marker}")
        } else {
            format!("{}\\{}", &marker[..delimiter], &marker[delimiter..])
        };
        for markdown in [
            format!("{text} b\n"),
            format!("- {text} b\n"),
            format!("- x\n  {text} b\n"),
            format!("> {text}\n"),
        ] {
            keeps_meaning_through_rst(&markdown, Flavor::Pandoc);
        }
    }
    for markdown in [
        "\\(#) b\n",
        "#\\) b\n",
        "x\n\n\\: b\n",
        "x\n\\: b\n",
        "A\\.  b\n",
    ] {
        keeps_meaning_through_rst(markdown, Flavor::Pandoc);
    }
    // No backslash where Pandoc reads text, nor in a flavor without such lists.
    for plain in [
        "x\na) b\n",
        "A. Smith\n",
        "did. so\n",
        "(see) this\n",
        "a.b\n",
        ":a\n",
    ] {
        let (_, back) = there_and_back(plain, Flavor::Pandoc);
        assert_eq!(back, plain);
    }
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        let (_, back) = there_and_back("a) b\n\n(1) c\n", flavor);
        assert_eq!(back, "a) b\n\n(1) c\n");
    }
}

#[test]
fn a_bare_url_after_an_escape_reads_as_github_reads_it() {
    // cmark-gfm takes the backslash before the closing quote into the address;
    // Ω read no link there, and the view's plain quotes then made one.
    let markdown = "a \\\"http://x.test\\\" b\n";
    let doc = Panache::new(Flavor::Gfm).embed(markdown);
    let links: Vec<_> = doc
        .semantic(markdown)
        .into_iter()
        .filter(|(_, kind, _)| *kind == Kind::Link)
        .map(|(_, _, attrs)| attrs["target"].clone())
        .collect();
    assert_eq!(links, ["http://x.test\\"]);
    for markdown in [
        markdown,
        "see http://x.test\\\nnext\n",
        "{\\\"u\\\":\\\"http://x.test/p\\\",\\\"v\\\":1}\n",
        "http://x.test\\\n",
    ] {
        keeps_meaning_through_rst(markdown, Flavor::Gfm);
    }
}

#[test]
fn gfm_links_the_bare_schemes_cmark_gfm_links() {
    let targets = |markdown: &str| -> Vec<String> {
        Panache::new(Flavor::Gfm)
            .embed(markdown)
            .semantic(markdown)
            .into_iter()
            .filter(|(_, kind, _)| *kind == Kind::Link)
            .map(|(_, _, attrs)| attrs["target"].clone())
            .collect()
    };
    for text in [
        "tag:x.test data:x doi:10.1/x tel:123 urn:a:b javascript:alert\n",
        "ssh://x.test file:///etc/x git+ssh://x.test http:x\n",
        "mailto:abc mailto:a@x MAILTO:a@x.test\n",
    ] {
        assert_eq!(targets(text), Vec::<String>::new(), "{text:?}");
        keeps_meaning_through_rst(text, Flavor::Gfm);
        let (_, back) = there_and_back(text, Flavor::Gfm);
        assert_eq!(back, text);
    }
    let linked = "HTTP://x.test ftp://x.test mailto:a@x.test. xmpp:a@x.test/r\n";
    assert_eq!(
        targets(linked),
        [
            "HTTP://x.test",
            "ftp://x.test",
            "mailto:a@x.test",
            "xmpp:a@x.test/r"
        ]
    );
    keeps_meaning_through_rst(linked, Flavor::Gfm);
    keeps_meaning_through_rst("mailto\\:a@x.test and xmpp\\:a@x.test\n", Flavor::Gfm);
}

#[test]
fn a_block_without_a_final_newline_keeps_its_meaning() {
    // The view ends its last line, which the block's raw text then held and
    // the source's did not.
    for markdown in [
        "<!-- c -->",
        "a\n\n<div>\nb\n</div>",
        "> <!-- c -->",
        "- <!-- c -->",
        "| a |\n|---|\n| b |",
        "a\r\n\r\n<!-- c -->",
    ] {
        for flavor in [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc] {
            keeps_meaning_through_rst(markdown, flavor);
        }
    }
}

#[test]
fn a_link_over_lines_in_a_container_leaves_the_container_out() {
    // The quote's `>` and a list item's indentation were part of the title and
    // of the destination.
    let attr = |markdown: &str, flavor, key: &str| {
        let doc = Panache::new(flavor).embed(markdown);
        doc.semantic(markdown)
            .into_iter()
            .find(|(_, kind, _)| *kind == Kind::Link)
            .map(|(_, _, attrs)| attrs[key].clone())
            .unwrap()
    };
    for flavor in [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc] {
        for markdown in ["> [a](/u \"t\n> v\")\n", "- [a](/u \"t\n  v\")\n"] {
            assert_eq!(attr(markdown, flavor, "title"), "t\nv", "{markdown:?}");
        }
    }
    for markdown in ["> [a](b\n> yz)\n", "- [a](b\n  yz)\n"] {
        assert_eq!(
            attr(markdown, Flavor::Pandoc, "target"),
            "b\nyz",
            "{markdown:?}"
        );
    }
    // These cross in a carrier, which holds the destination's line break (a
    // plain link's is still lost, cause 19).
    for markdown in [
        "1. **[a](b\n   yz)**\n",
        "- [`a`](b\nyz)\n",
        "> *[a](b\n> yz)*\n",
    ] {
        assert_eq!(
            attr(markdown, Flavor::Pandoc, "target"),
            "b\nyz",
            "{markdown:?}"
        );
        keeps_meaning_through_rst(markdown, Flavor::Pandoc);
    }
}

#[test]
fn a_url_that_is_text_stays_text_in_the_gfm_view() {
    // GitHub links no address after an open `[`, and the view escapes that
    // bracket, so a bare address after it was linked on the way back.
    for markdown in [
        "[http://x.test]\n",
        "see [ http://x.test ] now\n",
        "[{\"a\":\"http://x.test\"}]\n",
        "http\\://x.test and ssh\\://x.test\n",
    ] {
        for flavor in FLAVORS {
            keeps_meaning_through_rst(markdown, flavor);
        }
    }
    let (_, back) = there_and_back("[see http://x.test](/u)\n", Flavor::Gfm);
    assert_eq!(back, "[see http://x.test](/u)\n");
}

#[test]
fn a_pandoc_lettered_list_stays_lettered_through_rst() {
    // Pandoc numbers lists in letters and Roman numerals; Ω read them as
    // bullets, and the rST view wrote bullets.
    for (markdown, rst_marker) in [
        ("a.  x\nb.  y\n", "a. x\nb. y"),
        ("A)  x\nB)  y\n", "A. x\nB. y"),
        ("(c) x\n(d) y\n", "c. x\nd. y"),
        ("ii. x\niii. y\n", "ii. x\niii. y"),
        ("I.  x\nII. y\n", "I. x\nII. y"),
        ("#. x\n#. y\n", "1. x\n2. y"),
        ("(3) x\n(4) y\n", "3. x\n4. y"),
    ] {
        let rst = keeps_meaning_through_rst(markdown, Flavor::Pandoc);
        assert!(rst.contains(rst_marker), "{markdown:?} -> {rst:?}");
        assert!(!rst.contains("- x"), "{markdown:?} -> {rst:?}");
    }
    // Back in Markdown the Pandoc view writes the native markers; the
    // flavors without such lists get an annotation over decimal ones.
    let (_, back) = there_and_back("(c) x\n(d) y\n", Flavor::Pandoc);
    assert_eq!(back, "c. x\nd. y\n");
    let rst = "c. x\nd. y\n";
    assert_eq!(
        markdown_view(rst, Flavor::CommonMark),
        "<!-- omega:enumtype loweralpha -->\n\n3. x\n4. y\n"
    );
}

#[test]
fn the_pandoc_view_numbers_every_list_the_way_it_reads_back() {
    // Every kind from every start, with the markers where Pandoc would read
    // the list differently (a lone `v` is a letter, `i` is a numeral, a
    // capital with a period needs two spaces) falling back to the annotation.
    // One item each: the parser ends a list that starts on a letter that is
    // also a numeral (`v.`, then `w.`) at its second item, which Pandoc does
    // not (`tasks/open/261208-pandoc-fancy-lists-read-as-bullets.md`).
    let pandoc = Panache::new(Flavor::Pandoc);
    for kind in ["loweralpha", "upperalpha", "lowerroman", "upperroman"] {
        for start in [1, 2, 4, 5, 9, 10, 22, 26, 27, 50, 100, 1000, 4998] {
            let source = format!("<!-- omega:enumtype {kind} -->\n\n{start}. x\n");
            let tree = pandoc.embed(&source);
            let view = Pandoc.project(&tree, &source);
            let again = pandoc.embed(&view);
            assert_eq!(
                again.semantic(&view),
                tree.semantic(&source),
                "{kind} {start}: {view:?}"
            );
        }
    }
}

#[test]
fn an_indented_html_comment_stays_inline_through_rst() {
    // Found over harvested documents (`tasks/open/261205`). Pandoc reads a
    // comment, or another `<!` or `<?` construct, at the start of a line as
    // a block, and with a space before it as inline HTML in a paragraph. The
    // rST view holds the node alone in its paragraph, and the Markdown view
    // wrote it flush left, which reads as a block. One space of the first
    // line is trivia that rST does not hold, and the Markdown view picks it
    // again where the flush spelling reads differently.
    for markdown in [
        " <!-- c -->\n",
        "   <!-- c --> tail\n",
        " <?php x ?>\n",
        "> <!-- c -->\n",
        "- <!-- c -->\n",
    ] {
        let flavor = Flavor::Pandoc;
        let (_, back) = there_and_back(markdown, flavor);
        let read = Panache::new(flavor);
        assert_eq!(
            read.embed(&back).semantic(&back),
            read.embed(markdown).semantic(markdown),
            "{markdown:?} -> {back:?}"
        );
    }
}

#[test]
fn a_hard_break_in_emphasis_with_raw_html_keeps_both_through_rst() {
    // Found over harvested documents (`tasks/open/261205`): pytest output with
    // `*` pairing a hard break and `<locals>` inside one emphasis. The rST
    // view flattened the emphasis to text, so the inline HTML became text.
    // The `omega-nest` carrier now holds a hard break (`<br/>`), so such an
    // emphasis travels in it; emphasis holding only text and a hard break is
    // still plain rST emphasis with the hard-breaks comment.
    for flavor in [Flavor::Pandoc] {
        for markdown in [
            "*a  \nb <i> c*\n",
            "*a  \nb <i> c*\nd\n",
            "**a\\\n`x` <i>**\n",
        ] {
            let rst = keeps_meaning_through_rst(markdown, flavor);
            assert!(rst.contains("omega-nest"), "{markdown:?} -> {rst:?}");
        }
        let rst = keeps_meaning_through_rst("*a  \nb*\n", flavor);
        assert!(!rst.contains("omega-nest"), "{rst:?}");
    }
}

#[test]
fn an_rst_literal_over_lines_crosses_markdown_as_a_carrier() {
    // A code span reads a line ending as a space (CommonMark), and an rST
    // inline literal keeps its own, so a wrapped literal is carried
    // (`tasks/closed/261217-code-span-line-break.md`).
    let rst = "A ``wrapped\nliteral`` here.\n";
    let (before, after, markdown) = trip(rst, &Rst, &CommonMark, &Panache::default());
    assert_eq!(before, after, "{markdown}");
    assert!(markdown.contains("(omega64:code:INLINE)"), "{markdown}");
    // One on one line is a code span.
    let (_, _, markdown) = trip(
        "A ``literal`` here.\n",
        &Rst,
        &CommonMark,
        &Panache::default(),
    );
    assert_eq!(markdown, "A `literal` here.\n");
}
