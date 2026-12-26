//! A structured write that moves a block whose lines are indented with tabs
//! (task `261201-move-tab-indented-block-refused`).
//!
//! docutils reads a tab as the spaces up to the next multiple of 8 columns of
//! the file's line, so a block's later lines can carry a tab that reaches past
//! the container's columns. A move takes the container's columns off such a
//! line as docutils counts them, so it succeeds wherever the same move of the
//! text written with spaces does.

use omega_core::Session;
use omega_rst::Rst;

/// `source` with every tab written as the spaces docutils expands it to.
fn spaced(source: &str) -> String {
    source
        .split_inclusive('\n')
        .map(|line| {
            let mut out = String::new();
            for c in line.chars() {
                if c == '\t' {
                    let next = (out.chars().count() / 8 + 1) * 8;
                    while out.chars().count() < next {
                        out.push(' ');
                    }
                } else {
                    out.push(c);
                }
            }
            out
        })
        .collect()
}

/// Move the node at preorder row `row` to be child `index` of the node at row
/// `parent`; the new text, or whether it was refused.
fn moved(source: &str, row: usize, parent: usize, index: usize) -> Option<String> {
    let mut session = Session::open(Rst, source.to_owned());
    let ids: Vec<_> = {
        let tree = session.tree();
        tree.preorder().into_iter().map(|n| session.id(n)).collect()
    };
    session.move_block(ids[row], ids[parent], index).ok()?;
    Some(session.flush().to_owned())
}

/// The first example of the task: the inner list goes to the top.
#[test]
fn a_tab_that_reaches_past_the_container_moves_with_its_block() {
    let source = "- - | line\n\t  deeper\n\nzz\n";
    let got = moved(source, 2, 0, 0).expect("moves like the spaced text");
    let want = moved(&spaced(source), 2, 0, 0).expect("the spaced text moves");
    // The line is 6 columns past the inner item and ends up 6 columns past
    // the new item's content, which is 2 columns in.
    assert_eq!(got, "\n- | line\n        deeper\n\nzz\n");
    assert_eq!(got, want);
}

/// Moves of the text with its tabs and with spaces agree, in and out of
/// containers.
#[test]
fn moves_of_tab_lines_agree_with_the_spaced_text() {
    for source in [
        "- - term\n\t  deeper\n\nzz\n",
        "- a\n\n  - term\n\t  deeper\n\n- b\n",
        "- term\n\t  deeper\n\nzz\n",
        "zz\n\n- - term\n  \t  deeper\n",
    ] {
        let n = Session::open(Rst, source.to_owned())
            .tree()
            .preorder()
            .len();
        for row in 1..n {
            for parent in 0..n {
                for index in 0..3 {
                    let got = moved(source, row, parent, index);
                    let want = moved(&spaced(source), row, parent, index);
                    assert_eq!(
                        got.is_some(),
                        want.is_some(),
                        "{source:?} row {row} to {parent}/{index}"
                    );
                }
            }
        }
    }
}

/// A block whose tab stays a tab where it is, and would be spaces in its new
/// place (or the other way about), is the same block: raw text is compared
/// with each tab read at the column of its node.
#[test]
fn a_block_whose_tab_becomes_spaces_in_the_new_place_moves() {
    let source = "- .. parsed-literal::\n\n  \t  a\n\t b\n";
    // Into a new item of the same list: the raw text keeps its tabs in the old
    // place and gets spaces in the new one.
    let got = moved(source, 3, 1, 0).expect("moves like the spaced text");
    assert!(moved(&spaced(source), 3, 1, 0).is_some());
    assert_eq!(got, "- .. parsed-literal::\n\n  \t  a\n  \t b\n- ");
}

/// Spaced text is written as it was: the retry only ever applies to a text
/// with a tab.
#[test]
fn a_move_of_spaced_text_is_unchanged() {
    let got = moved("- - term\n    deeper\n\nzz\n", 2, 0, 0).unwrap();
    assert_eq!(got, "\n- term\n  deeper\n\nzz\n");
}

/// A tab in the indentation of a list item's own marker line is part of the
/// container's prefix; its columns come off as docutils counts them.
#[test]
fn a_tab_on_the_marker_line_of_a_container_moves() {
    for source in [
        "\t- - a\n\t    b\n\nzz\n",
        "\t- - term\n\t\t  deeper\n\nzz\n",
        "\t- ::\n\n\t\t  lit\n\t- x\n",
    ] {
        let n = Session::open(Rst, source.to_owned())
            .tree()
            .preorder()
            .len();
        for row in 1..n {
            for parent in 0..n {
                for index in 0..3 {
                    let got = moved(source, row, parent, index);
                    let want = moved(&spaced(source), row, parent, index);
                    assert_eq!(
                        got.is_some(),
                        want.is_some(),
                        "{source:?} row {row} to {parent}/{index}"
                    );
                }
            }
        }
    }
}

/// Run structured write number `op` on the node at preorder row `row`; the
/// new text, or `None` if it was refused.
fn written(source: &str, op: usize, row: usize, arg: usize) -> Option<String> {
    use omega_core::Enclose;
    let mut session = Session::open(Rst, source.to_owned());
    let ids: Vec<_> = {
        let tree = session.tree();
        tree.preorder().into_iter().map(|n| session.id(n)).collect()
    };
    let id = *ids.get(row)?;
    let done = match op {
        0 => session.nest_item(id).is_ok(),
        1 => session.unnest_item(id).is_ok(),
        2 => session.dissolve(id).is_ok(),
        3 => session
            .enclose(
                &[id],
                [Enclose::Quote, Enclose::Item, Enclose::List][arg % 3],
            )
            .is_ok(),
        _ => session.split(id, arg).is_ok(),
    };
    done.then(|| session.flush().to_owned())
}

/// The other structured writes (nest, unnest, dissolve, enclose, split) try
/// again like a move, so each succeeds on a tab-indented text wherever it
/// succeeds on the text written with spaces.
#[test]
fn other_writes_agree_with_the_spaced_text() {
    for source in [
        "- - term\n\t  deeper\n- item\nzz\n",
        "- item\n\n\t1. one\n\t  two\nzz\n",
        "  \t- item\n\n  \t- ::\n\n    \t  lit\nzz\n",
        "- item\n  more\n\n\t- - term\n\t\t  deeper\n\nzz\n",
        "- - term\n\n\t\t    lit\n",
        "- - term\n\n\t  - ::\n",
    ] {
        let n = Session::open(Rst, source.to_owned())
            .tree()
            .preorder()
            .len();
        for op in 0..5 {
            for row in 0..n {
                for arg in 0..6 {
                    let got = written(source, op, row, arg);
                    let want = written(&spaced(source), op, row, arg);
                    if want.is_some() {
                        assert!(got.is_some(), "{source:?} op {op} row {row} arg {arg}");
                    }
                }
            }
        }
    }
}
