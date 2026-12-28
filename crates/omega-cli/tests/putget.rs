//! Writes through a foreign view over the corpus, both directions (README,
//! "Writes through a foreign view"). Every write is held to
//! `omega_core::laws::put_through`, which also checks that byte-exact PutGet
//! holds exactly when the content is the view's own spelling.
//!
//! Three kinds of content are written:
//! - **the view itself**, over each block (GetPut);
//! - **an edit made in the view**: the view of the block with a word added to
//!   its first text or a line to its code;
//! - **hand-written content**: each top-level block of the corpus in the
//!   view's format, in its author's spelling, written over a paragraph of a
//!   corpus document in the other format, and inserted after it.
//!
//! `cargo test -p omega-cli --test putget -- --nocapture` prints the counts.
//! With `OMEGA_PUTGET_DUMP=DIR`, every document an accepted write into rST
//! gives is saved beside the original, for docutils to read.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use omega_core::laws::{PutOutcome, put_through};
use omega_core::{Embed, Id, Kind, Project, PutError, Session, Via, WriteError};
use omega_md::{CommonMark, Panache};
use omega_roundtrip::{CORPUS, Format, discover};
use omega_rst::{Rst, RstProjector};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn documents(format: Format) -> Vec<(String, String)> {
    discover(&root(), CORPUS)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == format)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path.to_string_lossy().into_owned(), text)
        })
        .collect()
}

