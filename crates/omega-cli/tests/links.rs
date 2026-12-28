//! Links by name and their definitions in every format (README, "Named
//! links"): what the front ends read, what each view writes, and that a name
//! keeps leading to its definition across every pair of formats and under
//! writes.

use omega_core::{Embed, Id, Kind, Project, PutError, Session, Spec, Via, WriteError, merge3};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};
use proptest::prelude::*;

type Rows = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

fn means(reader: &dyn Embed, text: &str) -> Rows {
    let tree = reader.embed(text);
    tree.check_reading(text.len()).unwrap();
    tree.semantic(text)
}

fn md(flavor: Flavor) -> Panache {
    Panache::new(flavor)
}

const CM: Flavor = Flavor::CommonMark;

/// Each format a document can be written in: its name, projector and reader.
fn formats() -> Vec<(&'static str, &'static dyn Project, Box<dyn Embed>)> {
    vec![
        ("rst", &RstProjector, Box::new(Rst)),
        ("commonmark", &CommonMark, Box::new(md(CM))),
        ("gfm", &Gfm, Box::new(md(Flavor::Gfm))),
        ("pandoc", &Pandoc, Box::new(md(Flavor::Pandoc))),
    ]
}

/// The links and definitions of `text`, and the kinds of what is opaque, one
/// line each: `>name` for a link by name, `name=target "title"`.
fn said(reader: &dyn Embed, text: &str) -> Vec<String> {
    let line = |(_, kind, attrs): (usize, Kind, std::collections::BTreeMap<_, String>)| {
        let attr = |key: &str| attrs.get(key).cloned();
        match kind {
            Kind::Link => Some(match attr("reference") {
                Some(name) => format!(">{name}"),
                None => attr("target").unwrap(),
            }),
            Kind::LinkDefinition => {
                let title = attr("title").map_or(String::new(), |t| format!(" {t:?}"));
                Some(format!("{}={}{title}", attrs["name"], attrs["target"]))
            }
            Kind::Image => Some(format!("image {}", attrs["reference"])),
            Kind::Opaque { kind, .. } => Some(kind),
            _ => None,
        }
    };
    means(reader, text).into_iter().filter_map(line).collect()
}

fn view(reader: impl Embed, text: &str, writer: &dyn Project) -> String {
    Session::open(reader, text.to_owned()).view(writer)
}

const MARKDOWN: &str = "\
See [Docs], [the guide][docs] and [the
house style].

[Docs]: http://a.org \"T\"
[the house style]: style.html
";

