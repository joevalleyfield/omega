//! Section titles, transitions and paragraphs, following docutils 0.23's
//! parser (`Body.line`, `Text.underline`, `Text.text`, `Line.*` in
//! `parsers/rst/states.py`). Each test is one rule.

use omega_rst::{SyntaxKind, outline, parse};

/// Outline kinds, in order.
fn blocks(source: &str) -> Vec<&'static str> {
    let tree = parse(source);
    assert_eq!(tree.to_string(), source, "lossless");
    outline(&tree).into_iter().map(|e| e.kind).collect()
}

/// Kinds and texts of every token under the first node of `kind`.
fn tokens_of(source: &str, kind: SyntaxKind) -> Vec<(SyntaxKind, String)> {
    let tree = parse(source);
    let node = tree
        .descendants()
        .find(|n| n.kind() == kind)
        .unwrap_or_else(|| panic!("no {kind:?} in {tree:#?}"));
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .map(|t| (t.kind(), t.text().to_owned()))
        .collect()
}

// Underlined titles.

#[test]
fn underlined_title() {
    assert_eq!(blocks("Title\n=====\n"), ["section_title"]);
}

#[test]
fn underline_may_be_longer() {
    assert_eq!(blocks("Title\n----------\n"), ["section_title"]);
}

#[test]
fn one_character_title_and_underline() {
    assert_eq!(blocks("A\n=\n"), ["section_title"]);
}

#[test]
fn short_underline_under_four_is_text() {
    assert_eq!(blocks("Title\n==\n"), ["paragraph"]);
}

#[test]
fn short_underline_of_four_or_more_is_still_a_title() {
    assert_eq!(blocks("A long title\n====\n"), ["section_title"]);
}

#[test]
fn wide_characters_count_two_columns() {
    // Two CJK characters are four columns wide: a 3-character underline
    // is too short and under 4, so it's text; 4 characters is a title.
    assert_eq!(blocks("日本\n===\n"), ["paragraph"]);
    assert_eq!(blocks("日本\n====\n"), ["section_title"]);
}

#[test]
fn title_followed_directly_by_paragraph() {
    assert_eq!(
        blocks("Title\n=====\nText.\n"),
        ["section_title", "paragraph"]
    );
}

#[test]
fn trailing_spaces_after_underline_are_allowed() {
    assert_eq!(blocks("Title\n=====   \n"), ["section_title"]);
}

#[test]
fn underline_must_be_one_repeated_character() {
    assert_eq!(blocks("Title\n=-=-=\n"), ["paragraph"]);
}

#[test]
fn alphanumerics_are_not_adornment() {
    assert_eq!(blocks("Title\nxxxxx\n"), ["paragraph"]);
}

#[test]
fn indented_underline_is_not_an_underline() {
    // docutils parses this as a definition list (term, indented definition);
    // definition lists belong to the lists follow-on. This task only owns
    // "not a section title".
    assert!(!blocks("Title\n  =====\n").contains(&"section_title"));
}

// Overlined titles.

#[test]
fn overlined_title() {
    assert_eq!(blocks("=====\nTitle\n=====\n"), ["section_title"]);
}

#[test]
fn overlined_title_may_be_inset() {
    assert_eq!(blocks("=========\n  Title\n=========\n"), ["section_title"]);
}

#[test]
fn mismatched_overline_and_underline_is_an_error() {
    // docutils reports an error and swallows the lines: no outline entries.
    assert_eq!(blocks("=====\nTitle\n-----\n"), Vec::<&str>::new());
    assert!(
        parse("=====\nTitle\n-----\n")
            .descendants()
            .any(|n| n.kind() == SyntaxKind::ERROR)
    );
}

#[test]
fn short_mismatched_overline_is_text() {
    assert_eq!(blocks("==\nTitle\n--\n"), ["paragraph"]);
}

#[test]
fn overline_title_without_underline_at_end_of_input_is_an_error() {
    assert_eq!(blocks("=====\nTitle\n"), Vec::<&str>::new());
}

#[test]
fn two_adornment_lines_are_an_error() {
    assert_eq!(blocks("=====\n-----\n"), Vec::<&str>::new());
}

// Transitions.

#[test]
fn transition_between_paragraphs() {
    assert_eq!(
        blocks("One.\n\n----\n\nTwo.\n"),
        ["paragraph", "transition", "paragraph"]
    );
}

#[test]
fn transition_at_end_of_input() {
    assert_eq!(blocks("One.\n\n--------"), ["paragraph", "transition"]);
}

#[test]
fn short_transition_is_text() {
    assert_eq!(
        blocks("One.\n\n---\n\nTwo.\n"),
        ["paragraph", "paragraph", "paragraph"]
    );
}

// Paragraphs.

#[test]
fn paragraph_runs_to_a_blank_line() {
    assert_eq!(blocks("a\nb\nc\n\nd\n"), ["paragraph", "paragraph"]);
}

#[test]
fn adornment_inside_a_paragraph_is_text() {
    assert_eq!(blocks("a\nb\n-----\n"), ["paragraph"]);
}

#[test]
fn whitespace_only_lines_are_blank() {
    assert_eq!(blocks("a\n   \nb\n"), ["paragraph", "paragraph"]);
}

// Tokens.

#[test]
fn adornments_and_trailing_whitespace_are_their_own_tokens() {
    use SyntaxKind::*;
    assert_eq!(
        tokens_of("=====\r\n Title \r\n===== \r\n", SECTION_TITLE),
        [
            (ADORNMENT, "=====".to_owned()),
            (NEWLINE, "\r\n".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (TEXT, "Title".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (NEWLINE, "\r\n".to_owned()),
            (ADORNMENT, "=====".to_owned()),
            (WHITESPACE, " ".to_owned()),
            (NEWLINE, "\r\n".to_owned()),
        ]
    );
}

#[test]
fn transition_holds_its_adornment() {
    use SyntaxKind::*;
    assert_eq!(
        tokens_of("\n~~~~~~\n\n", TRANSITION),
        [(ADORNMENT, "~~~~~~".to_owned()), (NEWLINE, "\n".to_owned())]
    );
}
