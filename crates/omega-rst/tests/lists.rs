//! Bullet, enumerated, field and option lists, following docutils 0.23
//! (`Body.bullet`, `list_item`, `enumerator`, `parse_enumerator`,
//! `is_enumerated_list_item`, `field_marker`, `option_marker`, and the
//! list states). Every expected outline below was produced by docutils
//! first, through `tools/rst_oracle.py`'s docutils side.

use omega_rst::{SyntaxKind, SyntaxNode, outline, parse};

/// Outline as depth-indented kinds, e.g. `["bullet_list", "  list_item"]`.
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

// Bullet lists.
outline_test!(
    bullet_list,
    "- a\n- b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    each_bullet_character,
    "* a\n\n+ b\n\n\u{2022} c\n\n\u{2023} d\n\n\u{2043} e\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "bullet_list",
        "  list_item",
        "    paragraph",
        "bullet_list",
        "  list_item",
        "    paragraph",
        "bullet_list",
        "  list_item",
        "    paragraph",
        "bullet_list",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    different_bullet_starts_a_new_list,
    "- a\n* b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "bullet_list",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    items_separated_by_blank_lines,
    "- a\n\n- b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    item_continues_at_the_text_column,
    "- a\n  more\n",
    ["bullet_list", "  list_item", "    paragraph"]
);
outline_test!(
    item_with_several_blocks,
    "- a\n\n  b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "    paragraph"
    ]
);
outline_test!(
    short_continuation_ends_the_item,
    "-  a\n  b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "block_quote",
        "  paragraph"
    ]
);
outline_test!(
    unindented_text_after_item,
    "- a\nb\n",
    ["bullet_list", "  list_item", "    paragraph", "paragraph"]
);
outline_test!(empty_item, "-\n", ["bullet_list", "  list_item"]);
outline_test!(
    empty_item_then_item,
    "-\n- b\n",
    ["bullet_list", "  list_item", "  list_item", "    paragraph"]
);
outline_test!(
    item_body_on_next_line,
    "-\n  a\n",
    ["bullet_list", "  list_item", "    paragraph"]
);
outline_test!(
    item_body_on_next_line_any_indent,
    "-\n     a\n",
    ["bullet_list", "  list_item", "    paragraph"]
);
outline_test!(
    nested_bullet_list,
    "- a\n\n  - b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "    bullet_list",
        "      list_item",
        "        paragraph"
    ]
);
outline_test!(bullet_needs_a_space, "-a\n", ["paragraph"]);
outline_test!(bullet_in_paragraph_is_text, "Para\n- a\n", ["paragraph"]);
outline_test!(
    bullet_list_in_block_quote,
    "  - a\n  - b\n",
    [
        "block_quote",
        "  bullet_list",
        "    list_item",
        "      paragraph",
        "    list_item",
        "      paragraph"
    ]
);
outline_test!(
    item_with_literal_block,
    "- a::\n\n    lit\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "    literal_block"
    ]
);
outline_test!(
    item_with_title_is_an_error,
    "- Title\n  =====\n",
    ["bullet_list", "  list_item"]
);
outline_test!(
    indented_line_ends_the_list,
    "- a\n\n   b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "    block_quote",
        "      paragraph"
    ]
);
outline_test!(
    bullet_then_definition_list_term,
    "- a\n  b\nterm\n  def\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph"
    ]
);

