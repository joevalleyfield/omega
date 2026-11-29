//! Writes copy a spelling the document uses consistently, and take the default
//! otherwise (README, "Writes copy the document").

use omega_core::{Enclose, Id, Session};
use omega_rst::Rst;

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