/// Counts by what was written and what came of it.
#[derive(Default)]
struct Tally(BTreeMap<(&'static str, String), usize>);

impl Tally {
    fn add(&mut self, what: &'static str, outcome: &Result<PutOutcome, PutError>) {
        let outcome = match outcome {
            Ok(PutOutcome::Unchanged) => "unchanged".to_owned(),
            Ok(PutOutcome::Written { exact, declared }) => format!(
                "written, view {}{}",
                if *exact {
                    "gives the bytes"
                } else {
                    "gives the meaning"
                },
                if *declared { ", role declared" } else { "" }
            ),
            Err(refused) => {
                let name = format!("{refused:?}");
                format!("refused: {}", name.split('(').next().unwrap())
            }
        };
        *self.0.entry((what, outcome)).or_default() += 1;
    }

    fn print(&self, direction: &str) {
        println!("== {direction}");
        for ((what, outcome), count) in &self.0 {
            println!("{count:6}  {what}: {outcome}");
        }
    }
}

thread_local!(static DUMPED: Cell<usize> = const { Cell::new(0) });

fn dump(before: &str, after: &str) {
    let Ok(dir) = std::env::var("OMEGA_PUTGET_DUMP") else {
        return;
    };
    let n = DUMPED.with(|d| d.replace(d.get() + 1));
    std::fs::write(format!("{dir}/{n}.before.rst"), before).unwrap();
    std::fs::write(format!("{dir}/{n}.after.rst"), after).unwrap();
}

/// The blocks a view can be asked to write.
fn blocks<E: Embed>(session: &Session<E>, via: Via<'_>) -> Vec<Id> {
    session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .filter(|&id| session.view_blocks(&[id], via).is_ok())
        .collect()
}

/// The view of the block, edited as someone using the view might: a word
/// added to its first run of text, or a line to its code.
fn edited<E: Embed>(session: &Session<E>, id: Id, via: Via<'_>) -> Option<String> {
    let node = session.node(id)?;
    let mut alone = session.tree().forest(&[node]);
    for n in alone.preorder() {
        let kind = alone.node(n).kind.clone();
        let value = alone.node(n).attrs.get("value").cloned();
        match (kind, value) {
            (Kind::Text, Some(value)) => alone.set_attr(n, "value", format!("added {value}")),
            (Kind::CodeBlock, Some(value)) => {
                alone.set_attr(n, "value", format!("{value}added\n"));
            }
            _ => continue,
        }
        return Some(via.writer.project(&alone, session.flush()));
    }
    None
}

/// Every top-level block of the corpus documents in `format`, as its author
/// spelled it.
fn hand_written(format: Format, front: &impl Embed) -> Vec<String> {
    let mut out = Vec::new();
    for (_, text) in documents(format) {
        let tree = front.embed(&text);
        for node in tree.preorder() {
            let inner = &tree.node(node).kind;
            if !matches!(inner, Kind::Document | Kind::Section { .. }) {
                continue;
            }
            for &child in &tree.node(node).children {
                if matches!(
                    tree.node(child).kind,
                    Kind::Section { .. } | Kind::Title | Kind::Locked { .. }
                ) {
                    continue;
                }
                let extent = tree.node(child).extent();
                let block = text[extent].trim_end_matches(['\n', '\r']);
                out.push(format!("{block}\n"));
            }
        }
    }
    out
}

/// Run every kind of write on the documents in `format`, through a view in
/// the other format.
fn exercise<E, G>(
    format: Format,
    front: E,
    native: &dyn Project,
    reader: &G,
    writer: &dyn Project,
    content: &[String],
) -> Tally
where
    E: Embed + Clone,
    G: Embed,
{
    let via = Via { reader, writer };
    let rst = format == Format::Rst;
    let mut tally = Tally::default();
    // Paragraphs that stand directly in the document or a section, as places
    // for hand-written content: (document, row).
    let mut hosts: Vec<(usize, usize)> = Vec::new();
    let bases: Vec<(String, Session<E>)> = documents(format)
        .into_iter()
        .map(|(path, text)| (path, Session::open(front.clone(), text)))
        .collect();
    for (d, (path, base)) in bases.iter().enumerate() {
        let order = base.tree().preorder();
        for id in blocks(base, via) {
            let node = base.node(id).unwrap();
            let parent = base.tree().parent(node).unwrap();
            let top = base.tree().node(node).kind == Kind::Paragraph
                && matches!(
                    base.tree().node(parent).kind,
                    Kind::Document | Kind::Section { .. }
                );
            let own = base.view_blocks(&[id], via).unwrap();
            let mut s = base.clone();
            let got = put_through(&mut s, id, &own, via, native)
                .unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(got, Ok(PutOutcome::Unchanged), "{path}: GetPut {own:?}");
            tally.add("1 view written back", &got);

            let Some(new) = edited(base, id, via) else {
                continue;
            };
            let mut s = base.clone();
            let got = put_through(&mut s, id, &new, via, native)
                .unwrap_or_else(|e| panic!("{path}: {e}"));
            if rst && matches!(got, Ok(PutOutcome::Written { .. })) {
                dump(base.flush(), s.flush());
            }
            // A paragraph whose view hides nothing can host other content.
            if top && !matches!(got, Err(PutError::Hidden(_))) {
                hosts.push((d, order.iter().position(|&n| n == node).unwrap()));
            }
            tally.add("2 edit made in the view", &got);
        }
    }
    for (i, block) in content.iter().enumerate() {
        // Spread the blocks over the hosts.
        let (d, row) = hosts[(i * 7) % hosts.len()];
        let (path, base) = &bases[d];
        let node = base.tree().preorder()[row];
        let mut s = base.clone();
        let got = put_through(&mut s, base.id(node), block, via, native)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        if rst && matches!(got, Ok(PutOutcome::Written { .. })) {
            dump(base.flush(), s.flush());
        }
        tally.add("3 hand-written, over a paragraph", &got);

        let parent = base.tree().parent(node).unwrap();
        let after = 1 + base
            .tree()
            .node(parent)
            .children
            .iter()
            .position(|&c| c == node)
            .unwrap();
        let mut s = base.clone();
        let got = put_insert_checked(&mut s, base.id(parent), after, block, via, native)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        if rst && got.is_ok() {
            dump(base.flush(), s.flush());
        }
        tally.add(
            "4 hand-written, inserted",
            &got.map(|exact| PutOutcome::Written {
                exact,
                declared: s.flush().starts_with(".. role:: omega-")
                    && !base.flush().starts_with(".. role:: omega-"),
            }),
        );
    }
    tally
}

/// An insert through the view, checked: the old text survives around what
/// was added, and the new blocks read back through the view with the
/// content's meaning. `Ok(Ok(exact))` says whether they read back byte for
/// byte.
fn put_insert_checked<E: Embed>(
    session: &mut Session<E>,
    parent: Id,
    index: usize,
    content: &str,
    via: Via<'_>,
    native: &dyn Project,
) -> Result<Result<bool, PutError>, String> {
    let before = session.flush().to_owned();
    let ids = match session.put_insert(parent, index, content, via, native) {
        Err(refused) => {
            if session.flush() != before {
                return Err("a refused insert changed the document".into());
            }
            return Ok(Err(refused));
        }
        Ok(ids) => ids,
    };
    let after = session.flush();
    // Every old line is still there, in order.
    let mut lines = after.split_inclusive('\n');
    for old in before.split_inclusive('\n') {
        if !lines.any(|new| new == old || new.trim_end_matches(['\n', '\r']) == old) {
            return Err(format!(
                "insert of {content:?} lost the line {old:?}\n{after}"
            ));
        }
    }
    if session.tree().outline() != session.embedder().embed(after).outline() {
        return Err("the tree is not what a fresh embed gives".into());
    }
    let together = session
        .view_blocks(&ids, via)
        .map_err(|e| format!("inserted blocks can't be viewed: {e:?}"))?;
    let wanted = via.reader.read(content).tree.semantic(content);
    let got = via.reader.read(&together).tree.semantic(&together);
    if got[1..] != wanted[1..] {
        return Err(format!("inserted blocks read otherwise: {together:?}"));
    }
    let exact = together.trim_end_matches('\n') == content.trim_end_matches('\n');
    let own = via
        .writer
        .project_own(&via.reader.read(content).tree, content);
    if exact != (own.trim_end_matches('\n') == content.trim_end_matches('\n')) {
        return Err(format!(
            "byte-exact PutGet is {exact} against the content's own view: {together:?}"
        ));
    }
    Ok(Ok(exact))
}

/// The refusals of one kind of write, as `(category, count)`. The corpus is
/// never reformatted, so these change only when behaviour does; a change in
/// either direction should be looked at.
fn refusals(tally: &Tally, what: &str) -> Vec<(String, usize)> {
    tally
        .0
        .iter()
        .filter_map(|((w, outcome), n)| {
            let category = outcome.strip_prefix("refused: ")?;
            w.starts_with(what).then(|| (category.to_owned(), *n))
        })
        .collect()
}

fn pinned(expected: &[(&str, usize)]) -> Vec<(String, usize)> {
    expected
        .iter()
        .map(|(c, n)| ((*c).to_owned(), *n))
        .collect()
}

#[test]
fn writing_markdown_through_a_view_of_rst_documents() {
    let panache = Panache::default();
    let content = hand_written(Format::Markdown, &panache);
    let tally = exercise(
        Format::Rst,
        Rst,
        &RstProjector,
        &panache,
        &CommonMark,
        &content,
    );
    tally.print("Markdown written into rST documents");
    assert_eq!(refusals(&tally, "2"), pinned(&[]));
    // Content block i goes to host (7 i) mod n, so adding a block to a
    // corpus Markdown file re-pairs the blocks after it: these counts moved
    // from 20 and 46 when `corpus/SOURCES.md`, the first file, gained the
    // AsciiDoc section (2026-12-20), with no change in the front ends, and
    // from 18 and 45 when `unusual-spaces.rst` joined the hosts (2026-12-25;
    // without that file they were still 18 and 45).
    assert_eq!(refusals(&tally, "3"), pinned(&[("Inexpressible", 19)]));
    assert_eq!(refusals(&tally, "4"), pinned(&[("Inexpressible", 41)]));
}

#[test]
fn writing_rst_through_a_view_of_markdown_documents() {
    let content = hand_written(Format::Rst, &Rst);
    let tally = exercise(
        Format::Markdown,
        Panache::default(),
        &CommonMark,
        &Rst,
        &RstProjector,
        &content,
    );
    tally.print("rST written into Markdown documents");
    assert_eq!(
        refusals(&tally, "2"),
        pinned(&[("Inexpressible", 1), ("Untranslatable", 5)])
    );
    assert_eq!(refusals(&tally, "3"), pinned(&[("Unparsed", 1)]));
    assert_eq!(refusals(&tally, "4"), pinned(&[("Unparsed", 1)]));
}

// Particular cases, each with the document it gives.

/// A Markdown document written through its rST view.
fn md(source: &str) -> Session<Panache> {
    Session::open(Panache::default(), source.to_owned())
}

/// An rST document written through its Markdown view.
fn rst(source: &str) -> Session<Rst> {
    Session::open(Rst, source.to_owned())
}

/// The ID of the `n`th node of `kind`, in document order.
fn nth<E: Embed>(session: &Session<E>, kind: &Kind, n: usize) -> Id {
    let node = session
        .tree()
        .preorder()
        .into_iter()
        .filter(|&node| &session.tree().node(node).kind == kind)
        .nth(n)
        .unwrap_or_else(|| panic!("no {kind:?} number {n}"));
    session.id(node)
}

fn as_rst<R>(f: impl FnOnce(Via<'_>) -> R) -> R {
    f(Via {
        reader: &Rst,
        writer: &RstProjector,
    })
}

fn as_md<R>(f: impl FnOnce(Via<'_>) -> R) -> R {
    let panache = Panache::default();
    f(Via {
        reader: &panache,
        writer: &CommonMark,
    })
}

/// Write `content` over the `n`th `kind` of a Markdown document through its
/// rST view, checked by the law.
fn put_rst(
    session: &mut Session<Panache>,
    kind: &Kind,
    n: usize,
    content: &str,
) -> Result<PutOutcome, PutError> {
    let id = nth(session, kind, n);
    as_rst(|via| put_through(session, id, content, via, &CommonMark)).unwrap()
}

fn put_md(
    session: &mut Session<Rst>,
    kind: &Kind,
    n: usize,
    content: &str,
) -> Result<PutOutcome, PutError> {
    let id = nth(session, kind, n);
    as_md(|via| put_through(session, id, content, via, &RstProjector)).unwrap()
}

const EXACT: Result<PutOutcome, PutError> = Ok(PutOutcome::Written {
    exact: true,
    declared: false,
});
const BY_MEANING: Result<PutOutcome, PutError> = Ok(PutOutcome::Written {
    exact: false,
    declared: false,
});

#[test]
fn a_write_changes_its_block_and_nothing_else() {
    let mut doc = md("Title\n=====\n\nOne _kept_.\n\nTwo.\n\n\n\n*   kept\n");
    assert_eq!(
        put_rst(&mut doc, &Kind::Paragraph, 1, "Now ``two``.\n"),
        EXACT
    );
    assert_eq!(
        doc.flush(),
        "Title\n=====\n\nOne _kept_.\n\nNow `two`.\n\n\n\n*   kept\n"
    );

    let mut doc = rst("Title\n#####\n\nOne *kept*.\n\nTwo.\n\n\n*  kept\n");
    assert_eq!(put_md(&mut doc, &Kind::Paragraph, 1, "Now `two`.\n"), EXACT);
    assert_eq!(
        doc.flush(),
        "Title\n#####\n\nOne *kept*.\n\nNow ``two``.\n\n\n*  kept\n"
    );
}

#[test]
fn the_view_gives_the_bytes_back_only_when_they_are_its_own_spelling() {
    // Underscores are not how the Markdown view spells emphasis.
    let mut doc = rst("Aaa.\n");
    assert_eq!(put_md(&mut doc, &Kind::Paragraph, 0, "_b_\n"), BY_MEANING);
    assert_eq!(doc.flush(), "*b*\n");
    let id = nth(&doc, &Kind::Paragraph, 0);
    assert_eq!(as_md(|via| doc.view_blocks(&[id], via)).unwrap(), "*b*\n");
}

#[test]
fn content_that_means_the_same_changes_nothing() {
    // GetPut, and any other spelling of what the block says.
    let source = "Some __strong__\ntext.\n";
    let mut doc = md(source);
    let id = nth(&doc, &Kind::Paragraph, 0);
    let shown = as_rst(|via| doc.view_blocks(&[id], via)).unwrap();
    assert_eq!(shown, "Some **strong**\ntext.\n");
    for content in [
        shown.as_str(),
        "Some **strong**\ntext.",
        "\n\nSome **strong**\ntext.\n\n",
    ] {
        assert_eq!(
            put_rst(&mut doc, &Kind::Paragraph, 0, content),
            Ok(PutOutcome::Unchanged)
        );
        assert_eq!(doc.flush(), source);
    }
}

#[test]
fn a_view_that_hides_part_of_a_block_cannot_change_it() {
    // The rST view doesn't keep an unusual space in a link's destination.
    let source = "[a](/u&#160;v)\n";
    let mut doc = md(source);
    let kind = doc
        .tree()
        .node(doc.tree().node(doc.tree().root()).children[0])
        .kind
        .clone();
    let id = nth(&doc, &kind, 0);
    let shown = as_rst(|via| doc.view_blocks(&[id], via)).unwrap();
    assert_eq!(
        put_rst(&mut doc, &kind, 0, &shown),
        Ok(PutOutcome::Unchanged)
    );
    assert_eq!(
        put_rst(&mut doc, &kind, 0, "changed\n"),
        Err(PutError::Hidden(id))
    );
    assert_eq!(doc.flush(), source);
}

#[test]
fn a_view_that_shows_a_code_language_can_change_the_block() {
    let mut doc = md("```python\nx = 1\n```\n");
    let id = nth(&doc, &Kind::CodeBlock, 0);
    let shown = as_rst(|via| doc.view_blocks(&[id], via)).unwrap();
    assert_eq!(shown, ".. code:: python\n\n   x = 1\n");
    assert_eq!(
        put_rst(&mut doc, &Kind::CodeBlock, 0, ".. code:: sh\n\n   ls\n"),
        Ok(PutOutcome::Written {
            exact: true,
            declared: false
        })
    );
    assert_eq!(doc.flush(), "```sh\nls\n```\n");
}

#[test]
fn a_write_to_a_code_block_keeps_its_info_string() {
    let mut doc = md("```python {.a}\nx = 1\n```\n");
    let id = nth(&doc, &Kind::CodeBlock, 0);
    let shown = as_rst(|via| doc.view_blocks(&[id], via)).unwrap();
    assert_eq!(
        shown,
        ".. omega:code-info python {.a}\n\n.. code:: python\n\n   x = 1\n"
    );
    let edited = shown.replace("x = 1", "x = 2");
    assert!(matches!(
        put_rst(&mut doc, &Kind::CodeBlock, 0, &edited),
        Ok(PutOutcome::Written { .. })
    ));
    assert_eq!(doc.flush(), "```python {.a}\nx = 2\n```\n");
}

#[test]
fn each_refusal_has_its_name() {
    let mut doc = rst("T\n=\n\nPara.\n\n- item\n");
    let section = nth(&doc, &Kind::Section { level: 1 }, 0);
    let item = nth(&doc, &Kind::ListItem, 0);
    let title = nth(&doc, &Kind::Title, 0);
    assert_eq!(
        put_md(&mut doc, &Kind::Section { level: 1 }, 0, "x\n"),
        Err(PutError::Target(section))
    );
    assert_eq!(
        put_md(&mut doc, &Kind::ListItem, 0, "x\n"),
        Err(PutError::Target(item))
    );
    assert_eq!(
        put_md(&mut doc, &Kind::Title, 0, "x\n"),
        Err(PutError::Write(WriteError::NotABlock(title)))
    );
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, " \n"),
        Err(PutError::Empty)
    );
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, "# Heading\n"),
        Err(PutError::Heading)
    );
    // rST has no spelling of a line end or odd space in a destination.
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, "[a](/u&#160;v)\n"),
        Err(PutError::Untranslatable)
    );
    // A view in the document's own format is not a foreign view.
    let id = nth(&doc, &Kind::Paragraph, 0);
    let own = Via {
        reader: &Rst,
        writer: &RstProjector,
    };
    assert_eq!(
        doc.put(id, "x\n", own, &RstProjector),
        Err(PutError::Formats)
    );
    assert_eq!(doc.flush(), "T\n=\n\nPara.\n\n- item\n");

    // Locked text, as the rST view of a Markdown lock shows it.
    let mut doc = md("Para.\n");
    assert_eq!(
        put_rst(
            &mut doc,
            &Kind::Paragraph,
            0,
            ".. omega:locked md\n\n::\n\n   - - \n     quoted\n"
        ),
        Err(PutError::LockedContent)
    );
    assert_eq!(doc.flush(), "Para.\n");

    // The paragraph introduces the literal block, so a list can't replace it.
    let mut doc = rst("See::\n\n    code\n");
    let id = nth(&doc, &Kind::Paragraph, 0);
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, "- a\n"),
        Err(PutError::Inexpressible(id))
    );
}

