//! Math across the two formats (README, Math expressions, M7): a `Math` node
//! read from either format keeps its LaTeX, writes in each format's own
//! spelling where that holds the source, and goes through a carrier where it
//! doesn't, so no source is ever changed or dropped.

#![allow(clippy::single_range_in_vec_init)]

use omega_core::{Embed, Kind, Project, Tree};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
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
        "See [x\\^2](omega:math:INLINE) here.\n\n```math\na\n```\n"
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

fn display_tree(source: &str) -> Tree {
    let mut tree = Tree::new(0);
    let root = tree.root();
    let block = tree.push(root, Kind::Math, vec![0..0]);
    tree.set_attr(block, "source", source);
    tree.set_attr(block, "display", "true");
    tree
}

fn gfm() -> Panache {
    Panache::new(Flavor::Gfm)
}

/// A line the Pandoc flavor would otherwise take for something else stays in
/// the equation; only an indented line is joined, and the break is recorded
/// in a LaTeX comment on the last line (README, M7).
#[test]
fn pandoc_keeps_lines_that_open_blocks_elsewhere() {
    for source in [
        "a\n- b\n= c\n1. d\n# e\n> f",
        "a\n-\n=",
        "-x\n+ y",
        "= a\n- b",
    ] {
        let md = Pandoc.project(&display_tree(source), "");
        assert_eq!(md, format!("$$\n{source}\n$$\n"));
        assert_eq!(maths(&pandoc().embed(&md), &md), [m(1, source, true)]);
    }
    let source = "a\n- b\n= c\n  d";
    let md = Pandoc.project(&display_tree(source), "");
    assert_eq!(md, "$$\na\n- b\n= c d\n% omega:layout 9+2\n$$\n");
    assert_eq!(maths(&pandoc().embed(&md), &md), [m(1, source, true)]);
}

/// GFM's reference renderer ends an equation at a line that opens a block, so
/// that line is joined to the one before and the break is recorded.
#[test]
fn gfm_joins_lines_that_open_blocks() {
    let source = "a\n- b\n= c\n1. d";
    let md = Gfm.project(&display_tree(source), "");
    assert_eq!(md, "$$\na - b\n= c 1. d\n% omega:layout 1 9\n$$\n");
    assert_eq!(maths(&gfm().embed(&md), &md), [m(1, source, true)]);
    // A line that merely starts with the same characters stays where it is.
    let source = "a\n= b\n-x\n<  y\n2 z\n|w";
    let md = Gfm.project(&display_tree(source), "");
    assert_eq!(md, format!("$$\n{source}\n$$\n"));
}

/// A first line that a reader would take for something else shares the line
/// of the opening `$$`; the reader trims the equation, so nothing is recorded.
#[test]
fn a_first_line_that_opens_a_block_shares_the_opener() {
    for (view, source, md) in [
        (&Pandoc as &dyn Project, "-\nb", "$$ -\nb\n$$\n"),
        (&Pandoc, "- - -", "$$ - - -\n$$\n"),
        (&Pandoc, ":\nb", "$$ :\nb\n$$\n"),
        (&Gfm, "- a\nb", "$$ - a\nb\n$$\n"),
        (&Gfm, "> a\n- b", "$$ > a - b\n% omega:layout 3\n$$\n"),
    ] {
        let projected = view.project(&display_tree(source), "");
        assert_eq!(projected, md);
        for reader in [pandoc(), gfm()] {
            assert_eq!(
                maths(&reader.embed(&projected), &projected),
                [m(1, source, true)]
            );
        }
    }
}

/// The fence carrier is longer than any run of backticks in the source, and a
/// lone CR (which would split a line) goes to the comment carrier.
#[test]
fn the_math_fence_fits_its_source() {
    let source = "a\n```\n````\n`b`";
    let md = CommonMark.project(&display_tree(source), "");
    assert_eq!(md, format!("`````math\n{source}\n`````\n"));
    for flavor in Flavor::ALL {
        let again = Panache::new(flavor).embed(&md);
        assert_eq!(maths(&again, &md), [m(1, source, true)], "{flavor:?}");
    }
    let md = CommonMark.project(&display_tree("a\rb"), "");
    assert!(md.starts_with("<!-- omega"), "{md}");
}

