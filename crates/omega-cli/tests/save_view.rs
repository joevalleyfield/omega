//! Saving a whole edited view (README, "Saving a whole edited view").
//!
//! Over the corpus, in both directions:
//! - **identity**: saving the unedited view gives the document back byte for
//!   byte, or is refused with nothing changed;
//! - **one block edited in the view**: the save equals `put` of that block.
//!
//! `cargo test -p omega-cli --test save_view -- --nocapture` prints the counts.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use omega_core::{Embed, Kind, Project, SaveError, Session, Via};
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

fn category(result: &Result<omega_core::Saved, SaveError>) -> String {
    match result {
        Ok(saved) if saved.replaced + saved.inserted + saved.deleted == 0 => "unchanged".into(),
        Ok(_) => "saved".into(),
        Err(SaveError::Block { error, .. }) => format!("refused: block {error:?}")
            .split('(')
            .next()
            .unwrap()
            .to_owned(),
        Err(other) => format!("refused: {other:?}")
            .split([' ', '(', '{'])
            .nth(1)
            .unwrap()
            .to_owned(),
    }
}

/// Each top-level block with a text run that a word can be added to.
fn edits<E: Embed>(session: &Session<E>, via: Via<'_>) -> Vec<(omega_core::Id, String)> {
    let tree = session.tree();
    let mut out = Vec::new();
    for parent in tree.preorder() {
        if !matches!(
            tree.node(parent).kind,
            Kind::Document | Kind::Section { .. }
        ) {
            continue;
        }
        for &child in &tree.node(parent).children {
            if tree.node(child).kind != Kind::Paragraph {
                continue;
            }
            let mut alone = tree.forest(&[child]);
            let Some(text) = alone.preorder().into_iter().find(|&n| {
                alone.node(n).kind == Kind::Text && alone.node(n).attrs.contains_key("value")
            }) else {
                continue;
            };
            let value = alone.node(text).attrs["value"].clone();
            alone.set_attr(text, "value", format!("added {value}"));
            out.push((
                session.id(child),
                via.writer.project(&alone, session.flush()),
            ));
        }
    }
    out
}

fn exercise<E: Embed + Clone, G: Embed>(
    format: Format,
    front: E,
    native: &dyn Project,
    reader: &G,
    writer: &dyn Project,
) -> BTreeMap<String, usize> {
    let via = Via { reader, writer };
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    for (path, text) in documents(format) {
        let base = Session::open(front.clone(), text.clone());
        let view = base.view(writer);

        let mut s = base.clone();
        let result = s.save_view(&view, via, native);
        if result.is_ok() {
            assert_eq!(s.flush(), text, "{path}: identity changed the document");
        } else {
            assert_eq!(s.flush(), text, "{path}: a refused save changed it");
        }
        *tally
            .entry(format!("1 identity: {}", category(&result)))
            .or_default() += 1;

        for (id, new) in edits(&base, via) {
            let shown = base.view_blocks(&[id], via);
            let Ok(shown) = shown else { continue };
            let shown = shown.trim_end_matches(['\n', '\r']);
            let (_, blocks_view) = writer.declarations(&view);
            if blocks_view.matches(shown).count() != 1 {
                continue;
            }
            let (_, new_body) = writer.declarations(&new);
            let edited = blocks_view.replacen(shown, new_body.trim_end_matches(['\n', '\r']), 1);
            let mut direct = base.clone();
            let put = direct.put(id, &new, via, native);
            let mut s = base.clone();
            let result = s.save_view(&edited, via, native);
            let kind = match (&put, &result) {
                (Ok(_), Ok(_)) => {
                    assert_eq!(s.flush(), direct.flush(), "{path}: save differs from put");
                    "saved, equals put".to_owned()
                }
                (Err(_), Err(_)) => "both refused".to_owned(),
                (Ok(_), Err(e)) => {
                    format!("refused though put worked: {}", category(&Err(e.clone())))
                }
                (Err(_), Ok(_)) => panic!("{path}: saved what put refused"),
            };
            if result.is_err() {
                assert_eq!(s.flush(), text, "{path}: a refused save changed it");
            }
            *tally
                .entry(format!("2 one block edited: {kind}"))
                .or_default() += 1;
        }
    }
    tally
}

fn show(direction: &str, tally: &BTreeMap<String, usize>) {
    println!("== {direction}");
    for (what, n) in tally {
        println!("{n:6}  {what}");
    }
}

#[test]
fn saving_a_whole_view_of_markdown_documents_as_rst() {
    let panache = Panache::default();
    let tally = exercise(
        Format::Markdown,
        panache.clone(),
        &CommonMark,
        &Rst,
        &RstProjector,
    );
    show("Markdown documents, edited as rST", &tally);
}

