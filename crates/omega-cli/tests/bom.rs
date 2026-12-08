//! A UTF-8 byte order mark at the start of a file is trivia of the document:
//! the text reads as it does without it, and a write leaves it where it is
//! (README, "Byte order mark").

use omega_core::{Embed, Enclose, Id, Kind, Retype, Session, WriteError};
use omega_md::{CommonMark, Flavor, Panache};
use omega_rst::{Rst, RstProjector};

const BOM: &str = "\u{feff}";

const MARKDOWN: &[&str] = &[
    "# T\n\ntext one. more.\n\n## U\n\nlast\n",
    "T\n=\n\ntext\n",
    "- a\n- b\n- c\n\nafter\n",
    "1. a\n2. b\n",
    "> q\n>\n> r\n\np\n",
    "```\ncode\n```\n\np\n",
    "one two. three.\n\nfour\n",
    "---\ntitle: x\n---\n\n# H\n",
    "***\n\np\n",
    "# T\r\n\r\na\r\n\r\nb\r\n",
    "\n# T\n",
    "[r]: /u\n\n[a][r]\n",
    "only",
    "",
];

const RST: &[&str] = &[
    "T\n=\n\ntext one. more.\n\nU\n-\n\nlast\n",
    "=\nT\n=\n\ntext\n",
    "- a\n- b\n- c\n\nafter\n",
    "1. a\n2. b\n",
    "   q\n\np\n",
    ".. note::\n\n   n\n\np\n",
    "one two. three.\n\nfour\n",
    ":field: x\n\np\n",
    "intro::\n\n    code\n\np\n",
    "only",
    "",
];

type Op<E> = Box<dyn Fn(&mut Session<E>, &[Id]) -> Result<(), WriteError>>;

/// Every write, at every row (and pair of places) of a tree of `rows` nodes.
fn operations<E: Embed + 'static>(rows: usize) -> Vec<(String, Op<E>)> {
    let mut ops: Vec<(String, Op<E>)> = Vec::new();
    let mut add = |name: String, op: Op<E>| ops.push((name, op));
    for r in 0..rows {
        add(format!("delete {r}"), Box::new(move |s, i| s.delete(i[r])));
        // Row 0 is the document, whose replacement is the whole file.
        if r > 0 {
            add(
                format!("replace {r}"),
                Box::new(move |s, i| s.replace(i[r], "new")),
            );
        }
        for index in 0..4 {
            add(
                format!("insert {r} {index}"),
                Box::new(move |s, i| s.insert_source(i[r], index, "new\n").map(drop)),
            );
            add(
                format!("insert section {r} {index}"),
                Box::new(move |s, i| s.insert_section(i[r], index, "New").map(drop)),
            );
            for to in 0..rows {
                add(
                    format!("move {r} {to} {index}"),
                    Box::new(move |s, i| s.move_block(i[r], i[to], index)),
                );
            }
        }
        for with in [Enclose::Quote, Enclose::Item, Enclose::List] {
            add(
                format!("enclose {r} {with:?}"),
                Box::new(move |s, i| s.enclose(&[i[r]], with).map(drop)),
            );
        }
        add(
            format!("enclose section {r}"),
            Box::new(move |s, i| s.enclose_section(&[i[r]], "New").map(drop)),
        );
        add(
            format!("dissolve {r}"),
            Box::new(move |s, i| s.dissolve(i[r])),
        );
        add(format!("nest {r}"), Box::new(move |s, i| s.nest_item(i[r])));
        add(
            format!("unnest {r}"),
            Box::new(move |s, i| s.unnest_item(i[r])),
        );
        add(
            format!("section in {r}"),
            Box::new(move |s, i| s.section_in(i[r])),
        );
        add(
            format!("section out {r}"),
            Box::new(move |s, i| s.section_out(i[r])),
        );
        for by in [-1, 1] {
            add(
                format!("shift {r} {by}"),
                Box::new(move |s, i| s.shift_heading(i[r], by)),
            );
        }
        for to in [Retype::Paragraph, Retype::Heading { level: 1 }] {
            add(
                format!("retype {r} {to:?}"),
                Box::new(move |s, i| s.retype(i[r], to).map(drop)),
            );
        }
        add(
            format!("split {r}"),
            Box::new(move |s, i| s.split(i[r], 8).map(drop)),
        );
        if r + 1 < rows {
            for next in r + 1..rows {
                add(
                    format!("merge {r} {next}"),
                    Box::new(move |s, i| s.merge(i[r], i[next])),
                );
            }
        }
    }
    ops
}

