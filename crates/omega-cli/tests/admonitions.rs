//! Admonitions in every format (README, "Admonitions"): what the front ends
//! read, what each view writes, and that one keeps its meaning across every
//! pair of formats and under writes.

use omega_core::{ADMONITIONS, Embed, Id, Kind, Project, Session, Spec, WriteError};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};
use proptest::prelude::*;

type Rows = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

fn means(reader: &dyn Embed, text: &str) -> Rows {
    let tree = reader.embed(text);
    tree.check(text.len()).unwrap();
    tree.semantic(text)
}

/// Each format a document can be written in: its name, projector and reader.
fn formats() -> Vec<(&'static str, &'static dyn Project, Box<dyn Embed>)> {
    let md = |flavor| Box::new(Panache::new(flavor));
    vec![
        ("rst", &RstProjector, Box::new(Rst)),
        ("commonmark", &CommonMark, md(Flavor::CommonMark)),
        ("gfm", &Gfm, md(Flavor::Gfm)),
        ("pandoc", &Pandoc, md(Flavor::Pandoc)),
    ]
}

/// The structure of `text` as indented lines: kinds, and text in quotes.
fn shape(reader: &dyn Embed, text: &str) -> String {
    let mut out = String::new();
    for (depth, kind, attrs) in means(reader, text).into_iter().skip(1) {
        let kind = match kind {
            Kind::Opaque { format, kind } => format!("Opaque:{format}:{kind}"),
            Kind::Admonition => {
                let kind = attrs.get("kind").map_or("-", String::as_str);
                format!("Admonition:{kind}")
            }
            other => format!("{other:?}"),
        };
        let said = attrs
            .get("value")
            .or(attrs.get("raw"))
            .map_or_else(String::new, |v| format!(" {v:?}"));
        out.push_str(&format!("{}{kind}{said}\n", "  ".repeat(depth - 1)));
    }
    out
}

fn view(reader: impl Embed, text: &str, writer: &dyn Project) -> String {
    Session::open(reader, text.to_owned()).view(writer)
}

fn md(flavor: Flavor) -> Panache {
    Panache::new(flavor)
}

const RST: &str = "\
.. note::

   A *note*.

   - with a list

.. danger::

   Stop.

.. admonition:: Mind the *gap*
   :class: warning

   Step over it.

.. admonition:: By the way

   ::

       code
";

const SHAPE: &str = "\
Admonition:note
  Paragraph
    Text \"A \"
    Emphasis
      Text \"note\"
    Text \".\"
  BulletList
    ListItem
      Paragraph
        Text \"with a list\"
Admonition:danger
  Paragraph
    Text \"Stop.\"
Admonition:warning
  AdmonitionTitle
    Text \"Mind the \"
    Emphasis
      Text \"gap\"
  Paragraph
    Text \"Step over it.\"
Admonition:-
  AdmonitionTitle
    Text \"By the way\"
  CodeBlock \"code\\n\"
";

#[test]
fn every_format_reads_and_writes_its_own_spelling() {
    assert_eq!(shape(&Rst, RST), SHAPE);
    assert_eq!(RstProjector.project_own(&Rst.embed(RST), RST), RST);
    let commonmark = "\
<!-- omega:admonition note -->

> **Note**
>
> A *note*.
>
> - with a list

<!-- omega:admonition danger -->

> **Danger**
>
> Stop.

<!-- omega:admonition warning -->

> **Mind the *gap***
>
> Step over it.

<!-- omega:admonition -->

> **By the way**
>
> ```
> code
> ```
";
    let gfm = "\
> [!NOTE]
> A *note*.
>
> - with a list

<!-- omega:admonition danger -->

> [!CAUTION]
> **Danger**
>
> Stop.

<!-- omega:admonition warning -->

> [!WARNING]
> **Mind the *gap***
>
> Step over it.

<!-- omega:admonition -->

> [!NOTE]
> **By the way**
>
> ```
> code
> ```
";
    let pandoc = "\
:::: note
::: title
Note
:::

A *note*.

- with a list
::::

:::: danger
::: title
Danger
:::

Stop.
::::

:::: warning
::: title
Mind the *gap*
:::

Step over it.
::::

:::: admonition
::: title
By the way
:::

```
code
```
::::
";
    for (flavor, writer, text) in [
        (Flavor::CommonMark, &CommonMark as &dyn Project, commonmark),
        (Flavor::Gfm, &Gfm, gfm),
        (Flavor::Pandoc, &Pandoc, pandoc),
    ] {
        assert_eq!(view(Rst, RST, writer), text);
        assert_eq!(shape(&md(flavor), text), SHAPE);
        assert_eq!(view(md(flavor), text, &RstProjector), RST);
    }
}

