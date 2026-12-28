//! The rST front end's embedding into Ω's stage 0 semantic tree. Expected
//! section structures below were produced by docutils first, through
//! `tools/rst_oracle.py`'s `docutils_sections`.

#![allow(clippy::single_range_in_vec_init)]

use std::path::{Path, PathBuf};

use omega_core::{Embed, Kind, Session, Spec};
use omega_roundtrip::{ALL, Format, discover};
use omega_rst::Rst;
use proptest::prelude::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn corpus() -> Vec<(PathBuf, String)> {
    discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == Format::Rst)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path, text)
        })
        .collect()
}

/// `(depth, level, title)` for every section, like the oracle's.
fn sections(source: &str) -> Vec<(usize, usize, String)> {
    let tree = Rst.embed(source);
    let mut out = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut stack = vec![(tree.root(), 0)];
    while let Some((id, depth)) = stack.pop() {
        let node = tree.node(id);
        while open.last().is_some_and(|&d| d >= depth) {
            open.pop();
        }
        match node.kind {
            Kind::Section { level } => {
                out.push((open.len(), level, String::new()));
                open.push(depth);
            }
            Kind::Title => {
                let range = node.extent();
                let lines: Vec<&str> = source[range].lines().collect();
                let mut lines = &lines[..lines.len() - 1];
                if lines.len() > 1 {
                    lines = &lines[1..];
                }
                out.last_mut().unwrap().2 = lines[0].trim().to_owned();
            }
            _ => {}
        }
        stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
    }
    out
}

fn expect(source: &str, expected: &[(usize, usize, &str)]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|&(d, l, t)| (d, l, t.to_owned()))
        .collect();
    assert_eq!(sections(source), expected, "{source:?}");
}

// L2 through Ω, and the shape every front end must produce.

#[test]
fn every_rst_corpus_document_embeds_and_flushes_exactly() {
    let docs = corpus();
    assert!(docs.len() >= 14);
    for (path, text) in docs {
        let session = Session::open(Rst, text.clone());
        // Reading depends on the text alone: a second reading is the same
        // tree. `replace` relies on it when the text is unchanged.
        assert_eq!(
            session.tree(),
            &Rst.embed(&text),
            "{}: two readings differ",
            path.display()
        );
        assert_eq!(session.flush(), text, "{}", path.display());
        assert_eq!(
            session.tree().check(text.len()),
            Ok(()),
            "{}",
            path.display()
        );
    }
}

proptest! {
    #[test]
    fn any_string_embeds_well_formed(source in any::<String>()) {
        prop_assert_eq!(Rst.embed(&source).check(source.len()), Ok(()));
    }

    #[test]
    fn markup_heavy_strings_embed_well_formed(
        source in "[ \t\na1iI#|>*:.\\-+=_`()\\[\\]/,<~]{0,80}",
    ) {
        prop_assert_eq!(Rst.embed(&source).check(source.len()), Ok(()));
    }

    #[test]
    fn title_heavy_strings_embed_well_formed(
        source in "((A|B|=|-|~|\\+){1,4}\n){0,10}",
    ) {
        prop_assert_eq!(Rst.embed(&source).check(source.len()), Ok(()));
    }
}

// The vocabulary.

fn kinds(source: &str) -> Vec<(usize, String)> {
    Rst.embed(source)
        .outline()
        .into_iter()
        .map(|(depth, kind, _)| {
            let kind = match kind {
                Kind::Opaque { kind, .. } => format!("Opaque:{kind}"),
                other => format!("{other:?}"),
            };
            (depth, kind)
        })
        .collect()
}

fn shape(source: &str, expected: &[(usize, &str)]) {
    let expected: Vec<_> = expected.iter().map(|&(d, k)| (d, k.to_owned())).collect();
    assert_eq!(kinds(source), expected, "{source:?}");
}

#[test]
fn common_constructs_map_to_the_vocabulary() {
    shape(
        "p *e* **s** ``c`` `l <u>`_\n\n- a\n\n1. b\n\n  q\n\nx::\n\n  lit\n\n----\n",
        &[
            (0, "Document"),
            (1, "Paragraph"),
            (2, "Text"),
            (2, "Emphasis"),
            (3, "Text"),
            (2, "Text"),
            (2, "Strong"),
            (3, "Text"),
            (2, "Text"),
            (2, "InlineCode"),
            (2, "Text"),
            (2, "Link"),
            (3, "Text"),
            (1, "BulletList"),
            (2, "ListItem"),
            (3, "Paragraph"),
            (4, "Text"),
            (1, "OrderedList"),
            (2, "ListItem"),
            (3, "Paragraph"),
            (4, "Text"),
            (1, "BlockQuote"),
            (2, "Paragraph"),
            (3, "Text"),
            (1, "Paragraph"),
            (2, "Text"),
            (1, "CodeBlock"),
            (1, "ThematicBreak"),
        ],
    );
}

#[test]
fn everything_else_is_an_opaque_leaf() {
    shape(
        ".. figure:: hi\n\n.. _t:\n\n.. [1] f\n\n:a: b\n\nterm\n  def\n\n>>> 1\n\n| l\n\n.. comment\n\nsee [1]_ and |s| and :r:`x` and y_\n",
        &[
            (0, "Document"),
            (1, "Opaque:DIRECTIVE"),
            (1, "Opaque:TARGET"),
            (1, "Opaque:FOOTNOTE"),
            (1, "Opaque:FIELD_LIST"),
            (1, "DefinitionList"),
            (2, "DefinitionItem"),
            (3, "Term"),
            (4, "Text"),
            (3, "Definition"),
            (4, "Paragraph"),
            (5, "Text"),
            (1, "Opaque:DOCTEST_BLOCK"),
            (1, "Opaque:LINE_BLOCK"),
            (1, "Opaque:COMMENT"),
            (1, "Paragraph"),
            (2, "Text"),
            (2, "Opaque:FOOTNOTE_REFERENCE"),
            (2, "Text"),
            (2, "Opaque:SUBSTITUTION_REFERENCE"),
            (2, "Text"),
            (2, "Opaque:INTERPRETED_TEXT"),
            (2, "Text"),
            (2, "Opaque:REFERENCE"),
        ],
    );
}

// Section rules.

#[test]
fn levels_follow_the_order_styles_first_appear() {
    expect(
        "A\n=\n\nB\n-\n\nC\n=\n\nD\n-\n",
        &[(0, 1, "A"), (1, 2, "B"), (0, 1, "C"), (1, 2, "D")],
    );
    // The first style seen is level 1 whatever its character.
    expect(
        "A\n-\n\nB\n=\n\nC\n-\n",
        &[(0, 1, "A"), (1, 2, "B"), (0, 1, "C")],
    );
}

#[test]
fn a_level_comment_gives_the_title_after_it_its_level() {
    // The first style is level 1 to docutils; the comment says 3, and the
    // next title nests under it by the level it names.
    expect(
        ".. omega:level 3\n\nA\n=\n\n.. omega:level 4\n\nB\n-\n\n.. omega:level 2\n\nC\n=\n",
        &[(0, 3, "A"), (1, 4, "B"), (0, 2, "C")],
    );
    // A title with no comment keeps the level its style gives it.
    expect(
        "A\n=\n\n.. omega:level 5\n\nB\n-\n",
        &[(0, 1, "A"), (1, 5, "B")],
    );
}

#[test]
fn a_level_comment_that_does_not_precede_a_title_is_an_opaque_comment() {
    let kinds = kinds(".. omega:level 3\n\nplain\n");
    assert!(kinds.iter().any(|(_, k)| k.contains("Opaque")), "{kinds:?}");
}

