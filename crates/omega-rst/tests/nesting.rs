//! Nested blocks: block quotes and attributions, literal blocks, definition
//! lists, and footnote and citation bodies, following docutils 0.23
//! (`Body.indent`, `block_quote`, `split_attribution`, `Text.*`,
//! `literal_block`, `QuotedLiteralBlock`, `Definition`, `footnote`). Every
//! expected outline below was produced by docutils first, through
//! `tools/rst_oracle.py`'s docutils side.

use omega_rst::{SyntaxKind, SyntaxNode, outline, parse};

/// Outline as depth-indented kinds, e.g. `["block_quote", "  paragraph"]`.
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
}

// Block quotes.
outline_test!(
    block_quote_after_paragraph,
    "Para\n\n   quote\n",
    ["paragraph", "block_quote", "  paragraph"]
);
outline_test!(
    block_quote_with_tab_indent,
    "Para\n\n\tquote\n",
    ["paragraph", "block_quote", "  paragraph"]
);
outline_test!(
    nested_block_quote_by_deeper_indent,
    "Para\n\n      deep\n\n   shallow\n",
    [
        "paragraph",
        "block_quote",
        "  block_quote",
        "    paragraph",
        "  paragraph"
    ]
);
outline_test!(
    block_quote_ended_by_unindented_text,
    "   q\nText\n",
    ["block_quote", "  paragraph", "paragraph"]
);
outline_test!(
    unexpected_indentation_in_paragraph_is_a_block_quote,
    "a\nb\n  c\n",
    ["paragraph", "block_quote", "  paragraph"]
);
outline_test!(
    title_in_block_quote_is_an_error,
    "   Title\n   =====\n",
    ["block_quote"]
);
outline_test!(
    overlined_title_in_block_quote_is_an_error,
    "   ====\n   Title\n   ====\n",
    ["block_quote"]
);
outline_test!(
    transition_in_block_quote_is_an_error,
    "   ----\n",
    ["block_quote"]
);
outline_test!(
    short_adornment_in_block_quote_is_text,
    "   --\n",
    ["block_quote", "  paragraph"]
);

// Attributions.
outline_test!(
    attribution,
    "   quote\n\n   -- Someone\n",
    ["block_quote", "  paragraph", "  attribution"]
);
outline_test!(
    attribution_with_three_dashes_and_no_space,
    "   q\n\n   --A\n",
    ["block_quote", "  paragraph", "  attribution"]
);
outline_test!(
    attribution_with_em_dash,
    "   q\n\n   \u{2014} Em\n",
    ["block_quote", "  paragraph", "  attribution"]
);
outline_test!(
    attribution_continues_at_one_indent,
    "   q\n\n   -- A\n     cont\n",
    ["block_quote", "  paragraph", "  attribution"]
);
outline_test!(
    attribution_continues_at_the_quote_column,
    "   q\n\n   -- A\n   q2\n",
    ["block_quote", "  paragraph", "  attribution"]
);
outline_test!(
    ragged_attribution_is_not_one,
    "   q\n\n   -- A\n     b\n      c\n",
    [
        "block_quote",
        "  paragraph",
        "  definition_list",
        "    definition_list_item",
        "      term",
        "      definition",
        "        definition_list",
        "          definition_list_item",
        "            term",
        "            definition",
        "              paragraph"
    ]
);
outline_test!(
    attribution_needs_a_blank_line_before,
    "   q\n   -- A\n",
    ["block_quote", "  paragraph"]
);
outline_test!(
    attribution_needs_content_before,
    "   -- A\n",
    ["block_quote", "  paragraph"]
);
outline_test!(
    attribution_needs_text,
    "   q\n\n   ---\n",
    ["block_quote", "  paragraph", "  paragraph"]
);
outline_test!(
    four_dashes_are_no_attribution,
    "   q\n\n   ---- A\n",
    ["block_quote", "  paragraph", "  paragraph"]
);
outline_test!(
    indented_attribution_is_a_nested_quote,
    "   q\n\n     -- A\n",
    [
        "block_quote",
        "  paragraph",
        "  block_quote",
        "    paragraph"
    ]
);
outline_test!(
    text_after_attribution_starts_a_new_quote,
    "   q\n\n   -- A\n\n   q2\n",
    [
        "block_quote",
        "  paragraph",
        "  attribution",
        "block_quote",
        "  paragraph"
    ]
);
outline_test!(
    second_attribution_needs_content_in_its_quote,
    "   q\n\n   -- A\n\n   -- B\n",
    [
        "block_quote",
        "  paragraph",
        "  attribution",
        "block_quote",
        "  paragraph"
    ]
);
outline_test!(
    attribution_outside_a_quote_is_a_paragraph,
    "-- Not attribution\n",
    ["paragraph"]
);