const RST: &str = "\
See Docs_, `the guide <docs_>`__ and `the
house style`_.

.. omega:link-title T
.. _Docs: http://a.org
.. _the house style: style.html
";

#[test]
fn every_format_reads_and_writes_its_own_spelling() {
    let names = [
        ">Docs",
        ">docs",
        ">the house style",
        "Docs=http://a.org \"T\"",
        "the house style=style.html",
    ];
    assert_eq!(said(&Rst, RST), names);
    assert_eq!(view(Rst, RST, &CommonMark), MARKDOWN);
    for flavor in Flavor::ALL {
        assert_eq!(said(&md(flavor), MARKDOWN), names);
        assert_eq!(view(md(flavor), MARKDOWN, &RstProjector), RST);
    }
}

#[test]
fn markdown_reads_every_form_of_a_reference() {
    let source = "\
[a b][] [A
  B] [t][a  b] [*t*][ẞ] ![i][a b] [none] [t][none] [`c`]

> [Straße]: </u v> 'two
> lines'

- [ss]: <> (t)

[a b]: /1
[`c`]: /c\\*
[A b]: /2
";
    for flavor in [CM, Flavor::Gfm] {
        assert_eq!(
            said(&md(flavor), source),
            [
                ">a b",
                ">A B",
                ">a b",
                ">ẞ",
                "image a b",
                ">`c`",
                "Straße=/u v \"two\\nlines\"",
                "ss= \"t\"",
                "a b=/1",
                "`c`=/c*",
                "REFERENCE_DEFINITION",
            ]
        );
    }
}

#[test]
fn what_formats_would_read_differently_stays_opaque() {
    // Two labels that say one thing, a definition with no effect, and one that
    // Ω doesn't look into the place of.
    for (source, opaque) in [
        ("[a\\!] [a!]\n\n[a\\!]: /1\n[a!]: /2\n", 4),
        ("[a]\n\n[a]: /1\n[a]: /1\n", 1),
        ("[a]\n\n[^1]: x\n\n    [a]: /1\n", 2),
    ] {
        let found = said(&md(Flavor::Gfm), source);
        let kinds = found
            .iter()
            .filter(|k| k.contains("LINK") || k.contains("DEFINITION"));
        assert_eq!(kinds.count(), opaque, "{source}{found:?}");
    }
    let reference = |rest: &str| said(&Rst, &format!("a_\n\n{rest}"))[0].clone();
    for rest in [
        // Not defined, or defined twice.
        "",
        ".. _a: /1\n.. _a: /2\n",
        ".. _a: /1\n.. _A:\n\nx\n",
        ".. _a:\n.. _b: /1\n\n.. _a: /1\n",
        // Claimed by something else.
        ".. _a: /1\n\n_`a`\n",
        ".. _a: /1\n\n.. [#a] x\n",
        ".. _a: /1\n\n.. note::\n   :name: a\n\n   x\n",
        ".. _a: /1\n\n.. note:: .. _a: /2\n",
        // Defined where Ω doesn't look.
        ".. container::\n\n   .. _a: /1\n",
        ":f: .. _a: /1\n",
        // To somewhere that isn't an address, or not yet.
        ".. _a:\n\nx\n",
        ".. _a: b_\n.. _b: /1\n",
        "`a <b>`_\n",
        // To the words of a heading that something else has too.
        "a\n=\n\nA\n=\n",
        "a\n=\n\n`a <b>`_\n",
        "a\n=\n\n.. _a:\n\nx\n",
        "a\n=\n\n.. contents:: A\n",
        "a |s|\n=====\n",
    ] {
        assert_eq!(reference(rest), "REFERENCE", "{rest}");
    }
    for rest in [
        ".. _a: /1\n.. _A: /1\n",
        ".. _a: /1\n\n.. note::\n\n   .. _a: /1\n",
        ".. _a: /1\n\na\n=\n",
        ".. _a: /1\n\n`a <b>`_\n",
        // Chained: `a` leads where the target after it does.
        ".. _a:\n\n.. _b:\n.. _c: /1\n",
        "*A*\n===\n",
    ] {
        assert_eq!(reference(rest), ">a", "{rest}");
    }
    let others = "a__ `b <c_>`_ |s|_ `<c_>`_\n\n.. _c: /1\n\n__ /2\n.. __: /3\n.. _d:\n\nx\n";
    assert_eq!(
        said(&Rst, others),
        [
            "REFERENCE",
            ">c",
            "REFERENCE",
            "REFERENCE",
            "c=/1",
            "TARGET",
            "TARGET",
            "TARGET"
        ]
    );
}

#[test]
fn addresses_are_read_as_docutils_reads_them() {
    let source = "\
.. _a: http://x/
   y z\\ w
.. _b:
   u\\_
.. _`c: d`: me@example.org
.. _e\\: f: g\\\\h
";
    assert_eq!(
        said(&Rst, source),
        [
            "a=http://x/yz w",
            "b=u_",
            "c: d=mailto:me@example.org",
            "e: f=g\\h"
        ]
    );
    let back = view(Rst, source, &CommonMark);
    assert_eq!(
        back,
        "[a]: <http://x/yz w>\n[b]: u_\n[c: d]: mailto:me@example.org\n[e: f]: g\\\\h\n"
    );
}

#[test]
fn what_a_target_cannot_say_is_in_a_comment() {
    // No address, and one that docutils would take for an email address.
    let source = "[a] [t][b]\n\n[a]: <>\n[b]: me@example.org \"t\"\n";
    let rst = view(md(CM), source, &RstProjector);
    assert_eq!(
        rst,
        "\
.. role:: omega-nest

:omega-nest:`INLINE <a name=\"a\">a</a>` :omega-nest:`INLINE <a name=\"b\">t</a>`