#[test]
fn an_overline_makes_a_different_style() {
    expect(
        "A\n=\n\n=\nB\n=\n\nC\n=\n",
        &[(0, 1, "A"), (1, 2, "B"), (0, 1, "C")],
    );
}

#[test]
fn returning_to_a_higher_level_closes_the_deeper_sections() {
    expect(
        "A\n=\n\nB\n-\n\nC\n~\n\nD\n=\n\nE\n-\n",
        &[
            (0, 1, "A"),
            (1, 2, "B"),
            (2, 3, "C"),
            (0, 1, "D"),
            (1, 2, "E"),
        ],
    );
}

#[test]
fn a_title_that_skips_a_level_is_rejected_and_stays_opaque() {
    let source = "A\n=\n\nB\n-\n\nC\n~\n\nD\n=\n\nE\n~\n\nF\n-\n";
    // `E` jumps from level 1 to level 3: docutils drops it.
    expect(
        source,
        &[
            (0, 1, "A"),
            (1, 2, "B"),
            (2, 3, "C"),
            (0, 1, "D"),
            (1, 2, "F"),
        ],
    );
    let kinds = kinds(source);
    assert!(kinds.contains(&(2, "Opaque:SECTION_TITLE".to_owned())));
}

#[test]
fn a_rejected_title_does_not_establish_its_style() {
    // `~` would be level 3 from level 1, so it is rejected; docutils does
    // not record the style, and a later `~` is still new at level 2.
    expect(
        "A\n=\n\nB\n-\n\nC\n=\n\nD\n~\n\nE\n-\n",
        &[(0, 1, "A"), (1, 2, "B"), (0, 1, "C"), (1, 2, "E")],
    );
}

#[test]
fn titles_inside_other_blocks_are_not_sections() {
    expect(
        "A\n=\n\n  B\n  -\n\n  text\n\nC\n-\n",
        &[(0, 1, "A"), (1, 2, "C")],
    );
    expect("A\n=\n\n- B\n  -\n\nC\n-\n", &[(0, 1, "A"), (1, 2, "C")]);
}

#[test]
fn a_mismatched_title_is_not_a_section() {
    expect(
        "A\n=\n\n=====\nB\n---\n\nC\n-\n",
        &[(0, 1, "A"), (1, 2, "C")],
    );
}

#[test]
fn text_before_the_first_title_belongs_to_the_document() {
    expect("intro\n\nA\n=\n\ntext\n", &[(0, 1, "A")]);
    shape(
        "intro\n\nA\n=\n\ntext\n",
        &[
            (0, "Document"),
            (1, "Paragraph"),
            (2, "Text"),
            (1, "Section { level: 1 }"),
            (2, "Title"),
            (3, "Text"),
            (2, "Paragraph"),
            (3, "Text"),
        ],
    );
}

#[test]
fn a_section_runs_from_its_title_to_the_next_title_of_the_same_or_higher_level() {
    let source = "A\n=\n\nB\n-\n\nb\n\nC\n-\n\nD\n=\n";
    let tree = Rst.embed(source);
    let spans: Vec<_> = tree
        .outline()
        .into_iter()
        .filter(|(_, k, _)| matches!(k, Kind::Section { .. } | Kind::Title))
        .map(|(d, k, s)| (d, k, s[0].clone()))
        .collect();
    assert_eq!(
        spans,
        [
            (1, Kind::Section { level: 1 }, 0..18),
            (2, Kind::Title, 0..4),
            (2, Kind::Section { level: 2 }, 5..13),
            (3, Kind::Title, 5..9),
            (2, Kind::Section { level: 2 }, 13..18),
            (3, Kind::Title, 13..17),
            (1, Kind::Section { level: 1 }, 18..22),
            (2, Kind::Title, 18..22),
        ]
    );
}

#[test]
fn a_title_holds_its_inline_nodes_and_adornments() {
    let tree = Rst.embed("=======\nA *b*\n=======\n");
    let outline = tree.outline();
    let title = outline.iter().find(|(_, k, _)| *k == Kind::Title).unwrap();
    assert_eq!(title.2, [0..22]);
    assert!(
        outline
            .iter()
            .any(|(d, k, _)| *d == 3 && *k == Kind::Emphasis)
    );
}

// Writes on real rST.

#[test]
fn self_assignment_is_a_no_op_on_every_node_of_corpus_files() {
    for name in [
        "sphinx/field-lists.rst",
        "docutils/section_titles.rst",
        "sphinx/index.rst",
    ] {
        let source = std::fs::read_to_string(root().join("corpus/rst").join(name)).unwrap();
        let mut session = Session::open(Rst, source.clone());
        let before = session.tree().outline();
        let ids: Vec<_> = session
            .tree()
            .preorder()
            .into_iter()
            .map(|n| session.id(n))
            .collect();
        for &id in &ids {
            let text = session.text(id).unwrap().to_owned();
            session.replace(id, &text).unwrap();
            assert_eq!(session.flush(), source, "{name}");
        }
        assert_eq!(session.tree().outline(), before, "{name}");
        assert!(ids.iter().all(|&id| session.node(id).is_some()), "{name}");
    }
}

#[test]
fn replacing_a_paragraph_keeps_the_ids_of_untouched_nodes() {
    let source = "A\n=\n\nfirst\n\nsecond\n\nB\n-\n\nthird\n";
    let mut session = Session::open(Rst, source.to_owned());
    let ids: Vec<_> = session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| (session.id(n), session.tree().node(n).kind.clone()))
        .collect();
    let first = ids
        .iter()
        .find(|(id, k)| *k == Kind::Paragraph && session.text(*id).unwrap() == "first\n")
        .unwrap()
        .0;
    session
        .replace(first, "a much longer first paragraph\n")
        .unwrap();
    assert_eq!(
        session.flush(),
        "A\n=\n\na much longer first paragraph\n\nsecond\n\nB\n-\n\nthird\n"
    );
    for (id, kind) in &ids {
        assert!(session.node(*id).is_some(), "{kind:?} {id:?} lost");
    }
    assert_eq!(
        session.tree().outline(),
        Rst.embed(session.flush()).outline()
    );
}

#[test]
fn a_paragraph_edited_to_end_in_double_colon_turns_the_next_block_into_code() {
    let source = "para\n\n    indented\n\nafter\n";
    let mut session = Session::open(Rst, source.to_owned());
    // Before: the indented text is a block quote (docutils: block_quote).
    assert!(kinds(source).contains(&(1, "BlockQuote".to_owned())));
    let para = session.id(session.tree().node(session.tree().root()).children[0]);
    session.replace(para, "para::\n").unwrap();
    assert_eq!(session.flush(), "para::\n\n    indented\n\nafter\n");
    let kinds = kinds(session.flush());
    assert!(kinds.contains(&(1, "CodeBlock".to_owned())), "{kinds:?}");
    assert!(!kinds.contains(&(1, "BlockQuote".to_owned())), "{kinds:?}");
    assert_eq!(
        session.tree().outline(),
        Rst.embed(session.flush()).outline()
    );
}

/// What a node's text is replaced with, to probe PutGet.
fn variants(text: &str) -> [String; 4] {
    let body = text.trim_end();
    let tail = &text[body.len()..];
    [
        String::new(),
        text.repeat(2),
        format!("{body} extra{tail}"),
        format!("{body}::{tail}"),
    ]
}

