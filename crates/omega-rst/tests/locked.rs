//! The checks that lock what a front end can't read (README, "Locked
//! blocks") apply to rST too. No rST input is known to need a lock.

use omega_core::{Embed, Kind, Session};
use omega_rst::Rst;

fn locks(source: &str) -> usize {
    let session = Session::open(Rst, source.to_owned());
    assert_eq!(session.flush(), source);
    let tree = session.tree();
    tree.preorder()
        .into_iter()
        .filter(|&n| matches!(tree.node(n).kind, Kind::Locked { .. }))
        .count()
}

/// The nodes one nesting carrier holds all sit at the carrier's own bytes,
/// which `Tree::check` rejects as overlapping siblings. The reading is
/// faithful, so nothing locks.
#[test]
fn a_nesting_carriers_nodes_share_its_span_and_do_not_lock() {
    let source = ".. role:: omega-nest\n\nBefore.\n\n\
        :omega-nest:`INLINE <strong>bold <code>code</code> and more</strong>`\n\nAfter.\n";
    let tree = Rst.read(source).tree;
    assert!(tree.check(source.len()).unwrap_err().contains("overlap"));
    assert_eq!(locks(source), 0);
    assert_eq!(Rst.embed(source), tree);
}
