//! Decoding rST into Ω's attributes, and projecting Ω trees as rST.
//!
//! - Decode tests give each construct's expected attributes.
//! - Projector tests give the exact spelling of each construct and the
//!   escaping rules.
//! - Property tests build random trees, project them, and check three
//!   things: omega-rst reads the projection back as the same tree;
//!   docutils accepts it without errors; and docutils reads the same
//!   meaning (`tools/rst_meaning.py`).
//! - The corpus test projects every rST document and reads it back.

#![allow(clippy::single_range_in_vec_init)]

use std::path::{Path, PathBuf};
use std::process::Command;

use omega_core::{Embed, Kind, NodeId, Project, Tree};
use omega_roundtrip::{ALL, Format, discover};
use omega_rst::{Rst, RstProjector};
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

// A tree builder for tests: nodes with no source behind them.

#[derive(Debug, Clone)]
enum N {
    Sec(Vec<N>, Vec<N>),
    Para(Vec<N>),
    Text(String),
    Em(String),
    Strong(String),
    Code(String),
    Link(String, String),
    Quote(Vec<N>),
    Bullets(Vec<Vec<N>>),
    Ordered(u64, Option<&'static str>, Vec<Vec<N>>),
    Block(String),
    Rule,
    Break,
    /// An opaque node of another format: block or inline by position.
    Md(String, String),
}

fn build(blocks: &[N]) -> Tree {
    let mut tree = Tree::new(0);
    let root = tree.root();
    for n in blocks {
        add(&mut tree, root, n, 0);
    }
    tree
}

fn add(tree: &mut Tree, parent: NodeId, n: &N, depth: usize) {
    let push = |tree: &mut Tree, kind: Kind| tree.push(parent, kind, vec![0..0]);
    match n {
        N::Sec(title, body) => {
            let id = push(tree, Kind::Section { level: depth + 1 });
            let t = tree.push(id, Kind::Title, vec![0..0]);
            for n in title {
                add(tree, t, n, depth);
            }
            for n in body {
                add(tree, id, n, depth + 1);
            }
        }
        N::Para(inlines) => {
            let id = push(tree, Kind::Paragraph);
            for n in inlines {
                add(tree, id, n, depth);
            }
        }
        N::Text(s) => {
            let id = push(tree, Kind::Text);
            tree.set_attr(id, "value", s.as_str());
        }
        N::Em(s) | N::Strong(s) => {
            let kind = if matches!(n, N::Em(_)) {
                Kind::Emphasis
            } else {
                Kind::Strong
            };
            let id = push(tree, kind);
            let t = tree.push(id, Kind::Text, vec![0..0]);
            tree.set_attr(t, "value", s.as_str());
        }
        N::Code(s) => {
            let id = push(tree, Kind::InlineCode);
            tree.set_attr(id, "value", s.as_str());
        }
        N::Link(text, target) => {
            let id = push(tree, Kind::Link);
            tree.set_attr(id, "target", target.as_str());
            let t = tree.push(id, Kind::Text, vec![0..0]);
            tree.set_attr(t, "value", text.as_str());
        }
        N::Quote(blocks) => {
            let id = push(tree, Kind::BlockQuote);
            for n in blocks {
                add(tree, id, n, depth);
            }
        }
        N::Bullets(items) => {
            let id = push(tree, Kind::BulletList);
            for item in items {
                let li = tree.push(id, Kind::ListItem, vec![0..0]);
                for n in item {
                    add(tree, li, n, depth);
                }
            }
        }
        N::Ordered(start, enumtype, items) => {
            let id = push(tree, Kind::OrderedList);
            tree.set_attr(id, "start", start.to_string());
            if let Some(enumtype) = enumtype {
                tree.set_attr(id, "enumtype", *enumtype);
            }
            for item in items {
                let li = tree.push(id, Kind::ListItem, vec![0..0]);
                for n in item {
                    add(tree, li, n, depth);
                }
            }
        }
        N::Block(value) => {
            let id = push(tree, Kind::CodeBlock);
            tree.set_attr(id, "value", value.as_str());
        }
        N::Rule => {
            push(tree, Kind::ThematicBreak);
        }
        N::Break => {
            push(tree, Kind::HardBreak);
        }
        N::Md(kind, raw) => {
            let id = push(
                tree,
                Kind::Opaque {
                    format: "md",
                    kind: kind.clone(),
                },
            );
            tree.set_attr(id, "raw", raw.as_str());
        }
    }
}

fn project(blocks: &[N]) -> String {
    let tree = build(blocks);
    RstProjector.project(&tree, "")
}

fn para(inlines: Vec<N>) -> N {
    N::Para(inlines)
}

fn text(s: &str) -> N {
    N::Text(s.to_owned())
}

// The semantic outline as lines, in the shape tools/rst_meaning.py prints.

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn lines(tree: &Tree, source: &str) -> Vec<String> {
    tree.semantic(source)
        .into_iter()
        .map(|(depth, kind, attrs)| {
            let kind = match kind {
                Kind::Section { level } => format!("Section:{level}"),
                Kind::Opaque { format, kind } => format!("Opaque:{format}:{kind}"),
                other => format!("{other:?}"),
            };
            let attrs: Vec<String> = attrs
                .iter()
                .map(|(k, v)| format!("{}:{}", json_string(k), json_string(v)))
                .collect();
            format!("{depth} {kind} {{{}}}", attrs.join(","))
        })
        .collect()
}

fn embed_lines(source: &str) -> Vec<String> {
    lines(&Rst.embed(source), source)
}

fn tree_lines(blocks: &[N]) -> Vec<String> {
    lines(&build(blocks), "")
}

// Decoding.

fn first(source: &str, pick: impl Fn(&Kind) -> bool) -> (Tree, NodeId) {
    let tree = Rst.embed(source);
    let id = tree
        .preorder()
        .into_iter()
        .find(|&id| pick(&tree.node(id).kind))
        .unwrap_or_else(|| panic!("no such node in {source:?}"));
    (tree, id)
}

fn attr(source: &str, pick: impl Fn(&Kind) -> bool, key: &str) -> Option<String> {
    let (tree, id) = first(source, pick);
    tree.node(id).attrs.get(key).cloned()
}

fn texts(source: &str) -> Vec<String> {
    let tree = Rst.embed(source);
    tree.preorder()
        .into_iter()
        .filter(|&id| tree.node(id).kind == Kind::Text)
        .map(|id| tree.node(id).attrs["value"].clone())
        .collect()
}

#[test]
fn text_decodes_escapes_soft_breaks_and_indentation() {
    assert_eq!(texts("a \\*b\\* c\n"), ["a *b* c"]);
    assert_eq!(texts("a\\\\b\n"), ["a\\b"]);
    // An escaped space and a backslash before a line ending vanish.
    assert_eq!(texts("foo\\ bar\n"), ["foobar"]);
    assert_eq!(texts("foo\\\nbar\n"), ["foobar"]);
    // Soft breaks are `\n`; indentation and trailing whitespace go.
    assert_eq!(texts("- one   \n  two  \n  three\n"), ["one\ntwo\nthree"]);
    // Tabs expand from the absolute column.
    assert_eq!(texts("a\tb\n"), ["a       b"]);
}

#[test]
fn a_title_of_punctuation_is_still_text() {
    // Its tokens look like an adornment, but its position says it's the title.
    assert_eq!(texts(",\n====\n\nx\n"), [",", "x"]);
}

#[test]
fn a_session_views_a_document_as_rst_by_projecting() {
    use omega_core::Session;
    let source = "Title\n=====\n\n- a\n\n  b\n\n  text::\n\n    code\n";
    let session = Session::open(Rst, source.to_owned());
    // The document's own format is the source itself ...
    assert_eq!(session.view(&RstProjector), source);
    // ... and the projector's spelling is another matter.
    let projected = RstProjector.project(session.tree(), source);
    assert_eq!(embed_lines(&projected), embed_lines(source));
}

#[test]
fn text_runs_are_maximal_and_trimmed_at_paragraph_edges() {
    assert_eq!(texts("a *b* c\n"), ["a ", "b", " c"]);
    assert_eq!(texts("*b* c\n"), ["b", " c"]);
    assert_eq!(texts("a\\ *b*\\ c\n"), ["a", "b", "c"]);
    assert_eq!(texts("Title \\*\n=======\n"), ["Title *"]);
}

#[test]
fn a_literal_marker_is_not_text() {
    assert_eq!(texts("foo::\n\n  x\n"), ["foo:"]);
    assert_eq!(texts("foo ::\n\n  x\n"), ["foo"]);
    assert_eq!(texts("*a*::\n\n  x\n"), ["a", ":"]);
}

#[test]
fn inline_code_keeps_backslashes_and_the_literal_text() {
    let value = |s| attr(s, |k| *k == Kind::InlineCode, "value");
    assert_eq!(value("``a\\b``\n").as_deref(), Some("a\\b"));
    assert_eq!(value("x ``:role:`c```\n").as_deref(), Some(":role:`c`"));
    assert_eq!(value("- ``one\n  two``\n").as_deref(), Some("one\ntwo"));
}

#[test]
fn code_block_value_is_dedented_with_a_final_newline() {
    let value = |s| attr(s, |k| *k == Kind::CodeBlock, "value");
    assert_eq!(
        value("::\n\n    a\n\n      b\n    c\n").as_deref(),
        Some("a\n\n  b\nc\n")
    );
    // In a list item the item's indentation goes too.
    assert_eq!(value("- x::\n\n      code\n").as_deref(), Some("code\n"));
    // A quoted literal block keeps its quote characters.
    assert_eq!(value("x::\n\n> q\n> r\n").as_deref(), Some("> q\n> r\n"));
    // Tabs expand and trailing whitespace goes.
    assert_eq!(value("::\n\n\ta  \n").as_deref(), Some("a\n"));
    assert_eq!(
        attr("::\n\n  x\n", |k| *k == Kind::CodeBlock, "language"),
        None
    );
}

#[test]
fn links_exist_only_when_the_target_is_written_inline() {
    let link = |s| attr(s, |k| *k == Kind::Link, "target");
    assert_eq!(
        link("`t <http://x.org/a>`_\n").as_deref(),
        Some("http://x.org/a")
    );
    assert_eq!(
        link("`t <http://x.org/a>`__\n").as_deref(),
        Some("http://x.org/a")
    );
    assert_eq!(
        link("see http://x.org/a.\n").as_deref(),
        Some("http://x.org/a")
    );
    assert_eq!(link("me@x.org\n").as_deref(), Some("mailto:me@x.org"));
    assert_eq!(
        link("mailto:me@x.org\n").as_deref(),
        Some("mailto:me@x.org")
    );
    assert_eq!(link("`t <../rel.html>`_\n").as_deref(), Some("../rel.html"));
    assert_eq!(link("`t <a\\ b>`_\n").as_deref(), Some("a b"));
    assert_eq!(link("- `t <a\n  b>`_\n").as_deref(), Some("ab"));
    // A standalone address is its own text; an email keeps its form.
    assert_eq!(texts("me@x.org\n"), ["me@x.org"]);
    // Name references need the document, so they stay opaque.
    for source in ["name_\n", "`a phrase`_\n", "`t <name_>`_\n", "`x`__\n"] {
        let tree = Rst.embed(source);
        assert!(
            tree.preorder()
                .iter()
                .all(|&id| tree.node(id).kind != Kind::Link),
            "{source:?}"
        );
        assert!(
            tree.preorder()
                .iter()
                .any(|&id| matches!(&tree.node(id).kind, Kind::Opaque { kind, .. } if kind == "REFERENCE")),
            "{source:?}"
        );
    }
}

#[test]
fn link_children_are_its_visible_text() {
    assert_eq!(texts("`a *b* <u>`_\n"), ["a *b*"]);
    assert_eq!(texts("`<http://x.org>`_\n"), ["http://x.org"]);
    assert_eq!(texts("`a\\ b <u>`_\n"), ["ab"]);
}

#[test]
fn ordered_lists_record_start_and_enumerator_kind() {
    let a = |s, key| attr(s, |k| *k == Kind::OrderedList, key);
    assert_eq!(a("1. a\n", "start").as_deref(), Some("1"));
    assert_eq!(a("1. a\n", "enumtype"), None);
    assert_eq!(a("3. a\n4. b\n", "start").as_deref(), Some("3"));
    assert_eq!(a("#. a\n", "start").as_deref(), Some("1"));
    assert_eq!(a("(c) a\n", "start").as_deref(), Some("3"));
    assert_eq!(a("(c) a\n", "enumtype").as_deref(), Some("loweralpha"));
    assert_eq!(a("C) a\n", "enumtype").as_deref(), Some("upperalpha"));
    assert_eq!(a("iv. a\n", "start").as_deref(), Some("4"));
    assert_eq!(a("iv. a\n", "enumtype").as_deref(), Some("lowerroman"));
    assert_eq!(a("i. a\n", "enumtype").as_deref(), Some("lowerroman"));
    assert_eq!(a("XII. a\n", "start").as_deref(), Some("12"));
    assert_eq!(a("XII. a\n", "enumtype").as_deref(), Some("upperroman"));
}

#[test]
fn empty_comments_and_the_carrier_role_declaration_are_not_content() {
    let kinds = |s: &str| -> Vec<String> {
        lines(&Rst.embed(s), s)
            .iter()
            .map(|l| l.split(' ').nth(1).unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        kinds("a\n\n..\n\nb\n"),
        ["Document", "Paragraph", "Text", "Paragraph", "Text"]
    );
    assert_eq!(
        kinds(".. role:: omega-md\n\na\n"),
        ["Document", "Paragraph", "Text"]
    );
    // A comment with content, and other roles, are opaque.
    assert!(kinds(".. a note\n").contains(&"Opaque:rst:COMMENT".to_owned()));
    assert!(kinds(".. role:: other\n").contains(&"Opaque:rst:DIRECTIVE".to_owned()));
}

#[test]
fn opaque_rst_nodes_carry_position_independent_raw_text() {
    let raw = |s: &str| -> Vec<String> {
        let tree = Rst.embed(s);
        tree.preorder()
            .into_iter()
            .filter(|&id| matches!(&tree.node(id).kind, Kind::Opaque { .. }))
            .map(|id| tree.node(id).attrs["raw"].clone())
            .collect()
    };
    let nested = "- .. topic:: hi\n     more\n\n  x\n";
    let flat = ".. topic:: hi\n   more\n";
    assert_eq!(raw(nested), raw(flat));
    assert_eq!(raw(flat), [".. topic:: hi\n   more"]);
    assert_eq!(raw("a [1]_\nb\n\n.. [1] c\n")[0], "[1]_");
}

// Carriers decode to the other format's opaque nodes.

#[test]
fn carriers_decode_to_opaque_nodes_of_their_format() {
    let source = ".. role:: omega-md\n\n.. omega:md:HTML_BLOCK\n   <div>\n   </div>\n\n\
                  x :omega-md:`HTML_INLINE <b>\\s` y\n";
    let tree = Rst.embed(source);
    let carried: Vec<(String, String, String)> = tree
        .preorder()
        .into_iter()
        .filter_map(|id| match &tree.node(id).kind {
            Kind::Opaque { format: "md", kind } => Some((
                "md".to_owned(),
                kind.clone(),
                tree.node(id).attrs["raw"].clone(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        carried,
        [
            (
                "md".to_owned(),
                "HTML_BLOCK".to_owned(),
                "<div>\n</div>\n".to_owned()
            ),
            ("md".to_owned(), "HTML_INLINE".to_owned(), "<b> ".to_owned()),
        ]
    );
}

fn nasty_raws() -> Vec<&'static str> {
    vec![
        "",
        "x",
        "<div>\n</div>\n",
        "<div>\n</div>",
        "\n",
        "\n\n\nx\n\n\n",
        "a  \nb\t\n  \n\t",
        "   leading and trailing   ",
        "tab\there",
        "back\\slash \\n \\u{41} \\\\",
        "`ticks` ``more`` ```",
        ".. omega:md:X\n   .. omega:md:Y\n",
        ":omega-md:`X y`",
        "line\rbreak\u{0b}\u{0c}\u{1c}\u{85}\u{2028}\u{2029}\0end",
        "\r\n\r\n",
        "é 日本語 🙂\n",
        "trailing nbsp\u{a0}",
        "- a\n- b\n\n    code\n",
        "::\n\n.. note:: x\n",
        "| a | b |\n|---|---|\n",
        "[^1]: footnote\n",
    ]
}

#[test]
fn block_and_inline_carriers_survive_projection_and_embedding() {
    for raw in nasty_raws() {
        let blocks = [
            para(vec![text("before")]),
            N::Md("HTML_BLOCK".to_owned(), raw.to_owned()),
            N::Bullets(vec![vec![N::Md("HTML_BLOCK".to_owned(), raw.to_owned())]]),
            N::Quote(vec![N::Md("HTML_BLOCK".to_owned(), raw.to_owned())]),
            para(vec![
                text("a "),
                N::Md("HTML_INLINE".to_owned(), raw.to_owned()),
                text(" b"),
            ]),
        ];
        let out = project(&blocks);
        assert_eq!(embed_lines(&out), tree_lines(&blocks), "{raw:?}\n{out}");
    }
}

#[test]
fn carriers_are_accepted_by_docutils() {
    let mut files = Vec::new();
    for (n, raw) in nasty_raws().into_iter().enumerate() {
        let blocks = [
            para(vec![
                text("a "),
                N::Md("HTML_INLINE".to_owned(), raw.to_owned()),
                text(" b"),
            ]),
            N::Md("HTML_BLOCK".to_owned(), raw.to_owned()),
            N::Bullets(vec![vec![
                para(vec![text("item")]),
                N::Md("HTML_BLOCK".to_owned(), raw.to_owned()),
            ]]),
        ];
        files.push(write("carrier", n, &project(&blocks)));
    }
    accepted(&files);
}

// The projector's spelling.

#[test]
fn sections_get_underlines_by_depth() {
    let blocks = [N::Sec(
        vec![text("One")],
        vec![
            para(vec![text("p")]),
            N::Sec(vec![text("Two")], vec![N::Sec(vec![text("Three")], vec![])]),
        ],
    )];
    assert_eq!(
        project(&blocks),
        "One\n====\n\np\n\nTwo\n---\n\nThree\n~~~~~\n".replace("---\n", "----\n")
    );
}

#[test]
fn deep_sections_keep_a_valid_sequence() {
    let mut n = N::Sec(vec![text("leaf")], vec![]);
    for i in (0..30).rev() {
        n = N::Sec(vec![text(&format!("level {i}"))], vec![n]);
    }
    let out = project(&[n]);
    // The 14th level is the first with an overline.
    assert!(out.contains("========\nlevel 13\n========\n"), "{out}");
    let back = embed_lines(&out);
    let levels: Vec<usize> = back
        .iter()
        .filter_map(|l| l.split(' ').nth(1)?.strip_prefix("Section:")?.parse().ok())
        .collect();
    assert_eq!(levels.len(), 31);
    assert!(
        levels.windows(2).all(|w| w[1] == w[0] + 1 || w[1] <= 26),
        "{levels:?}"
    );
}

#[test]
fn a_section_is_spelled_by_nesting_depth_not_by_level() {
    // A first heading at level 2, and a skipped level: the underline gives
    // the depth, and a comment gives the level where it differs.
    let mut tree = Tree::new(0);
    let root = tree.root();
    let s2 = tree.push(root, Kind::Section { level: 2 }, vec![0..0]);
    let t = tree.push(s2, Kind::Title, vec![0..0]);
    let x = tree.push(t, Kind::Text, vec![0..0]);
    tree.set_attr(x, "value", "Two");
    let s4 = tree.push(s2, Kind::Section { level: 4 }, vec![0..0]);
    let t = tree.push(s4, Kind::Title, vec![0..0]);
    let x = tree.push(t, Kind::Text, vec![0..0]);
    tree.set_attr(x, "value", "Four");
    assert_eq!(
        RstProjector.project(&tree, ""),
        ".. omega:level 2\n\nTwo\n====\n\n.. omega:level 4\n\nFour\n----\n",
    );
}

#[test]
fn inline_markup_and_paragraphs() {
    let blocks = [
        para(vec![
            text("a "),
            N::Em("b".to_owned()),
            text(" "),
            N::Strong("c".to_owned()),
            text(" "),
            N::Code("d".to_owned()),
            text(" e"),
        ]),
        para(vec![text("one\ntwo")]),
    ];
    assert_eq!(project(&blocks), "a *b* **c** ``d`` e\n\none\ntwo\n");
}

#[test]
fn markup_next_to_letters_is_separated_by_an_escaped_space() {
    let blocks = [para(vec![
        text("pre"),
        N::Em("mid".to_owned()),
        text("post"),
    ])];
    let out = project(&blocks);
    assert_eq!(out, "pre\\ *mid*\\ post\n");
    assert_eq!(embed_lines(&out), tree_lines(&blocks));
    let blocks = [para(vec![N::Em("a".to_owned()), N::Strong("b".to_owned())])];
    assert_eq!(project(&blocks), "*a*\\ **b**\n");
}

#[test]
fn text_is_escaped_where_it_could_become_markup() {
    for (value, spelled) in [
        ("2*3*4", "2\\*3\\*4"),
        ("a * b", "a * b"),
        ("snake_case", "snake_case"),
        ("trailing_", "trailing\\_"),
        ("a `b` c", "a \\`b\\` c"),
        ("x|y|z", "x\\|y\\|z"),
        ("a | b", "a | b"),
        ("back\\slash", "back\\\\slash"),
        ("see http://x.org now", "see http\\://x.org now"),
        ("mail me@x.org", "mail me\\@x.org"),
        ("note: this", "note: this"),
        ("[1]_", "[1]\\_"),
        ("end::", "end\\:\\:"),
        ("<b>", "<b>"),
    ] {
        let blocks = [para(vec![text(value)])];
        let out = project(&blocks);
        assert_eq!(out, format!("{spelled}\n"), "{value:?}");
        assert_eq!(embed_lines(&out), tree_lines(&blocks), "{value:?}");
    }
}

#[test]
fn lines_that_could_start_a_construct_are_guarded() {
    for value in [
        "- not a list",
        "* nor this",
        "+ plus",
        "1. numbered",
        "(a) lettered",
        "iv) roman",
        "#. auto",
        ":field: x",
        ":",
        "-a option",
        "--long option  desc",
        "/slash  desc",
        ".. comment",
        "..",
        "__ anon",
        ">>> doctest",
        "| line",
        "+---+",
        "====",
        "----",
        "= x",
        "ok\n- continuation lines may start so",
        "ok\n----",
        "ok\n====",
        "ok\n1. one",
    ] {
        let blocks = [para(vec![text(value)])];
        let out = project(&blocks);
        assert_eq!(embed_lines(&out), tree_lines(&blocks), "{value:?}\n{out}");
    }
}

#[test]
fn lists_spell_markers_and_indent_their_content() {
    let blocks = [
        N::Bullets(vec![
            vec![para(vec![text("a")])],
            vec![
                para(vec![text("b")]),
                N::Bullets(vec![vec![para(vec![text("c")])]]),
            ],
        ]),
        N::Ordered(
            3,
            None,
            vec![vec![para(vec![text("x")])], vec![para(vec![text("y")])]],
        ),
        N::Ordered(1, Some("upperroman"), vec![vec![para(vec![text("r")])]]),
        N::Ordered(
            9,
            None,
            vec![
                vec![para(vec![text("nine")])],
                vec![para(vec![text("ten")]), para(vec![text("more")])],
            ],
        ),
    ];
    assert_eq!(
        project(&blocks),
        "\
- a
- b

  - c

3. x
4. y

..

I. r

..

9.  nine

10. ten

    more
"
        .replace("9.  nine", "9. nine")
    );
}

#[test]
fn ambiguous_enumerators_fall_back_to_arabic() {
    let item = || vec![para(vec![text("x")])];
    for (start, enumtype, spelled) in [
        // A lone `v` reads as a letter, a lone `i` as a numeral.
        (5, "lowerroman", "5. x\n"),
        (10, "upperroman", "10. x\n"),
        (9, "loweralpha", "9. x\n"),
        // No letters past `z`.
        (26, "upperalpha", "26. x\n27. x\n"),
        // These are fine.
        (6, "lowerroman", "vi. x\n"),
        (3, "upperalpha", "C. x\n"),
        (1, "lowerroman", "i. x\n"),
        (1, "upperroman", "I. x\n"),
    ] {
        let count = spelled.matches(" x\n").count();
        let blocks = [N::Ordered(start, Some(enumtype), vec![item(); count])];
        assert_eq!(project(&blocks), spelled, "{enumtype} from {start}");
    }
}

#[test]
fn tight_and_loose_lists() {
    let tight = [N::Bullets(vec![
        vec![para(vec![text("a")])],
        vec![para(vec![text("b")])],
    ])];
    assert_eq!(project(&tight), "- a\n- b\n");
    let loose = [N::Bullets(vec![
        vec![para(vec![text("a")]), para(vec![text("a2")])],
        vec![para(vec![text("b")])],
    ])];
    assert_eq!(project(&loose), "- a\n\n  a2\n\n- b\n");
}

#[test]
fn code_blocks_attach_to_the_paragraph_before() {
    let code = |s: &str| N::Block(s.to_owned());
    assert_eq!(
        project(&[para(vec![text("see:")]), code("x\n")]),
        "see::\n\n    x\n"
    );
    assert_eq!(
        project(&[para(vec![text("see")]), code("x\n")]),
        "see ::\n\n    x\n"
    );
    assert_eq!(
        project(&[para(vec![N::Em("see".to_owned())]), code("x\n")]),
        "*see* ::\n\n    x\n"
    );
    // Nothing to attach to, or text that already ends in `::`.
    assert_eq!(project(&[code("x\n")]), "::\n\n    x\n");
    assert_eq!(
        project(&[para(vec![text("a::")]), code("x\n")]),
        "a\\:\\:\n\n::\n\n    x\n"
    );
    assert_eq!(
        project(&[code("a\n\n  b\n"), code("c\n")]),
        "::\n\n    a\n\n      b\n\n::\n\n    c\n"
    );
}

#[test]
fn code_blocks_read_back_as_the_same_value() {
    for value in [
        "x\n",
        "a\n\n  b\nc\n",
        "> q\n> r\n",
        "..\n",
        "::\n",
        "- x\n",
        "`t`\n",
    ] {
        let blocks = [para(vec![text("see:")]), N::Block(value.to_owned())];
        let out = project(&blocks);
        assert_eq!(embed_lines(&out), tree_lines(&blocks), "{value:?}\n{out}");
    }
}

#[test]
fn block_quotes_are_indented_and_separated_where_they_would_merge() {
    let quote = |s: &str| N::Quote(vec![para(vec![text(s)])]);
    assert_eq!(
        project(&[para(vec![text("p")]), quote("q")]),
        "p\n\n    q\n"
    );
    // After a list, another quote, or a literal block the quote needs a
    // separator or it would join the previous block.
    for before in [
        N::Bullets(vec![vec![para(vec![text("i")])]]),
        quote("first"),
        N::Block("c\n".to_owned()),
    ] {
        let blocks = [before, quote("second")];
        let out = project(&blocks);
        assert!(out.contains("\n..\n"), "{out}");
        assert_eq!(embed_lines(&out), tree_lines(&blocks), "{out}");
    }
    // A quote that starts with a quote, and a quote starting a list item.
    let nested = [N::Quote(vec![quote("inner")])];
    assert_eq!(project(&nested), "    ..\n\n        inner\n");
    assert_eq!(embed_lines(&project(&nested)), tree_lines(&nested));
    let item = [N::Bullets(vec![vec![quote("in item")]])];
    assert_eq!(project(&item), "- ..\n\n      in item\n");
    assert_eq!(embed_lines(&project(&item)), tree_lines(&item));
}

#[test]
fn transitions() {
    assert_eq!(
        project(&[para(vec![text("a")]), N::Rule, para(vec![text("b")])]),
        "a\n\n----\n\nb\n"
    );
    // Not inside a list item or quote, which can't hold one.
    assert_eq!(project(&[N::Quote(vec![N::Rule])]), "    \\----\n");
}

#[test]
fn adjacent_lists_of_one_kind_are_separated() {
    let item = |s: &str| vec![para(vec![text(s)])];
    for blocks in [
        [N::Bullets(vec![item("a")]), N::Bullets(vec![item("b")])],
        [
            N::Ordered(1, None, vec![item("a")]),
            N::Ordered(2, None, vec![item("b")]),
        ],
    ] {
        let out = project(&blocks);
        assert_eq!(embed_lines(&out), tree_lines(&blocks), "{out}");
    }
}

#[test]
fn links() {
    let link = |t: &str, u: &str| {
        para(vec![
            text("x "),
            N::Link(t.to_owned(), u.to_owned()),
            text(" y"),
        ])
    };
    assert_eq!(
        project(&[link("t", "http://x.org/a")]),
        "x `t <http://x.org/a>`__ y\n"
    );
    assert_eq!(
        project(&[link("http://x.org/a", "http://x.org/a")]),
        "x http://x.org/a y\n"
    );
    assert_eq!(
        project(&[link("me@x.org", "mailto:me@x.org")]),
        "x me@x.org y\n"
    );
    assert_eq!(
        project(&[link("a `b` <c>", "u")]),
        "x `a \\`b\\` \\<c> <u>`__ y\n"
    );
    assert_eq!(
        project(&[link("t", "a b>c\\d_")]),
        "x `t <a\\ b\\>c\\\\d\\_>`__ y\n"
    );
    // docutils reads `mail_` before it looks for an address, so an address
    // that holds such a reference isn't written bare; and an unescaped `<`
    // would end the search for the embedded one.
    assert_eq!(
        project(&[link("http://x.org/e-mail_-_b", "http://x.org/e-mail_-_b")]),
        "x `http://x.org/e-mail_-_b <http://x.org/e-mail_-_b>`__ y\n"
    );
    assert_eq!(
        project(&[link("http://x.org/a_b", "http://x.org/a_b")]),
        "x http://x.org/a_b y\n"
    );
    assert_eq!(
        project(&[link("t", "http://<u>@<h>/r")]),
        "x `t <http://\\<u\\>@\\<h\\>/r>`__ y\n"
    );
    // Sentence punctuation after a bare address stays outside it; anything
    // else that could continue the address is separated.
    let bare = |after: &str| {
        let blocks = [para(vec![
            text("see "),
            N::Link("http://x.org/a".to_owned(), "http://x.org/a".to_owned()),
            text(after),
        ])];
        (
            project(&blocks),
            embed_lines(&project(&blocks)) == tree_lines(&blocks),
        )
    };
    assert_eq!(
        bare(". Next"),
        ("see http://x.org/a. Next\n".to_owned(), true)
    );
    assert_eq!(bare("."), ("see http://x.org/a.\n".to_owned(), true));
    assert_eq!(bare(":1"), ("see http://x.org/a\\ \\:1\n".to_owned(), true));
    assert_eq!(bare("x"), ("see http://x.org/a\\ x\n".to_owned(), true));
    for (t, u) in [
        ("t", "http://x.org/a"),
        ("http://x.org/a", "http://x.org/a"),
        ("me@x.org", "mailto:me@x.org"),
        ("a `b` <c>", "u"),
        ("t", "a b>c\\d_"),
        ("http://x.org/e-mail_-_b", "http://x.org/e-mail_-_b"),
        ("a_-_@x.test", "mailto:a_-_@x.test"),
        ("t", "http://<u>@<h>/r"),
        ("t", "#frag"),
        ("t", "../rel/x.html?q=1&r=2"),
        ("http://x.org/a.", "http://x.org/a."),
        ("x", "name_"),
    ] {
        let blocks = [link(t, u)];
        let out = project(&blocks);
        assert_eq!(embed_lines(&out), tree_lines(&blocks), "{t:?} {u:?}\n{out}");
    }
}

// Mismatches: valid rST, different meaning.

#[test]
fn what_rst_cannot_spell_still_projects_to_valid_rst() {
    let blocks = [
        // Nested inline markup is flattened to the outer construct's text.
        para(vec![N::Em("a b".to_owned())]),
        // Hard breaks become soft ones.
        para(vec![text("one"), N::Break, text("two")]),
        // A literal that can't be written becomes text.
        para(vec![
            N::Code(" padded ".to_owned()),
            text(" and "),
            N::Code("a``b`".to_owned()),
        ]),
        // An empty paragraph and an empty code block.
        para(vec![]),
        N::Block(String::new()),
        // A link with no target keeps its text.
        para(vec![N::Link("just text".to_owned(), String::new())]),
        // A title that is empty.
        N::Sec(vec![], vec![para(vec![text("x")])]),
    ];
    let out = project(&blocks);
    assert!(out.contains("one\ntwo"), "{out}");
    assert!(out.contains("just text"), "{out}");
    let file = write("mismatch", 0, &out);
    accepted(&[file]);
    // And omega-rst can read it back without trouble.
    let tree = Rst.embed(&out);
    assert_eq!(tree.check(out.len()), Ok(()));
}

// docutils as the reader.

fn scratch() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rst-projection");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(prefix: &str, n: usize, text: &str) -> PathBuf {
    let path = scratch().join(format!("{prefix}-{n}.rst"));
    std::fs::write(&path, text).unwrap();
    path
}

fn python(script: &str, args: &[&Path], extra: &[&str]) -> (bool, String) {
    let output = Command::new("python3")
        .arg(root().join("tools").join(script))
        .args(extra)
        .args(args)
        .current_dir(root())
        .output()
        .expect("python3 runs");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    )
}

/// docutils reports no errors (and no warnings) for these files.
fn accepted(files: &[PathBuf]) {
    let paths: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let (ok, report) = python("rst_check.py", &paths, &["--fail-level", "2"]);
    assert!(ok, "docutils objects:\n{report}");
}

/// docutils reports no errors, and no warnings but the ones about where a
/// transition sits (a thematic break at the start or end of a section can't
/// be spelled any better in rST).
fn accepted_but_for_transitions(files: &[PathBuf]) {
    let paths: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let (_, report) = python("rst_check.py", &paths, &["--fail-level", "9"]);
    let objections: Vec<&str> = report
        .lines()
        .filter(|l| !l.starts_with("rst-check:") && !l.contains("WARNING: Transition at the"))
        .collect();
    assert!(
        objections.is_empty(),
        "docutils objects:\n{}",
        objections.join("\n")
    );
}

/// docutils reads each file's meaning as the expected lines say.
fn same_meaning(cases: &[(PathBuf, Vec<String>)]) {
    let paths: Vec<&Path> = cases.iter().map(|(p, _)| p.as_path()).collect();
    let (ok, report) = python("rst_meaning.py", &paths, &[]);
    assert!(ok, "{report}");
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for line in report.lines() {
        if let Some(name) = line.strip_prefix("=== ") {
            sections.push((name.to_owned(), Vec::new()));
        } else if let Some((_, lines)) = sections.last_mut() {
            lines.push(line.to_owned());
        }
    }
    assert_eq!(sections.len(), cases.len());
    for ((path, expected), (name, got)) in cases.iter().zip(sections) {
        assert_eq!(path.to_string_lossy(), name);
        if &got != expected {
            let k = got
                .iter()
                .zip(expected)
                .position(|(a, b)| a != b)
                .unwrap_or(got.len().min(expected.len()));
            panic!(
                "docutils reads {} differently, first at line {k}:\n  docutils: {:?}\n  expected: {:?}\n{}",
                path.display(),
                got.get(k),
                expected.get(k),
                std::fs::read_to_string(path).unwrap()
            );
        }
    }
}

// Random trees.

const ALPHABET: &[char] = &[
    'a', 'b', 'z', 'A', 'I', 'i', 'v', 'x', '1', '2', '9', ' ', ' ', ' ', '*', '_', '`', '|', '\\',
    ':', '@', '<', '>', '[', ']', '(', ')', '.', ',', '-', '+', '=', '#', '~', '^', '"', '\'', '/',
    '&', '%', '!', '?', 'é', '日', '\n',
];

fn raw_text() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(ALPHABET), 1..24)
        .prop_map(|chars| chars.into_iter().collect())
}

/// Text as an rST paragraph can hold it: no leading or trailing whitespace
/// per line, no empty lines, not empty.
fn prose() -> impl Strategy<Value = String> {
    raw_text().prop_filter_map("empty after normalizing", |s| {
        let lines: Vec<&str> = s
            .split('\n')
            .map(|l| l.trim_matches(' '))
            .filter(|l| !l.is_empty())
            .collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    })
}

/// Text with no line breaks, for titles and markup.
fn word() -> impl Strategy<Value = String> {
    prose().prop_map(|s| s.replace('\n', " "))
}

fn code_value() -> impl Strategy<Value = String> {
    prop::collection::vec(
        (
            0usize..4,
            prop::collection::vec(prop::sample::select(ALPHABET), 0..12),
        ),
        1..5,
    )
    .prop_map(|lines| {
        let mut out = String::new();
        for (n, (pad, chars)) in lines.into_iter().enumerate() {
            let body: String = chars.into_iter().filter(|&c| c != '\n').collect();
            let body = body.trim().to_owned();
            // The first line fixes the common indentation at zero.
            let pad = if n == 0 { 0 } else { pad };
            if body.is_empty() && n > 0 {
                out.push('\n');
            } else if body.is_empty() {
                out.push('x');
                out.push('\n');
            } else {
                out.push_str(&" ".repeat(pad));
                out.push_str(&body);
                out.push('\n');
            }
        }
        // A literal block can't end in blank lines.
        let kept = out.trim_end_matches('\n').len();
        out.truncate(kept);
        out.push('\n');
        out
    })
}

fn target() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "http://example.org/a",
        "https://x.org/p?q=1&r=2",
        "mailto:me@x.org",
        "../rel/x.html",
        "#frag",
        "a b",
        "u>v",
        "x_y_",
        "back\\slash",
        "ftp://f.org/dir/",
    ])
    .prop_map(str::to_owned)
}

