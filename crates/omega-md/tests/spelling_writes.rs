//! Writes copy a spelling the document uses consistently, and take the default
//! otherwise (README, "Writes copy the document").

use omega_core::{Enclose, Id, Retype, Session};
use omega_md::{Flavor, Panache};

fn open(text: &str) -> Session<Panache> {
    Session::open(Panache::default(), text.to_owned())
}

/// The first block, in reading order, whose text is `words`.
fn block(s: &Session<Panache>, words: &str) -> Id {
    s.tree()
        .preorder()
        .into_iter()
        .map(|n| s.id(n))
        .find(|&id| s.text(id).is_ok_and(|t| t.trim() == words))
        .unwrap_or_else(|| panic!("no block {words:?}"))
}

fn listed(text: &str, words: &str) -> String {
    let mut s = open(text);
    let id = block(&s, words);
    s.enclose(&[id], Enclose::List).unwrap();
    s.flush().to_owned()
}

fn headed(text: &str, words: &str, level: usize) -> String {
    let mut s = open(text);
    let id = block(&s, words);
    s.retype(id, Retype::Heading { level }).unwrap();
    s.flush().to_owned()
}

#[test]
fn a_new_list_copies_the_documents_bullet() {
    assert_eq!(
        listed("* one\n\ntext\n\nmake me\n", "make me"),
        "* one\n\ntext\n\n* make me\n"
    );
    let mut s = open("+ one\n\ntext\n\nmake me\n");
    let id = block(&s, "make me");
    s.enclose(&[id], Enclose::Item).unwrap();
    assert_eq!(s.flush(), "+ one\n\ntext\n\n+ make me\n");
}

#[test]
fn a_mixed_or_unused_bullet_takes_the_default() {
    assert_eq!(
        listed("* one\n\ntext\n\n+ two\n\ntext\n\nmake me\n", "make me"),
        "* one\n\ntext\n\n+ two\n\ntext\n\n- make me\n"
    );
    assert_eq!(
        listed("text\n\nmake me\n", "make me"),
        "text\n\n- make me\n"
    );
}

#[test]
fn the_bullet_is_judged_at_the_new_lists_depth() {
    // Depth 1 is `*` throughout, though depth 2 is `+`.
    let doc = "* one\n  + deeper\n\ntext\n\nmake me\n";
    assert_eq!(
        listed(doc, "make me"),
        "* one\n  + deeper\n\ntext\n\n* make me\n"
    );
}

#[test]
fn a_bullet_that_would_join_the_neighbouring_list_falls_back_to_the_default() {
    // A `*` list right after a `*` list would be one list.
    assert_eq!(
        listed("* one\n\nmake me\n", "make me"),
        "* one\n\n- make me\n"
    );
}

const SETEXT: &str = "Top\n===\n\nSub\n---\n\nmake me\n\nbody\n";

#[test]
fn a_new_heading_copies_the_documents_form_for_its_level() {
    assert_eq!(
        headed(SETEXT, "make me", 2),
        "Top\n===\n\nSub\n---\n\nmake me\n-------\n\nbody\n"
    );
}

#[test]
fn an_unused_level_copies_a_form_used_at_every_other_level() {
    assert_eq!(
        headed("Top\n===\n\nmake me\n", "make me", 2),
        "Top\n===\n\nmake me\n-------\n"
    );
    // Markdown has no setext heading below level 2.
    assert_eq!(
        headed(SETEXT, "make me", 3),
        SETEXT.replace("make me", "### make me")
    );
}

#[test]
fn a_mixed_level_takes_atx() {
    let doc = "Top\n===\n\n## a\n\nb\n---\n\nmake me\n";
    assert_eq!(
        headed(doc, "make me", 2),
        doc.replace("make me", "## make me")
    );
}

#[test]
fn closing_hashes_are_copied_when_every_atx_heading_has_them() {
    let doc = "# Top #\n\nmake me\n";
    assert_eq!(headed(doc, "make me", 2), "# Top #\n\n## make me ##\n");
    let mixed = "# Top #\n\n## a\n\nmake me\n";
    assert_eq!(
        headed(mixed, "make me", 2),
        mixed.replace("make me", "## make me")
    );
}

#[test]
fn inserted_and_enclosing_sections_copy_the_form() {
    let mut s = open("Top\n===\n\ntext\n");
    let root = s.id(s.tree().root());
    s.insert_section(root, 1, "Next").unwrap();
    assert!(s.flush().ends_with("Next\n====\n"), "{:?}", s.flush());

    let mut s = open("Top\n===\n\nintro\n\nlast\n");
    let id = block(&s, "last");
    s.enclose_section(&[id], "Wrapped").unwrap();
    assert_eq!(s.flush(), "Top\n===\n\nintro\n\nWrapped\n-------\n\nlast\n");
}

/// A section that changes level is written in the form the document uses for
/// the new one.
#[test]
fn a_section_that_changes_level_copies_the_form_for_the_new_one() {
    let mut s = open("A\n===\n\na\n\nB\n===\n\nb\n");
    let a = block(&s, "A\n===\n\na");
    s.section_in(a).unwrap();
    assert_eq!(s.flush(), "B\n===\n\nb\n\nA\n---\n\na\n");
}

/// `- x` over a rule is a list item, so a setext document gets this heading
/// in ATX.
#[test]
fn a_form_that_does_not_read_back_falls_back_to_atx() {
    let mut s = open("Top\n===\n\ntext\n");
    let root = s.id(s.tree().root());
    s.insert_section(root, 1, "- x").unwrap();
    assert!(s.flush().ends_with("\n# - x\n"), "{:?}", s.flush());
}

#[test]
fn a_moved_section_falls_back_to_atx_for_a_heading_setext_cannot_spell() {
    let mut s = open("# - x\n\na\n\nB\n===\n\nSub\n---\n\nb\n");
    let a = block(&s, "# - x\n\na");
    s.section_in(a).unwrap();
    // Level 2 is setext here (`Sub`). The moved section lands before it.
    assert_eq!(s.flush(), "B\n===\n\n## - x\n\na\n\nSub\n---\n\nb\n");
}

#[test]
fn crlf_documents_get_no_bare_line_feed() {
    let doc = "Top\r\n===\r\n\r\nmake me\r\n";
    let out = headed(doc, "make me", 2);
    assert_eq!(out, "Top\r\n===\r\n\r\nmake me\r\n-------\r\n");
    let out = listed("* a\r\n\r\ntext\r\n\r\nmake me\r\n", "make me");
    assert_eq!(out, "* a\r\n\r\ntext\r\n\r\n* make me\r\n");
}

#[test]
fn every_flavor_copies_the_bullet() {
    for flavor in Flavor::ALL {
        let mut s = Session::open(Panache::new(flavor), "* a\n\nt\n\nmake me\n".to_owned());
        let id = s
            .tree()
            .preorder()
            .into_iter()
            .map(|n| s.id(n))
            .find(|&id| s.text(id).is_ok_and(|t| t.trim() == "make me"))
            .unwrap();
        s.enclose(&[id], Enclose::List).unwrap();
        assert_eq!(s.flush(), "* a\n\nt\n\n* make me\n", "{flavor:?}");
    }
}
