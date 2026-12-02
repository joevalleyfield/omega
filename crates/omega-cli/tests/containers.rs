//! A carried construct inside containers (task
//! `261130-carried-text-in-containers`): its text is the same wherever its
//! carrier sits.
//!
//! The corpus has too few carried constructs of several lines inside
//! containers to show this, so the documents here are generated: each
//! construct inside each container, with LF and CRLF line endings, through
//! `F → G → F`. Meaning is `Tree::semantic`, which includes every carried
//! text, and it is compared with the source's at `G` and again at `F`.
//!
//! Comparing readings isn't enough: where the front end reading `F` drops
//! indentation itself, `G` and `F` agree with the wrong text. So the carried
//! texts of a construct in a container must also be those it has at the top
//! level, where no container takes anything off its lines.

use omega_core::{Embed, Kind, Project};
use omega_md::{CommonMark, Flavor, Panache};
use omega_rst::{Rst, RstProjector};

/// Constructs that Markdown carries from rST, each with indentation of its
/// own on some line.
const RST: &[(&str, &str)] = &[
    ("image", ".. image:: gnu.png\n   :width: 40"),
    ("image-deep", ".. image:: gnu.png\n        :width: 40"),
    (
        "code",
        ".. code-block:: python\n\n   def f():\n       return 1\n\n   print(f())",
    ),
    ("code-narrow", ".. code-block:: python\n\n x = 1\n  y = 2"),
    ("note", ".. note::\n\n   Body.\n\n      Quoted in note."),
    ("comment", ".. a comment\n   second\n       third"),
    ("bare-comment", "..\n   bare comment\n     more"),
    ("substitution", ".. |x| replace::\n   long text\n     more"),
    (
        "footnote",
        ".. [1] A footnote\n   continued\n\n      deeper",
    ),
    ("target", ".. _here:\n   http://example.com/\n   more"),
    ("grid-table", "+---+---+\n| a | b |\n|   | c |\n+---+---+"),
    (
        "simple-table",
        "=====  =====\na      b\n=====  =====\n1      2\n=====  =====",
    ),
    ("field-list", ":name: value\n   continued\n     deeper"),
    (
        "option-list",
        "-a   all of it\n-b   other\n       continued",
    ),
    ("doctest", ">>> if x:\n...     y()\n    out"),
    ("line-block", "| one\n|    two\n  three"),
    ("definition-list", "term\n    definition\n\n        quoted"),
    ("tabs", ".. note::\n\n   a\tb\n\n   \tindented by a tab"),
    (
        "blank-with-spaces",
        ".. code-block:: c\n\n   a\n      \n       b",
    ),
    (
        "role-two-lines",
        "Text :ref:`a\nlong name` and |a\nsubstitution| here.",
    ),
    // `-->` and a setext underline make the Markdown carrier use base64.
    ("comment-end", ".. note::\n\n   x --> y\n      z"),
    ("underline", ".. note::\n\n   T\n   ===\n      z"),
];

/// Constructs that rST carries from Markdown. Reference definitions aren't
/// here: the parser reads one with a second line differently inside
/// containers (a paragraph, or a code block after the definition), before
/// anything is carried.
const MD: &[(&str, &str)] = &[
    ("html", "<div>\n    <p>x</p>\n  </div>"),
    ("html-comment", "<!-- a\n      b\n  c -->"),
    ("pre", "<pre>\n  a\n\n      b\n</pre>"),
    ("html-tab", "<div>\n\t<p>x</p>\n \t</div>"),
    ("pre-blank-spaces", "<pre>\na\n   \n    b\n</pre>"),
    ("inline-html", "Text <span\nclass=\"x\">in</span> here."),
];