fn inline() -> impl Strategy<Value = N> {
    prop_oneof![
        4 => prose().prop_map(N::Text),
        1 => word().prop_filter_map("blank", |s| (!s.trim().is_empty()).then(|| N::Em(s.trim().to_owned()))),
        1 => word().prop_filter_map("blank", |s| (!s.trim().is_empty()).then(|| N::Strong(s.trim().to_owned()))),
        1 => word().prop_map(N::Code),
        1 => (word(), target()).prop_map(|(t, u)| N::Link(t.trim().to_owned(), u)),
        1 => target().prop_map(|u| {
            let text = u.strip_prefix("mailto:").unwrap_or(&u).to_owned();
            N::Link(text, u)
        }),
    ]
}

/// Merge adjacent text, trim the paragraph's edges, drop what rST can't
/// hold, and make code that is spellable keep its value.
fn paragraph(inlines: Vec<N>) -> Option<N> {
    let mut out: Vec<N> = Vec::new();
    for n in inlines {
        let n = match n {
            N::Code(v) if !codeable(&v) => N::Text(v),
            N::Link(t, u) if t.trim().is_empty() || u.trim().is_empty() => N::Text(t),
            n => n,
        };
        match (out.last_mut(), n) {
            (Some(N::Text(last)), N::Text(more)) => last.push_str(&more),
            (_, n) => out.push(n),
        }
    }
    // Text in a paragraph: lines trimmed, no blank lines.
    for n in &mut out {
        if let N::Text(s) = n {
            let lines: Vec<&str> = s.split('\n').collect();
            let last = lines.len() - 1;
            let mut value = String::new();
            for (i, line) in lines.iter().enumerate() {
                let line = if i > 0 { line.trim_start() } else { line };
                let line = if i < last { line.trim_end() } else { line };
                if i > 0 && i < last && line.is_empty() {
                    continue;
                }
                if i > 0 {
                    value.push('\n');
                }
                value.push_str(line);
            }
            *s = value;
        }
    }
    if let Some(N::Text(s)) = out.first_mut() {
        *s = s.trim_start().to_owned();
    }
    if let Some(N::Text(s)) = out.last_mut() {
        *s = s.trim_end().to_owned();
    }
    out.retain(|n| !matches!(n, N::Text(s) if s.is_empty()));
    // Merge again: removing empty text can bring texts together.
    let mut merged: Vec<N> = Vec::new();
    for n in out {
        match (merged.last_mut(), n) {
            (Some(N::Text(last)), N::Text(more)) => last.push_str(&more),
            (_, n) => merged.push(n),
        }
    }
    (!merged.is_empty()).then_some(N::Para(merged))
}