.. omega:link-definition name=\"a\" href=\"\"
.. omega:link-definition name=\"b\" href=\"me@example.org\" title=\"t\"
"
    );
    assert_eq!(means(&Rst, &rst), means(&md(CM), source));
    assert_eq!(view(Rst, &rst, &CommonMark), source);
    // The comments that don't fit are comments.
    for text in [
        ".. omega:link-title T\n\nx\n",
        ".. omega:link-title T\n\n.. _a:\n\nx\n",
        ".. omega:link-definition name=\"\" href=\"b\"\n",
        ".. omega:link-definition href=\"b\"\n",
    ] {
        assert!(said(&Rst, text).contains(&"COMMENT".to_owned()), "{text}");
    }
    // Without its definition such a link is the text of its carrier.
    let alone = rst.split(".. omega:link-def").next().unwrap();
    assert_eq!(said(&Rst, alone), ["INLINE", "INLINE"]);
}

#[test]
fn brackets_beside_a_name_do_not_join_it() {
    let source = "[a][][b] [a](b) [a]: c [x][]\n\n- [x][] y\n- a\n\n[a]: /1\n[b]: /2\n[x]: /3\n";
    for (name, writer, reader) in formats() {
        let wanted = means(&md(CM), source);
        let text = writer.project(&md(CM).embed(source), source);
        assert_eq!(means(&*reader, &text), wanted, "{name}: {text}");
    }
}

// Generated documents.

const NAMES: [&str; 24] = [
    "a",
    "Docs",
    "the guide",
    "a b c",
    "x",
    "a_b",
    "a_",
    "_a",
    "a: b",
    "a:b",
    "`c`",
    "*e*",
    "[l]",
    "a\\b",
    "<t>",
    "^1",
    "@k",
    "a|b",
    ":s:",
    "straße",
    "$5",
    "-",
    "漢字",
    "a > b",
];

fn target() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "http://x.org/a",
        "a.html#b",
        "",
        "a b",
        "a_",
        "b_",
        "a\\b",
        "<u>",
        "m@example.org",
        "mailto:m@example.org",
        "`u`_",
        "(",
        "u\"v",
        "a&amp;b",
        "http://x/_a_",
        "*",
        ":",
        "a)b",
    ])
}

fn title() -> impl Strategy<Value = Option<&'static str>> {
    prop_oneof![
        3 => Just(None),
        1 => prop::sample::select(vec!["T", "a \"b\" 'c'", "", " s ", "\\", "a\nb", "&lt;", "é\tb"])
            .prop_map(Some),
    ]
}

/// A link by the `n`th name: its own name as the text, or another.
fn link(n: usize) -> impl Strategy<Value = Spec> {
    let name = NAMES[n];
    let of = move |text: Vec<Spec>| Spec::new(Kind::Link).attr("reference", name).children(text);
    prop_oneof![
        4 => Just(of(vec![Spec::text(name)])),
        2 => prop::sample::select(NAMES.to_vec()).prop_map(move |t| of(vec![Spec::text(t)])),
        1 => Just(of(vec![Spec::text("a\nb")])),
        1 => Just(of(vec![Spec::text("p "), Spec::emphasis(vec![Spec::text("q")])])),
        1 => Just(of(vec![Spec::inline_code("c")])),
    ]
}

fn words() -> impl Strategy<Value = Spec> {
    prop::sample::select(vec![
        " and ",
        "(",
        ")",
        ":",
        ": x",
        "[",
        "]",
        "s",
        "'",
        "_",
        " a_ ",
        "(u)",
        "{.a}",
        "!",
        "-",
        "`",
        " [a] ",
        ".",
        "\"",
        "<",
        ">",
        " [Docs]: x ",
        "/",
    ])
    .prop_map(Spec::text)
}

