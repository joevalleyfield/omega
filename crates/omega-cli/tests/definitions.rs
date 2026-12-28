//! Definition lists in every format (README, "Definition lists"): what the
//! front ends read, what each view writes, and that a list keeps its meaning
//! across every pair of formats and under writes.

use omega_core::{Embed, Id, Kind, Project, Session, Spec, WriteError};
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
    vec![
        ("rst", &RstProjector, Box::new(Rst)),
        (
            "commonmark",
            &CommonMark,
            Box::new(Panache::new(Flavor::CommonMark)),
        ),
        ("gfm", &Gfm, Box::new(Panache::new(Flavor::Gfm))),
        ("pandoc", &Pandoc, Box::new(Panache::new(Flavor::Pandoc))),
    ]
}

/// The structure of `text` as indented lines: kinds, and text in quotes.
fn shape(reader: &dyn Embed, text: &str) -> String {
    let mut out = String::new();
    for (depth, kind, attrs) in means(reader, text).into_iter().skip(1) {
        let kind = match kind {
            Kind::Opaque { format, kind } => format!("Opaque:{format}:{kind}"),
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

const RST_LIST: &str = "\
-f : flag
    Force it.

    - more

two *words*
    .. omega:same-as-next

three
    One.

    .. omega:definition

    Another.

four
    .. omega:no-definition

five
    ..
";

const SHAPE: &str = "\
DefinitionList
  DefinitionItem
    Term
      Text \"a\"
    Classifier
      Text \"flag\"
    Definition
      Paragraph
        Text \"Force it.\"
      BulletList
        ListItem
          Paragraph
            Text \"more\"
  DefinitionItem
    Term
      Text \"two \"
      Emphasis
        Text \"words\"
    Term
      Text \"three\"
    Definition
      Paragraph
        Text \"One.\"
    Definition
      Paragraph
        Text \"Another.\"
  DefinitionItem
    Term
      Text \"four\"
  DefinitionItem
    Term
      Text \"five\"
    Definition
";

/// [`RST_LIST`] with a term that isn't an option.
fn rst_list() -> String {
    RST_LIST.replace("-f", "a")
}

#[test]
fn every_format_reads_and_writes_its_own_spelling() {
    let rst = rst_list();
    assert_eq!(shape(&Rst, &rst), SHAPE);
    let tree = Rst.embed(&rst);
    assert_eq!(RstProjector.project_own(&tree, &rst), rst);
    let marked = "\
<!-- omega:definitions -->

- a : <!-- omega:classifier -->flag

  Force it.

  - more

- two *words*\\
  three

  One.

  <!-- omega:definition -->

  Another.

- four

- five

  <!-- omega:definition -->
";
    assert_eq!(view(Rst, &rst, &CommonMark), marked);
    assert_eq!(view(Rst, &rst, &Gfm), marked);
    assert_eq!(shape(&Panache::new(Flavor::CommonMark), marked), SHAPE);
    let pandoc = "\
a : <!-- omega:classifier -->flag
:   Force it.

    - more

two *words*, <!-- omega:term -->three
:   One.

:   Another.

four
:   <!-- omega:no-definition -->

five
:
";
    assert_eq!(view(Rst, &rst, &Pandoc), pandoc);
    assert_eq!(shape(&Panache::new(Flavor::Pandoc), pandoc), SHAPE);
    assert_eq!(
        view(Panache::new(Flavor::Pandoc), pandoc, &RstProjector),
        rst
    );
}

#[test]
fn a_mark_that_does_not_fit_is_a_comment() {
    let md = Panache::new(Flavor::CommonMark);
    let comment = "Opaque:md:HTML_BLOCK \"<!-- omega:definitions -->";
    for after in [
        "text\n",
        "1. a\n",
        "- [ ] a\n",
        "- # a\n",
        "- *a\\\n  b*\n",
        "",
    ] {
        let source = format!("<!-- omega:definitions -->\n\n{after}");
        let shape = shape(&md, &source);
        assert!(shape.starts_with(comment), "{source:?}: {shape}");
        assert!(!shape.contains("Definition"), "{source:?}: {shape}");
    }
    // The marks inside a list mean nothing outside one.
    let source = "- a\n\n  <!-- omega:definition -->\n\n  b\n";
    assert!(!shape(&md, source).contains("Definition"));
    // In rST the last item has no next one to share with.
    let source = "a\n    .. omega:same-as-next\n";
    assert_eq!(
        shape(&Rst, source),
        "DefinitionList\n  DefinitionItem\n    Term\n      Text \"a\"\n    Definition\n      \
         Opaque:rst:COMMENT \".. omega:same-as-next\"\n"
    );
}

#[test]
fn an_rst_term_that_says_nothing_leaves_its_list_opaque() {
    assert_eq!(
        shape(&Rst, "\\\n a\n"),
        "Opaque:rst:DEFINITION_LIST \"\\\\\\n a\"\n"
    );
}

#[test]
fn lists_side_by_side_stay_apart() {
    let rst = "a\n    b\n\n..\n\nc\n    d\n";
    assert_eq!(shape(&Rst, rst).matches("DefinitionList").count(), 2);
    for (name, writer, reader) in formats() {
        let text = if name == "rst" {
            writer.project_own(&Rst.embed(rst), rst)
        } else {
            view(Rst, rst, writer)
        };
        assert_eq!(means(&*reader, &text), means(&Rst, rst), "{name}: {text}");
    }
    // A bullet list after a marked one is not more of it.
    let rst = "a\n    b\n\n- c\n\nd\n    e\n";
    let text = view(Rst, rst, &CommonMark);
    assert!(text.contains("\n* c\n"), "{text}");
    let md = Panache::new(Flavor::CommonMark);
    assert_eq!(means(&md, &text), means(&Rst, rst), "{text}");
}

#[test]
fn text_that_looks_like_a_mark_is_text() {
    let rst = "a \\: b, c\n    d\n\n\\-x : y \\: z\n    e\n";
    let meant = means(&Rst, rst);
    assert_eq!(
        meant
            .iter()
            .filter(|(_, kind, _)| *kind == Kind::Classifier)
            .count(),
        1
    );
    for (name, writer, reader) in formats() {
        let text = if name == "rst" {
            writer.project_own(&Rst.embed(rst), rst)
        } else {
            view(Rst, rst, writer)
        };
        assert_eq!(means(&*reader, &text), meant, "{name}: {text}");
    }
}

// Generated documents.

fn words() -> impl Strategy<Value = Spec> {
    prop::sample::select(vec![
        "one",
        "-x",
        "--long=<v>",
        "a : b",
        "a, b",
        "1. n",
        "term::",
        ":f: g",
        "* s",
        "~ t",
        "|p| _",
        "a | b",
        "<c>",
        "#h",
        "x y",
        "..",
        "(a) b",
        "\"q\"",
        "[l]: m",
        "Table: t",
    ])
    .prop_map(Spec::text)
}

fn inlines() -> impl Strategy<Value = Vec<Spec>> {
    prop_oneof![
        words().prop_map(|w| vec![w]),
        words().prop_map(|w| vec![Spec::emphasis(vec![w])]),
        prop::sample::select(vec!["-f", "a : b", "x`y", "--a, --b"])
            .prop_map(|c| vec![Spec::inline_code(c)]),
        (words(), Just(())).prop_map(|(w, ())| vec![Spec::inline_code("c"), Spec::text(" : "), {
            Spec::strong(vec![w])
        }]),
    ]
}

fn definition_list(blocks: BoxedStrategy<Vec<Spec>>) -> impl Strategy<Value = Spec> {
    let part = |kind: Kind, held: Vec<Spec>| Spec::new(kind).children(held);
    let term = (inlines(), prop::collection::vec(inlines(), 0..2));
    let item = (
        prop::collection::vec(term, 1..4),
        prop::collection::vec(blocks, 0..3),
    )
        .prop_map(move |(terms, definitions)| {
            let mut item = Spec::new(Kind::DefinitionItem);
            for (term, classifiers) in terms {
                item = item.child(part(Kind::Term, term));
                item = item.children(classifiers.into_iter().map(|c| part(Kind::Classifier, c)));
            }
            item.children(definitions.into_iter().map(|d| part(Kind::Definition, d)))
        });
    prop::collection::vec(item, 1..4)
        .prop_map(|items| Spec::new(Kind::DefinitionList).children(items))
}

fn blocks() -> BoxedStrategy<Vec<Spec>> {
    let leaf = prop_oneof![
        3 => inlines().prop_map(Spec::paragraph_of),
        1 => Just(Spec::code_block(Some("sh"), "x\n\n  y\n")),
        1 => Just(Spec::code_block(None, "x\n")),
        1 => Just(Spec::new(Kind::Opaque { format: "adoc", kind: "OPEN_BLOCK".into() })
            .attr("raw", "--\na\n\n b\n--\n")),
        1 => Just(Spec::new(Kind::Opaque { format: "rst", kind: "DIRECTIVE".into() })
            .attr("raw", ".. container:: a\n\n   b")),
    ];
    leaf.prop_recursive(3, 24, 3, |inner| {
        let some = prop::collection::vec(inner.clone(), 1..3);
        prop_oneof![
            some.clone().prop_map(Spec::block_quote),
            prop::collection::vec(some.clone(), 1..3).prop_map(Spec::bullet_list),
            prop::collection::vec(some, 1..3).prop_map(|items| Spec::ordered_list(1, items)),
            definition_list(prop::collection::vec(inner, 0..3).boxed()),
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

/// Whether the projector or reader `name` is known to change something in
/// this document that has nothing to do with its definition lists: the same
/// blocks without them (each list's definitions put in a bullet list) change
/// too.
fn flat(blocks: &[Spec]) -> Vec<Spec> {
    blocks
        .iter()
        .map(|block| match block.kind {
            Kind::DefinitionList => Spec::bullet_list(
                block
                    .children
                    .iter()
                    .map(|item| {
                        item.children
                            .iter()
                            .flat_map(|part| match part.kind {
                                Kind::Definition => flat(&part.children),
                                _ => vec![Spec::paragraph_of(part.children.clone())],
                            })
                            .collect()
                    })
                    .collect(),
            ),
            _ => Spec {
                children: flat(&block.children),
                ..block.clone()
            },
        })
        .collect()
}

fn lost(blocks: &[Spec], writer: &dyn Project, reader: &dyn Embed) -> Option<String> {
    let tree = document(blocks);
    let text = writer.project(&tree, "");
    (means(reader, &text) != tree.semantic("")).then_some(text)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1500))]

    #[test]
    fn generated_lists_keep_their_meaning(blocks in prop::collection::vec(blocks(), 1..4)) {
        let blocks: Vec<Spec> = blocks.into_iter().flatten().collect();
        for (name, writer, reader) in formats() {
            if let Some(text) = lost(&blocks, writer, &*reader)
                && lost(&flat(&blocks), writer, &*reader).is_none()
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

#[test]
fn writes_inside_a_definition() {
    let rst = "a\n    One.\n\nb\n    Two.\n\nend\n";
    let pandoc = "a\n:   One.\n\nb\n:   Two.\n\nend\n";
    let marked = "<!-- omega:definitions -->\n\n- a\n\n  One.\n\n- b\n\n  Two.\n\nend\n";
    fn check<E: Embed + Clone>(reader: E, text: &str, added: &str, without: &str) {
        let one = rows_of(&reader, text, &Kind::Paragraph)[0];
        let definition = rows_of(&reader, text, &Kind::Definition)[0];
        let item = rows_of(&reader, text, &Kind::DefinitionItem)[0];
        let list = rows_of(&reader, text, &Kind::DefinitionList)[0];
        let open = || Session::open(reader.clone(), text.to_owned());
        let mut s = open();
        s.insert_source(row(&s, definition), 1, "More.\n").unwrap();
        assert_eq!(s.flush(), added);
        // The only block of a definition stays; its item can go.
        let mut s = open();
        let only = s.delete(row(&s, one));
        assert!(
            matches!(only, Err(WriteError::Inexpressible(_))),
            "{only:?}"
        );
        assert_eq!(s.flush(), text);
        s.delete(row(&s, item)).unwrap();
        assert_eq!(s.flush(), without);
        let mut s = open();
        s.replace_block(row(&s, one), "Changed *it*.\n").unwrap();
        assert_eq!(s.flush(), text.replace("One.", "Changed *it*."));
        // The list goes whole, its mark with it, and moves whole.
        let mut s = open();
        s.delete(row(&s, list)).unwrap();
        assert_eq!(s.flush(), "end\n");
        let mut s = open();
        let root = row(&s, 0);
        s.move_block(row(&s, list), root, 1).unwrap();
        let body = text.strip_suffix("\n\nend\n").unwrap();
        assert_eq!(s.flush().trim_end(), format!("end\n\n{body}"));
        // An entry has no place outside its list, and nothing goes in beside
        // its terms.
        let mut s = open();
        assert!(s.move_block(row(&s, item), root, 0).is_err());
        assert!(s.insert_source(row(&s, item), 1, "x\n").is_err());
        assert_eq!(s.flush(), text);
    }
    check(
        Rst,
        rst,
        "a\n    One.\n\n    More.\n\nb\n    Two.\n\nend\n",
        "b\n    Two.\n\nend\n",
    );
    check(
        Panache::new(Flavor::Pandoc),
        pandoc,
        "a\n:   One.\n\n    More.\n\nb\n:   Two.\n\nend\n",
        "b\n:   Two.\n\nend\n",
    );
    check(
        Panache::new(Flavor::CommonMark),
        marked,
        &marked.replace("One.\n", "One.\n\n  More.\n"),
        "<!-- omega:definitions -->\n\n- b\n\n  Two.\n\nend\n",
    );
}

#[test]
fn a_term_is_edited_only_as_a_term() {
    let rst = "a\n    One.\n\nend\n";
    let term = rows_of(&Rst, rst, &Kind::Term)[0];
    let mut s = Session::open(Rst, rst.to_owned());
    assert_eq!(s.replace_typed(row(&s, term), "a *b*\n"), Ok(None));
    assert_eq!(s.flush(), "a *b*\n    One.\n\nend\n");
}