#[test]
fn saving_a_whole_view_of_rst_documents_as_markdown() {
    let panache = Panache::default();
    let tally = exercise(Format::Rst, Rst, &RstProjector, &panache, &CommonMark);
    show("rST documents, edited as Markdown", &tally);
}

fn md_session(text: &str) -> Session<Panache> {
    Session::open(Panache::default(), text.to_owned())
}

fn save(text: &str, edit: impl Fn(&str) -> String) -> Result<String, SaveError> {
    let mut session = md_session(text);
    let via = Via {
        reader: &Rst,
        writer: &RstProjector,
    };
    let view = session.view(&RstProjector);
    session.save_view(&edit(&view), via, &CommonMark)?;
    Ok(session.flush().to_owned())
}

const DOC: &str = "# Title\n\nOne.\n\nTwo.\n\n- a\n- b\n\n```\ncode\n```\n\n## Sub\n\nThree.\n";

#[test]
fn an_unedited_view_changes_nothing() {
    assert_eq!(save(DOC, str::to_owned).unwrap(), DOC);
}

#[test]
fn one_edited_block_is_what_put_writes_and_the_rest_stays() {
    let got = save(DOC, |v| v.replace("Two.", "Two, *edited*.")).unwrap();
    assert_eq!(got, DOC.replace("Two.", "Two, *edited*."));
}

#[test]
fn an_added_block_is_inserted_and_a_removed_block_deleted() {
    let got = save(DOC, |v| v.replace("One.\n", "One.\n\nNew.\n")).unwrap();
    assert_eq!(got, DOC.replace("One.\n", "One.\n\nNew.\n"));
    let got = save(DOC, |v| v.replace("Three.\n", "")).unwrap();
    assert_eq!(
        got,
        "# Title\n\nOne.\n\nTwo.\n\n- a\n- b\n\n```\ncode\n```\n\n## Sub\n"
    );
}

#[test]
fn a_block_added_at_the_start_of_a_section_and_of_the_document() {
    let got = save("Intro.\n\n# T\n\nBody.\n", |v| {
        format!("Zero.\n\n{}", v.replace("Body.", "Open.\n\nBody."))
    })
    .unwrap();
    assert_eq!(got, "Zero.\n\nIntro.\n\n# T\n\nOpen.\n\nBody.\n");
}

#[test]
fn a_changed_heading_refuses_the_whole_save() {
    let err = save(DOC, |v| {
        v.replace("Sub\n---", "Other\n-----").replace("Two.", "2.")
    })
    .unwrap_err();
    assert_eq!(err, SaveError::Heading);
}

#[test]
fn one_refused_block_refuses_everything_and_changes_nothing() {
    let mut session = md_session(DOC);
    let via = Via {
        reader: &Rst,
        writer: &RstProjector,
    };
    let view = session.view(&RstProjector);
    // A valid edit, and a heading inside content that is put over a block.
    let edited = view
        .replace("One.", "One, edited.")
        .replace("Two.", "Two.\n\nHead\n====");
    let err = session.save_view(&edited, via, &CommonMark).unwrap_err();
    assert!(
        matches!(err, SaveError::Heading | SaveError::Block { .. }),
        "{err:?}"
    );
    assert_eq!(session.flush(), DOC);
}

#[test]
fn runs_that_cannot_be_paired_are_replaced_as_a_region() {
    let doc = "Ant.\n\nBee.\n\nCat.\n\nDog.\n\nEel.\n\nFox.\n";
    let got = save(doc, |v| {
        v.replace("Bee.\n\nCat.\n", "Xray.\n\nYak.\n\nZed.\n")
    })
    .unwrap();
    assert_eq!(
        got,
        "Ant.\n\nXray.\n\nYak.\n\nZed.\n\nDog.\n\nEel.\n\nFox.\n"
    );
}

#[test]
fn a_rewrite_is_saved_whatever_its_size() {
    let doc = "Ant.\n\nBee.\n\nCat.\n\nDog.\n";
    let got = save(doc, |v| v.replace('.', "!")).unwrap();
    assert_eq!(got, "Ant!\n\nBee!\n\nCat!\n\nDog!\n");
    // Three blocks rewritten as two, nothing in common: no guess, no refusal.
    let got = save(doc, |v| {
        v.replace("Bee.\n\nCat.\n\nDog.\n", "Xray yak.\n\nZed quokka.\n")
    })
    .unwrap();
    assert_eq!(got, "Ant.\n\nXray yak.\n\nZed quokka.\n");
}

/// The IDs of the document's top-level blocks, in order.
fn block_ids(session: &Session<Panache>) -> Vec<omega_core::Id> {
    let tree = session.tree();
    tree.node(tree.root())
        .children
        .iter()
        .map(|&c| session.id(c))
        .collect()
}