#[test]
fn rst_directives_are_read_as_docutils_reads_them() {
    let one = |kind: &str| format!("Admonition:{kind}\n  Paragraph\n    Text \"a\\nb\"\n");
    // Letter case, a space before the colons, and where the text begins.
    for source in [
        ".. tip:: a\n   b\n",
        ".. TIP::\n   a\n   b\n",
        ".. Tip ::\n\n     a\n     b\n",
        "..   tip::   a\n b\n",
    ] {
        assert_eq!(shape(&Rst, source), one("tip"), "{source:?}");
    }
    for kind in ADMONITIONS {
        let source = format!(".. {kind}::\n   a\n   b\n");
        assert_eq!(shape(&Rst, &source), one(kind));
        // The kind's own name as a title says nothing more.
        let name = omega_core::admonition_name(kind);
        let source = format!(".. admonition:: {name}\n   :class: {kind}\n\n   a\n   b\n");
        assert_eq!(shape(&Rst, &source), one(kind));
    }
    // A title goes up to the blank line.
    assert_eq!(
        shape(
            &Rst,
            ".. admonition:: One ``two\n   three``\n\n   a\n   b\n"
        ),
        "Admonition:-\n  AdmonitionTitle\n    Text \"One \"\n    InlineCode \"two three\"\n  \
         Paragraph\n    Text \"a\\nb\"\n"
    );
    // What stands beside the least indented line is a quote.
    assert_eq!(
        shape(&Rst, ".. note::\n\n     q\n\n   a\n"),
        "Admonition:note\n  BlockQuote\n    Paragraph\n      Text \"q\"\n  Paragraph\n    \
         Text \"a\"\n"
    );
}

#[test]
fn a_directive_that_is_no_whole_admonition_is_opaque() {
    for source in [
        ".. note::",
        ".. admonition:: Title",
        ".. admonition::\n\n   No title.",
        ".. admonition:: \\\n\n   A title that says nothing.",
        ".. note::\n   :class: big\n\n   a",
        ".. note:: a\n   :name: n",
        ".. admonition:: T\n   :class: big\n\n   a",
        ".. admonition:: T\n   :class: note big\n\n   a",
        ".. admonition:: T\n   :class: note\n   :name: n\n\n   a",
        ".. topic:: T\n\n   a",
    ] {
        let text = format!("{source}\n");
        assert_eq!(
            shape(&Rst, &text),
            format!("Opaque:rst:DIRECTIVE {source:?}\n")
        );
        for (name, writer, reader) in formats() {
            if name != "rst" {
                let viewed = view(Rst, &text, writer);
                assert_eq!(means(&*reader, &viewed), means(&Rst, &text), "{name}");
            }
        }
    }
}

#[test]
fn a_mark_that_does_not_fit_is_a_comment() {
    let comment = "Opaque:md:HTML_BLOCK \"<!-- omega:admonition danger -->";
    for after in [
        "text\n",
        "> a\n",
        "> **a** b\n>\n> c\n",
        "> **a**\n",
        "> *a*\n>\n> b\n",
        "> - **a**\n>\n> b\n",
        "> **a\\\n> b**\n>\n> c\n",
        "",
    ] {
        let source = format!("<!-- omega:admonition danger -->\n\n{after}");
        let shape = shape(&md(Flavor::Gfm), &source);
        assert!(shape.starts_with(comment), "{source:?}: {shape}");
        assert!(!shape.contains("Admonition"), "{source:?}: {shape}");
    }
    // Someone made the alert another one: it is what it says now.
    let source = "<!-- omega:admonition danger -->\n\n> [!TIP]\n> **Danger**\n>\n> a\n";
    let shape = shape(&md(Flavor::Gfm), source);
    assert!(shape.starts_with(comment), "{shape}");
    assert!(
        shape.contains("Admonition:tip\n  Paragraph\n    Strong"),
        "{shape}"
    );
}

