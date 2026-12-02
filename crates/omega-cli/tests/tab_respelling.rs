//! A tab kept in an rST block's raw text, and the column the rST view puts
//! the block at (task `261201-rst-tab-width-after-respelling`).
//!
//! The view writes lists and quotes in its own spelling (a quote 4 columns in,
//! a bullet item's content 2, an ordered item's marker width plus 1), so a
//! block can come back at another column than it had. A tab's width depends
//! on the column it is at, so a tab is kept in a node's raw text only where
//! the node's column agrees, modulo 8, with the column of the default
//! spelling. Elsewhere it is written as the spaces docutils reads it as.

use omega_core::{Embed, Project};
use omega_md::{CommonMark, Flavor, Panache};
use omega_rst::{Rst, RstProjector};

fn raws(source: &str) -> Vec<(String, String)> {
    Rst.embed(source)
        .semantic(source)
        .into_iter()
        .map(|(_, kind, attrs)| (format!("{kind:?}"), format!("{attrs:?}")))
        .collect()
}

fn through_markdown(source: &str) -> String {
    let md = CommonMark.project(&Rst.embed(source), source);
    RstProjector.project(&Panache::new(Flavor::CommonMark).embed(&md), &md)
}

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

/// Cases whose block the view writes at a column that differs from the
/// source's by something other than a multiple of 8: the block has to mean
/// what it meant.
#[test]
fn a_tab_is_written_as_spaces_where_the_view_puts_the_block_at_another_column() {
    for source in [
        // A 3-space quote, which the view writes with 4.
        "p\n\n   .. parsed-literal::\n\n   \tdeeper\n        base\n",
        // A marker 4 wide, which the view writes 2 wide.
        "-   .. parsed-literal::\n\n     \tdeeper\n       base\n",
        // A tab inside a line.
        "-   .. parsed-literal::\n\n       a\tb\n       abcdef c\n",
    ] {
        let back = through_markdown(source);
        assert_eq!(
            raws(&back),
            raws(&spaced(source)),
            "{source:?} came back as {back:?}"
        );
    }
}

/// Where the view's default spelling is the source's, the tab stays and the
/// document comes back byte for byte.
#[test]
fn a_tab_stays_where_the_columns_are_the_default() {
    for source in [
        // A quote 4 columns in, as the view writes it.
        "p\n\n    .. parsed-literal::\n\n    \tdeeper\n            base\n",
        // A bullet item's content at 2.
        "- .. parsed-literal::\n\n  \tdeeper\n     base\n",
        // An ordered item at 3, and a wider marker at 4.
        "1. .. parsed-literal::\n\n   \tdeeper\n        base\n",
        "10. .. parsed-literal::\n\n    \tdeeper\n         base\n",
        // At the top level.
        ".. parsed-literal::\n\n\tdeeper\n        base\n",
    ] {
        assert_eq!(through_markdown(source), source, "{source:?}");
    }
}

/// Where the column differs from the default by a multiple of 8, the tab
/// stays too, and means what it meant at the new column.
#[test]
fn a_tab_stays_where_the_columns_agree_modulo_8() {
    for source in [
        // A quote 12 columns in: 12 = 4 modulo 8.
        "p\n\n            .. parsed-literal::\n\n            \tdeeper\n                    base\n",
        // A bullet item's content at 10: 10 = 2 modulo 8.
        "-         .. parsed-literal::\n\n          \tdeeper\n                  base\n",
    ] {
        let back = through_markdown(source);
        assert!(back.contains('\t'), "{back:?}");
        assert_eq!(
            raws(&back),
            raws(source),
            "{source:?} came back as {back:?}"
        );
    }
}