/// Inline code the projector writes as a literal (see the property test
/// `literals_it_writes_read_back`): simple enough to be sure.
fn codeable(v: &str) -> bool {
    !v.is_empty()
        && !v.starts_with(char::is_whitespace)
        && !v.ends_with(char::is_whitespace)
        && !v.contains("``")
        && !v.contains('\\')
        && !v.contains('`')
}

/// A block; `top` is whether it sits directly in a document or section,
/// the only place rST can spell a transition.
fn block(depth: u32, top: bool) -> BoxedStrategy<N> {
    let leaf = prop_oneof![
        5 => prop::collection::vec(inline(), 1..5).prop_filter_map("empty", paragraph),
        2 => code_value().prop_map(N::Block),
        1 => if top { Just(N::Rule).boxed() } else { Just(N::Para(vec![N::Text("rule".to_owned())])).boxed() },
    ];
    if depth == 0 {
        return leaf.boxed();
    }
    let inner = prop::collection::vec(block(depth - 1, false), 1..4);
    prop_oneof![
        6 => leaf,
        1 => inner.clone().prop_map(N::Quote),
        1 => prop::collection::vec(inner.clone(), 1..4).prop_map(N::Bullets),
        1 => (
            1u64..30,
            prop::sample::select(vec![None, Some("loweralpha"), Some("upperalpha"), Some("lowerroman"), Some("upperroman")]),
            prop::collection::vec(inner, 1..4),
        )
            .prop_map(|(start, enumtype, items)| {
                // rST reads a list starting at a lone `i` as Roman and one
                // starting at a lone `v`, `x`, `l`, `c`, `d` or `m` as
                // alphabetic, and has no letters past `z`: the projector
                // writes such lists with arabic numbers (see
                // `ambiguous_enumerators_fall_back_to_arabic`).
                let start = match enumtype {
                    Some("loweralpha" | "upperalpha") => if start % 18 + 1 == 9 { 10 } else { start % 18 + 1 },
                    Some(_) => if start % 30 + 1 == 5 || start % 30 + 1 == 10 { 6 } else { start % 30 + 1 },
                    None => start,
                };
                N::Ordered(start, enumtype, items)
            }),
    ]
    .boxed()
}