/// Inline content in which no two texts are side by side.
fn content(names: Vec<usize>) -> impl Strategy<Value = Vec<Spec>> {
    let link = prop::sample::select(names).prop_flat_map(link);
    prop::collection::vec((prop::option::of(words()), link), 1..4).prop_map(|parts| {
        let parts = parts.into_iter();
        parts
            .flat_map(|(text, link)| text.into_iter().chain([link]))
            .collect()
    })
}

fn trimmed(mut content: Vec<Spec>) -> Vec<Spec> {
    // Spaces at the ends of a paragraph are layout.
    if content[0].kind == Kind::Text {
        let value = content[0].attrs["value"].trim_start().to_owned();
        content[0] = Spec::text(&value);
    }
    content
}

fn blocks(names: Vec<usize>) -> BoxedStrategy<Spec> {
    let cell = |c: Vec<Spec>| Spec::new(Kind::TableCell).children(c);
    let leaf = prop_oneof![
        5 => content(names.clone()).prop_map(|c| Spec::paragraph_of(trimmed(c))),
        1 => prop::sample::select(names).prop_map(move |n| {
            let head = cell(vec![Spec::text("h")]);
            let link = Spec::new(Kind::Link)
                .attr("reference", NAMES[n])
                .child(Spec::text(NAMES[n]));
            Spec::new(Kind::Table)
                .child(Spec::new(Kind::TableRow).attr("header", "true").child(head))
                .child(Spec::new(Kind::TableRow).child(cell(vec![link])))
        }),
    ];
    leaf.prop_recursive(2, 8, 3, |inner| {
        let some = prop::collection::vec(inner, 1..3);
        prop_oneof![
            some.clone().prop_map(Spec::block_quote),
            prop::collection::vec(some, 1..3).prop_map(Spec::bullet_list),
        ]
    })
    .boxed()
}

/// `blocks` with a paragraph between lists and between quotes, which Pandoc
/// would read as one.
fn apart(blocks: Vec<Spec>) -> Vec<Spec> {
    let mut out: Vec<Spec> = Vec::new();
    for mut block in blocks {
        block.children = apart(block.children);
        let same = |last: &Spec| last.kind == block.kind;
        if matches!(block.kind, Kind::BulletList | Kind::BlockQuote) && out.last().is_some_and(same)
        {
            out.push(Spec::paragraph("z"));
        }
        out.push(block);
    }
    out
}