#[test]
fn code_with_tabs_is_written_through_either_view() {
    // The rST view of such a block hides nothing, so it can be edited there.
    let mut doc = md("```\nall:\n\tcc\n\n```\n");
    let id = nth(&doc, &Kind::CodeBlock, 0);
    let shown = as_rst(|via| doc.view_blocks(&[id], via)).unwrap();
    assert_eq!(
        put_rst(&mut doc, &Kind::CodeBlock, 0, &shown.replace("cc", "gcc")),
        EXACT
    );
    assert_eq!(doc.flush(), "```\nall:\n\tgcc\n\n```\n");
    // If an editor turned the tab into spaces, what is written is the rST
    // directive, carried whole: never the code with spaces for its tab.
    let expanded = shown.replace('\t', "        ");
    assert!(put_rst(&mut doc, &Kind::CodeBlock, 0, &expanded).is_ok());
    assert!(
        doc.flush().starts_with("<!-- omega:rst DIRECTIVE\n"),
        "{}",
        doc.flush()
    );

    // And Markdown code written into an rST file takes the same spelling.
    let mut doc = rst("Old.\n");
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, "```\n\tnew\n```\n"),
        EXACT
    );
    assert_eq!(
        doc.flush(),
        ".. code::\n        :class: omega-code omega-tabs-1\n\n        \tnew\n"
    );
    // Not over a literal block, whose `::` would stay before the directive.
    let mut doc = rst("::\n\n    old\n");
    let id = nth(&doc, &Kind::CodeBlock, 0);
    assert_eq!(
        put_md(&mut doc, &Kind::CodeBlock, 0, "```\n\tnew\n```\n"),
        Err(PutError::Inexpressible(id))
    );
}