// Enumerated lists.
outline_test!(
    arabic_period,
    "1. a\n2. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    arabic_rparen,
    "1) a\n2) b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    arabic_parens,
    "(1) a\n(2) b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    loweralpha,
    "a. x\nb. y\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    upperalpha,
    "A. x\nB. y\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    lowerroman,
    "i. x\nii. y\niii. z\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    upperroman,
    "I. x\nII. y\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    auto_enumerator,
    "#. a\n#. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    auto_after_explicit,
    "1. a\n#. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    explicit_after_auto_starts_new_list,
    "#. a\n2. b\n",
    ["paragraph"]
);
outline_test!(
    start_value_other_than_one,
    "3. a\n4. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    skipped_ordinal_starts_new_list,
    "1. a\n3. b\n",
    ["paragraph"]
);
outline_test!(format_change_starts_new_list, "1. a\n2) b\n", ["paragraph"]);
outline_test!(
    sequence_change_starts_new_list,
    "1. a\nb. b\n",
    ["paragraph"]
);
outline_test!(
    i_alone_is_roman,
    "i. a\n",
    ["enumerated_list", "  list_item", "    paragraph"]
);
outline_test!(
    v_alone_is_alpha,
    "v. a\nw. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    roman_list_continues_with_v,
    "iv. a\nv. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(invalid_roman_is_text, "iiii. a\n", ["paragraph"]);
outline_test!(mixed_case_roman_is_text, "Ii. a\n", ["paragraph"]);
outline_test!(
    enumerator_needs_blank_or_indented_next_line,
    "1. a\nb\n",
    ["paragraph"]
);
outline_test!(
    enumerator_followed_by_next_enumerator,
    "1. a\n2. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    enumerator_followed_by_auto,
    "1. a\n#. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    enumerator_at_end_of_input,
    "1. a\n",
    ["enumerated_list", "  list_item", "    paragraph"]
);
outline_test!(
    enumerator_followed_by_blank,
    "1. a\n\nb\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "paragraph"
    ]
);
outline_test!(
    enumerator_followed_by_indented,
    "1. a\n   b\n",
    ["enumerated_list", "  list_item", "    paragraph"]
);
outline_test!(enumerator_needs_a_space, "1.a\n", ["paragraph"]);
outline_test!(
    zero_start,
    "0. a\n1. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(leading_zero, "01. a\n02. b\n", ["paragraph"]);
outline_test!(
    alpha_past_z,
    "z. a\n\naa. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "paragraph"
    ]
);
outline_test!(enumerator_alone, "1.\n", ["enumerated_list", "  list_item"]);
outline_test!(
    sentence_starting_with_initial,
    "A. Smith wrote\nthis.\n",
    ["paragraph"]
);
outline_test!(
    alpha_past_z_has_no_next_enumerator,
    "z. a\nb\n",
    ["paragraph"]
);
outline_test!(
    nested_enumerated_list,
    "1. a\n\n   a. b\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "    enumerated_list",
        "      list_item",
        "        paragraph"
    ]
);
outline_test!(
    big_roman,
    "MMMMCMXCIX. a\n",
    ["enumerated_list", "  list_item", "    paragraph"]
);
outline_test!(too_big_roman, "MMMMM. a\n", ["paragraph"]);
outline_test!(next_enumerator_needs_space, "1. a\n2.b\n", ["paragraph"]);

// Field lists.
outline_test!(
    field_list,
    ":a: b\n:c: d\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    field_body_on_next_line,
    ":a:\n   b\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    empty_field_body,
    ":a:\n",
    ["field_list", "  field", "    field_name", "    field_body"]
);
outline_test!(
    field_body_continues,
    ":a: b\n    c\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    field_body_any_indent,
    ":a: b\n c\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    fields_separated_by_blank_lines,
    ":a: b\n\n:c: d\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    field_name_with_colon,
    ":a:b: c\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    field_name_with_escaped_colon,
    ":a\\: b: c\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    field_name_with_spaces,
    ":a b: c\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    field_name_cannot_start_with_space,
    ": a: b\n",
    ["paragraph"]
);
outline_test!(field_name_cannot_end_with_space, ":a : b\n", ["paragraph"]);
outline_test!(field_marker_needs_space_after, ":a:b\n", ["paragraph"]);
outline_test!(double_colon_is_no_field, "::a: b\n", ["paragraph"]);
outline_test!(
    colon_before_backquote_ends_name,
    ":a:`b`: c\n",
    ["paragraph"]
);
outline_test!(role_looking_field, ":ref:`x`\n", ["paragraph"]);
outline_test!(field_name_ending_in_backslash, ":a\\\n", ["paragraph"]);
outline_test!(
    field_list_in_block_quote,
    "   :a: b\n",
    [
        "block_quote",
        "  field_list",
        "    field",
        "      field_name",
        "      field_body",
        "        paragraph"
    ]
);
outline_test!(
    field_then_text,
    ":a: b\nText\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph",
        "paragraph"
    ]
);
outline_test!(
    field_body_paragraphs,
    ":a: b\n\n   c\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph",
        "      paragraph"
    ]
);