// Literal blocks.
outline_test!(
    literal_block_fully_minimized,
    "Para::\n\n   literal\n",
    ["paragraph", "literal_block"]
);
outline_test!(
    literal_block_partially_minimized,
    "Para ::\n\n   literal\n",
    ["paragraph", "literal_block"]
);
outline_test!(
    literal_block_expanded_has_no_paragraph,
    "::\n\n   literal\n",
    ["literal_block"]
);
outline_test!(
    literal_marker_alone_on_last_line,
    "Para\n::\n\n   literal\n",
    ["paragraph", "literal_block"]
);
outline_test!(
    literal_block_keeps_ragged_indentation,
    "::\n\n    a\n  b\n",
    ["literal_block"]
);
outline_test!(
    literal_block_after_multiline_paragraph_without_blank,
    "a\nb::\n  c\n",
    ["paragraph", "literal_block"]
);
outline_test!(
    literal_block_ends_at_unindented_text,
    "Para::\n\n   lit\nNext\n",
    ["paragraph", "literal_block", "paragraph"]
);
outline_test!(
    literal_block_swallows_dashes,
    "Para::\n\n   lit\n\n   -- A\n",
    ["paragraph", "literal_block"]
);
outline_test!(
    literal_block_in_block_quote,
    "   ::\n\n      lit\n",
    ["block_quote", "  literal_block"]
);
outline_test!(
    quoted_literal_block,
    "Para::\n\n> quoted\n> more\n\nNext\n",
    ["paragraph", "literal_block", "paragraph"]
);
outline_test!(
    quoted_literal_block_stops_at_another_quote,
    "Para::\n\n> quoted\n< more\n\nNext\n",
    ["paragraph", "literal_block", "paragraph", "paragraph"]
);
outline_test!(
    quoted_literal_block_stops_at_indentation,
    "Para::\n\n> quoted\n  more\n\nNext\n",
    [
        "paragraph",
        "literal_block",
        "block_quote",
        "  paragraph",
        "paragraph"
    ]
);
outline_test!(
    unquoted_text_is_no_literal_block,
    "Para::\n\nNot quoted\n",
    ["paragraph", "paragraph"]
);
outline_test!(literal_marker_at_end_of_input, "Para::\n", ["paragraph"]);
outline_test!(expanded_literal_marker_at_end_of_input, "::\n", []);
outline_test!(
    literal_marker_line_at_end_of_input,
    "Para\n::\n",
    ["paragraph"]
);
outline_test!(
    punctuated_last_line_at_end_of_input,
    "Para\n-- x::\n",
    ["paragraph"]
);
outline_test!(
    escaped_literal_marker,
    "a\\::\n\n   x\n",
    ["paragraph", "block_quote", "  paragraph"]
);
outline_test!(
    escaped_backslash_before_literal_marker,
    "a\\\\::\n\n   x\n",
    ["paragraph", "literal_block"]
);

// Definition lists.
outline_test!(
    definition_list,
    "term\n   definition\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph"
    ]
);
outline_test!(
    classifiers,
    "term : class : c2\n   def\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    classifier",
        "    classifier",
        "    definition",
        "      paragraph"
    ]
);
outline_test!(
    no_classifier_inside_inline_literal,
    "``a : b``\n   def\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph"
    ]
);
outline_test!(
    no_classifier_inside_emphasis,
    "*a : b*\n   def\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph"
    ]
);
outline_test!(
    consecutive_items,
    "t1\n  d1\nt2\n  d2\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph"
    ]
);
outline_test!(
    items_separated_by_blank_lines,
    "t1\n  d1\n\nt2\n  d2\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph"
    ]
);
outline_test!(
    text_without_definition_ends_the_list,
    "t1\n  d1\nPara\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "paragraph"
    ]
);
outline_test!(
    paragraph_between_lists,
    "t1\n  d1\n\nPara\n\nt2\n  d2\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "paragraph",
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph"
    ]
);
outline_test!(
    explicit_markup_ends_the_list,
    "t1\n  d1\n.. c\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "comment"
    ]
);
outline_test!(
    transition_ends_the_list,
    "t1\n  d1\n----\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "transition"
    ]
);
outline_test!(
    literal_marker_without_blank_line_is_a_term,
    "term::\n   def\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph"
    ]
);

// Footnote and citation bodies.
outline_test!(
    footnote_body_paragraphs,
    ".. [1] Text\n   more\n\n   Para 2\n",
    ["footnote", "  label", "  paragraph", "  paragraph"]
);
outline_test!(
    footnote_body_on_next_line,
    ".. [1]\n   Text\n",
    ["footnote", "  label", "  paragraph"]
);
outline_test!(
    title_in_footnote_is_an_error,
    ".. [1] Title\n   =====\n",
    ["footnote", "  label"]
);
outline_test!(
    citation_body,
    ".. [CIT] Text\n",
    ["citation", "  label", "  paragraph"]
);

// Tree shape and tokens.

fn first(tree: &SyntaxNode, kind: SyntaxKind) -> SyntaxNode {
    tree.descendants()
        .find(|n| n.kind() == kind)
        .unwrap_or_else(|| panic!("no {kind:?} in {tree:#?}"))
}