/// Blocks with links, and the definitions of all the names among them, some
/// inside a quote or a list item.
fn documents() -> impl Strategy<Value = Vec<Spec>> {
    prop::collection::vec((0..NAMES.len(), target(), title(), 0..6usize), 1..4).prop_flat_map(
        |defined| {
            let mut seen = Vec::new();
            let mut definitions = Vec::new();
            for (n, target, title, place) in defined {
                if seen.contains(&n) {
                    continue;
                }
                seen.push(n);
                let mut one = Spec::new(Kind::LinkDefinition)
                    .attr("name", NAMES[n])
                    .attr("target", target);
                if let Some(title) = title {
                    one = one.attr("title", title);
                }
                definitions.push(match place {
                    0 => Spec::block_quote(vec![one]),
                    1 => Spec::bullet_list(vec![vec![Spec::paragraph("i"), one]]),
                    _ => one,
                });
            }
            (
                prop::collection::vec(blocks(seen), 1..4),
                Just(definitions),
                any::<prop::sample::Index>(),
            )
                .prop_map(|(mut blocks, definitions, at)| {
                    let at = at.index(blocks.len() + 1);
                    blocks.splice(at..at, definitions);
                    apart(blocks)
                })
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1500))]

    #[test]
    fn generated_links_keep_their_meaning(blocks in documents()) {
        let tree = Spec::new(Kind::Section { level: 1 })
            .child(Spec::new(Kind::Title).child(Spec::text("T")))
            .children(blocks)
            .to_tree();
        let want = tree.semantic("");
        for (name, writer, reader) in formats() {
            let text = writer.project(&tree, "");
            let got = means(&*reader, &text);
            let at = want.iter().zip(&got).position(|(a, b)| a != b);
            let at = at.unwrap_or(want.len().min(got.len()));
            prop_assert_eq!(want.get(at), got.get(at), "{}: {}", name, text);
        }
    }

    /// Through each view and back, a document as someone might write it.
    #[test]
    fn written_links_keep_their_meaning(
        rst in pieces(&RST_PIECES),
        markdown in pieces(&MARKDOWN_PIECES),
    ) {
        for (name, writer, reader) in &formats()[1..] {
            let to = writer.project(&Rst.embed(&rst), &rst);
            prop_assert_eq!(means(&**reader, &to), means(&Rst, &rst), "{}: {}\n{}", name, rst, to);
            let to = RstProjector.project(&reader.embed(&markdown), &markdown);
            prop_assert_eq!(
                means(&Rst, &to), means(&**reader, &markdown), "{}: {}\n{}", name, markdown, to
            );
        }
    }

    /// A write either gives the document it should or changes nothing.
    #[test]
    fn writes_keep_the_laws(
        blocks in documents(),
        at in any::<prop::sample::Index>(),
        to in any::<prop::sample::Index>(),
        text in prop::sample::select(vec![
            "[a] and [Docs]", "[t][a]", "plain", "[a]: /new", "[Docs]: /new \"T\"", "[zz]",
            "- [x]\n- y", "[zz]\n\n[zz]: /z", "> [a]: /q",
        ]),
    ) {
        let source = view_of(&blocks, &RstProjector);
        let rst = Session::open(Rst, source);
        let via = Via { reader: &md(CM), writer: &CommonMark };
        laws(&rst, at, to, via, &RstProjector, text)?;
        let source = view_of(&blocks, &CommonMark);
        let markdown = Session::open(md(CM), source);
        let via = Via { reader: &Rst, writer: &RstProjector };
        let text = CommonMark.project_own(&md(CM).embed(text), text);
        let text = RstProjector.project(&md(CM).embed(&text), &text);
        laws(&markdown, at, to, via, &CommonMark, &text)?;
    }
}

const RST_PIECES: [&str; 26] = [
    "See Docs_ and docs_.",
    "`the guide`_, `the\nguide`_ (Docs_)",
    "`x <docs_>`_",
    "`x <docs_>`__",
    "`y <the guide_>`_ y_",
    "`Docs <http://d>`_",
    "Docs__",
    "a_ *b* a_\\s",
    "`a`_: x",
    "- Docs_\n- a_",
    "    a_",
    "a\n=",
    "Docs_\n----",
    "t\n  Docs_\n\n  .. _docs: http://1",
    ".. _docs: http://1",
    ".. _Docs: http://2",
    ".. _the guide: g.html\n.. _a: b",
    ".. _a: b\\ c",
    ".. _a:",
    ".. _a:\n.. _docs: http://1",
    ".. _a: docs_",
    "- i\n\n  .. _a: b",
    "__ http://an",
    ".. omega:link-title T\n.. _a: b",
    ".. note:: Docs_",
    "=  =\na_ b\n=  =\nc  Docs_\n=  =",
];

const MARKDOWN_PIECES: [&str; 24] = [
    "See [Docs] and [docs][].",
    "[the guide], [x][the  guide] [the\nguide]",
    "[*x* `y`][docs]",
    "[a](u) [a]",
    "[a]: b",
    "[a]: <b c> 'T'",
    "[Docs]: http://1",
    "[docs]:\n  http://2",
    "[the guide]: g.html\n[a]: c",
    "> [a]\n>\n> [docs]: http://3",
    "- [a]\n- [ ] [a]",
    "# [a]",
    "![i][a] [Docs]",
    "`[a]` \\[a]",
    "[a][b]",
    "[b]: u \"t\"",
    "[a][docs][b]",
    "[a][][b]",
    "*[a]* **[b]**",
    "[`c`]",
    "[`c`]: d",
    "[x\\]y]: e",
    "[x\\]y] [a\\_b]",
    "    [a]: code",
];