#[test]
fn code_with_trailing_whitespace_and_code_of_whitespace_alone_are_written_into_rst() {
    let mut doc = rst("Old.\n\nAfter.\n");
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, "```\na  \n```\n"),
        EXACT
    );
    assert_eq!(
        doc.flush(),
        ".. code::\n   :class: omega-code omega-trail-2\n\n   a  \n\nAfter.\n"
    );
    let mut doc = rst("Old.\n\nAfter.\n");
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, "```\n \t\n```\n"),
        EXACT
    );
    assert_eq!(
        doc.flush(),
        ".. omega:md:CODE_BLOCK\n   ```\n    \t\n   ```\n\nAfter.\n"
    );
}

#[test]
fn rst_literal_blocks_keep_their_introduction() {
    let source = "See::\n\n    old\n\nAfter.\n";
    let mut doc = rst(source);
    assert_eq!(
        put_md(&mut doc, &Kind::CodeBlock, 0, "```\nnew\n```\n"),
        EXACT
    );
    assert_eq!(doc.flush(), "See::\n\n    new\n\nAfter.\n");
    // The paragraph's view ends in one colon, or none.
    assert_eq!(put_md(&mut doc, &Kind::Paragraph, 0, "Look:\n"), EXACT);
    assert_eq!(doc.flush(), "Look::\n\n    new\n\nAfter.\n");
    assert_eq!(put_md(&mut doc, &Kind::Paragraph, 0, "As follows\n"), EXACT);
    assert_eq!(doc.flush(), "As follows ::\n\n    new\n\nAfter.\n");
}