// Option lists.
outline_test!(
    option_list,
    "-a  one\n-b  two\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    long_option,
    "--all  everything\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    option_with_argument,
    "-f FILE  read FILE\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "        option_argument",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    option_with_equals_argument,
    "--file=FILE  read\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "        option_argument",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    option_with_attached_argument,
    "-fFILE  read\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "        option_argument",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    option_with_angle_argument,
    "-f <a b>  read\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "        option_argument",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    dos_option,
    "/V  verbose\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    plus_option,
    "+x  enable\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    option_synonyms,
    "-a, --all  everything\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(option_needs_two_spaces, "-a one\n", ["paragraph"]);
outline_test!(
    option_description_on_next_line,
    "-a\n    one\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(option_without_description_is_text, "-a\n", ["paragraph"]);
outline_test!(
    option_then_paragraph,
    "-a  one\nText\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph",
        "paragraph"
    ]
);
outline_test!(
    option_description_continues,
    "-a  one\n    two\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    option_one_space_argument_then_one_space,
    "-f FILE read\n",
    ["paragraph"]
);
outline_test!(
    options_separated_by_blank_lines,
    "-a  one\n\n-b  two\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    option_list_ends_at_bullet,
    "-a  one\n- b\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph",
        "bullet_list",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    dash_alone_is_bullet,
    "- a\n",
    ["bullet_list", "  list_item", "    paragraph"]
);
outline_test!(
    long_option_with_space_argument,
    "--file FILE  read\n",
    [
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "        option_argument",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    option_argument_starting_with_digit,
    "-f 1  read\n",
    ["paragraph"]
);

// Mixed and definition-list boundaries.
outline_test!(
    definition_list_ends_at_bullet,
    "t\n  d\n- b\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "bullet_list",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    definition_list_ends_at_enumerator,
    "t\n  d\n1. b\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "enumerated_list",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    definition_list_ends_at_field,
    "t\n  d\n:a: b\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    definition_list_ends_at_option,
    "t\n  d\n-a  b\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "option_list",
        "  option_list_item",
        "    option_group",
        "      option",
        "        option_string",
        "    description",
        "      paragraph"
    ]
);
outline_test!(
    bullet_list_then_enumerated_list,
    "- a\n1. b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "enumerated_list",
        "  list_item",
        "    paragraph"
    ]
);
outline_test!(
    bullet_list_in_definition,
    "t\n  - a\n  - b\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      bullet_list",
        "        list_item",
        "          paragraph",
        "        list_item",
        "          paragraph"
    ]
);
outline_test!(
    enumerated_inside_bullet,
    "- 1. a\n  2. b\n",
    [
        "bullet_list",
        "  list_item",
        "    enumerated_list",
        "      list_item",
        "        paragraph",
        "      list_item",
        "        paragraph"
    ]
);
outline_test!(
    field_inside_bullet,
    "- :a: b\n",
    [
        "bullet_list",
        "  list_item",
        "    field_list",
        "      field",
        "        field_name",
        "        field_body",
        "          paragraph"
    ]
);
outline_test!(
    bullet_inside_footnote,
    ".. [1] - a\n       - b\n",
    [
        "footnote",
        "  label",
        "  bullet_list",
        "    list_item",
        "      paragraph",
        "    list_item",
        "      paragraph"
    ]
);