/// Kinds and texts of the direct children of `node`, nodes shown as their
/// kind only.
fn children(node: &SyntaxNode) -> Vec<(SyntaxKind, String)> {
    node.children_with_tokens()
        .map(|c| match c {
            rowan::NodeOrToken::Node(n) => (n.kind(), String::new()),
            rowan::NodeOrToken::Token(t) => (t.kind(), t.text().to_owned()),
        })
        .collect()
}

fn s(text: &str) -> String {
    text.to_owned()
}

#[test]
fn literal_marker_in_each_form() {
    use SyntaxKind::*;
    let tree = parse("A::\n\n   a\n\nB ::\n\n   b\n\nCcc\n::\n\n   c\n\n::\n\n   d\n");
    let paragraphs: Vec<_> = tree
        .children()
        .filter(|n| n.kind() == PARAGRAPH)
        .map(|p| children(&p))
        .collect();
    assert_eq!(
        paragraphs,
        [
            vec![
                (TEXT, s("A")),
                (LITERAL_MARKER, s("::")),
                (NEWLINE, s("\n"))
            ],
            vec![
                (TEXT, s("B")),
                (WHITESPACE, s(" ")),
                (LITERAL_MARKER, s("::")),
                (NEWLINE, s("\n"))
            ],
            vec![
                (TEXT, s("Ccc")),
                (NEWLINE, s("\n")),
                (LITERAL_MARKER, s("::")),
                (NEWLINE, s("\n"))
            ],
        ]
    );
    // The expanded form is a bare marker in the document, not a paragraph.
    let bare: Vec<_> = tree
        .children_with_tokens()
        .filter_map(|c| c.into_token())
        .map(|t| (t.kind(), t.text().to_owned()))
        .collect();
    assert_eq!(bare, [(LITERAL_MARKER, s("::")), (NEWLINE, s("\n"))]);
}

#[test]
fn blank_lines_are_nodes_owned_by_their_container() {
    use SyntaxKind::*;
    let tree = parse("   a\n  \n   b\n\nc\n");
    assert_eq!(
        children(&tree),
        [
            (BLOCK_QUOTE, s("")),
            (BLANK_LINE, s("")),
            (PARAGRAPH, s(""))
        ]
    );
    let quote = first(&tree, BLOCK_QUOTE);
    assert_eq!(quote.to_string(), "   a\n  \n   b\n");
    assert_eq!(
        children(&quote),
        [(PARAGRAPH, s("")), (BLANK_LINE, s("")), (PARAGRAPH, s(""))]
    );
}

#[test]
fn leading_whitespace_belongs_to_the_innermost_block() {
    use SyntaxKind::*;
    let tree = parse("   a\n   b\n");
    let quote = first(&tree, BLOCK_QUOTE);
    assert_eq!(children(&quote), [(PARAGRAPH, s(""))]);
    assert_eq!(
        children(&first(&tree, PARAGRAPH)),
        [
            (WHITESPACE, s("   ")),
            (TEXT, s("a")),
            (NEWLINE, s("\n")),
            (WHITESPACE, s("   ")),
            (TEXT, s("b")),
            (NEWLINE, s("\n")),
        ]
    );
}

#[test]
fn footnote_body_starts_mid_line() {
    use SyntaxKind::*;
    let tree = parse(".. [1] Text\n   more\n");
    let footnote = first(&tree, FOOTNOTE);
    assert_eq!(
        children(&footnote),
        [
            (EXPLICIT_MARKER, s("..")),
            (WHITESPACE, s(" ")),
            (LABEL, s("[1]")),
            (WHITESPACE, s(" ")),
            (PARAGRAPH, s("")),
        ]
    );
    assert_eq!(first(&tree, PARAGRAPH).to_string(), "Text\n   more\n");
}

#[test]
fn attribution_tokens() {
    use SyntaxKind::*;
    let tree = parse("   q\n\n   -- Someone\n");
    assert_eq!(
        children(&first(&tree, ATTRIBUTION)),
        [
            (WHITESPACE, s("   ")),
            (ATTRIBUTION_MARKER, s("--")),
            (WHITESPACE, s(" ")),
            (TEXT, s("Someone")),
            (NEWLINE, s("\n")),
        ]
    );
}

#[test]
fn term_and_classifier_tokens() {
    use SyntaxKind::*;
    let tree = parse("term : class\n   def\n");
    let item = first(&tree, DEFINITION_LIST_ITEM);
    assert_eq!(
        children(&item),
        [
            (TERM, s("")),
            (WHITESPACE, s(" ")),
            (CLASSIFIER_DELIMITER, s(":")),
            (WHITESPACE, s(" ")),
            (CLASSIFIER, s("")),
            (DEFINITION, s("")),
        ]
    );
    assert_eq!(first(&tree, TERM).to_string(), "term");
    assert_eq!(first(&tree, CLASSIFIER).to_string(), "class\n");
    assert_eq!(first(&tree, DEFINITION).to_string(), "   def\n");
}