#[test]
fn a_role_an_rst_carrier_needs_is_declared_once() {
    let mut doc = rst("Aaa.\n\nBee.\n");
    let content = "An <b>image</b>.\n";
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, content),
        Ok(PutOutcome::Written {
            exact: true,
            declared: true
        })
    );
    assert_eq!(
        doc.flush(),
        ".. role:: omega-md\n\nAn :omega-md:`INLINE_HTML <b>`\\ image\\ \
         :omega-md:`INLINE_HTML </b>`.\n\nBee.\n"
    );
    assert_eq!(put_md(&mut doc, &Kind::Paragraph, 1, content), EXACT);
    assert_eq!(doc.flush().matches(".. role::").count(), 1);
}

#[test]
fn written_lists_take_the_documents_bullet_and_stay_tight_or_loose() {
    let mut doc = md("* a\n* b\n  * c\n\nEnd.\n");
    // rST needs blank lines around a nested list, and none between these items.
    assert_eq!(
        put_rst(&mut doc, &Kind::BulletList, 0, "- a\n- B\n\n  - c\n"),
        EXACT
    );
    assert_eq!(doc.flush(), "* a\n* B\n  * c\n\nEnd.\n");

    let mut doc = md("- a\n\n- b\n\nEnd.\n");
    assert_eq!(
        put_rst(&mut doc, &Kind::BulletList, 0, "- a\n\n- c\n"),
        EXACT
    );
    assert_eq!(doc.flush(), "- a\n\n- c\n\nEnd.\n");
    // Content that says otherwise is followed: the view shows the spacing.
    let mut doc = md("- a\n\n- b\n\nEnd.\n");
    assert_eq!(put_rst(&mut doc, &Kind::BulletList, 0, "- a\n- c\n"), EXACT);
    assert_eq!(doc.flush(), "- a\n- c\n\nEnd.\n");
}