/// The fence carrier sits inside containers and reads back from there.
#[test]
fn the_math_fence_works_inside_containers() {
    let mut tree = Tree::new(0);
    let root = tree.root();
    let quote = tree.push(root, Kind::BlockQuote, vec![0..0]);
    let inner = tree.push(quote, Kind::Math, vec![0..0]);
    tree.set_attr(inner, "source", "a\n  b\n\nc");
    tree.set_attr(inner, "display", "true");
    let list = tree.push(root, Kind::BulletList, vec![0..0]);
    let item = tree.push(list, Kind::ListItem, vec![0..0]);
    let math = tree.push(item, Kind::Math, vec![0..0]);
    tree.set_attr(math, "source", "x\n- y");
    tree.set_attr(math, "display", "true");
    let md = CommonMark.project(&tree, "");
    assert_eq!(
        md,
        "> ```math\n> a\n>   b\n>\n> c\n> ```\n\n- ```math\n  x\n  - y\n  ```\n"
    );
    for flavor in [Flavor::CommonMark, Flavor::Pandoc] {
        let again = Panache::new(flavor).embed(&md);
        assert_eq!(maths(&again, &md), maths(&tree, ""), "{flavor:?}");
    }
    // GFM's tree of a quoted fence with several lines moves the later lines'
    // `> ` before the text, so it doesn't print back and the quote locks
    // (README, "Locked blocks"). The fence in the list item reads.
    assert_ne!(
        omega_md::parse(&md, Flavor::Gfm).to_string(),
        md,
        "the parser prints this back now: GFM belongs in the loop above"
    );
    let again = Panache::new(Flavor::Gfm).embed(&md);
    assert_eq!(maths(&again, &md), maths(&tree, "")[1..]);
    let locked: Vec<&str> = again
        .preorder()
        .into_iter()
        .filter(|&n| matches!(again.node(n).kind, Kind::Locked { .. }))
        .map(|n| &md[again.node(n).extent()])
        .collect();
    assert_eq!(locked, [&md[..md.find("\n\n- ").unwrap() + 1]]);
}

/// What cannot be reflowed goes to the carrier: a first line that opens a
/// block, a `%` comment a join would swallow the next line into, a source
/// that already ends in a layout comment.
#[test]
fn what_cannot_be_reflowed_is_carried() {
    for (view, source) in [
        (&Gfm as &dyn Project, "a % c\n- b"),
        (&Pandoc, "a\n% omega:layout 1"),
        (&Gfm, "a\n\n- b"),
    ] {
        let md = view.project(&display_tree(source), "");
        assert!(md.starts_with("```math\n"), "{source:?} {md}");
        assert_eq!(
            maths(&pandoc().embed(&md), &md),
            [m(1, source, true)],
            "{source:?}"
        );
    }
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

fn line_source() -> impl Strategy<Value = String> {
    let start = prop::sample::select(vec![
        "", "", "", "x", "- ", "-", "= ", "=", "+ ", "* ", "1. ", "2) ", "# ", "> ", "  ", "    ",
        "```", "~~~", ":", ": ", "~ ", "<div", "< ", "|", "_", "-x", "***", "- - -",
    ]);
    let line = (start, "[a-z =+]{0,4}").prop_map(|(s, t)| format!("{s}{t}"));
    prop::collection::vec(line, 1..6).prop_map(|l| l.join("\n"))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// The Pandoc flavor needs a carrier for a displayed equation only when a
    /// character it cannot hold is in it, or its first line is one that is
    /// moved to the opener line (and the line under that is then a hazard).
    #[test]
    fn pandoc_carries_only_what_it_must(source in line_source()) {
        let lines: Vec<&str> = source.split('\n').collect();
        let plain = source == source.trim()
            && lines.iter().all(|l| !l.is_empty() && *l == l.trim_end())
            && !lines[0].starts_with(['-', '=', '*', '_', ':', '~', ' ']);
        if !plain {
            return Ok(());
        }
        let md = Pandoc.project(&display_tree(&source), "");
        prop_assert!(!md.contains("```math"), "{md:?}");
    }

    /// Lines that open blocks in some reader come back as written, and across.
    #[test]
    fn layout_survives(source in line_source()) {
        let tree = display_tree(&source);
        check(&tree, &Pandoc, &pandoc())?;
        check(&tree, &Gfm, &gfm())?;
        check(&tree, &Gfm, &pandoc())?;
        let md = Gfm.project(&tree, "");
        let rst = RstProjector.project(&gfm().embed(&md), &md);
        prop_assert_eq!(maths(&Rst.embed(&rst), &rst), maths(&tree, ""), "{:?}", rst);
        let md = Pandoc.project(&Rst.embed(&rst), &rst);
        prop_assert_eq!(maths(&pandoc().embed(&md), &md), maths(&tree, ""), "{:?}", md);
    }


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