fn pieces(of: &'static [&'static str]) -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(of), 1..7)
        .prop_map(|pieces| pieces.join("\n\n") + "\n")
}

fn view_of(blocks: &[Spec], writer: &dyn Project) -> String {
    let tree = Spec::new(Kind::Section { level: 1 })
        .child(Spec::new(Kind::Title).child(Spec::text("T")))
        .children(blocks.iter().cloned())
        .to_tree();
    writer.project(&tree, "")
}

/// Delete, move, replace and put at a block of `session`, each on a copy.
fn laws<E: Embed + Clone>(
    session: &Session<E>,
    at: prop::sample::Index,
    to: prop::sample::Index,
    via: Via<'_>,
    native: &dyn Project,
    text: &str,
) -> Result<(), TestCaseError> {
    let tree = session.tree();
    let nodes: Vec<Id> = tree
        .preorder()
        .into_iter()
        .filter(|&n| {
            matches!(
                tree.node(n).kind,
                Kind::Paragraph | Kind::LinkDefinition | Kind::BlockQuote | Kind::BulletList
            )
        })
        .map(|n| session.id(n))
        .collect();
    let id = *at.get(&nodes);
    let root = tree.node(tree.root()).children[0];
    let places = tree.node(root).children.len();
    let fail = |why: String| TestCaseError::fail(format!("{why}\n{}", session.flush()));
    // The nodes of one carrier share its place, which these laws don't allow.
    if session.flush().contains("omega-nest:`") {
        return Ok(());
    }
    omega_core::laws::delete(&mut session.clone(), id).map_err(fail)?;
    omega_core::laws::move_block(
        &mut session.clone(),
        id,
        session.id(root),
        1 + to.index(places),
    )
    .map_err(fail)?;
    let put = omega_core::laws::put_through(&mut session.clone(), id, text, via, native);
    put.map_err(fail)?.ok();
    Ok(())
}

// Writes.

/// The ID of the `nth` node of `kind`.
fn nth(session: &Session<impl Embed>, kind: &Kind, nth: usize) -> Id {
    let tree = session.tree();
    let mut found = tree
        .preorder()
        .into_iter()
        .filter(|&n| tree.node(n).kind == *kind);
    session.id(found.nth(nth).expect("that many"))
}

const DEFINITION: Kind = Kind::LinkDefinition;

#[test]
fn an_edit_to_a_definition_reaches_all_its_uses() {
    let source = "[a], [t][a] and [b]\n\n[a]: /1\n[b]: /2\n";
    let mut s = Session::open(md(CM), source.to_owned());
    let id = nth(&s, &DEFINITION, 0);
    assert_eq!(s.links_by(id), 2);
    s.replace_block(id, "[a]: /new \"T\"").unwrap();
    assert_eq!(s.flush(), source.replace("/1", "/new \"T\""));
    // The same through a view.
    let via = Via {
        reader: &Rst,
        writer: &RstProjector,
    };
    assert_eq!(s.put(id, ".. _a: /3\n", via, &CommonMark), Ok(vec![id]));
    assert_eq!(s.flush(), source.replace("/1", "/3"));

    let rst = "a_ and `b\nc`_\n\n.. _a: /1\n.. _b c: /2\n";
    let mut s = Session::open(Rst, rst.to_owned());
    let via = Via {
        reader: &md(CM),
        writer: &CommonMark,
    };
    let id = nth(&s, &DEFINITION, 0);
    s.put(id, "[a]: </x y>\n", via, &RstProjector).unwrap();
    assert_eq!(s.flush(), rst.replace("/1", "/x\\ y"));
    // A paragraph names what the document defines, and nothing else.
    let paragraph = nth(&s, &Kind::Paragraph, 0);
    s.put(paragraph, "[B c] [z]\n", via, &RstProjector).unwrap();
    assert!(s.flush().starts_with("`B c`_ [z]\n\n"), "{}", s.flush());
}