#[test]
fn writes_inside_containers_and_into_crlf_documents() {
    let mut doc = md("> - one\n>\n>   two\n");
    assert_eq!(
        put_rst(&mut doc, &Kind::Paragraph, 1, "new\nlines\n"),
        EXACT
    );
    assert_eq!(doc.flush(), "> - one\n>\n>   new\n>   lines\n");

    let mut doc = rst("Aaa.\r\n\r\nBee.\r\n");
    assert_eq!(put_md(&mut doc, &Kind::Paragraph, 1, "two\nlines\n"), EXACT);
    assert_eq!(doc.flush(), "Aaa.\r\n\r\ntwo\r\nlines\r\n");
}

const NOTE: &str = ".. container::\n\n   line one\n   line two\n";

#[test]
fn foreign_text_of_several_lines_in_a_crlf_document_is_carried_and_read_back() {
    // README, "Line endings": the host's CRLF is not part of the carried text.
    let mut doc = md("Aaa.\r\n\r\nBee.\r\n");
    let root = nth(&doc, &Kind::Document, 0);
    let new = as_rst(|via| doc.put_insert(root, 1, NOTE, via, &CommonMark)).unwrap();
    assert_eq!(new.len(), 1);
    assert_eq!(
        doc.flush(),
        "Aaa.\r\n\r\n<!-- omega:rst DIRECTIVE\r\n.. container::\r\n\r\n   line one\r\n   line two\r\n-->\r\n\r\nBee.\r\n"
    );
    let node = doc
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| matches!(&doc.tree().node(n).kind, Kind::Opaque { .. }))
        .unwrap();
    assert_eq!(
        doc.tree().raw(node, doc.flush()).replace("\r\n", "\n"),
        ".. container::\n\n   line one\n   line two"
    );
    // Over a paragraph, and through the law (PutGet by meaning or bytes).
    let mut doc = md("Aaa.\r\n\r\nBee.\r\n");
    assert!(put_rst(&mut doc, &Kind::Paragraph, 1, NOTE).is_ok());
    assert_eq!(
        doc.flush().matches("\r\n").count(),
        doc.flush().matches('\n').count()
    );
}