fn document() -> impl Strategy<Value = Vec<N>> {
    let section = |inner: BoxedStrategy<N>| {
        (
            prop::collection::vec(
                prop_oneof![
                    3 => word().prop_filter_map("blank", |s| (!s.trim().is_empty()).then(|| N::Text(s.trim().to_owned()))),
                    1 => word().prop_filter_map("blank", |s| (!s.trim().is_empty()).then(|| N::Em(s.trim().to_owned()))),
                ],
                1..3,
            ),
            prop::collection::vec(block(1, true), 0..3),
            prop::collection::vec(inner, 0..3),
        )
            .prop_map(|(title, blocks, subs)| {
                let mut title_nodes: Vec<N> = Vec::new();
                for n in title {
                    match (title_nodes.last_mut(), n) {
                        (Some(N::Text(last)), N::Text(more)) => last.push_str(&more),
                        (_, n) => title_nodes.push(n),
                    }
                }
                if let Some(N::Text(s)) = title_nodes.first_mut() {
                    *s = s.trim_start().to_owned();
                }
                if let Some(N::Text(s)) = title_nodes.last_mut() {
                    *s = s.trim_end().to_owned();
                }
                title_nodes.retain(|n| !matches!(n, N::Text(s) if s.is_empty()));
                let mut body = blocks;
                body.extend(subs);
                N::Sec(title_nodes, body)
            })
            .boxed()
    };
    let leaf_section = section(Just(N::Para(vec![N::Text("x".to_owned())])).boxed());
    let mid = section(leaf_section);
    let top = section(mid);
    (
        prop::collection::vec(block(2, true), 0..3),
        prop::collection::vec(top, 0..3),
    )
        .prop_map(|(mut blocks, sections)| {
            blocks.extend(sections);
            blocks
        })
}