#[test]
fn the_lens_laws_hold_on_every_corpus_file() {
    use omega_core::laws;
    for (path, text) in corpus() {
        let mut session = Session::open(Rst, text.clone());
        laws::get_put(&mut session).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

        let probe = Session::open(Rst, text.clone());
        let nodes = probe.tree().preorder();
        let stride = (nodes.len() / 8).max(1);
        for &node in nodes.iter().step_by(stride) {
            let id = probe.id(node);
            let Ok(old) = probe.text(id) else { continue };
            for new in variants(old) {
                let mut session = probe.clone();
                laws::put_get(&mut session, id, &new)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            }
        }
    }
}

/// Delete is law-abiding on real documents, and not vacuously refused: most
/// top-level paragraphs can be deleted.
#[test]
fn delete_holds_on_every_corpus_file() {
    use omega_core::laws;
    let (mut paragraphs, mut deleted) = (0, 0);
    let mut refusals = Vec::new();
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let nodes = probe.tree().preorder();
        let stride = (nodes.len() / 8).max(1);
        for (i, &node) in nodes.iter().enumerate() {
            let top_paragraph = probe.tree().node(node).kind == Kind::Paragraph
                && probe
                    .tree()
                    .parent(node)
                    .is_some_and(|p| probe.tree().node(p).kind == Kind::Document);
            if i % stride != 0 && !top_paragraph {
                continue;
            }
            let mut session = probe.clone();
            let ok = laws::delete(&mut session, probe.id(node))
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            if top_paragraph {
                paragraphs += 1;
                deleted += usize::from(ok);
                if !ok {
                    refusals.push(format!(
                        "{}: {:?}",
                        path.display(),
                        probe.text(probe.id(node)).unwrap_or("")
                    ));
                }
            }
        }
    }
    assert!(
        deleted * 10 >= paragraphs * 8,
        "only {deleted} of {paragraphs} top-level paragraphs deleted; refused:\n{}",
        refusals.join("\n")
    );
}

/// Insert and move are law-abiding on real documents, and mostly possible.
#[test]
fn insert_and_move_hold_on_every_corpus_file() {
    use omega_core::laws;
    let (mut asked, mut inserted) = (0, 0);
    let (mut moves, mut moved) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        // Containers that take blocks: the document and its sections.
        let containers: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Document | Kind::Section { .. }))
            .collect();
        let step = (containers.len() / 6).max(1);
        for &c in containers.iter().step_by(step) {
            let first = usize::from(tree.node(c).kind != Kind::Document);
            let mut session = probe.clone();
            let ok = laws::insert(&mut session, probe.id(c), first, "Inserted paragraph.\n")
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            inserted += usize::from(ok);
        }
        // Move top-level blocks to the front of the first section.
        let Some(&home) = containers.get(1) else {
            continue;
        };
        let blocks: Vec<_> = containers
            .iter()
            .flat_map(|&c| tree.node(c).children.iter().copied())
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .collect();
        let step = (blocks.len() / 6).max(1);
        for &b in blocks.iter().step_by(step) {
            let mut session = probe.clone();
            let ok = laws::move_block(&mut session, probe.id(b), probe.id(home), 1)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            moves += 1;
            moved += usize::from(ok);
        }
    }
    eprintln!("inserts {inserted}/{asked}, moves {moved}/{moves}");
    assert!(
        inserted * 10 >= asked * 8,
        "only {inserted} of {asked} inserts happened"
    );
    assert!(
        moved * 10 >= moves * 5,
        "only {moved} of {moves} moves happened"
    );
}

/// Split and merge are law-abiding on real documents, and mostly possible.
#[test]
fn split_and_merge_hold_on_every_corpus_file() {
    use omega_core::laws;
    let (mut cuts, mut cut) = (0, 0);
    let (mut joins, mut joined) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let paragraphs: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .filter(|&n| {
                tree.parent(n).is_some_and(|p| {
                    matches!(
                        tree.node(p).kind,
                        Kind::Document | Kind::Section { .. } | Kind::BlockQuote | Kind::ListItem
                    )
                })
            })
            .collect();
        let step = (paragraphs.len() / 8).max(1);
        for &n in paragraphs.iter().step_by(step) {
            let id = probe.id(n);
            let own = probe.text(id).unwrap();
            let boundary = |mut k: usize| {
                while !own.is_char_boundary(k) {
                    k += 1;
                }
                k
            };
            // A cut at a space past the middle, and one mid-word.
            let middle = boundary(own.len() / 2);
            let word = own[middle..].find(' ').map(|k| middle + k);
            for at in [word, Some(boundary(own.len() / 3))].into_iter().flatten() {
                let mut session = probe.clone();
                let ok = laws::split(&mut session, id, at)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                cuts += 1;
                cut += usize::from(ok);
            }
            // Merge with the paragraph right after it, if there is one.
            let parent = tree.parent(n).unwrap();
            let kids = &tree.node(parent).children;
            let at = kids.iter().position(|&k| k == n).unwrap();
            if let Some(&next) = kids
                .get(at + 1)
                .filter(|&&k| tree.node(k).kind == Kind::Paragraph)
            {
                let mut session = probe.clone();
                let ok = laws::merge(&mut session, id, probe.id(next))
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                joins += 1;
                joined += usize::from(ok);
            }
        }
    }
    eprintln!("splits {cut}/{cuts}, merges {joined}/{joins}");
    assert!(cut * 10 >= cuts * 8, "only {cut} of {cuts} splits happened");
    assert!(
        joined * 10 >= joins * 2,
        "only {joined} of {joins} merges happened"
    );
}

/// The blocks the tests describe and ask the document to spell.
fn specs() -> Vec<Spec> {
    vec![
        Spec::paragraph(
            "Plain *stars* _under_ [brackets] <tag> # hash 1. one \\ back `tick` & amp",
        ),
        Spec::paragraph("- not a list, 1. not a list, # not a heading"),
        Spec::paragraph_of(vec![
            Spec::text("Some "),
            Spec::emphasis(vec![Spec::text("em")]),
            Spec::text(" and "),
            Spec::strong(vec![Spec::text("bold")]),
            Spec::text(" with "),
            Spec::inline_code("code()"),
            Spec::text("."),
        ]),
        Spec::bullet_list(vec![
            vec![Spec::paragraph("alpha")],
            vec![Spec::paragraph("beta")],
        ]),
        Spec::ordered_list(
            3,
            vec![
                vec![Spec::paragraph("three")],
                vec![Spec::paragraph("four")],
            ],
        ),
        Spec::block_quote(vec![Spec::paragraph("quoted")]),
        Spec::code_block(Some("rust"), "fn main() {}\n"),
        Spec::code_block(None, "plain\ncode\n"),
        Spec::thematic_break(),
    ]
}

/// Described blocks are spelled faithfully, or refused: never misspelled.
#[test]
fn insert_node_holds_on_every_corpus_file() {
    use omega_core::laws;
    let specs = specs();
    let (mut asked, mut done) = (0, 0);
    let mut refused: Vec<String> = Vec::new();
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let containers: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Document | Kind::Section { .. }))
            .collect();
        let step = (containers.len() / 3).max(1);
        for &c in containers.iter().step_by(step) {
            let first = usize::from(tree.node(c).kind != Kind::Document);
            for spec in &specs {
                let mut session = probe.clone();
                let ok = laws::insert_node(
                    &mut session,
                    probe.id(c),
                    first,
                    spec,
                    &omega_rst::RstProjector,
                )
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                done += usize::from(ok);
                if !ok {
                    refused.push(format!("{:?}", spec.kind));
                }
            }
        }
    }
    refused.sort();
    refused.dedup();
    eprintln!("nodes {done}/{asked}; refused kinds: {refused:?}");
    assert!(
        done * 10 >= asked * 7,
        "only {done} of {asked} nodes were written"
    );
}

