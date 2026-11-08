//! Math across the two formats (README, Math expressions, M7): a `Math` node
//! read from either format keeps its LaTeX, writes in each format's own
//! spelling where that holds the source, and goes through a carrier where it
//! doesn't, so no source is ever changed or dropped.

#![allow(clippy::single_range_in_vec_init)]

use omega_core::{Embed, Kind, Project, Tree};
use omega_md::{CommonMark, Flavor, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};
use proptest::prelude::*;

fn pandoc() -> Panache {
    Panache::new(Flavor::Pandoc)
}

/// The `Math` nodes of a tree: (depth, source, displayed).
fn maths(tree: &Tree, source: &str) -> Vec<(usize, String, bool)> {
    tree.semantic(source)
        .into_iter()
        .filter(|(_, kind, _)| *kind == Kind::Math)
        .map(|(depth, _, attrs)| {
            (
                depth,
                attrs.get("source").cloned().unwrap_or_default(),
                attrs.contains_key("display"),
            )
        })
        .collect()
}

fn m(depth: usize, source: &str, display: bool) -> (usize, String, bool) {
    (depth, source.to_owned(), display)
}

#[test]
fn rst_reads_the_role_and_a_plain_directive() {
    let source = "See :math:`x^2` here.\n\n.. math::\n\n   a = 1\n   b = 2\n";
    assert_eq!(
        maths(&Rst.embed(source), source),
        [m(2, "x^2", false), m(1, "a = 1\nb = 2", true)]
    );
}

#[test]
fn rst_directives_with_options_or_several_equations_stay_opaque() {
    for source in [
        ".. math::\n   :name: pyth\n\n   c\n",
        ".. math::\n\n   a\n\n   b\n",
        ".. math:: a\n",
    ] {
        let tree = Rst.embed(source);
        assert!(maths(&tree, source).is_empty(), "{source:?}");
        assert!(
            tree.semantic(source)
                .iter()
                .any(|(_, k, _)| matches!(k, Kind::Opaque { format: "rst", .. })),
            "{source:?}"
        );
    }
}

#[test]
fn markdown_reads_dollar_math_in_the_flavors_that_have_it() {
    let source =
        "Inline $x^2 + 1$ and $$ y $$ here.\n\n$$\n\\alpha = f(x)\n$$\n\n> $$\n> b\n> $$\n";
    assert_eq!(
        maths(&pandoc().embed(source), source),
        [
            m(2, "x^2 + 1", false),
            m(2, "y", true),
            m(1, "\\alpha = f(x)", true),
            m(2, "b", true),
        ]
    );
    // CommonMark reads none.
    assert!(maths(&Panache::default().embed(source), source).is_empty());
}

/// rST to Markdown and back keeps the math, and the Markdown for Pandoc
/// and GFM has dollar signs in it.
#[test]
fn rst_math_reaches_markdown_as_dollars_and_comes_back() {
    let source = "See :math:`a^2 + b^2 = c^2` here.\n\n.. math::\n\n   \\alpha = f(x)\n";
    let tree = Rst.embed(source);
    let md = Pandoc.project(&tree, source);
    assert_eq!(
        md,
        "See $a^2 + b^2 = c^2$ here.\n\n$$\n\\alpha = f(x)\n$$\n"
    );
    assert_eq!(maths(&pandoc().embed(&md), &md), maths(&tree, source));
    let back = RstProjector.project(&pandoc().embed(&md), &md);
    assert_eq!(maths(&Rst.embed(&back), &back), maths(&tree, source));
}

/// A flavor that reads no math gets a carrier, which any flavor reads back.
#[test]
fn commonmark_carries_math() {
    let source = "See :math:`x^2` here.\n\n.. math::\n\n   a\n";
    let tree = Rst.embed(source);
    let md = CommonMark.project(&tree, source);
    assert_eq!(
        md,
        "See [x\\^2](omega:math:INLINE) here.\n\n<!-- omega:math DISPLAY\na\n-->\n"
    );
    for flavor in Flavor::ALL {
        let again = Panache::new(flavor).embed(&md);
        assert_eq!(maths(&again, &md), maths(&tree, source), "{flavor:?}");
    }
}