#[test]
fn no_write_leaves_a_link_without_its_definition() {
    fn check<E: Embed>(reader: E, source: &str, other: &str) {
        let mut s = Session::open(reader, source.to_owned());
        let (used, unused) = (nth(&s, &DEFINITION, 0), nth(&s, &DEFINITION, 1));
        assert!(matches!(s.delete(used), Err(WriteError::Inexpressible(_))));
        assert!(s.replace_block(used, other).is_err());
        assert!(s.replace_block(used, "text").is_err());
        // Nor turns another link, or takes over a name.
        let root = s.id(s.tree().root());
        assert!(
            s.insert_source(root, 0, &other.replace("other", "a"))
                .is_err()
        );
        assert_eq!(s.flush(), source);
        // The order of definitions says nothing, and one without links can go.
        s.move_block(used, root, 0).unwrap();
        s.delete(unused).unwrap();
        assert!(!s.flush().contains("/2"));
        assert_eq!(s.links_by(used), 1);
    }
    check(md(CM), "x [a]\n\n[a]: /1\n[b]: /2\n", "[other]: /3\n");
    check(
        md(Flavor::Pandoc),
        "x [a]\n\n[a]: /1\n[b]: /2\n",
        "[other]: /3\n",
    );
    check(Rst, "x a_\n\n.. _a: /1\n.. _b: /2\n", ".. _other: /3\n");
    // Text that a definition would turn into a link.
    let source = "say [b]\n";
    let mut s = Session::open(md(CM), source.to_owned());
    let root = s.id(s.tree().root());
    assert!(s.insert_source(root, 1, "[b]: /1\n").is_err());
    // The second of two leads where the first did.
    let twice = "[a]\n\n[a]: /1\n[a]: /2\n";
    let mut s = Session::open(md(CM), twice.to_owned());
    assert!(s.delete(nth(&s, &DEFINITION, 0)).is_err());
    // And a name before a target, where the target does.
    let chained = "a_\n\n.. _a:\n.. _b: /1\n\nx\n";
    let mut s = Session::open(Rst, chained.to_owned());
    assert!(s.delete(nth(&s, &DEFINITION, 1)).is_err());
    s.replace_block(nth(&s, &DEFINITION, 0), ".. _a: /2\n")
        .unwrap();
    s.delete(nth(&s, &DEFINITION, 1)).unwrap();
    assert_eq!(s.flush(), "a_\n\n.. _a: /2\n\nx\n");
}

#[test]
fn definitions_are_added_as_one_block() {
    let source = "[a]\n\n[a]: /1\n\nend\n";
    let mut s = Session::open(md(CM), source.to_owned());
    let root = s.id(s.tree().root());
    s.insert_source(root, 2, "[b]: /2\n").unwrap();
    assert_eq!(s.flush(), "[a]\n\n[a]: /1\n\n[b]: /2\n\nend\n");
    let mut s = Session::open(Rst, "a_\n\n.. _a: /1\n".to_owned());
    let root = s.id(s.tree().root());
    s.insert_source(root, 2, ".. _b: /2\n").unwrap();
    assert_eq!(s.flush(), "a_\n\n.. _a: /1\n.. _b: /2\n");
}