/// Described blocks are written into a small document, and the ones rST can
/// spell there come out as a person would write them.
#[test]
fn insert_node_spells_described_blocks_readably() {
    let mut session = Session::open(Rst, "Doc\n===\n\nOld paragraph.\n".to_owned());
    let doc = session.id(session.tree().preorder()[1]);
    for (n, spec) in specs().iter().take(5).enumerate() {
        session
            .insert_node(doc, 1 + n, spec, &omega_rst::RstProjector)
            .unwrap_or_else(|e| panic!("{:?}: {e:?}", spec.kind));
    }
    assert_eq!(
        session.flush(),
        "Doc
===

Plain \\*stars\\* _under\\_ [brackets] <tag> # hash 1. one \\\\ back \\`tick\\` & amp

\\- not a list, 1. not a list, # not a heading

Some *em* and **bold** with ``code()``.

- alpha
- beta

3. three
4. four

Old paragraph.
"
    );
}

/// Blocks go into and out of quotes and list items: the container's line
/// prefix is learned from the text, and every result is checked by meaning.
#[test]
fn nested_containers_hold_on_every_corpus_file() {
    use omega_core::laws;
    let specs = specs();
    let (mut asked, mut inserted) = (0, 0);
    let (mut nodes, mut spelled) = (0, 0);
    let (mut moves, mut moved) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let nested: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::BlockQuote | Kind::ListItem))
            .collect();
        let step = (nested.len() / 6).max(1);
        for &c in nested.iter().step_by(step) {
            let end = tree.node(c).children.len();
            let mut session = probe.clone();
            let ok = laws::insert(&mut session, probe.id(c), end, "Inserted paragraph.\n")
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            inserted += usize::from(ok);
            for spec in specs.iter().step_by(2) {
                let mut session = probe.clone();
                let ok = laws::insert_node(
                    &mut session,
                    probe.id(c),
                    end,
                    spec,
                    &omega_rst::RstProjector,
                )
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                nodes += 1;
                spelled += usize::from(ok);
            }
            // Bring a top-level paragraph in, and send this container's first
            // paragraph out to the front of the document.
            let top: Vec<_> = tree
                .node(tree.root())
                .children
                .iter()
                .copied()
                .filter(|&n| tree.node(n).kind == Kind::Paragraph)
                .collect();
            if let Some(&p) = top.first() {
                let mut session = probe.clone();
                let ok = laws::move_block(&mut session, probe.id(p), probe.id(c), end)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                moves += 1;
                moved += usize::from(ok);
            }
            if let Some(&inner) = tree
                .node(c)
                .children
                .iter()
                .find(|&&n| tree.node(n).kind == Kind::Paragraph)
            {
                let mut session = probe.clone();
                let ok = laws::move_block(&mut session, probe.id(inner), probe.id(tree.root()), 0)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                moves += 1;
                moved += usize::from(ok);
            }
        }
    }
    eprintln!("nested: inserts {inserted}/{asked}, nodes {spelled}/{nodes}, moves {moved}/{moves}");
    assert!(
        inserted * 10 >= asked * 7,
        "only {inserted} of {asked} inserts happened"
    );
    assert!(
        spelled * 10 >= nodes * 6,
        "only {spelled} of {nodes} nodes were written"
    );
    assert!(
        moved * 10 >= moves * 5,
        "only {moved} of {moves} moves happened"
    );
}

/// Paragraphs become headings and headings become paragraphs, or the retype
/// is refused: never a different document.
#[test]
fn retype_holds_on_every_corpus_file() {
    use omega_core::{Retype, laws};
    let (mut asked, mut headed) = (0, 0);
    let (mut sections, mut flattened) = (0, 0);
    let mut by_offset = [(0, 0); 2];
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let paragraphs: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .filter_map(|n| {
                let p = tree.parent(n)?;
                match tree.node(p).kind {
                    Kind::Document => Some((n, 0)),
                    Kind::Section { level } => Some((n, level)),
                    _ => None,
                }
            })
            .collect();
        let step = (paragraphs.len() / 6).max(1);
        for &(n, above) in paragraphs.iter().step_by(step) {
            for (k, level) in [above + 1, above + 2].into_iter().enumerate() {
                let mut session = probe.clone();
                let ok = laws::retype(&mut session, probe.id(n), Retype::Heading { level })
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                headed += usize::from(ok);
                by_offset[k].0 += 1;
                by_offset[k].1 += usize::from(ok);
            }
        }
        let secs: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Section { .. }))
            .collect();
        let step = (secs.len() / 6).max(1);
        for &n in secs.iter().step_by(step) {
            let mut session = probe.clone();
            let ok = laws::retype(&mut session, probe.id(n), Retype::Paragraph)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            sections += 1;
            flattened += usize::from(ok);
        }
    }
    eprintln!(
        "headings {headed}/{asked} (+1: {:?}, +2: {:?}), paragraphs {flattened}/{sections}",
        by_offset[0], by_offset[1]
    );
    assert!(
        headed * 10 >= asked * 3,
        "only {headed} of {asked} headings were made"
    );
    assert!(
        flattened * 10 >= sections * 5,
        "only {flattened} of {sections} headings became paragraphs"
    );
}

#[test]
fn retype_reuses_the_documents_adornment_for_a_level() {
    use omega_core::Retype;
    let text = "Doc\n===\n\nIntro.\n\nMake heading\n\nBody here.\n\nSub\n---\n\nSub body.\n";
    let paragraph = |session: &Session<Rst>, words: &str| {
        session
            .tree()
            .preorder()
            .into_iter()
            .map(|n| session.id(n))
            .find(|&id| session.text(id).is_ok_and(|t| t.trim() == words))
            .unwrap()
    };
    // Level 2 is the style the document already uses for it (`-`).
    let mut session = Session::open(Rst, text.to_owned());
    let id = paragraph(&session, "Make heading");
    session.retype(id, Retype::Heading { level: 2 }).unwrap();
    assert_eq!(
        session.flush(),
        "Doc\n===\n\nIntro.\n\nMake heading\n------------\n\nBody here.\n\nSub\n---\n\nSub body.\n"
    );
    // A third level would introduce a style before level 2's first use, which
    // would swap the two: refused, and nothing changes.
    let mut session = Session::open(Rst, text.to_owned());
    let id = paragraph(&session, "Make heading");
    assert!(session.retype(id, Retype::Heading { level: 3 }).is_err());
    assert_eq!(session.flush(), text);
    // A heading becomes a paragraph, its section's blocks staying in place.
    let mut session = Session::open(Rst, text.to_owned());
    let sub = session
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| session.tree().node(n).kind == Kind::Section { level: 2 })
        .map(|n| session.id(n))
        .unwrap();
    session.retype(sub, Retype::Paragraph).unwrap();
    assert_eq!(
        session.flush(),
        "Doc\n===\n\nIntro.\n\nMake heading\n\nBody here.\n\nSub\n\nSub body.\n"
    );
}

/// Headings shift past neighbouring blocks, or the shift is refused: nothing
/// else about the document changes.
#[test]
fn shift_heading_holds_on_every_corpus_file() {
    use omega_core::laws;
    let (mut asked, mut shifted) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let sections: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Section { .. }))
            .collect();
        let step = (sections.len() / 6).max(1);
        for &n in sections.iter().step_by(step) {
            for by in [-2, -1, 1, 2] {
                let mut session = probe.clone();
                let ok = laws::shift_heading(&mut session, probe.id(n), by)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                shifted += usize::from(ok);
            }
        }
    }
    eprintln!("shifts {shifted}/{asked}");
    // Many headings sit next to other headings, which a shift can't cross.
    assert!(
        shifted * 10 >= asked * 2,
        "only {shifted} of {asked} shifts happened"
    );
}