/// `text` with `spaces` before each line that isn't empty, and `first`
/// before its first line instead, if given.
fn indent(text: &str, spaces: usize, first: Option<&str>) -> String {
    let pad = " ".repeat(spaces);
    text.split('\n')
        .enumerate()
        .map(|(i, line)| match first {
            Some(first) if i == 0 => format!("{first}{line}"),
            _ if line.is_empty() => line.to_owned(),
            _ => format!("{pad}{line}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn rst_containers(body: &str) -> Vec<(&'static str, String)> {
    let item = |body: &str| indent(body, 2, Some("- "));
    let after = |head: &str, body: &str, by: usize| format!("{head}\n\n{}", indent(body, by, None));
    vec![
        ("top", body.to_owned()),
        ("quote1", indent(body, 1, None)),
        ("quote2", indent(body, 2, None)),
        ("quote3", indent(body, 3, None)),
        ("quote4", indent(body, 4, None)),
        ("quote8", indent(body, 8, None)),
        ("item", item(body)),
        ("item-later", after("- item", body, 2)),
        ("enumerated", indent(body, 3, Some("1. "))),
        ("enumerated-10", indent(body, 4, Some("10. "))),
        ("nested", after("- a", &after("- b", body, 2), 2)),
        (
            "nested-3",
            after("- a", &after("- b", &after("- c", body, 2), 2), 2),
        ),
        ("item-in-quote", indent(&item(body), 3, None)),
        (
            "later-in-item-in-quote",
            indent(&after("- item\n\n  more", body, 2), 3, None),
        ),
        ("quote-in-item", after("- item", &indent(body, 3, None), 2)),
        ("quote-in-quote", indent(&after("Outer.", body, 3), 3, None)),
        ("later-in-quote", indent(&after("First.", body, 0), 3, None)),
        ("definition", format!("term\n{}", indent(body, 4, None))),
    ]
}

fn md_containers(body: &str) -> Vec<(&'static str, String)> {
    let quote = |body: &str, marker: &str| {
        body.split('\n')
            .map(|line| {
                if line.is_empty() {
                    ">".to_owned()
                } else if marker == ">" && line.starts_with(' ') {
                    // `>` takes one space after it as its own.
                    format!("> {line}")
                } else {
                    format!("{marker}{line}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let q = |body: &str| quote(body, "> ");
    let item = |body: &str| indent(body, 2, Some("- "));
    let after = |head: &str, body: &str| format!("{head}\n\n{}", indent(body, 2, None));
    vec![
        ("top", body.to_owned()),
        ("indented-2", indent(body, 2, None)),
        ("indented-3", indent(body, 3, None)),
        ("quote", q(body)),
        ("quote-no-space", quote(body, ">")),
        ("quote-wide", quote(body, ">   ")),
        ("item", item(body)),
        ("item-later", after("- item", body)),
        ("enumerated-10", indent(body, 4, Some("10. "))),
        ("nested", after("- a", &after("- b", body))),
        ("item-in-quote", q(&item(body))),
        (
            "later-in-item-in-quote",
            q(&after("- item\n\n  more", body)),
        ),
        ("later-item-in-quote", q(&after("- item", body))),
        ("quote-in-item", after("- item", &q(body))),
        ("quote-on-marker-line", item(&q(body))),
        ("quote-in-quote", q(&q(body))),
        ("later-in-quote", q(&format!("First.\n\n{body}"))),
    ]
}

/// Why a case still changes meaning, if it is known to, at the top level as
/// much as in a container. Each must still differ, so that a fix or a new
/// failure shows here.
fn known(construct: &str, eol: &str) -> Option<&'static str> {
    (construct == "inline-html" && eol == "\r\n").then_some(
        "the Markdown projector writes a paragraph line by line, which drops \
         the CR of a CRLF inside carried inline text",
    )
}

/// Where `source`'s meaning is lost going `F → G → F`, if it is.
fn lost(
    source: &str,
    from: &dyn Embed,
    view: &dyn Project,
    to: &dyn Embed,
    back: &dyn Project,
) -> Option<String> {
    let tree = from.embed(source);
    let wanted = tree.semantic(source);
    let g = view.project(&tree, source);
    let g_tree = to.embed(&g);
    let at_g = g_tree.semantic(&g);
    let f = back.project(&g_tree, &g);
    let at_f = from.embed(&f).semantic(&f);
    for (stage, got) in [("G", at_g), ("F", at_f)] {
        if got != wanted {
            let at = wanted
                .iter()
                .zip(&got)
                .position(|(a, b)| a != b)
                .unwrap_or(wanted.len().min(got.len()));
            return Some(format!(
                "at {stage}: wanted {:?}, got {:?}\n--- F\n{source:?}\n--- G\n{g:?}\n--- F again\n{f:?}",
                wanted.get(at),
                got.get(at),
            ));
        }
    }
    None
}

/// The texts of the opaque nodes in `source`, line endings made `\n` and the
/// final one dropped.
fn carried_texts(source: &str, from: &dyn Embed) -> Vec<String> {
    let tree = from.embed(source);
    tree.preorder()
        .into_iter()
        .filter(|&id| matches!(tree.node(id).kind, Kind::Opaque { .. }))
        .map(|id| {
            let raw = tree.raw(id, source).replace("\r\n", "\n");
            raw.strip_suffix('\n').unwrap_or(&raw).to_owned()
        })
        .collect()
}

fn matrix(
    direction: &str,
    from: &dyn Embed,
    view: &dyn Project,
    to: &dyn Embed,
    back: &dyn Project,
    constructs: &[(&str, &str)],
    containers: fn(&str) -> Vec<(&'static str, String)>,
) {
    let mut problems = Vec::new();
    let mut known_seen = 0;
    let mut documents = 0;
    for (construct, body) in constructs {
        let wrap = |wrapped: &str, eol: &str| {
            format!("Intro.\n\n{wrapped}\n\nAfter.\n").replace('\n', eol)
        };
        let top = carried_texts(&wrap(body, "\n"), from);
        assert!(!top.is_empty(), "{construct}: nothing is carried");
        for (container, wrapped) in containers(body) {
            let name = format!("{direction} {construct} {container}");
            for eol in ["\n", "\r\n"] {
                let source = wrap(&wrapped, eol);
                documents += 1;
                let mut how = lost(&source, from, view, to, back);
                // An rST definition list is itself carried, so what it holds
                // isn't a node of its own.
                let texts = carried_texts(&source, from);
                // A tab is as wide as the column it is at, so a text that
                // holds one is read at the column of its container (task
                // `261201-rst-tab-width-after-respelling`; the meaning is
                // still checked by `lost`).
                let tabbed = body.contains('\t');
                if how.is_none() && container != "definition" && !tabbed && texts != top {
                    how = Some(format!(
                        "carried {texts:?}, at the top level {top:?}\n--- F\n{source:?}"
                    ));
                }
                match (how, known(construct, eol).is_some()) {
                    (Some(how), false) => problems.push(format!("{name} {eol:?} {how}")),
                    (Some(_), true) => known_seen += 1,
                    (None, true) => problems.push(format!(
                        "{name} {eol:?}: listed as known but keeps its meaning"
                    )),
                    (None, false) => {}
                }
            }
        }
    }
    println!("{direction}: {documents} documents, {known_seen} known mismatches");
    assert!(
        problems.is_empty(),
        "{} cases\n{}",
        problems.len(),
        problems
            .iter()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n\n")
    );
}

#[test]
fn rst_constructs_in_containers_keep_their_text_through_markdown() {
    // The Pandoc flavor isn't here: its parser reads a carrier on a list
    // marker's line as a paragraph when the raw text has a blank line (the
    // task records it).
    for flavor in [Flavor::CommonMark, Flavor::Gfm].map(Panache::new) {
        let view: &dyn Project = &CommonMark;
        matrix(
            "rst→md→rst",
            &Rst,
            view,
            &flavor,
            &RstProjector,
            RST,
            rst_containers,
        );
    }
}

#[test]
fn markdown_constructs_in_containers_keep_their_text_through_rst() {
    let md = Panache::default();
    matrix(
        "md→rst→md",
        &md,
        &RstProjector,
        &Rst,
        &CommonMark,
        MD,
        md_containers,
    );
}

/// Still wrong, and not ours to decode: in a block quote two lists deep, the
/// parser ends an HTML block after its first line, so a block carrier there
/// isn't read at all. cmark-gfm reads the same text as one HTML block holding
/// the carrier whole. When the parser is fixed this fails, and the container
/// belongs in the matrices above.
#[test]
fn a_quote_two_lists_deep_is_still_misread_by_the_parser() {
    let source = "- a\n\n  - b\n\n    > <!-- omega:rst COMMENT\n    > .. x\n    > -->\n";
    assert_ne!(carried_texts(source, &Panache::default()), [".. x"]);
}

/// Carriers a person or another tool might write, whose quote markers and
/// indentation aren't the projector's. LF only: a carrier whose header line
/// ends in CRLF isn't read as a carrier, wherever it is.
#[test]
fn hand_written_carriers_in_containers_give_the_text_a_markdown_reader_sees() {
    let cases = [
        ("quote", "> <!-- omega:rst X\n> a\n>    b\n> -->\n"),
        (
            "no space after some markers",
            "> <!-- omega:rst X\n>a\n>    b\n>-->\n",
        ),
        (
            "comment indented in a quote",
            ">  <!-- omega:rst X\n>  a\n>     b\n>  -->\n",
        ),
        (
            "later in a quote",
            "> p\n>\n> <!-- omega:rst X\n> a\n>    b\n> -->\n",
        ),
        (
            "item in a quote",
            "> - <!-- omega:rst X\n>   a\n>      b\n>   -->\n",
        ),
        (
            "quote in an item",
            "- > <!-- omega:rst X\n  > a\n  >    b\n  > -->\n",
        ),
        (
            "quote in a quote",
            "> > <!-- omega:rst X\n> > a\n> >    b\n> > -->\n",
        ),
    ];
    for (name, source) in cases {
        assert_eq!(
            carried_texts(source, &Panache::default()),
            ["a\n   b"],
            "{name}: {source:?}"
        );
    }
}
