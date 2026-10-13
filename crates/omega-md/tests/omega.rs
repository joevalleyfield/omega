//! Markdown through Ω (stage 0), on the real corpus and the project's own
//! documents: law L2 through a session, the tree's shape, and structured
//! writes.

use std::path::{Path, PathBuf};

use omega_core::{Embed, Id, Kind, Session};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{ALL, Format, discover};
use proptest::prelude::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every Markdown document the harness knows, with its text.
fn documents() -> Vec<(PathBuf, String)> {
    let docs = discover(&root(), ALL).unwrap();
    let out: Vec<_> = docs
        .into_iter()
        .filter(|d| d.format == Format::Markdown)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path, text)
        })
        .collect();
    assert!(out.len() >= 30, "only {} Markdown documents", out.len());
    out
}

#[test]
fn every_document_flushes_unchanged_and_is_well_formed() {
    for flavor in Flavor::ALL {
        for (path, text) in documents() {
            let session = Session::open(Panache::new(flavor), text.clone());
            assert_eq!(
                session.flush(),
                text,
                "{} ({})",
                path.display(),
                flavor.name()
            );
            if let Err(e) = session.tree().check(text.len()) {
                panic!("{} ({}): {e}", path.display(), flavor.name());
            }
        }
    }
}

#[test]
fn self_assignment_of_every_node_is_a_no_op() {
    for (path, text) in documents() {
        let mut session = Session::open(Panache::default(), text.clone());
        let before = session.tree().outline();
        let ids: Vec<Id> = session
            .tree()
            .preorder()
            .into_iter()
            .map(|n| session.id(n))
            .collect();
        for &id in &ids {
            let current = session.text(id).unwrap().to_owned();
            session.replace(id, &current).unwrap();
        }
        assert_eq!(session.flush(), text, "{}", path.display());
        assert_eq!(session.tree().outline(), before, "{}", path.display());
        assert!(
            ids.iter().all(|&id| session.node(id).is_some()),
            "{}: an ID was lost",
            path.display()
        );
    }
}

/// The first node of `kind` in preorder.
fn first(session: &Session<Panache>, kind: &Kind) -> Id {
    let node = session
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| &session.tree().node(n).kind == kind)
        .expect("a node of that kind");
    session.id(node)
}

#[test]
fn a_write_changes_only_its_node() {
    let text = "# Title\n\nFirst *paragraph*.\n\n- item\n\nLast paragraph.\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let paragraph = first(&session, &Kind::Paragraph);
    let others: Vec<(Id, String)> = session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .filter(|&id| id != paragraph && session.text(id).is_ok())
        .map(|id| (id, session.text(id).unwrap().to_owned()))
        .collect();

    // A block's span includes its line ending, so the new text does too.
    session
        .replace(paragraph, "A **new** first paragraph.\n")
        .unwrap();

    assert_eq!(
        session.flush(),
        "# Title\n\nA **new** first paragraph.\n\n- item\n\nLast paragraph.\n"
    );
    // Nodes outside the change keep their IDs and their text; containers
    // keep their IDs with grown text; only nodes inside the old paragraph
    // (its text runs and emphasis) may be gone.
    for (id, old) in others {
        let Some(_) = session.node(id) else {
            assert!(
                "First *paragraph*.\n".contains(&old),
                "{old:?} disappeared but wasn't inside the replaced paragraph"
            );
            continue;
        };
        let now = session.text(id).unwrap();
        assert!(
            now == old || now.contains("A **new** first paragraph."),
            "{old:?} became {now:?}"
        );
    }
    assert!(session.text(first(&session, &Kind::Strong)).unwrap() == "**new**");
    assert_eq!(
        session.tree().outline(),
        Panache::default().embed(session.flush()).outline()
    );
}

#[test]
fn a_write_can_change_how_its_neighbour_parses() {
    // Turning a paragraph into a setext underline's text makes the next
    // line... a heading: the whole document is re-embedded, so the tree
    // follows.
    let text = "Intro\n\nplain\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let paragraph = session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .find(|&id| session.text(id).is_ok_and(|t| t == "plain\n"))
        .unwrap();
    assert_eq!(session.text(paragraph).unwrap(), "plain\n");
    session.replace(paragraph, "plain\n=====\n").unwrap();
    assert_eq!(session.flush(), "Intro\n\nplain\n=====\n");
    assert!(
        session
            .tree()
            .preorder()
            .into_iter()
            .any(|n| session.tree().node(n).kind == Kind::Section { level: 1 })
    );
    assert_eq!(
        session.node(paragraph),
        None,
        "the paragraph became a title"
    );
}