#[test]
fn shift_heading_moves_the_underline_with_the_title() {
    let text = "Top\n===\n\nalpha\n\nbeta\n\nSub\n---\n\ngamma\n\ndelta\n";
    let sub = |session: &Session<Rst>| {
        session
            .tree()
            .preorder()
            .into_iter()
            .map(|n| session.id(n))
            .find(|&id| session.text(id).is_ok_and(|t| t.starts_with("Sub\n---")))
            .unwrap()
    };
    let mut session = Session::open(Rst, text.to_owned());
    let id = sub(&session);
    session.shift_heading(id, -1).unwrap();
    assert_eq!(
        session.flush(),
        "Top\n===\n\nalpha\n\nSub\n---\n\nbeta\n\ngamma\n\ndelta\n"
    );
    let mut session = Session::open(Rst, text.to_owned());
    let id = sub(&session);
    session.shift_heading(id, 1).unwrap();
    assert_eq!(
        session.flush(),
        "Top\n===\n\nalpha\n\nbeta\n\ngamma\n\nSub\n---\n\ndelta\n"
    );
}

/// Sections swap places with a neighbouring section, whole, or the move is
/// refused: the same IDs exist afterwards and only the order changes.
#[test]
fn section_moves_hold_on_every_corpus_file() {
    use omega_core::laws;
    let (mut asked, mut moved) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        for parent in tree.preorder() {
            let kids = &tree.node(parent).children;
            let first = usize::from(matches!(tree.node(parent).kind, Kind::Section { .. }));
            for (i, &kid) in kids.iter().enumerate().skip(first) {
                if !matches!(tree.node(kid).kind, Kind::Section { .. }) {
                    continue;
                }
                // Up one place, and down one (indexes count the section out).
                for to in [i.checked_sub(1), Some(i + 1)].into_iter().flatten() {
                    if to < first || to >= kids.len() {
                        continue;
                    }
                    let mut session = probe.clone();
                    let ok = laws::move_block(&mut session, probe.id(kid), probe.id(parent), to)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    asked += 1;
                    moved += usize::from(ok);
                }
            }
        }
    }
    eprintln!("section moves {moved}/{asked}");
    assert!(
        moved * 10 >= asked * 5,
        "only {moved} of {asked} section moves happened"
    );
}

#[test]
fn a_section_goes_out_and_in_with_the_documents_own_underlines() {
    let text = "Omega\n=====\n\nIntro.\n\nThe idea\n--------\n\nIdea body.\n\nThe property\n------------\n\nProperty body.\n";
    let find = |session: &Session<Rst>, title: &str| {
        session
            .tree()
            .preorder()
            .into_iter()
            .map(|n| session.id(n))
            .find(|&id| session.text(id).is_ok_and(|t| t.starts_with(title)))
            .unwrap()
    };
    let mut session = Session::open(Rst, text.to_owned());
    let idea = find(&session, "The idea");
    session.section_out(idea).unwrap();
    assert_eq!(
        session.flush(),
        "The idea\n========\n\nIdea body.\n\nOmega\n=====\n\nIntro.\n\nThe property\n------------\n\nProperty body.\n"
    );
    session.section_in(idea).unwrap();
    assert_eq!(session.flush(), text);
}

/// Sections go out above their parent and in to the section after them, or the
/// move is refused: the same IDs exist afterwards, and only heading levels and
/// position change.
#[test]
fn section_out_and_in_hold_on_every_corpus_file() {
    use omega_core::laws;
    let (mut asked, mut moved) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let sections: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Section { .. }))
            .collect();
        let step = (sections.len() / 8).max(1);
        for &n in sections.iter().step_by(step) {
            for out in [true, false] {
                let mut session = probe.clone();
                let ok = laws::section_move(&mut session, probe.id(n), out)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                moved += usize::from(ok);
            }
        }
    }
    eprintln!("section out/in {moved}/{asked}");
    assert!(
        moved * 10 >= asked * 3,
        "only {moved} of {asked} section moves happened"
    );
}

#[test]
fn a_move_converts_between_blocks_and_items_by_destination() {
    let text = "Title\n=====\n\nintro\n\n- a\n- b\n- c\n\nafter para\n";
    let first = |s: &Session<Rst>, kind: Kind, start: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                s.tree().node(n).kind == kind && s.text(s.id(n)).is_ok_and(|x| x.starts_with(start))
            })
            .unwrap())
    };
    let mut s = Session::open(Rst, text.to_owned());
    let item = s.node(first(&s, Kind::ListItem, "- a")).unwrap();
    let list = s.id(s.tree().parent(item).unwrap());
    let para = first(&s, Kind::Paragraph, "after para");
    s.move_block(para, list, 1).unwrap();
    assert_eq!(
        s.flush(),
        "Title\n=====\n\nintro\n\n- a\n- after para\n- b\n- c\n"
    );
    let mut s = Session::open(Rst, text.to_owned());
    let b = first(&s, Kind::ListItem, "- b");
    let section = s.id(s.tree().preorder()[1]);
    s.move_block(b, section, 1).unwrap();
    assert_eq!(
        s.flush(),
        "Title\n=====\n\nb\n\nintro\n\n- a\n- c\n\nafter para\n"
    );
}

/// Blocks and items change into each other as they move between containers and
/// lists, or the move is refused: nothing is lost but an item that dissolves.
#[test]
fn moves_that_convert_hold_on_every_corpus_file() {
    use omega_core::laws;
    let (mut asked, mut moved) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let order = tree.preorder();
        let lists: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| matches!(tree.node(n).kind, Kind::BulletList | Kind::OrderedList))
            .collect();
        let items: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| tree.node(n).kind == Kind::ListItem)
            .collect();
        let paragraphs: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .collect();
        let sections: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Document | Kind::Section { .. }))
            .collect();
        let sample = |v: &[omega_core::NodeId]| -> Vec<omega_core::NodeId> {
            let step = (v.len() / 4).max(1);
            v.iter().copied().step_by(step).take(4).collect()
        };
        let mut attempts: Vec<(omega_core::NodeId, omega_core::NodeId, usize)> = Vec::new();
        // A block into a list (as an item at the start, in the middle, at the end).
        for &para in &sample(&paragraphs) {
            for &list in sample(&lists).iter().take(2) {
                let n = tree.node(list).children.len();
                for at in [0, n / 2, n] {
                    attempts.push((para, list, at));
                }
            }
        }
        // An item into a list, and an item into a section or the document.
        for &item in &sample(&items) {
            for &list in sample(&lists).iter().take(2) {
                attempts.push((item, list, 0));
            }
            for &sec in sample(&sections).iter().take(2) {
                let first = usize::from(matches!(tree.node(sec).kind, Kind::Section { .. }));
                attempts.push((item, sec, first));
            }
        }
        for (what, into, at) in attempts {
            let mut session = probe.clone();
            let ok = laws::move_convert(&mut session, probe.id(what), probe.id(into), at)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            moved += usize::from(ok);
        }
    }
    eprintln!("converting moves {moved}/{asked}");
    assert!(
        moved * 10 >= asked,
        "only {moved} of {asked} converting moves happened"
    );
}

/// Neighbouring blocks are wrapped in a quote (indentation), an item or a list.
#[test]
fn enclose_wraps_neighbouring_blocks() {
    use omega_core::Enclose;
    let text = "Title\n=====\n\none\n\ntwo\n\nthree\n";
    for (with, want) in [
        (
            Enclose::Quote,
            "Title\n=====\n\none\n\n    two\n\n    three\n",
        ),
        (Enclose::Item, "Title\n=====\n\none\n\n- two\n\n  three\n"),
        (Enclose::List, "Title\n=====\n\none\n\n- two\n- three\n"),
    ] {
        let mut s = Session::open(Rst, text.to_owned());
        let ids: Vec<_> = s
            .tree()
            .preorder()
            .into_iter()
            .filter(|&n| s.tree().node(n).kind == Kind::Paragraph)
            .map(|n| s.id(n))
            .collect();
        s.enclose(&ids[1..], with).unwrap();
        assert_eq!(s.flush(), want, "{with:?}");
    }
}