fn ids<E: Embed>(session: &Session<E>) -> Vec<Id> {
    session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .collect()
}

/// The kinds and values a reading gives, without positions.
fn meaning<E: Embed>(embedder: &E, source: &str) -> Vec<String> {
    embedder
        .embed(source)
        .semantic(source)
        .into_iter()
        .map(|entry| format!("{entry:?}"))
        .collect()
}

fn check<E: Embed + Clone + 'static>(embedder: &E, plain: &str, failures: &mut Vec<String>) {
    let marked = format!("{BOM}{plain}");
    if meaning(embedder, &marked) != meaning(embedder, plain) {
        failures.push(format!("{plain:?}: reads differently with the mark"));
        return;
    }
    let tree = embedder.embed(&marked);
    for node in tree.preorder() {
        let node = tree.node(node);
        if node.kind != Kind::Document {
            assert!(node.extent().start >= BOM.len(), "{plain:?}: {node:?}");
        }
    }
    let rows = tree.preorder().len();
    for (name, op) in operations::<E>(rows) {
        let run = |source: &str| {
            let mut session = Session::open(embedder.clone(), source.to_owned());
            let ids = ids(&session);
            let result = op(&mut session, &ids);
            (
                result.map_err(|e| std::mem::discriminant(&e)),
                session.flush().to_owned(),
            )
        };
        let (plain_result, plain_text) = run(plain);
        let (marked_result, marked_text) = run(&marked);
        let expected = format!("{BOM}{plain_text}");
        if plain_result != marked_result || marked_text != expected {
            failures.push(format!(
                "{plain:?} {name}: {plain_result:?} {plain_text:?}, with the mark {marked_result:?} {marked_text:?}"
            ));
        }
    }
}

fn report(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{} failures, first:\n{}",
        failures.len(),
        failures[..failures.len().min(12)].join("\n")
    );
}

#[test]
fn replacing_the_document_replaces_the_mark_too() {
    let mut session = Session::open(Panache::default(), format!("{BOM}# T\n"));
    let root = session.id(session.tree().root());
    session.replace(root, &format!("{BOM}# U\n")).unwrap();
    assert_eq!(session.flush(), format!("{BOM}# U\n"));
    let root = session.id(session.tree().root());
    session.replace(root, "plain\n").unwrap();
    assert_eq!(session.flush(), "plain\n");
}

#[test]
fn a_lock_after_the_mark_starts_after_it() {
    for (swap, panic) in [(Some("# T"), None), (None, Some("# T"))] {
        let mut reader = Panache::default();
        reader = match (swap, panic) {
            (Some(mark), _) => reader.failing_on(mark),
            (_, Some(mark)) => reader.panicking_on(mark),
            _ => unreachable!(),
        };
        let plain = "# T\n\ntext\n\nmore\n";
        let mut failures = Vec::new();
        check(&reader, plain, &mut failures);
        report(failures);
        let diagnoses = |source: &str| {
            let session = Session::open(reader.clone(), source.to_owned());
            session
                .lock_causes()
                .into_iter()
                .map(|(_, d)| (d.cause, d.mismatch))
                .collect::<Vec<_>>()
        };
        let moved: Vec<_> = diagnoses(plain)
            .into_iter()
            .map(|(cause, at)| (cause, at.map(|at| at + BOM.len())))
            .collect();
        assert!(!moved.is_empty());
        assert_eq!(diagnoses(&format!("{BOM}{plain}")), moved);
    }
}

#[test]
fn a_write_through_a_foreign_view_keeps_the_mark() {
    let mut session = Session::open(Panache::default(), format!("{BOM}# T\n\ntext\n"));
    let paragraph = ids(&session)
        .into_iter()
        .find(|&id| {
            let node = session.node(id).unwrap();
            session.tree().node(node).kind == Kind::Paragraph
        })
        .unwrap();
    let via = omega_core::Via {
        writer: &RstProjector,
        reader: &Rst,
    };
    session.put(paragraph, "*new*\n", via, &CommonMark).unwrap();
    assert_eq!(session.flush(), format!("{BOM}# T\n\n*new*\n"));
}

#[test]
fn markdown_reads_and_writes_the_same_after_a_byte_order_mark() {
    let mut failures = Vec::new();
    for flavor in [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc] {
        for plain in MARKDOWN {
            check(&Panache::new(flavor), plain, &mut failures);
        }
    }
    report(failures);
}

#[test]
fn rst_reads_and_writes_the_same_after_a_byte_order_mark() {
    let mut failures = Vec::new();
    for plain in RST {
        check(&Rst, plain, &mut failures);
    }
    report(failures);
}