#[test]
fn foreign_text_in_an_lf_or_mixed_document_is_unchanged_by_the_crlf_rule() {
    let mut doc = md("Aaa.\n\nBee.\n");
    let root = nth(&doc, &Kind::Document, 0);
    as_rst(|via| doc.put_insert(root, 1, NOTE, via, &CommonMark)).unwrap();
    assert_eq!(
        doc.flush(),
        "Aaa.\n\n<!-- omega:rst DIRECTIVE\n.. container::\n\n   line one\n   line two\n-->\n\nBee.\n"
    );
    // A document that mixes endings: the write succeeds and keeps every old
    // line as it was.
    let mut doc = md("Aaa.\r\n\r\nBee.\n\nCee.\n");
    let root = nth(&doc, &Kind::Document, 0);
    as_rst(|via| doc.put_insert(root, 1, NOTE, via, &CommonMark)).unwrap();
    let out = doc.flush().to_owned();
    assert!(out.starts_with("Aaa.\r\n\r\n"), "{out:?}");
    assert!(out.ends_with("Bee.\n\nCee.\n"), "{out:?}");
}

#[test]
fn rst_text_with_crlf_of_its_own_into_a_crlf_markdown_document() {
    let mut doc = md("Aaa.\r\n\r\nBee.\r\n");
    let root = nth(&doc, &Kind::Document, 0);
    let note = NOTE.replace('\n', "\r\n");
    as_rst(|via| doc.put_insert(root, 1, &note, via, &CommonMark)).unwrap();
    assert!(
        doc.flush()
            .contains("<!-- omega:rst DIRECTIVE\r\n.. container::")
    );
}

#[test]
fn the_written_block_keeps_its_id_when_it_stays_one_block_of_its_kind() {
    let mut doc = md("Aaa.\n\nBee.\n");
    let (a, b) = (
        nth(&doc, &Kind::Paragraph, 0),
        nth(&doc, &Kind::Paragraph, 1),
    );
    let written = as_rst(|via| doc.put(a, "Cee.\n", via, &CommonMark)).unwrap();
    assert_eq!(written, [a]);
    let written = as_rst(|via| doc.put(a, "Dee.\n\nEee.\n", via, &CommonMark)).unwrap();
    assert_eq!(written.len(), 2);
    assert!(!written.contains(&a));
    assert_eq!(doc.node(a), None);
    assert_eq!(doc.text(b).unwrap(), "Bee.\n");
    assert_eq!(doc.flush(), "Dee.\n\nEee.\n\nBee.\n");
}

#[test]
fn inserting_through_a_view() {
    let mut doc = rst("Aaa.\n\nBee.\n");
    let root = nth(&doc, &Kind::Document, 0);
    let new = as_md(|via| doc.put_insert(root, 1, "- `x`\n", via, &RstProjector)).unwrap();
    assert_eq!(new.len(), 1);
    assert_eq!(doc.flush(), "Aaa.\n\n- ``x``\n\nBee.\n");
    assert_eq!(
        as_md(|via| doc.put_insert(root, 9, "x\n", via, &RstProjector)),
        Err(PutError::Write(WriteError::BadIndex(root)))
    );
}

#[test]
fn a_displayed_equation_is_written_and_read_back() {
    let mut doc = md("Aaa.\n\nBee.\n");
    assert_eq!(
        put_rst(&mut doc, &Kind::Paragraph, 0, ".. math::\n\n   x^2\n"),
        EXACT
    );
    assert_eq!(doc.flush(), "```math\nx^2\n```\n\nBee.\n");
    // And again, over the equation.
    assert_eq!(
        put_rst(&mut doc, &Kind::Math, 0, ".. math::\n\n   y^2\n"),
        EXACT
    );
    assert_eq!(doc.flush(), "```math\ny^2\n```\n\nBee.\n");
}

/// Insert `content` first in the document, which must refuse it unchanged.
fn refused_insert<E: Embed>(
    session: &mut Session<E>,
    content: &str,
    via: Via<'_>,
    native: &dyn Project,
) -> PutError {
    let before = session.flush().to_owned();
    let root = nth(session, &Kind::Document, 0);
    let refused = session
        .put_insert(root, 0, content, via, native)
        .unwrap_err();
    assert_eq!(session.flush(), before);
    refused
}

fn unparsed<T>(found: &str) -> Result<T, PutError> {
    Err(PutError::Unparsed(found.to_owned()))
}