#[test]
fn a_quote_that_is_no_alert_stays_a_quote() {
    let gfm = md(Flavor::Gfm);
    for (source, text) in [
        ("> [!NOTE]\n", "[!NOTE]"),
        ("> [!NOTE] Title\n> a\n", "[!NOTE] Title\\na"),
        ("> [!DANGER]\n> a\n", "[!DANGER]\\na"),
        ("> \\[!NOTE]\n> a\n", "[!NOTE]\\na"),
        // A known limit: GitHub takes the marker in any letter case.
        ("> [!note]\n> a\n", "[!note]\\na"),
    ] {
        let quote = format!("BlockQuote\n  Paragraph\n    Text \"{text}\"\n");
        assert_eq!(shape(&gfm, source), quote, "{source:?}");
        assert_eq!(
            Session::open(gfm.clone(), source.to_owned()).flush(),
            source
        );
        let rst = view(gfm.clone(), source, &RstProjector);
        assert_eq!(means(&Rst, &rst), means(&gfm, source), "{rst}");
        let back = view(Rst, &rst, &Gfm);
        assert_eq!(means(&gfm, &back), means(&gfm, source), "{back}");
    }
    // CommonMark and Pandoc have no alerts.
    for flavor in [Flavor::CommonMark, Flavor::Pandoc] {
        let shape = shape(&md(flavor), "> [!NOTE]\n> a\n");
        assert!(shape.starts_with("BlockQuote\n  Paragraph\n"), "{shape}");
    }
}

#[test]
fn a_nested_alert_is_read_and_written_as_a_quote_with_a_mark() {
    let gfm = md(Flavor::Gfm);
    let source = "- a\n\n  > [!TIP]\n  > b\n";
    let rst = "- a\n\n  .. tip::\n\n     b\n";
    assert_eq!(view(gfm, source, &RstProjector), rst);
    assert_eq!(
        view(Rst, rst, &Gfm),
        "- a\n\n  <!-- omega:admonition tip -->\n\n  > **Tip**\n  >\n  > b\n"
    );
}

#[test]
fn a_pandoc_div_is_an_admonition_where_pandoc_makes_one_of_it() {
    let pandoc = md(Flavor::Pandoc);
    let note = "Admonition:note\n  Paragraph\n    Text \"a\"\n";
    for source in [
        "::: note\na\n:::\n",
        "::: {.note}\na\n:::\n",
        ":::::: note ::::::\na\n:::\n",
        ":::: note\n::: title\nNote\n:::\n\na\n::::\n",
    ] {
        assert_eq!(shape(&pandoc, source), note, "{source:?}");
    }
    for source in [
        "::: Note\na\n:::\n",
        "::: {.note .big}\na\n:::\n",
        "::: {#n .note}\na\n:::\n",
        "::: admonition\na\n:::\n",
        "::: warnings\na\n:::\n",
        ":::: note\n::: title\nT\n:::\n::::\n",
        ":::: note\n::: title\n- T\n:::\n\na\n::::\n",
    ] {
        let shape = shape(&pandoc, source);
        assert!(
            shape.starts_with("Opaque:md:FENCED_DIV"),
            "{source:?}: {shape}"
        );
    }
}

/// Links by name lead in and out of an admonition, as docutils has them.
#[test]
fn names_reach_into_an_admonition() {
    let rst = "\
See `the page`_.

.. note::

   And `the page`_.

   .. _the page: https://example.org/
";
    let shape = shape(&Rst, rst);
    assert_eq!(shape.matches("Link\n").count(), 2, "{shape}");
    assert!(shape.contains("  LinkDefinition"), "{shape}");
    for (name, writer, reader) in formats().into_iter().skip(1) {
        let text = view(Rst, rst, writer);
        assert_eq!(means(&*reader, &text), means(&Rst, rst), "{name}: {text}");
    }
}

