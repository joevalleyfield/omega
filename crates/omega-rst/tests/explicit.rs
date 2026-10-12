//! Explicit markup: comments, directives, hyperlink targets, substitution
//! definitions, footnotes and citations, following docutils 0.23
//! (`Body.explicit_markup`, `explicit.constructs`, `comment`,
//! `get_first_known_indented`). Every expected outline below is docutils'
//! own, checked by running each input through `tools/rst_oracle.py`'s
//! docutils side.
//!
//! Tests marked `#[ignore]` hold docutils' full answer for inputs that also
//! need nested blocks (block quotes, footnote bodies); they become the
//! acceptance tests for the nesting follow-on. Each has an active companion
//! asserting the part explicit markup owns.

use omega_rst::{SyntaxKind, outline, parse};

/// Outline as depth-indented kinds, e.g. `["footnote", "  label"]`.
fn blocks(source: &str) -> Vec<String> {
    let tree = parse(source);
    assert_eq!(tree.to_string(), source, "lossless");
    outline(&tree)
        .into_iter()
        .map(|e| format!("{}{}", "  ".repeat(e.depth), e.kind))
        .collect()
}

/// Kinds and texts of the tokens on the first line of the first node of
/// `kind`.
fn first_line_tokens(source: &str, kind: SyntaxKind) -> Vec<(SyntaxKind, String)> {
    let tree = parse(source);
    let node = tree
        .descendants()
        .find(|n| n.kind() == kind)
        .unwrap_or_else(|| panic!("no {kind:?} in {tree:#?}"));
    let mut out = Vec::new();
    for token in node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
    {
        let done = token.kind() == SyntaxKind::NEWLINE;
        out.push((token.kind(), token.text().to_owned()));
        if done {
            break;
        }
    }
    out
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

// Comments.
outline_test!(comment, ".. a comment\n", ["comment"]);
outline_test!(
    comment_multiline,
    ".. a\n   b\n   c\n\nPara\n",
    ["comment", "paragraph"]
);
outline_test!(
    comment_absorbs_indented_block_after_blank,
    ".. note\n\n   indented\n",
    ["comment"]
);
outline_test!(
    empty_comment_absorbs_indented_without_blank,
    "..\n   text\n",
    ["comment"]
);
outline_test!(
    empty_comment_wart_full,
    ignore = "needs block quotes (nesting follow-on)",
    "..\n\n   quoted\n",
    ["comment", "block_quote", "  paragraph"]
);

#[test]
fn empty_comment_wart_ends_at_the_blank_line() {
    // docutils: "A tiny but practical wart." The indented block after the
    // blank is a block quote, not part of the comment.
    assert_eq!(
        blocks("..\n\n   quoted\n").first().map(String::as_str),
        Some("comment")
    );
    let tree = parse("..\n\n   quoted\n");
    let comment = tree
        .descendants()
        .find(|n| n.kind() == SyntaxKind::COMMENT)
        .unwrap();
    assert_eq!(comment.to_string(), "..\n");
}

// Directives (always opaque for now).
outline_test!(directive, ".. note:: Hi\n   more\n", ["directive"]);
outline_test!(directive_space_before_colons, ".. note ::\n", ["directive"]);
outline_test!(
    directive_name_with_colon,
    ".. py:function:: f()\n",
    ["directive"]
);
outline_test!(
    directive_needs_space_after_colons,
    ".. note::x\n",
    ["comment"]
);

// Hyperlink targets.
outline_test!(target, ".. _name: https://example.com\n", ["target"]);
outline_test!(target_anonymous, ".. __: https://example.com\n", ["target"]);
outline_test!(
    target_anonymous_shorthand,
    "__ https://example.com\n",
    ["target"]
);
outline_test!(
    target_quoted_name,
    ".. _`a: b`: https://example.com\n",
    ["target"]
);
outline_test!(
    target_space_before_colon,
    ".. _name : https://example.com\n",
    ["target"]
);
outline_test!(target_without_colon_is_a_comment, ".. _name\n", ["comment"]);
outline_test!(
    target_stops_at_blank_line_full,
    ignore = "needs block quotes (nesting follow-on)",
    ".. _a: x\n\n   indented\n",
    ["target", "block_quote", "  paragraph"]
);

#[test]
fn target_stops_at_blank_line() {
    let tree = parse(".. _a: x\n\n   indented\n");
    let target = tree
        .descendants()
        .find(|n| n.kind() == SyntaxKind::TARGET)
        .unwrap();
    assert_eq!(target.to_string(), ".. _a: x\n");
}

// Substitution definitions.
outline_test!(
    substitution_definition,
    ".. |x| replace:: y\n",
    ["substitution_definition"]
);
outline_test!(
    substitution_without_directive_is_an_error,
    ".. |x| plain\n",
    []
);

// Names and content continuing on the next line.
outline_test!(
    target_name_continues_on_next_line,
    ".. _a\n   b: https://example.com\n",
    ["target"]
);
outline_test!(
    target_name_never_closing_is_a_comment,
    ".. _a\n   b\n",
    ["comment"]
);
outline_test!(
    substitution_name_continues_on_next_line,
    ".. |a\n   b| replace:: x\n",
    ["substitution_definition"]
);
outline_test!(
    substitution_name_never_closing_is_a_comment,
    ".. |a\n   b\n",
    ["comment"]
);
outline_test!(
    substitution_directive_on_next_line,
    ".. |x|\n   replace:: y\n",
    ["substitution_definition"]
);
outline_test!(
    substitution_non_directive_on_next_line_is_an_error,
    ".. |x|\n   plain\n",
    []
);
outline_test!(substitution_without_content_is_an_error, ".. |x|\n", []);
outline_test!(
    substitution_continued_name_needs_a_directive,
    ".. |a\n   b| plain\n",
    []
);

// Footnotes and citations: labels now, bodies with nesting.
outline_test!(
    footnote_numbered_full,
    ignore = "needs nested bodies (nesting follow-on)",
    ".. [1] Text\n",
    ["footnote", "  label", "  paragraph"]
);
outline_test!(
    footnote_numbered_has_label,
    ".. [1] Text\n",
    ["footnote", "  label"]
);
outline_test!(footnote_auto_has_no_label, ".. [#] Text\n", ["footnote"]);
outline_test!(
    footnote_auto_named_has_no_label,
    ".. [#note] Text\n",
    ["footnote"]
);
outline_test!(footnote_symbol_has_no_label, ".. [*] Text\n", ["footnote"]);
outline_test!(
    citation_has_label,
    ".. [CIT2002] Text\n",
    ["citation", "  label"]
);
outline_test!(
    citation_full,
    ignore = "needs nested bodies (nesting follow-on)",
    ".. [CIT2002] Text\n",
    ["citation", "  label", "  paragraph"]
);

// Sequences and boundaries.
outline_test!(
    consecutive_explicit_markup,
    ".. a\n.. b\n",
    ["comment", "comment"]
);
outline_test!(
    unindented_text_ends_explicit_markup,
    ".. a\nText\n",
    ["comment", "paragraph"]
);
outline_test!(
    four_dots_is_a_transition,
    "Para\n\n....\n\nPara\n",
    ["paragraph", "transition", "paragraph"]
);
outline_test!(dots_without_space_is_text, "..text\n", ["paragraph"]);

// Tokens.

#[test]
fn directive_head_tokens() {
    use SyntaxKind::*;
    assert_eq!(
        first_line_tokens(".. note :: Hi there\n", DIRECTIVE),
        [
            (EXPLICIT_MARKER, "..".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (DIRECTIVE_NAME, "note".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (DOUBLE_COLON, "::".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (TEXT, "Hi there".to_owned()),
            (NEWLINE, "\n".to_owned()),
        ]
    );
}

#[test]
fn target_head_tokens() {
    use SyntaxKind::*;
    assert_eq!(
        first_line_tokens(".. _name: https://example.com\r\n", TARGET),
        [
            (EXPLICIT_MARKER, "..".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (TARGET_NAME, "_name:".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (TEXT, "https://example.com".to_owned()),
            (NEWLINE, "\r\n".to_owned()),
        ]
    );
}

#[test]
fn substitution_head_tokens() {
    use SyntaxKind::*;
    assert_eq!(
        first_line_tokens(".. |sub| replace:: text\n", SUBSTITUTION_DEFINITION),
        [
            (EXPLICIT_MARKER, "..".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (SUBSTITUTION_NAME, "|sub|".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (DIRECTIVE_NAME, "replace".to_owned()),
            (DOUBLE_COLON, "::".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (TEXT, "text".to_owned()),
            (NEWLINE, "\n".to_owned()),
        ]
    );
}

#[test]
fn footnote_label_token() {
    use SyntaxKind::*;
    assert_eq!(
        first_line_tokens(".. [1] Text\n", FOOTNOTE),
        [
            (EXPLICIT_MARKER, "..".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (LABEL, "[1]".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (TEXT, "Text".to_owned()),
            (NEWLINE, "\n".to_owned()),
        ]
    );
}

#[test]
fn anonymous_shorthand_marker_token() {
    use SyntaxKind::*;
    assert_eq!(
        first_line_tokens("__ https://example.com\n", TARGET),
        [
            (TARGET_NAME, "__".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (TEXT, "https://example.com".to_owned()),
            (NEWLINE, "\n".to_owned()),
        ]
    );
}