/// A deterministic runner; `OMEGA_RST_FUZZ_SEED` picks another stream of
/// documents, and `OMEGA_RST_FUZZ` how many to try, for a longer run.
fn runner() -> TestRunner {
    match std::env::var("OMEGA_RST_FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse::<u8>().ok())
    {
        Some(seed) => TestRunner::new_with_rng(
            proptest::test_runner::Config::default(),
            proptest::test_runner::TestRng::from_seed(
                proptest::test_runner::RngAlgorithm::ChaCha,
                &[seed; 32],
            ),
        ),
        None => TestRunner::deterministic(),
    }
}

fn fuzz_count(default: usize) -> usize {
    std::env::var("OMEGA_RST_FUZZ")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

/// Generate `count` documents, deterministically.
fn documents(count: usize) -> Vec<Vec<N>> {
    let mut runner = runner();
    let strategy = document();
    (0..count)
        .map(|_| strategy.new_tree(&mut runner).unwrap().current())
        .collect()
}

/// A document the projector can't help but change: empty section titles,
/// and a lone `N::Para` among section bodies where a title is wanted.
fn describe(blocks: &[N]) -> String {
    format!("{blocks:#?}")
}

#[test]
fn random_trees_project_to_rst_that_reads_back_as_the_same_tree() {
    let mut files = Vec::new();
    let mut cases = Vec::new();
    for (n, blocks) in documents(fuzz_count(400)).into_iter().enumerate() {
        let out = project(&blocks);
        assert_eq!(
            embed_lines(&out),
            tree_lines(&blocks),
            "omega-rst reads document {n} differently:\n{out}\n{}",
            describe(&blocks)
        );
        let path = write("random", n, &out);
        cases.push((path.clone(), tree_lines(&blocks)));
        files.push(path);
    }
    // docutils is the reader that matters: it accepts every projection ...
    accepted_but_for_transitions(&files);
    // ... and reads each as the tree says.
    same_meaning(&cases);
}

#[test]
fn literals_it_writes_read_back() {
    // Whatever value the projector chooses to write as a literal must be the
    // value docutils reads; the rest travel in the `omega-nest` carrier,
    // which Ω reads as the same code (checked below) and docutils as the
    // role's plain text.
    let mut runner = runner();
    let strategy = prop::collection::vec(prop::sample::select(ALPHABET), 1..10);
    let mut cases = Vec::new();
    for n in 0..fuzz_count(300) {
        let chars = strategy.new_tree(&mut runner).unwrap().current();
        let value: String = chars.into_iter().collect();
        let blocks = [para(vec![text("x "), N::Code(value.clone()), text(" y")])];
        let out = project(&blocks);
        let tree = Rst.embed(&out);
        let code = tree
            .preorder()
            .into_iter()
            .find(|&id| tree.node(id).kind == Kind::InlineCode);
        let expected = match code {
            Some(id) => {
                assert_eq!(tree.node(id).attrs["value"], value, "{out}");
                if out.contains(":omega-nest:") {
                    continue;
                }
                vec![
                    "0 Document {}".to_owned(),
                    "1 Paragraph {}".to_owned(),
                    "2 Text {\"value\":\"x \"}".to_owned(),
                    format!("2 InlineCode {{\"value\":{}}}", json_string(&value)),
                    "2 Text {\"value\":\" y\"}".to_owned(),
                ]
            }
            None => embed_lines(&out),
        };
        cases.push((write("literal", n, &out), expected));
    }
    same_meaning(&cases);
}

// The same-format round trip over the corpus.

#[test]
fn projecting_a_corpus_document_and_reading_it_back_changes_nothing() {
    let docs = discover(&root(), ALL).unwrap();
    let mut count = 0;
    let mut files = Vec::new();
    for doc in docs.iter().filter(|d| d.format == Format::Rst) {
        let source = std::fs::read_to_string(root().join(&doc.path)).unwrap();
        let tree = Rst.embed(&source);
        let out = RstProjector.project(&tree, &source);
        let back = Rst.embed(&out);
        assert_eq!(back.check(out.len()), Ok(()), "{}", doc.path.display());
        let before = lines(&tree, &source);
        let after = lines(&back, &out);
        let k = before.iter().zip(&after).position(|(a, b)| a != b);
        assert_eq!(
            before,
            after,
            "{} differs at node {k:?}",
            doc.path.display()
        );
        files.push(write("corpus", count, &out));
        count += 1;
    }
    assert!(count >= 14);
    // docutils objects to no more in the projection than in the source
    // (the corpus uses Sphinx-only roles and directives).
    for (doc, file) in docs.iter().filter(|d| d.format == Format::Rst).zip(&files) {
        let original = root().join(&doc.path);
        let (_, before) = python(
            "rst_check.py",
            &[original.as_path()],
            &["--fail-level", "9"],
        );
        let (_, after) = python("rst_check.py", &[file.as_path()], &["--fail-level", "9"]);
        let count = |report: &str| {
            report
                .lines()
                .filter(|l| l.contains("ERROR") || l.contains("SEVERE"))
                .count()
        };
        assert!(
            count(&after) <= count(&before),
            "{}: {} errors before, {} after\n{after}",
            doc.path.display(),
            count(&before),
            count(&after)
        );
    }
}

#[test]
#[ignore = "debugging aid: prints the smallest failing random documents"]
fn probe_smallest_failures() {
    let mut failures = Vec::new();
    for blocks in documents(fuzz_count(400)) {
        let out = project(&blocks);
        let (a, b) = (embed_lines(&out), tree_lines(&blocks));
        if a != b {
            failures.push((out, a, b));
        }
    }
    failures.sort_by_key(|(out, _, _)| out.len());
    println!("{} failures", failures.len());
    for (n, (out, a, b)) in failures.iter().take(8).enumerate() {
        std::fs::write(scratch().join(format!("probe-{n}.rst")), out).unwrap();
        let _ = (a, b);
    }
    for (out, a, b) in failures.iter().take(6) {
        let k = a
            .iter()
            .zip(b)
            .position(|(x, y)| x != y)
            .unwrap_or(a.len().min(b.len()));
        println!(
            "---- document:\n{out}\n  read:  {:?}\n  built: {:?}",
            a.get(k),
            b.get(k)
        );
    }
}

#[test]
#[ignore = "debugging aid: prints the projection of a Markdown-shaped document"]
fn show_a_markdown_shaped_projection() {
    let p = |inlines: Vec<N>| N::Para(inlines);
    let blocks = [N::Sec(
        vec![text("A guide to "), N::Code("omega".to_owned())],
        vec![
            p(vec![
                text("Ω keeps "),
                N::Em("meaning".to_owned()),
                text(" across formats; see "),
                N::Link(
                    "the README".to_owned(),
                    "https://example.org/readme".to_owned(),
                ),
                text(" or "),
                N::Link(
                    "https://example.org".to_owned(),
                    "https://example.org".to_owned(),
                ),
                text(". Some HTML: "),
                N::Md("HTML_INLINE".to_owned(), "<kbd>Ctrl</kbd>".to_owned()),
                text("."),
            ]),
            N::Bullets(vec![
                vec![p(vec![text("first")])],
                vec![
                    p(vec![text("second, with code:")]),
                    N::Block("fn main() {\n    println!(\"hi\");\n}\n".to_owned()),
                ],
                vec![N::Quote(vec![p(vec![text("a quote inside")])])],
            ]),
            N::Md(
                "HTML_BLOCK".to_owned(),
                "<details>\n<summary>More</summary>\n\nhidden\n</details>\n".to_owned(),
            ),
            N::Ordered(
                3,
                None,
                vec![vec![p(vec![text("three")])], vec![p(vec![text("four")])]],
            ),
            N::Quote(vec![p(vec![text("Wise words.")])]),
            N::Rule,
            N::Sec(vec![text("Details")], vec![p(vec![text("Deeper.")])]),
        ],
    )];
    print!("{}", project(&blocks));
}

#[test]
fn nested_inline_markup_is_one_carrier_role() {
    let tree = Rst.embed(":omega-nest:`INLINE <strong>a <code>b</code></strong>` c\n");
    let source = ":omega-nest:`INLINE <strong>a <code>b</code></strong>` c\n";
    let kinds: Vec<Kind> = tree
        .semantic(source)
        .into_iter()
        .map(|(_, k, _)| k)
        .collect();
    assert_eq!(
        kinds,
        [
            Kind::Document,
            Kind::Paragraph,
            Kind::Strong,
            Kind::Text,
            Kind::InlineCode,
            Kind::Text
        ]
    );
    // Malformed notation stays an opaque role.
    let bad = ":omega-nest:`INLINE <em>x`\n";
    assert!(
        Rst.embed(bad)
            .semantic(bad)
            .iter()
            .any(|(_, k, _)| matches!(k, Kind::Opaque { .. }))
    );
}