// Generated documents.

fn words() -> impl Strategy<Value = Spec> {
    prop::sample::select(vec![
        "one",
        "Note",
        "Danger",
        "a : b",
        ":f: g",
        ":class: tip",
        "1. n",
        "[!NOTE]",
        "* s",
        "::",
        ":::",
        "::: x",
        "|p| _",
        "a | b",
        "<c>",
        "#h",
        "x y",
        "..",
        "\"q\"",
        "[l]: m",
        "a*b",
        "**",
        "T::",
        "[ ] t",
        "note::",
    ])
    .prop_map(Spec::text)
}

fn inlines() -> impl Strategy<Value = Vec<Spec>> {
    prop_oneof![
        3 => words().prop_map(|w| vec![w]),
        1 => words().prop_map(|w| vec![Spec::emphasis(vec![w])]),
        1 => words().prop_map(|w| vec![Spec::strong(vec![w])]),
        1 => prop::sample::select(vec!["-f", "a : b", "x`y", "::"])
            .prop_map(|c| vec![Spec::inline_code(c)]),
        1 => words().prop_map(|w| vec![
            Spec::strong(vec![w]),
            Spec::text(" and "),
            Spec::inline_code("c"),
        ]),
        1 => words().prop_map(|w| vec![
            Spec::text("see "),
            Spec::new(Kind::Link).attr("target", "u").child(w),
        ]),
    ]
}

fn admonition(blocks: BoxedStrategy<Vec<Spec>>) -> impl Strategy<Value = Spec> {
    let title = prop::option::of(inlines());
    let kind = prop::option::of(prop::sample::select(ADMONITIONS.to_vec()));
    (kind, title, blocks).prop_map(|(kind, title, blocks)| {
        let mut out = Spec::new(Kind::Admonition);
        let named = |t: &Vec<Spec>| {
            let name = Spec::text(&omega_core::admonition_name(kind.unwrap_or("x")));
            *t == [name]
        };
        let title = title.filter(|t| !named(t));
        if let Some(kind) = kind {
            out = out.attr("kind", kind);
        }
        // One with no kind has a title.
        let title = title.or_else(|| kind.is_none().then(|| vec![Spec::text("T")]));
        let title = title.map(|t| Spec::new(Kind::AdmonitionTitle).children(t));
        out.children(title).children(blocks)
    })
}

fn blocks() -> BoxedStrategy<Vec<Spec>> {
    let opaque = |format, kind: &str, raw: &str| {
        let kind = kind.to_owned();
        Spec::new(Kind::Opaque { format, kind }).attr("raw", raw)
    };
    let leaf = prop_oneof![
        5 => inlines().prop_map(Spec::paragraph_of),
        1 => Just(Spec::code_block(Some("sh"), "x\n\n  y\n")),
        1 => Just(Spec::code_block(None, ":::\n> x\n")),
        1 => Just(opaque("adoc", "OPEN_BLOCK", "--\na\n\n b\n--\n")),
        1 => Just(opaque("rst", "DIRECTIVE", ".. topic:: a\n\n   b")),
        1 => Just(opaque("rst", "DIRECTIVE", ".. note::")),
        1 => Just(opaque("rst", "DIRECTIVE", ".. note::\n   :name: n\n\n   b")),
    ];
    leaf.prop_recursive(3, 24, 3, |inner| {
        let some = prop::collection::vec(inner.clone(), 1..3);
        prop_oneof![
            1 => some.clone().prop_map(Spec::block_quote),
            1 => prop::collection::vec(some.clone(), 1..3).prop_map(Spec::bullet_list),
            1 => prop::collection::vec(some.clone(), 1..3)
                .prop_map(|items| Spec::ordered_list(1, items)),
            4 => admonition(some.boxed()),
        ]
    })
    .prop_map(|block| vec![block])
    .boxed()
}