/// Enclosing runs of blocks holds the law on every corpus file, or is refused.
#[test]
fn enclosing_holds_on_every_corpus_file() {
    use omega_core::{Enclose, laws};
    let (mut asked, mut done) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let mut runs: Vec<Vec<omega_core::NodeId>> = Vec::new();
        for n in tree.preorder() {
            let kids = &tree.node(n).children;
            let start = usize::from(matches!(tree.node(n).kind, Kind::Section { .. }));
            for len in [1, 2, 3] {
                if kids.len() >= start + len && runs.len() < 400 {
                    runs.push(kids[start..start + len].to_vec());
                    if kids.len() > start + len {
                        runs.push(kids[kids.len() - len..].to_vec());
                    }
                }
            }
        }
        let step = (runs.len() / 12).max(1);
        for run in runs.into_iter().step_by(step) {
            for with in [Enclose::Quote, Enclose::Item, Enclose::List] {
                let mut session = probe.clone();
                let ids: Vec<_> = run.iter().map(|&n| probe.id(n)).collect();
                let ok = laws::enclose(&mut session, &ids, with)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                done += usize::from(ok);
            }
        }
    }
    eprintln!("enclosures {done}/{asked}");
    assert!(
        done * 10 >= asked,
        "only {done} of {asked} enclosures happened"
    );
}

/// Putting the last blocks of a section under a new heading holds the law on
/// every document, or is refused.
#[test]
fn enclosing_as_a_section_holds_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut done) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let mut runs: Vec<Vec<omega_core::NodeId>> = Vec::new();
        for n in tree.preorder() {
            let kids = &tree.node(n).children;
            let start = usize::from(matches!(tree.node(n).kind, Kind::Section { .. }));
            // The trailing run of plain blocks, whole and in part.
            let blocks = kids
                .iter()
                .skip(start)
                .take_while(|&&k| !matches!(tree.node(k).kind, Kind::Section { .. }))
                .count();
            for len in 1..=blocks.min(3) {
                runs.push(kids[start + blocks - len..start + blocks].to_vec());
            }
            if blocks > 0 && runs.len() < 400 {
                runs.push(kids[start..start + blocks].to_vec());
            }
        }
        let step = (runs.len() / 12).max(1);
        for run in runs.into_iter().step_by(step) {
            let mut session = probe.clone();
            let ids: Vec<_> = run.iter().map(|&n| probe.id(n)).collect();
            let ok = laws::enclose_section(&mut session, &ids, "Wrapped")
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            done += usize::from(ok);
        }
    }
    eprintln!("section enclosures {done}/{asked}");
    assert!(
        done * 10 >= asked,
        "only {done} of {asked} section enclosures happened"
    );
}

/// The last blocks of a section go under a new heading.
#[test]
fn enclose_section_wraps_the_last_blocks() {
    let mut s = Session::open(Rst, "Title\n=====\n\none\n\ntwo\n".to_owned());
    let ids: Vec<_> = s
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| s.tree().node(n).kind == Kind::Paragraph)
        .map(|n| s.id(n))
        .collect();
    s.enclose_section(&ids[1..], "Wrapped").unwrap();
    assert_eq!(
        s.flush(),
        "Title\n=====\n\none\n\nWrapped\n-------\n\ntwo\n"
    );
}

/// Adding a section at a gap holds the law on every rST document, or is refused.
#[test]
fn inserting_a_section_holds_on_every_rst_document() {
    use omega_core::laws;
    let (mut asked, mut done) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let mut gaps = Vec::new();
        for n in tree.preorder() {
            if !matches!(tree.node(n).kind, Kind::Document | Kind::Section { .. }) {
                continue;
            }
            let start = usize::from(matches!(tree.node(n).kind, Kind::Section { .. }));
            for index in start..=tree.node(n).children.len() {
                gaps.push((probe.id(n), index));
            }
        }
        let step = (gaps.len() / 16).max(1);
        for (parent, index) in gaps.into_iter().step_by(step) {
            let mut session = probe.clone();
            let ok = laws::insert_section(&mut session, parent, index, "Added")
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            done += usize::from(ok);
        }
    }
    eprintln!("section insertions {done}/{asked}");
    assert!(
        done * 10 >= asked,
        "only {done} of {asked} section insertions happened"
    );
}

/// A new rST section is written in the document's own adornment for its level.
#[test]
fn insert_section_uses_the_documents_adornments() {
    let doc = "Top\n===\n\nSub\n---\n\ntext\n\nNext\n----\n\nmore\n";
    let mut s = Session::open(Rst, doc.to_owned());
    let top = s
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| matches!(s.tree().node(n).kind, Kind::Section { level: 1 }))
        .map(|n| s.id(n))
        .unwrap();
    // Between Sub and Next, a sibling at their level.
    s.insert_section(top, 2, "Added").unwrap();
    assert_eq!(
        s.flush(),
        "Top\n===\n\nSub\n---\n\ntext\n\nAdded\n-----\n\nNext\n----\n\nmore\n"
    );
    // A sibling of Top, after everything.
    let root = s.id(s.tree().root());
    s.insert_section(root, 1, "Last").unwrap();
    assert!(
        s.flush().ends_with("more\n\nLast\n====\n"),
        "{:?}",
        s.flush()
    );
    // Among the blocks of a section it would take the blocks below with it.
    let mut s = Session::open(Rst, "Title\n=====\n\none\n\ntwo\n".to_owned());
    let t = s.id(s.tree().preorder()[1]);
    assert!(s.insert_section(t, 1, "Mid").is_err());
    assert_eq!(s.flush(), "Title\n=====\n\none\n\ntwo\n");
}

/// Numbered lists stay numbered in order, which rST requires, when items
/// arrive, leave or reorder.
#[test]
fn moves_renumber_numbered_lists() {
    let text = "Title\n=====\n\nintro\n\n3. a\n4. b\n5. c\n\nafter\n";
    let first = |s: &Session<Rst>, kind: Kind, start: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                s.tree().node(n).kind == kind && s.text(s.id(n)).is_ok_and(|x| x.starts_with(start))
            })
            .unwrap())
    };
    let list_of = |s: &Session<Rst>| {
        let item = s.node(first(s, Kind::ListItem, "3. a")).unwrap();
        s.id(s.tree().parent(item).unwrap())
    };
    let mut s = Session::open(Rst, text.to_owned());
    let (para, list) = (first(&s, Kind::Paragraph, "after"), list_of(&s));
    s.move_block(para, list, 1).unwrap();
    assert_eq!(
        s.flush(),
        "Title\n=====\n\nintro\n\n3. a\n4. after\n5. b\n6. c\n"
    );
    let mut s = Session::open(Rst, text.to_owned());
    let (a, list) = (first(&s, Kind::ListItem, "3. a"), list_of(&s));
    s.move_block(a, list, 2).unwrap();
    assert_eq!(
        s.flush(),
        "Title\n=====\n\nintro\n\n3. b\n4. c\n5. a\n\nafter\n"
    );
    let mut s = Session::open(Rst, text.to_owned());
    let a = first(&s, Kind::ListItem, "3. a");
    let section = s.id(s.tree().preorder()[1]);
    s.move_block(a, section, 1).unwrap();
    assert_eq!(
        s.flush(),
        "Title\n=====\n\na\n\nintro\n\n3. b\n4. c\n\nafter\n"
    );
}