#[test]
fn markup_the_reader_could_not_parse_is_refused() {
    // What the rST reader makes `PROBLEMATIC` or `ERROR`, with the text it
    // names; the last is inside a field list, which Ω holds as opaque.
    for (content, found) in [
        ("**unclosed and `half\n", "**"),
        ("a |sub\n", "|"),
        (":a:`b`:c:\n", ":a:`b`:c:"),
        ("- **bad\n", "**"),
        (
            "+----+----+\n| a  | b  |\n+----+---\n",
            "+----+----+\n| a  | b  |\n+----+---",
        ),
        (".. |a| nothing here\n", ".. |a| nothing here"),
        ("----\nx\n", "----\nx"),
        (":field: **x\n", "**"),
    ] {
        let mut doc = md("Aaa.\n");
        assert_eq!(
            put_rst(&mut doc, &Kind::Paragraph, 0, content),
            unparsed(found),
            "{content:?}"
        );
        assert_eq!(doc.flush(), "Aaa.\n");
        let refused = as_rst(|via| refused_insert(&mut doc, content, via, &CommonMark));
        assert_eq!(Err::<(), _>(refused), unparsed(found), "{content:?}");
    }
    // A carrier typed through the Markdown view would put the same raw text
    // into an rST file.
    for (content, found) in [
        ("[\\*\\*](omega:rst:PROBLEMATIC)bad\n", "**"),
        (
            "<!-- omega:rst ERROR\n.. |a| nothing here\n-->\n",
            ".. |a| nothing here",
        ),
        ("<!-- omega:rst FIELD_LIST\n:field: **x\n-->\n", "**"),
    ] {
        let mut doc = rst("Aaa.\n");
        assert_eq!(
            put_md(&mut doc, &Kind::Paragraph, 0, content),
            unparsed(found),
            "{content:?}"
        );
        let refused = as_md(|via| refused_insert(&mut doc, content, via, &RstProjector));
        assert_eq!(Err::<(), _>(refused), unparsed(found), "{content:?}");
    }
    // Typed as Markdown, the same characters are text, and rST gets them
    // escaped.
    let mut doc = rst("Aaa.\n");
    assert_eq!(put_md(&mut doc, &Kind::Paragraph, 0, "\\*\\*bad\n"), EXACT);
    assert_eq!(Rst.unparsed(doc.flush()), Vec::<String>::new());
}

#[test]
fn unparsed_markup_a_block_already_holds_may_stay_but_not_grow() {
    // A Markdown document that holds a mistake, carried.
    let source = "[\\*\\*](omega:rst:PROBLEMATIC)bad word.\n";
    let mut doc = md(source);
    let id = nth(&doc, &Kind::Paragraph, 0);
    let shown = as_rst(|via| doc.view_blocks(&[id], via)).unwrap();
    assert_eq!(shown, "**\\ bad word.\n");
    assert_eq!(
        put_rst(&mut doc, &Kind::Paragraph, 0, &shown),
        Ok(PutOutcome::Unchanged)
    );
    // Another one of the same text, or of another, is refused.
    assert_eq!(
        put_rst(&mut doc, &Kind::Paragraph, 0, "**bad and **worse.\n"),
        unparsed("**")
    );
    assert_eq!(
        put_rst(&mut doc, &Kind::Paragraph, 0, "**bad `word.\n"),
        unparsed("`")
    );
    // Inserted content has no earlier block to have held it.
    let refused = as_rst(|via| refused_insert(&mut doc, &shown, via, &CommonMark));
    assert_eq!(Err::<(), _>(refused), unparsed("**"));
    assert_eq!(doc.flush(), source);
    // An edit that keeps it, then one that removes it.
    assert_eq!(
        put_rst(&mut doc, &Kind::Paragraph, 0, "**\\ bad term.\n"),
        EXACT
    );
    assert_eq!(doc.flush(), "[\\*\\*](omega:rst:PROBLEMATIC)bad term.\n");
    assert_eq!(put_rst(&mut doc, &Kind::Paragraph, 0, "Good.\n"), EXACT);
    assert_eq!(doc.flush(), "Good.\n");
    // Removed, it can't come back through the view.
    assert_eq!(
        put_rst(&mut doc, &Kind::Paragraph, 0, &shown),
        unparsed("**")
    );

    // An rST document with a mistake of its own, through its Markdown view.
    let mut doc = rst("Some **bad word.\n");
    let id = nth(&doc, &Kind::Paragraph, 0);
    let shown = as_md(|via| doc.view_blocks(&[id], via)).unwrap();
    assert_eq!(
        put_md(&mut doc, &Kind::Paragraph, 0, &shown),
        Ok(PutOutcome::Unchanged)
    );
    assert_eq!(
        put_md(
            &mut doc,
            &Kind::Paragraph,
            0,
            &shown.replace("word", "term")
        ),
        EXACT
    );
    assert_eq!(doc.flush(), "Some **\\ bad term.\n");
}