fn document(blocks: &[Spec]) -> omega_core::Tree {
    Spec::new(Kind::Section { level: 1 })
        .child(Spec::new(Kind::Title).child(Spec::text("T")))
        .children(blocks.iter().cloned())
        .to_tree()
}

/// The same blocks with each admonition a quote that begins with its title, so
/// that what a format changes in any document isn't laid to admonitions.
fn quoted(blocks: &[Spec]) -> Vec<Spec> {
    let as_quote = |block: &Spec| match block.kind {
        Kind::Admonition => Spec::block_quote(quoted(&block.children)),
        Kind::AdmonitionTitle => Spec::paragraph_of(block.children.clone()),
        _ => Spec {
            children: quoted(&block.children),
            ..block.clone()
        },
    };
    blocks.iter().map(as_quote).collect()
}

fn lost(blocks: &[Spec], writer: &dyn Project, reader: &dyn Embed) -> Option<String> {
    let tree = document(blocks);
    let text = writer.project(&tree, "");
    (means(reader, &text) != tree.semantic("")).then_some(text)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1500))]

    #[test]
    fn generated_admonitions_keep_their_meaning(
        blocks in prop::collection::vec(blocks(), 1..4)
    ) {
        let blocks: Vec<Spec> = blocks.into_iter().flatten().collect();
        for (name, writer, reader) in formats() {
            if let Some(text) = lost(&blocks, writer, &*reader)
                && lost(&quoted(&blocks), writer, &*reader).is_none()
            {
                let tree = document(&blocks);
                let (want, got) = (tree.semantic(""), means(&*reader, &text));
                let at = want.iter().zip(&got).position(|(a, b)| a != b);
                let at = at.unwrap_or(want.len().min(got.len()));
                panic!("{name}: {text}\nwanted {:?}\ngot {:?}", want.get(at), got.get(at));
            }
        }
    }
}

fn row(session: &Session<impl Embed>, n: usize) -> Id {
    session.id(session.tree().preorder()[n])
}

/// The rows of `text` whose kind is `kind`.
fn rows_of(reader: &impl Embed, text: &str, kind: &Kind) -> Vec<usize> {
    let tree = reader.embed(text);
    let kinds = tree.preorder().into_iter().map(|n| &tree.node(n).kind);
    kinds
        .enumerate()
        .filter_map(|(n, k)| (k == kind).then_some(n))
        .collect()
}

/// Every write a container takes, on `text`: an admonition that holds the
/// paragraph `One.`, and then the paragraph `end`. `more` is `text` with the
/// paragraph `More.` after `One.`.
fn check_writes<E: Embed + Clone>(reader: E, text: &str, more: &str) {
    let one = *rows_of(&reader, text, &Kind::Paragraph).first().unwrap();
    let end = *rows_of(&reader, text, &Kind::Paragraph).last().unwrap();
    let admonition = rows_of(&reader, text, &Kind::Admonition)[0];
    let titled = rows_of(&reader, text, &Kind::AdmonitionTitle).len();
    let open = || Session::open(reader.clone(), text.to_owned());
    let mut s = open();
    s.insert_source(row(&s, admonition), 1 + titled, "More.\n")
        .unwrap();
    assert_eq!(s.flush(), more);
    // And back out of it.
    let second = rows_of(&reader, more, &Kind::Paragraph)[1];
    s.delete(row(&s, second)).unwrap();
    assert_eq!(s.flush(), text);
    let mut s = open();
    s.replace_block(row(&s, one), "Changed *it*.\nTwice.\n")
        .unwrap();
    let held = s.own_text(row(&s, one)).unwrap();
    assert_eq!(held.trim_end(), "Changed *it*.\nTwice.");
    // Its only block stays; the admonition goes whole, its mark with it.
    let mut s = open();
    let only = s.delete(row(&s, one));
    assert!(
        matches!(only, Err(WriteError::Inexpressible(_))),
        "{only:?}"
    );
    s.delete(row(&s, admonition)).unwrap();
    assert_eq!(s.flush(), "end\n");
    let mut s = open();
    let root = row(&s, 0);
    s.move_block(row(&s, admonition), root, 1).unwrap();
    let body = text.strip_suffix("\n\nend\n").unwrap();
    assert_eq!(s.flush().trim_end(), format!("end\n\n{body}"));
    // A block goes in.
    let mut s = open();
    let into = row(&s, admonition);
    s.move_block(row(&s, end), into, 1 + titled).unwrap();
    assert_eq!(rows_of(&reader, s.flush(), &Kind::Paragraph).len(), 2);
    let shape = shape(&reader, s.flush());
    assert!(
        shape.ends_with("  Paragraph\n    Text \"end\"\n"),
        "{shape}"
    );
    // Nothing goes above a title.
    if titled == 1 {
        let mut s = open();
        assert!(s.insert_source(row(&s, admonition), 0, "x\n").is_err());
        assert_eq!(s.flush(), text);
    }
}