outline_test!(
    definition_list_ends_at_doctest,
    "t\n  d\n>>> x\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "doctest_block"
    ]
);
outline_test!(
    definition_list_ends_at_line_block,
    "t\n  d\n| x\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
        "line_block",
        "  line"
    ]
);

// Definition lists also stop at table patterns, though tables aren't
// parsed yet. docutils' outline continues with the table; here only the end
// of the definition list is checked.

#[test]
fn definition_list_ends_at_table_patterns() {
    let list = [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      paragraph",
    ];
    for next in ["== ==", "+--+--+"] {
        let got = blocks(&format!("t\n  d\n{next}\n"));
        assert_eq!(got[..5], list, "{next}");
        assert!(
            got[5..].iter().all(|b| !b.starts_with(' ')),
            "{next}: {got:?}"
        );
    }
}

// Tokens.

fn tokens(node: &SyntaxNode) -> Vec<(SyntaxKind, String)> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .map(|t| (t.kind(), t.text().to_owned()))
        .collect()
}

fn first(source: &str, kind: SyntaxKind) -> SyntaxNode {
    let tree = parse(source);
    tree.descendants()
        .find(|n| n.kind() == kind)
        .unwrap_or_else(|| panic!("no {kind:?} in {tree:#?}"))
}

fn s(text: &str) -> String {
    text.to_owned()
}

#[test]
fn bullet_item_tokens() {
    use SyntaxKind::*;
    assert_eq!(
        tokens(&first("  \u{2022} a\n    b\n", LIST_ITEM)),
        [
            (WHITESPACE, s("  ")),
            (BULLET, s("\u{2022}")),
            (WHITESPACE, s(" ")),
            (TEXT, s("a")),
            (NEWLINE, s("\n")),
            (WHITESPACE, s("    ")),
            (TEXT, s("b")),
            (NEWLINE, s("\n")),
        ]
    );
}

#[test]
fn enumerator_token_keeps_its_punctuation() {
    use SyntaxKind::*;
    for marker in ["(iv)", "B)", "#.", "12."] {
        let source = format!("{marker} a\n");
        let item = first(&source, LIST_ITEM);
        assert_eq!(
            tokens(&item)[0],
            (ENUMERATOR, marker.to_owned()),
            "{source}"
        );
    }
}

#[test]
fn field_tokens() {
    use SyntaxKind::*;
    let field = first(":a b: c\n", FIELD);
    assert_eq!(
        tokens(&field),
        [
            (FIELD_MARKER, s(":")),
            (TEXT, s("a b")),
            (FIELD_MARKER, s(":")),
            (WHITESPACE, s(" ")),
            (TEXT, s("c")),
            (NEWLINE, s("\n")),
        ]
    );
    assert_eq!(first(":a b: c\n", FIELD_NAME).to_string(), ":a b:");
    assert_eq!(first(":a b: c\n", FIELD_BODY).to_string(), "c\n");
    assert_eq!(first(":a:\n", FIELD_BODY).to_string(), "");
}

#[test]
fn option_tokens() {
    use SyntaxKind::*;
    let group = first("-a, --file=FILE  read\n", OPTION_GROUP);
    assert_eq!(group.to_string(), "-a, --file=FILE");
    assert_eq!(
        tokens(&group),
        [
            (TEXT, s("-a")),
            (OPTION_SEPARATOR, s(",")),
            (WHITESPACE, s(" ")),
            (TEXT, s("--file")),
            (OPTION_ARGUMENT_DELIMITER, s("=")),
            (TEXT, s("FILE")),
        ]
    );
    assert_eq!(first("-f <a b>  x\n", OPTION_ARGUMENT).to_string(), "<a b>");
    assert_eq!(first("-a  one\n", DESCRIPTION).to_string(), "one\n");
}