/// Deleting an item closes the gap in a numbered list (rST needs that).
#[test]
fn deleting_an_item_renumbers_the_rest() {
    let mut s = Session::open(Rst, "Title\n=====\n\n3. a\n4. b\n5. c\n".to_owned());
    let b = s
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| {
            s.tree().node(n).kind == Kind::ListItem
                && s.text(s.id(n)).is_ok_and(|t| t.starts_with("4. b"))
        })
        .map(|n| s.id(n))
        .unwrap();
    s.delete(b).unwrap();
    assert_eq!(s.flush(), "Title\n=====\n\n3. a\n4. c\n");
}

/// Lettered and roman lists keep counting in their own numerals when items
/// leave, arrive or reorder, whether or not any document has one.
#[test]
fn lettered_and_roman_lists_keep_counting() {
    let item = |s: &Session<Rst>, start: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                s.tree().node(n).kind == Kind::ListItem
                    && s.text(s.id(n)).is_ok_and(|x| x.starts_with(start))
            })
            .unwrap())
    };
    // Deleting the item marked `gone` closes the gap.
    for (text, gone, then) in [
        ("a. x\nb. y\nc. z\n", "b.", "a. x\nb. z\n"),
        ("A. x\nB. y\nC. z\n", "A.", "A. y\nB. z\n"),
        ("(a) x\n(b) y\n(c) z\n", "(b)", "(a) x\n(b) z\n"),
        ("a) x\nb) y\nc) z\n", "a)", "a) y\nb) z\n"),
        ("c. x\nd. y\ne. z\n", "c.", "c. y\nd. z\n"),
        (
            "i. x\nii. y\niii. z\niv. w\n",
            "ii.",
            "i. x\nii. z\niii. w\n",
        ),
        ("I. x\nII. y\nIII. z\n", "III.", "I. x\nII. y\n"),
        ("(i) x\n(ii) y\n(iii) z\n", "(i)", "(i) y\n(ii) z\n"),
        ("iv. x\nv. y\nvi. z\n", "iv.", "iv. y\nv. z\n"),
        // docutils counts these itself.
        ("#. x\n#. y\n#. z\n", "#.", "#. y\n#. z\n"),
    ] {
        let mut s = Session::open(Rst, format!("Title\n=====\n\n{text}"));
        let id = item(&s, gone);
        s.delete(id).unwrap();
        assert_eq!(
            s.flush(),
            format!("Title\n=====\n\n{then}"),
            "deleting {gone} from {text:?}"
        );
    }
    // Reordering renumbers in the list's numerals.
    let mut s = Session::open(Rst, "Title\n=====\n\nI. x\nII. y\nIII. z\n".to_owned());
    let (x, list) = (item(&s, "I."), {
        let n = s.node(item(&s, "I.")).unwrap();
        s.id(s.tree().parent(n).unwrap())
    });
    s.move_block(x, list, 2).unwrap();
    assert_eq!(s.flush(), "Title\n=====\n\nI. y\nII. z\nIII. x\n");
    // A block that arrives takes its place in the count.
    let mut s = Session::open(Rst, "Title\n=====\n\na. x\nb. y\n\nafter\n".to_owned());
    let list = {
        let n = s.node(item(&s, "a.")).unwrap();
        s.id(s.tree().parent(n).unwrap())
    };
    let para = s.id(s
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| s.text(s.id(n)).is_ok_and(|x| x.trim() == "after"))
        .unwrap());
    s.move_block(para, list, 1).unwrap();
    assert_eq!(s.flush(), "Title\n=====\n\na. x\nb. after\nc. y\n");
    // A new nested list starts at the first numeral, and coming out again
    // gives back the text.
    for text in [
        "a. x\nb. y\nc. z\n",
        "i. x\nii. y\niii. z\n",
        "B. x\nC. y\nD. z\n",
    ] {
        let full = format!("Title\n=====\n\n{text}");
        let mut s = Session::open(Rst, full.clone());
        let second = text.lines().nth(1).unwrap().split_once(' ').unwrap().0;
        let y = item(&s, second);
        s.nest_item(y).unwrap();
        let nested = s.flush().to_owned();
        let first = match second {
            "b." => "a.",
            "ii." => "i.",
            _ => "A.",
        };
        assert!(
            nested.contains(&format!("{first} y")),
            "a new list starts at {first}: {nested:?}"
        );
        s.unnest_item(y).unwrap();
        assert_eq!(s.flush(), full);
    }
}

/// The laws hold on lists written in every enumerator style, nested and not,
/// though no document in the corpus may use most of them.
#[test]
fn every_enumerator_style_holds_the_laws() {
    use omega_core::laws;
    let styles: [(&str, [&str; 4]); 11] = [
        ("arabic", ["1.", "2.", "3.", "4."]),
        ("parens", ["(1)", "(2)", "(3)", "(4)"]),
        ("right paren", ["1)", "2)", "3)", "4)"]),
        ("lower alpha", ["a.", "b.", "c.", "d."]),
        ("lower alpha parens", ["(a)", "(b)", "(c)", "(d)"]),
        ("upper alpha", ["A.", "B.", "C.", "D."]),
        ("lower roman", ["i.", "ii.", "iii.", "iv."]),
        ("upper roman", ["I.", "II.", "III.", "IV."]),
        ("roman parens", ["(i)", "(ii)", "(iii)", "(iv)"]),
        ("offset start", ["c.", "d.", "e.", "f."]),
        ("auto", ["#.", "#.", "#.", "#."]),
    ];
    let (mut asked, mut done) = (0, 0);
    let mut per_style: Vec<(&str, usize, usize)> = Vec::new();
    for (name, m) in &styles {
        let before = (asked, done);
        // A flat list, and the same list nested under an item of another style.
        let flat = format!(
            "Title\n=====\n\n{} a\n{} b\n{} c\n{} d\n",
            m[0], m[1], m[2], m[3]
        );
        for (outer_name, o) in &styles {
            let nested = format!(
                "Title\n=====\n\n{} outer\n\n   {} a\n   {} b\n   {} c\n   {} d\n\n{} next\n",
                o[0], m[0], m[1], m[2], m[3], o[1]
            );
            for (label, text) in [("flat", &flat), ("nested", &nested)] {
                let probe = Session::open(Rst, text.clone());
                let items: Vec<_> = probe
                    .tree()
                    .preorder()
                    .into_iter()
                    .filter(|&n| probe.tree().node(n).kind == Kind::ListItem)
                    .collect();
                assert!(
                    items.len() >= 4,
                    "{name}/{outer_name} {label}: lists not read as lists: {text:?}"
                );
                for &item in &items {
                    let what =
                        format!("{name} in {outer_name} ({label}) item {:?}", probe.id(item));
                    let mut session = probe.clone();
                    done += usize::from(
                        laws::delete(&mut session, probe.id(item))
                            .unwrap_or_else(|e| panic!("{what}: delete: {e}")),
                    );
                    asked += 1;
                    for out in [false, true] {
                        let mut session = probe.clone();
                        done += usize::from(
                            laws::nest_item(&mut session, probe.id(item), out)
                                .unwrap_or_else(|e| panic!("{what}: nest(out={out}): {e}")),
                        );
                        asked += 1;
                    }
                }
                if label == "flat" {
                    break; // the outer style does not matter for a flat list
                }
            }
        }
        per_style.push((name, done - before.1, asked - before.0));
    }
    for (name, did, tried) in &per_style {
        eprintln!("  {name}: {did}/{tried}");
        // A style that is refused every time would pass the laws vacuously.
        assert!(
            did * 3 >= *tried,
            "{name}: only {did} of {tried} changes happened"
        );
    }
    eprintln!("constructed lists: {done}/{asked} changes accepted");
    assert!(done * 2 >= asked, "only {done} of {asked} changes happened");
}