#[test]
fn writes_inside_an_admonition() {
    let more = |text: &str, prefix: &str| {
        text.replace(
            "One.\n",
            &format!("One.\n{}\n{prefix}More.\n", prefix.trim()),
        )
    };
    for text in [
        ".. note:: One.\n\nend\n",
        ".. note::\n   One.\n\nend\n",
        ".. note::\n\n   One.\n\nend\n",
        ".. admonition:: T\n   :class: tip\n\n   One.\n\nend\n",
    ] {
        check_writes(Rst, text, &more(text, "   "));
    }
    let gfm = md(Flavor::Gfm);
    for text in [
        "> [!NOTE]\n> One.\n\nend\n",
        "<!-- omega:admonition error -->\n\n> [!CAUTION]\n> **Error**\n>\n> One.\n\nend\n",
        "<!-- omega:admonition -->\n\n> **T**\n>\n> One.\n\nend\n",
    ] {
        check_writes(gfm.clone(), text, &more(text, "> "));
    }
    let pandoc = md(Flavor::Pandoc);
    for text in [
        "::: note\nOne.\n:::\n\nend\n",
        ":::: note\n::: title\nT\n:::\n\nOne.\n::::\n\nend\n",
    ] {
        check_writes(pandoc.clone(), text, &more(text, ""));
    }
}

#[test]
fn a_title_is_edited_only_as_a_title() {
    fn check(reader: impl Embed, text: &str) {
        let title = rows_of(&reader, text, &Kind::AdmonitionTitle)[0];
        let mut s = Session::open(reader, text.to_owned());
        let held = s.text(row(&s, title)).unwrap().to_owned();
        assert_eq!(held.trim_end(), "T *x*");
        let written = held.replace("T *x*", "New *t*");
        assert_eq!(s.replace_typed(row(&s, title), &written), Ok(None));
        assert_eq!(s.flush(), text.replace("T *x*", "New *t*"));
    }
    check(Rst, ".. admonition:: T *x*\n\n   a\n");
    let marked = "<!-- omega:admonition -->\n\n> **T *x***\n>\n> a\n";
    check(md(Flavor::CommonMark), marked);
    let div = ":::: note\n::: title\nT *x*\n:::\n\na\n::::\n";
    check(md(Flavor::Pandoc), div);
}

/// Two edits to different paragraphs of one admonition merge, and a change of
/// its kind is one of the two.
#[test]
fn edits_inside_an_admonition_merge() {
    let base = ".. note::\n\n   One.\n\n   Two.\n\n   Three.\n\nend\n";
    let ours = base.replace("One.", "One, changed.");
    let theirs = base.replace("Three.", "Three, changed.");
    let merged = omega_core::merge3(&Rst, base, &ours, &theirs).unwrap();
    assert_eq!(merged.text, ours.replace("Three.", "Three, changed."));
    let theirs = base.replace("note", "warning");
    let merged = omega_core::merge3(&Rst, base, &ours, &theirs);
    // Whichever way it goes, neither change is dropped without a word.
    if let Ok(merged) = merged {
        assert_eq!(merged.text, ours.replace("note", "warning"));
    }
}
