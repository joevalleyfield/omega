//! Tabs after markers, following docutils 0.23, which expands every tab to
//! the next 8-column stop before parsing. Every expected outline below was
//! produced by docutils first, through `tools/rst_oracle.py --docutils`.

use omega_rst::{outline, parse};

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

outline_test!(
    tab_after_bullet_sets_text_column,
    "-\ta\n\n\tcont\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "    paragraph"
    ]
);
outline_test!(
    tab_after_bullet_wide_column_ends_item,
    "- \ta\n  b\n",
    [
        "bullet_list",
        "  list_item",
        "    paragraph",
        "block_quote",
        "  paragraph"
    ]
);
outline_test!(
    tab_after_enumerator,
    "1.\ta\n\n\tcont\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "    paragraph"
    ]
);
outline_test!(
    tab_after_parenthesized_enumerator,
    "(a)\tx\n\n   y\n",
    [
        "enumerated_list",
        "  list_item",
        "    paragraph",
        "block_quote",
        "  paragraph"
    ]
);
outline_test!(
    tab_after_field_marker,
    ":f:\ta\n\tb\n",
    [
        "field_list",
        "  field",
        "    field_name",
        "    field_body",
        "      paragraph"
    ]
);
outline_test!(
    tab_after_option_group,
    "-a\ta\n\tb\n",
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
// The tab only reaches column 8, one space wide: not the two an option
// group needs, so docutils reads a paragraph.
outline_test!(
    tab_one_column_wide_is_not_option_gap,
    "-a, --b\tdesc\n",
    ["paragraph"]
);
outline_test!(tab_after_explicit_markup, "..\tnote\n", ["comment"]);
outline_test!(tab_after_anonymous_target, "__\thttp://x\n", ["target"]);
outline_test!(
    tab_after_footnote_label,
    ".. [1]\ttext\n",
    ["footnote", "  label", "  paragraph"]
);
outline_test!(
    tab_after_attribution_marker,
    "q\n\n  text\n\n  --\tAuthor\n",
    ["paragraph", "block_quote", "  paragraph", "  attribution"]
);
outline_test!(tab_after_doctest_prompt, ">>>\ta\n", ["doctest_block"]);
outline_test!(
    tab_after_indented_doctest_prompt,
    "   >>>\tx y z\n",
    ["block_quote", "  doctest_block"]
);
outline_test!(
    tab_after_doctest_prompt_in_definition,
    "Term\n  >>>\tx\n",
    [
        "definition_list",
        "  definition_list_item",
        "    term",
        "    definition",
        "      doctest_block"
    ]
);