/// Items nest into the item before them and come back out, or the change is
/// refused: nothing is lost and reading order stays.
#[test]
fn nesting_items_holds_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut done, mut stuck) = (0, 0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let items: Vec<_> = probe
            .tree()
            .preorder()
            .into_iter()
            .filter(|&n| probe.tree().node(n).kind == Kind::ListItem)
            .collect();
        let step = (items.len() / 40).max(1);
        for &item in items.iter().step_by(step) {
            for out in [false, true] {
                let mut session = probe.clone();
                let ok = laws::nest_item(&mut session, probe.id(item), out)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                done += usize::from(ok);
                // A change that happened can be taken back (not always to the same
                // blank lines between items, so only the structure is compared).
                if ok && !out {
                    let again = laws::nest_item(&mut session, probe.id(item), true)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    stuck += usize::from(!again);
                }
            }
        }
    }
    eprintln!("nesting {done}/{asked}, {stuck} nested items could not come back out");
    // Lazy continuation lines are the known reason an item can't be taken out again.
    assert!(
        stuck * 10 <= done,
        "{stuck} of {done} nested items could not come back out"
    );
    assert!(
        done * 20 >= asked,
        "only {done} of {asked} nesting changes happened"
    );
}

/// Nesting an item and un-nesting it again gives back the same text.
#[test]
fn nesting_and_unnesting_items_are_inverses() {
    let text = "Title\n=====\n\n- a\n- b\n- c\n";
    let mut s = Session::open(Rst, text.to_owned());
    let b = s
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| {
            s.tree().node(n).kind == Kind::ListItem
                && s.text(s.id(n)).is_ok_and(|x| x.starts_with("- b"))
        })
        .map(|n| s.id(n))
        .unwrap();
    s.nest_item(b).unwrap();
    assert_eq!(s.flush(), "Title\n=====\n\n- a\n\n  - b\n- c\n");
    s.unnest_item(b).unwrap();
    assert_eq!(s.flush(), text);
}

/// Unwrapping a quote, list or section holds the law on every document, or is
/// refused.
#[test]
fn dissolving_holds_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut done) = (0, 0);
    for (path, text) in corpus() {
        let probe = Session::open(Rst, text.clone());
        let tree = probe.tree();
        let containers: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| {
                matches!(
                    tree.node(n).kind,
                    Kind::BlockQuote | Kind::BulletList | Kind::OrderedList | Kind::Section { .. }
                )
            })
            .collect();
        let step = (containers.len() / 40).max(1);
        for &n in containers.iter().step_by(step) {
            let mut session = probe.clone();
            let ok = laws::dissolve(&mut session, probe.id(n))
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            done += usize::from(ok);
        }
    }
    eprintln!("dissolves {done}/{asked}");
    assert!(
        done * 10 >= asked,
        "only {done} of {asked} dissolves happened"
    );
}

/// Dissolving unwraps a list or a quote, and undoes enclose.
#[test]
fn dissolve_unwraps_and_undoes_enclose() {
    use omega_core::Enclose;
    let text = "Title\n=====\n\none\n\ntwo\n\nthree\n";
    for with in [Enclose::Quote, Enclose::List, Enclose::Item] {
        let mut s = Session::open(Rst, text.to_owned());
        let ids: Vec<_> = s
            .tree()
            .preorder()
            .into_iter()
            .filter(|&n| s.tree().node(n).kind == Kind::Paragraph)
            .map(|n| s.id(n))
            .collect();
        let wrapper = s.enclose(&ids[1..], with).unwrap();
        s.dissolve(wrapper).unwrap();
        assert_eq!(s.flush(), text, "{with:?}");
    }
    let mut s = Session::open(Rst, "Title\n=====\n\n- a\n- b\n\nafter\n".to_owned());
    let list = s
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| s.tree().node(n).kind == Kind::BulletList)
        .map(|n| s.id(n))
        .unwrap();
    s.dissolve(list).unwrap();
    assert_eq!(s.flush(), "Title\n=====\n\na\n\nb\n\nafter\n");
}

/// A section moves to any parent at any gap, or the move is refused: nothing
/// is lost, and the headings follow the place.
#[test]
fn placing_sections_holds_on_every_document() {
    use omega_core::laws;
    let open = |t| Session::open(Rst, t);
    let (mut asked, mut done) = (0, 0);
    for (path, text) in corpus() {
        let probe = open(text.clone());
        let tree = probe.tree();
        let sections: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Section { .. }))
            .collect();
        let mut parents = vec![tree.root()];
        parents.extend(&sections);
        let (sstep, pstep) = ((sections.len() / 6).max(1), (parents.len() / 5).max(1));
        for &section in sections.iter().step_by(sstep) {
            for &parent in parents.iter().step_by(pstep) {
                let count = tree.node(parent).children.len();
                // The gap just after the heading's blocks is unknown in
                // general, so try the end and the first gap that could fit.
                for index in [count.saturating_sub(1).max(1), count] {
                    let mut session = probe.clone();
                    let ok = laws::section_place(
                        &mut session,
                        probe.id(section),
                        probe.id(parent),
                        index,
                    )
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    asked += 1;
                    done += usize::from(ok);
                }
            }
        }
    }
    eprintln!("placing sections {done}/{asked}");
    assert!(
        done * 50 >= asked,
        "only {done} of {asked} placements happened"
    );
}

/// A section takes the level its new position gives it; the underline style
/// for a level comes from the document's own, in order of first use.
#[test]
fn a_section_takes_the_level_of_its_new_position() {
    let section = |s: &Session<Rst>, title: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                matches!(s.tree().node(n).kind, Kind::Section { .. })
                    && s.text(s.id(n)).is_ok_and(|t| t.starts_with(title))
            })
            .unwrap())
    };
    let doc = "Top\n===\n\nMid\n---\n\nLow\n~~~\n\nlow text\n\nOther\n=====\n\nother text\n";
    for (moving, parent, gap, then) in [
        // Up to the top level: its underline becomes the first style.
        (
            "Low",
            None,
            2,
            "Top\n===\n\nMid\n---\n\nOther\n=====\n\nother text\n\nLow\n===\n\nlow text\n",
        ),
        // Down a level: the third style, at the title's length.
        (
            "Other",
            Some("Mid"),
            2,
            "Top\n===\n\nMid\n---\n\nLow\n~~~\n\nlow text\n\nOther\n~~~~~\n\nother text\n",
        ),
        // With its subsection: both move by the same amount.
        (
            "Mid",
            Some("Other"),
            2,
            "Top\n===\n\nOther\n=====\n\nother text\n\nMid\n---\n\nLow\n~~~\n\nlow text\n",
        ),
        // One level deeper than any style the document has used: a new style,
        // the next unused one, is begun.
        (
            "Other",
            Some("Low"),
            2,
            "Top\n===\n\nMid\n---\n\nLow\n~~~\n\nlow text\n\nOther\n`````\n\nother text\n",
        ),
    ] {
        let mut s = Session::open(Rst, doc.to_owned());
        let id = section(&s, moving);
        let to = match parent {
            Some(title) => section(&s, title),
            None => s.id(s.tree().root()),
        };
        s.move_block(id, to, gap)
            .unwrap_or_else(|e| panic!("moving {moving}: {e:?}"));
        assert_eq!(s.flush(), then, "moving {moving} to {parent:?} at {gap}");
    }
}
