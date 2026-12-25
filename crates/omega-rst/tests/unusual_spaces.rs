//! White space other than spaces and tabs (README, "Unusual spaces in rST").
//!
//! docutils strips from the end of each line all that Python's `str.isspace`
//! accepts, before it parses. So a document that holds such a character at the
//! end of a line, or alone on one, must mean what it means with a space there.
//! The shapes were first compared with docutils through `tools/rst_oracle.py`.

use omega_core::{Embed, Kind};
use omega_rst::{Rst, outline, parse};

/// Every character `str.isspace` accepts, but for the space, the tab and those
/// that `str.splitlines` ends a line at. Form feed and vertical tab are in it,
/// since docutils turns them into spaces first.
const SPACES: &str = "\u{b}\u{c}\u{1f}\u{a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\
                      \u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{202f}\u{205f}\u{3000}";

/// Documents with `@` where the character goes.
const SHAPES: &[&str] = &[
    "Text.\n@\n.. tip::\n\n  Hi.\n",
    "Text.\n@ @\n.. tip::@\n\n  Hi.\n",
    "- a\n  @\n  b\n@\n- c\n",
    "1. a\n@\n2. b\n",
    "- a\n@\n  - b\n  - c\n@\n- d\n",
    "P::@\n\n  code@\n@\n    more\n\nend\n",
    "  q\n@\n  r\n\nP\n",
    "Title@\n=====@\n\nText\n",
    "=====@\nTitle@\n=====@\n\nx\n",
    "P\n\n..@\n\n  q\n",
    "a\n\n-----@\n\nb\n",
    ">>> x\n@\ny\n",
    "-@\n- b\n",
    "== ==\na  b\n== ==\nc  d\n== ==\n@\nx\n",
    "+--+\n|a |\n+--+\n@\nx\n",
    "Some *em*@\nmore@\n",
    "P\n@",
    "a@\r\n@\r\n.. tip::@\r\n\r\n  Hi.\r\n",
];

/// The semantic rows, without the raw text of opaque blocks, which is kept
/// character for character.
fn meaning(source: &str) -> Vec<String> {
    let tree = Rst.embed(source);
    let rows = tree.semantic(source).into_iter();
    rows.map(|(depth, kind, mut attrs)| {
        if matches!(kind, Kind::Opaque { .. }) {
            attrs.remove("raw");
        }
        format!("{depth} {kind:?} {attrs:?}")
    })
    .collect()
}

#[test]
fn a_space_of_any_kind_at_the_end_of_a_line_is_as_a_plain_one() {
    for shape in SHAPES {
        let plain = shape.replace('@', " ");
        for c in SPACES.chars() {
            let odd = shape.replace('@', &c.to_string());
            let tree = parse(&odd);
            assert_eq!(tree.to_string(), odd, "lossless");
            assert_eq!(outline(&tree), outline(&parse(&plain)), "{odd:?}");
            assert_eq!(meaning(&odd), meaning(&plain), "{odd:?}");
        }
    }
}

#[test]
fn inside_a_line_or_at_its_start_it_is_text() {
    let text = "\u{a0}a\u{a0}*b*\u{2009}c\n";
    let rows = meaning(text).join("\n");
    assert!(rows.contains("\\u{a0}a\\u{a0}"), "{rows}");
    assert!(rows.contains("\\u{2009}c"), "{rows}");
    let kinds: Vec<_> = outline(&parse(text)).into_iter().map(|e| e.kind).collect();
    assert_eq!(kinds, ["paragraph"], "it doesn't indent");
}

#[test]
fn a_blank_line_of_unusual_spaces_makes_a_list_loose() {
    for c in SPACES.chars() {
        let source = format!("- a\n{c}\n- b\n");
        let tree = Rst.embed(&source);
        let nodes = tree.preorder();
        let is_list = |&&n: &&omega_core::NodeId| tree.node(n).kind == Kind::BulletList;
        let list = *nodes.iter().find(is_list).unwrap();
        assert!(omega_core::rst_loose(&tree, &source, list), "{c:?}");
    }
}