#[test]
fn a_saved_view_can_add_and_remove_links_with_their_definitions() {
    let save = |source: &str, edit: &dyn Fn(&str) -> String| {
        let mut s = Session::open(Rst, source.to_owned());
        let via = Via {
            reader: &md(CM),
            writer: &CommonMark,
        };
        let shown = s.view(&CommonMark);
        let saved = s.save_view(&edit(&shown), via, &RstProjector);
        let refused = saved.err().map(|e| e.to_string());
        if refused.is_some() {
            assert_eq!(s.flush(), source);
        }
        refused.map_or_else(|| s.flush().to_owned(), |why| format!("refused: {why}"))
    };
    let source = "See a_.\n\nMore.\n\n.. _a: /1\n.. _b: /2\n";
    // The link comes before its definition, and after it.
    let add = |v: &str| {
        v.replace("More", "[New one]")
            .replace("/2\n", "/2\n[new one]: /3\n")
    };
    assert_eq!(
        save(source, &add),
        source
            .replace("More", "`New one`_")
            .replace("/2\n", "/2\n.. _new one: /3\n")
    );
    let before = |v: &str| format!("[n]: /3\n\n{}\n[n] too\n", v);
    assert_eq!(
        save(source, &before),
        format!(".. _n: /3\n\n{source}\nn_ too\n")
    );
    let remove = |v: &str| v.replace("See [a].", "See.").replace("[a]: /1\n", "");
    assert_eq!(
        save(source, &remove),
        source.replace("See a_.", "See.").replace(".. _a: /1\n", "")
    );
    let alone = |v: &str| v.replace("[a]: /1\n", "");
    let why = save(source, &alone);
    assert!(
        why.contains("block 3 of the document was not deleted: the rest"),
        "{why}"
    );
}

#[test]
fn merged_edits_agree_on_what_names_mean() {
    fn check<E: Embed>(reader: &E, base: &str, link: &str, definition: &str) {
        let with = |from: &str, to: &str| base.replace(from, to);
        let used = with("two", &format!("two {link}"));
        // A link on one side, and an edit to its definition on the other.
        let moved = with("/b", "/new");
        let merged = merge3(reader, base, &used, &moved).map(|m| m.text);
        assert_eq!(merged.ok(), Some(used.replace("/b", "/new")));
        // The definition gone, and the link's name taken for something else.
        let gone = with(definition, "");
        assert!(merge3(reader, base, &used, &gone).is_err());
        let ours = format!("{base}\n{}", definition.replace('b', "c"));
        let theirs = with("one", &format!("one {}", link.replace('b', "c")));
        assert!(merge3(reader, base, &ours, &theirs).is_err());
    }
    check(
        &md(CM),
        "one\n\ntwo\n\n[a]: /a\n[b]: /b\n",
        "[b]",
        "[b]: /b\n",
    );
    // To rST a name that isn't defined is a reference all the same.
    let base = "one\n\ntwo\n\n.. _a: /a\n.. _b: /b\n";
    let used = base.replace("two", "two b_");
    let gone = base.replace(".. _b: /b\n", "");
    assert!(merge3(&Rst, base, &used, &gone).is_err());
    let moved = base.replace("/b", "/new");
    let merged = merge3(&Rst, base, &used, &moved).map(|m| m.text);
    assert_eq!(merged.ok(), Some(used.replace("/b", "/new")));
}

#[test]
fn a_view_that_hides_nothing_of_a_block_with_links_can_be_written() {
    // Text beside a bracket that a name would join.
    let mut s = Session::open(Rst, "x\n\n.. _a: /1\n".to_owned());
    let via = Via {
        reader: &md(CM),
        writer: &CommonMark,
    };
    let id = nth(&s, &Kind::Paragraph, 0);
    s.put(id, "[a]\\: [a]\\(b) [*q*][a]\n", via, &RstProjector)
        .unwrap();
    assert!(
        s.flush().contains("<a name=\"a\"><em>q</em></a>"),
        "{}",
        s.flush()
    );
    assert_eq!(
        s.view_blocks(&[id], via).unwrap(),
        "[a]\\: [a]\\(b) [*q*][a]\n"
    );
    let refused = s.put(id, "[a]: /2\n", via, &RstProjector);
    assert_eq!(refused, Err(PutError::Inexpressible(id)));
}