#[test]
fn pairing_keeps_the_edited_blocks_id_and_a_region_keeps_the_first() {
    let doc = "Ant.\n\nThe quick brown fox jumps.\n\nA lazy dog sleeps all day.\n\nEel.\n";
    let run = |edit: &dyn Fn(&str) -> String| {
        let mut session = md_session(doc);
        let before = block_ids(&session);
        let via = Via {
            reader: &Rst,
            writer: &RstProjector,
        };
        let view = session.view(&RstProjector);
        session.save_view(&edit(&view), via, &CommonMark).unwrap();
        (before, block_ids(&session))
    };
    // Delete the first, edit the second: the second's ID survives (paired).
    let (before, after) = run(&|v| {
        v.replace(
            "The quick brown fox jumps.\n\nA lazy dog sleeps all day.\n",
            "A lazy dog sleeps all night.\n",
        )
    });
    assert_eq!(after[1], before[2]);
    // Nothing alike: the first old block's ID stands for the region.
    let (before, after) = run(&|v| {
        v.replace(
            "The quick brown fox jumps.\n\nA lazy dog sleeps all day.\n",
            "Zed quokka.\n",
        )
    });
    assert_eq!(after[1], before[1]);
    assert_eq!(after.len(), 3);
}

#[test]
fn line_endings_survive() {
    let crlf = "One.\r\n\r\nTwo.\r\n\r\nThree.\r\n";
    let got = save(crlf, |v| v.replace("Two.", "Two, *edited*.")).unwrap();
    assert_eq!(got, "One.\r\n\r\nTwo, *edited*.\r\n\r\nThree.\r\n");
    let got = save(crlf, |v| v.replace("Two.\n\n", "")).unwrap();
    assert_eq!(got, "One.\r\n\r\nThree.\r\n");
    let mixed = "One.\n\nTwo.\r\n\r\nThree.\n";
    let got = save(mixed, |v| v.replace("One.", "Uno.")).unwrap();
    assert_eq!(got, "Uno.\n\nTwo.\r\n\r\nThree.\n");
}

#[test]
fn the_other_direction_saves_an_rst_document_through_markdown() {
    let doc = "Title\n=====\n\nOne.\n\nTwo.\n";
    let mut session = Session::open(Rst, doc.to_owned());
    let panache = Panache::default();
    let via = Via {
        reader: &panache,
        writer: &CommonMark,
    };
    let view = session.view(&CommonMark);
    let saved = session
        .save_view(&view.replace("Two.", "Two, **bold**."), via, &RstProjector)
        .unwrap();
    assert_eq!(saved.replaced, 1);
    assert_eq!(session.flush(), "Title\n=====\n\nOne.\n\nTwo, **bold**.\n");
}

const PAIRED: &str = "Intro line here.\n\nThe quick brown fox jumps.\n\nA lazy dog sleeps all day.\n\nOutro line there.\n\nMore after it all.\n\nLast words here now.\n";

#[test]
fn an_edit_and_a_deleted_neighbor_pair_by_similarity() {
    let got = save(PAIRED, |v| {
        v.replace(
            "The quick brown fox jumps.\n\nA lazy dog sleeps all day.\n",
            "The quick brown fox jumps high.\n",
        )
    })
    .unwrap();
    assert_eq!(
        got,
        PAIRED.replace(
            "The quick brown fox jumps.\n\nA lazy dog sleeps all day.\n",
            "The quick brown fox jumps high.\n"
        )
    );
    let got = save(PAIRED, |v| {
        v.replace(
            "The quick brown fox jumps.\n\nA lazy dog sleeps all day.\n",
            "A lazy dog sleeps all night.\n",
        )
    })
    .unwrap();
    assert!(
        got.contains("A lazy dog sleeps all night.\n\nOutro"),
        "{got}"
    );
    assert!(!got.contains("fox"), "{got}");
}

#[test]
fn two_edits_and_an_added_block_between_pair_in_order() {
    let got = save(PAIRED, |v| {
        v.replace("fox jumps.", "fox jumps high.")
            .replace("sleeps all day.", "sleeps all day long.")
            .replace("\n\nA lazy", "\n\nBrand new text.\n\nA lazy")
    })
    .unwrap();
    assert_eq!(
        got,
        PAIRED
            .replace("fox jumps.", "fox jumps high.")
            .replace("sleeps all day.", "sleeps all day long.")
            .replace("\n\nA lazy", "\n\nBrand new text.\n\nA lazy")
    );
}

#[test]
fn a_tie_between_pairings_replaces_the_run_as_a_region() {
    let doc = "One two three four.\n\nOne two three five.\n\nTail a.\n\nTail b.\n\nTail c.\n";
    let got = save(doc, |v| {
        v.replace(
            "One two three four.\n\nOne two three five.\n",
            "One two three six.\n",
        )
    })
    .unwrap();
    assert_eq!(got, "One two three six.\n\nTail a.\n\nTail b.\n\nTail c.\n");
}