/// A closing `$` followed by a digit doesn't close, so that math is carried.
#[test]
fn math_before_a_digit_is_carried() {
    let source = "Is :math:`x`\\ 5 apples.\n";
    let tree = Rst.embed(source);
    let md = Pandoc.project(&tree, source);
    assert!(md.contains("omega:math:INLINE"), "{md}");
    assert_eq!(maths(&pandoc().embed(&md), &md), [m(2, "x", false)]);
}

/// A literal dollar sign in text is escaped where `$` means math.
#[test]
fn a_dollar_in_text_stays_text() {
    let source = "Costs $5 and $6.\n";
    let tree = Rst.embed(source);
    let md = Pandoc.project(&tree, source);
    let again = pandoc().embed(&md);
    assert!(maths(&again, &md).is_empty(), "{md}");
    assert_eq!(again.semantic(&md), tree.semantic(source));
}

fn source_char() -> impl Strategy<Value = char> {
    prop_oneof![
        8 => prop::sample::select(vec!['a', 'b', 'x', '1', '2', '+', '=', '^', '_', '(', ')', '{', '}']),
        4 => prop::sample::select(vec![' ', '\n']),
        2 => prop::sample::select(vec!['\\', '$', '`', ':', '-', '#', '>', '*', '[', '!', '.', '|']),
        1 => Just('\t'),
        1 => Just('é'),
    ]
}

fn math_source() -> impl Strategy<Value = String> {
    prop::collection::vec(source_char(), 1..14).prop_map(|c| c.into_iter().collect())
}

/// A paragraph holding `source` as inline math between text, and a block of
/// displayed math, with no source behind them.
fn tree_with(source: &str, display: bool) -> Tree {
    let mut tree = Tree::new(0);
    let root = tree.root();
    let para = tree.push(root, Kind::Paragraph, vec![0..0]);
    let t = tree.push(para, Kind::Text, vec![0..0]);
    tree.set_attr(t, "value", "a ");
    let inline = tree.push(para, Kind::Math, vec![0..0]);
    tree.set_attr(inline, "source", source);
    if display {
        tree.set_attr(inline, "display", "true");
    }
    let t = tree.push(para, Kind::Text, vec![0..0]);
    tree.set_attr(t, "value", " b");
    let block = tree.push(root, Kind::Math, vec![0..0]);
    tree.set_attr(block, "source", source);
    tree.set_attr(block, "display", "true");
    tree
}

fn check(tree: &Tree, view: &dyn Project, back: &dyn Embed) -> Result<(), TestCaseError> {
    let projected = view.project(tree, "");
    let again = back.embed(&projected);
    prop_assert_eq!(
        maths(&again, &projected),
        maths(tree, ""),
        "projected as {:?}",
        projected
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Whatever the source, each projector keeps it (natively or by carrier)
    /// and its own front end reads the same math back.
    #[test]
    fn any_source_survives_each_format(source in math_source(), display in any::<bool>()) {
        let tree = tree_with(&source, display);
        check(&tree, &RstProjector, &Rst)?;
        check(&tree, &CommonMark, &Panache::default())?;
        check(&tree, &Pandoc, &pandoc())?;
    }

    /// And across: Markdown to rST to Markdown, and the other way.
    #[test]
    fn any_source_survives_the_other_format(source in math_source(), display in any::<bool>()) {
        let tree = tree_with(&source, display);
        let rst = RstProjector.project(&tree, "");
        let md = Pandoc.project(&Rst.embed(&rst), &rst);
        prop_assert_eq!(maths(&pandoc().embed(&md), &md), maths(&tree, ""), "{:?}", md);
        let md = Pandoc.project(&tree, "");
        let rst = RstProjector.project(&pandoc().embed(&md), &md);
        prop_assert_eq!(maths(&Rst.embed(&rst), &rst), maths(&tree, ""), "{:?}", rst);
    }
}
