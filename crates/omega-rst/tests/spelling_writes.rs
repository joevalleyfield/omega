//! Writes copy a spelling the document uses consistently, and take the default
//! otherwise (README, "Writes copy the document").

use omega_core::{Enclose, Id, Retype, Session};
use omega_rst::Rst;
use omega_style::{Store, project};

fn block(s: &Session<Rst>, words: &str) -> Id {
    s.tree()
        .preorder()
        .into_iter()
        .map(|n| s.id(n))
        .find(|&id| s.text(id).is_ok_and(|t| t.trim() == words))
        .unwrap_or_else(|| panic!("no block {words:?}"))
}

fn listed(text: &str) -> String {
    let mut s = Session::open(Rst, text.to_owned());
    let id = block(&s, "make me");
    s.enclose(&[id], Enclose::List).unwrap();
    s.flush().to_owned()
}

#[test]
fn a_new_list_copies_the_documents_bullet() {
    assert_eq!(
        listed("* one\n\ntext\n\nmake me\n"),
        "* one\n\ntext\n\n* make me\n"
    );
    assert_eq!(
        listed("• one\n\ntext\n\nmake me\n"),
        "• one\n\ntext\n\n• make me\n"
    );
}

#[test]
fn a_mixed_bullet_takes_the_default() {
    let doc = "* one\n\ntext\n\n+ two\n\ntext\n\nmake me\n";
    assert_eq!(listed(doc), doc.replace("make me", "- make me"));
}

/// A session on `text` under the built-in community style for rST.
fn styled(text: &str) -> Session<Rst> {
    let store = Store::new(None, None);
    let style = store.resolve("community-rst").unwrap();
    let mut s = Session::open(Rst, text.to_owned());
    s.set_canon(project::canon("community-rst", &style.config));
    s
}

fn headed(text: &str, level: usize) -> (String, Vec<String>) {
    let mut s = styled(text);
    let id = block(&s, "make me");
    s.retype(id, Retype::Heading { level }).unwrap();
    (s.flush().to_owned(), s.take_style_notes())
}

#[test]
fn a_first_heading_takes_the_chosen_adornment() {
    let (text, notes) = headed("make me\n\nbody\n", 1);
    assert_eq!(text, "#######\nmake me\n#######\n\nbody\n");
    assert_eq!(notes, Vec::<String>::new());
}

#[test]
fn an_adornment_the_document_cannot_take_falls_back_and_is_said() {
    // Level 1 is `=` here, so a `#` title would be a second level.
    let (text, notes) = headed("Top\n===\n\ntext\n\nmake me\n\nbody\n", 1);
    assert_eq!(text, "Top\n===\n\ntext\n\nmake me\n=======\n\nbody\n");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("underline `=`"), "{notes:?}");
}

#[test]
fn a_level_the_document_lacks_takes_the_chosen_adornment() {
    let (text, notes) = headed("###\nTop\n###\n\ntext\n\nmake me\n\nbody\n", 2);
    assert_eq!(
        text,
        "###\nTop\n###\n\ntext\n\n*******\nmake me\n*******\n\nbody\n"
    );
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_new_list_takes_the_chosen_bullet_and_the_adjacent_one_beside_it() {
    for (doc, expected) in [
        ("- one\n\ntext\n\nmake me\n", "- one\n\ntext\n\n* make me\n"),
        ("* one\n\nmake me\n", "* one\n\n- make me\n"),
    ] {
        let mut s = styled(doc);
        let id = block(&s, "make me");
        s.enclose(&[id], Enclose::List).unwrap();
        assert_eq!(s.flush(), expected);
        assert!(s.take_style_notes().is_empty());
    }
}
