//! Line blocks and doctest blocks, following docutils 0.23
//! (`Body.line_block`, `line_block_line`, `nest_line_block_segment`, the
//! `LineBlock` state, and `Body.doctest`). Every expected outline below was
//! produced by docutils first, through `tools/rst_oracle.py`'s docutils
//! side.

use omega_rst::{SyntaxKind, SyntaxNode, outline, parse};

/// Outline as depth-indented kinds, e.g. `["line_block", "  line"]`.
fn blocks(source: &str) -> Vec<String> {
    let tree = parse(source);
    assert_eq!(tree.to_string(), source, "lossless");
    outline(&tree)
        .into_iter()
        .map(|e| format!("{}{}", "  ".repeat(e.depth), e.kind))
        .collect()
}

macro_rules! outline_test {
    ($name:ident, $source:expr, [$($kind:expr),* $(,)?]) => {
        #[test]
        fn $name() {
            let expected: Vec<String> = vec![$($kind.to_owned()),*];
            assert_eq!(blocks($source), expected);
        }
    };
    ($name:ident, ignore = $why:literal, $source:expr, [$($kind:expr),* $(,)?]) => {
        #[test]
        #[ignore = $why]
        fn $name() {
            let expected: Vec<String> = vec![$($kind.to_owned()),*];
            assert_eq!(blocks($source), expected);
        }
    };
}

// Line blocks.
outline_test!(line_block, "| a\n| b\n", ["line_block", "  line", "  line"]);
outline_test!(line_block_single_line, "| a\n", ["line_block", "  line"]);
outline_test!(
    line_continues_on_indented_line,
    "| a\n  continued\n| b\n",
    ["line_block", "  line", "  line"]
);
outline_test!(
    empty_line,
    "| a\n|\n| b\n",
    ["line_block", "  line", "  line", "  line"]
);
outline_test!(
    empty_first_line,
    "|\n| a\n",
    ["line_block", "  line", "  line"]
);
outline_test!(
    nested_by_spaces_after_bar,
    "| a\n|   b\n| c\n",
    ["line_block", "  line", "  line_block", "    line", "  line"]
);
outline_test!(
    doubly_nested,
    "| a\n|  b\n|   c\n|  d\n",
    [
        "line_block",
        "  line",
        "  line_block",
        "    line",
        "    line_block",
        "      line",
        "    line"
    ]
);
outline_test!(
    first_line_indented_most,
    "|   a\n| b\n",
    ["line_block", "  line_block", "    line", "  line"]
);
outline_test!(
    empty_line_inherits_indent,
    "| a\n|   b\n|\n| c\n",
    [
        "line_block",
        "  line",
        "  line_block",
        "    line",
        "    line",
        "  line"
    ]
);
outline_test!(
    blank_line_ends_line_block,
    "| a\n\n| b\n",
    ["line_block", "  line", "line_block", "  line"]
);
outline_test!(
    text_ends_line_block,
    "| a\nText\n",
    ["line_block", "  line", "paragraph"]
);
outline_test!(bar_needs_a_space, "|a\n", ["paragraph"]);
outline_test!(
    line_block_in_block_quote,
    "   | a\n   | b\n",
    ["block_quote", "  line_block", "    line", "    line"]
);
outline_test!(
    line_block_in_list_item,
    "- | a\n  | b\n",
    [
        "bullet_list",
        "  list_item",
        "    line_block",
        "      line",
        "      line"
    ]
);
outline_test!(bar_in_paragraph_is_text, "Para\n| a\n", ["paragraph"]);
outline_test!(
    line_block_then_bullet,
    "| a\n- b\n",
    [
        "line_block",
        "  line",
        "bullet_list",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(tab_after_bar, "|\ta\n", ["line_block", "  line"]);
outline_test!(
    tabs_after_bar_set_line_indent,
    "|\ta\n|\t\tb\n",
    ["line_block", "  line", "  line_block", "    line"]
);
outline_test!(
    tab_after_bar_inherits_empty_line_indent,
    "|\n|\t\tb\n",
    ["line_block", "  line", "  line_block", "    line"]
);
outline_test!(
    indented_line_after_blank_is_block_quote,
    "| a\n\n  b\n",
    ["line_block", "  line", "block_quote", "  paragraph"]
);

// Doctest blocks.
outline_test!(doctest_block, ">>> 1 + 1\n2\n", ["doctest_block"]);
outline_test!(
    doctest_runs_to_blank_line,
    ">>> a\n... b\nc\n\nPara\n",
    ["doctest_block", "paragraph"]
);
outline_test!(
    doctest_includes_indented_lines,
    ">>> if x:\n...     y\n  z\n",
    ["doctest_block"]
);
outline_test!(doctest_prompt_alone, ">>>\n", ["doctest_block"]);
outline_test!(doctest_needs_a_space, ">>>x\n", ["paragraph"]);
outline_test!(
    doctest_in_block_quote,
    "   >>> x\n",
    ["block_quote", "  doctest_block"]
);
outline_test!(doctest_in_paragraph_is_text, "Para\n>>> x\n", ["paragraph"]);
outline_test!(
    doctest_in_list_item,
    "- >>> x\n  1\n",
    ["bullet_list", "  list_item", "    doctest_block"]
);
outline_test!(
    two_doctest_blocks,
    ">>> a\n\n>>> b\n",
    ["doctest_block", "doctest_block"]
);

// Tree shape and tokens.

fn first(tree: &SyntaxNode, kind: SyntaxKind) -> SyntaxNode {
    tree.descendants()
        .find(|n| n.kind() == kind)
        .unwrap_or_else(|| panic!("no {kind:?} in {tree:#?}"))
}

fn texts(node: &SyntaxNode) -> Vec<(SyntaxKind, String)> {
    node.children_with_tokens()
        .map(|c| match c {
            rowan::NodeOrToken::Node(n) => (n.kind(), n.to_string()),
            rowan::NodeOrToken::Token(t) => (t.kind(), t.text().to_owned()),
        })
        .collect()
}

#[test]
fn line_tokens_and_continuation() {
    use SyntaxKind::*;
    let tree = parse("|  a\n   b\n");
    assert_eq!(
        texts(&first(&tree, LINE)),
        [
            (LINE_BLOCK_MARKER, "|".to_owned()),
            (WHITESPACE, "  ".to_owned()),
            (TEXT, "a".to_owned()),
            (NEWLINE, "\n".to_owned()),
            (WHITESPACE, "   ".to_owned()),
            (TEXT, "b".to_owned()),
            (NEWLINE, "\n".to_owned()),
        ]
    );
}

#[test]
fn nested_line_blocks_are_nodes() {
    use SyntaxKind::*;
    let tree = parse("| a\n|   b\n|   c\n| d\n");
    let outer = first(&tree, LINE_BLOCK);
    assert_eq!(
        texts(&outer),
        [
            (LINE, "| a\n".to_owned()),
            (LINE_BLOCK, "|   b\n|   c\n".to_owned()),
            (LINE, "| d\n".to_owned()),
        ]
    );
}

#[test]
fn doctest_block_is_opaque_text() {
    use SyntaxKind::*;
    let tree = parse(">>> x\n1\n\nPara\n");
    assert_eq!(first(&tree, DOCTEST_BLOCK).to_string(), ">>> x\n1\n");
    assert!(
        first(&tree, DOCTEST_BLOCK)
            .children_with_tokens()
            .all(|c| matches!(c.kind(), TEXT | WHITESPACE | NEWLINE))
    );
}