/// Whether Panache's own CST is lossless for `source` in `flavor`. A
/// debug build of `panache-parser` panics on some byte-reordering inputs (its
/// own `debug_assert!`); a release build returns a tree whose text differs.
fn panache_lossless(source: &str, flavor: Flavor) -> bool {
    std::panic::catch_unwind(|| omega_md::parse(source, flavor).to_string() == source)
        .unwrap_or(false)
}

/// Known upstream deviation (current behavior, pinned so a fix is noticed;
/// the user triages upstream reports): in CommonMark and GFM, a setext
/// underline inside a list item that starts with a lazy line reorders bytes.
/// `*\n]\n -\n` reads back as `*]\n -\n\n`. Pandoc is unaffected.
#[test]
fn known_deviation_setext_in_list_item_reorders_bytes() {
    let source = "*\n]\n -\n";
    assert!(!panache_lossless(source, Flavor::CommonMark));
    assert!(!panache_lossless(source, Flavor::Gfm));
    assert!(panache_lossless(source, Flavor::Pandoc));
}

/// Known upstream deviation (current behavior, pinned; the user triages
/// upstream reports): in CommonMark and GFM, an email autolink whose local
/// part is one character (`<a@b.co>`, valid CommonMark) panics inside
/// `panache-parser` (`inlines/links.rs`, a slice index), in release builds
/// too. `<ab@cd.ef>` is fine, and Pandoc is unaffected.
#[test]
fn known_deviation_one_character_email_autolink_panics() {
    for source in ["<a@b.co>\n", "x <a@b> y\n"] {
        assert!(!panache_lossless(source, Flavor::CommonMark), "{source:?}");
        assert!(!panache_lossless(source, Flavor::Gfm), "{source:?}");
        assert!(panache_lossless(source, Flavor::Pandoc), "{source:?}");
    }
    assert!(panache_lossless("<ab@cd.ef>\n", Flavor::CommonMark));
}

/// Known upstream deviation (pinned; the user triages upstream reports): an
/// HTML block that starts on a list marker's line (`- <!-- c -->`) is read
/// as inline HTML in a paragraph. CommonMark says HTML block
/// (markdown-it-py agrees). The CommonMark projector avoids it by starting
/// such an item's content on the next line.
#[test]
fn known_deviation_html_block_on_a_list_marker_line_is_inline() {
    let tree = omega_md::parse("- <!-- c -->\n", Flavor::CommonMark);
    let kinds: Vec<String> = tree
        .descendants()
        .map(|n| format!("{:?}", n.kind()))
        .collect();
    assert!(kinds.contains(&"INLINE_HTML".to_owned()), "{kinds:?}");
    assert!(!kinds.contains(&"HTML_BLOCK".to_owned()), "{kinds:?}");
}

proptest! {
    /// Any text embeds into a well-formed tree and flushes unchanged, in
    /// every flavor.
    #[test]
    /// Inputs Panache itself doesn't keep lossless are skipped: this property
    /// is about Ω's layer, and the upstream deviations are pinned separately.
    fn any_text_is_well_formed(source in "[ \\n#*_`>\\-+=1.a\\[\\]()<>!|:]{0,80}") {
        for flavor in Flavor::ALL {
            if !panache_lossless(&source, flavor) {
                continue;
            }
            let session = Session::open(Panache::new(flavor), source.clone());
            prop_assert_eq!(session.flush(), source.as_str());
            prop_assert_eq!(session.tree().check(source.len()), Ok(()));
        }
    }

    #[test]
    fn arbitrary_strings_are_well_formed(source in any::<String>()) {
        prop_assume!(panache_lossless(&source, Flavor::CommonMark));
        let tree = Panache::default().embed(&source);
        prop_assert_eq!(tree.check(source.len()), Ok(()));
    }
}

/// Projecting a document with the CommonMark projector and reading it back
/// gives the same meaning: decode and projector checked against each other
/// on real documents.
#[test]
fn projection_reads_back_as_the_same_meaning() {
    use omega_core::Project;
    let mut failures = Vec::new();
    let docs = documents();
    for (path, text) in &docs {
        let embedder = Panache::default();
        let tree = embedder.embed(text);
        let projected = omega_md::CommonMark.project(&tree, text);
        let again = embedder.embed(&projected);
        let (a, b) = (tree.semantic(text), again.semantic(&projected));
        if a != b {
            let at = a
                .iter()
                .zip(&b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()));
            failures.push(format!(
                "{}: first difference at node {at}:\n  before {:?}\n  after  {:?}",
                path.display(),
                a.get(at),
                b.get(at)
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} documents changed meaning:\n{}",
        failures.len(),
        docs.len(),
        failures.join("\n")
    );
}
