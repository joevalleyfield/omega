//! Inline markup, following docutils 0.23's `Inliner`. Every expected
//! inline outline below came from docutils first, through
//! `tools/rst_oracle.py`'s docutils side, which makes every role opaque and
//! applies omega-rst's recorded deviations (see the oracle's patches).
//!
//! Entries are `block depth kind raw`: the outline index of the text
//! element, the nesting depth, docutils' element name, and the source text
//! with whitespace runs collapsed.

use omega_rst::{SyntaxKind, inline_outline, parse};

fn inlines(source: &str) -> Vec<String> {
    let tree = parse(source);
    assert_eq!(tree.to_string(), source, "lossless");
    inline_outline(&tree)
        .into_iter()
        .map(|e| {
            let raw = e.raw.split_whitespace().collect::<Vec<_>>().join(" ");
            format!("{} {} {} {}", e.block, e.depth, e.kind, raw)
        })
        .collect()
}

macro_rules! inline_test {
    ($name:ident, $source:expr, [$($entry:expr),* $(,)?]) => {
        #[test]
        fn $name() {
            let expected: Vec<String> = vec![$($entry.to_owned()),*];
            assert_eq!(inlines($source), expected);
        }
    };
}

// Emphasis, strong, literals.
inline_test!(emphasis, "a *b* c\n", ["0 0 emphasis *b*"]);
inline_test!(strong, "a **b** c\n", ["0 0 strong **b**"]);
inline_test!(inline_literal, "a ``b`` c\n", ["0 0 literal ``b``"]);
inline_test!(
    emphasis_spanning_lines,
    "a *b\nc* d\n",
    ["0 0 emphasis *b c*"]
);
inline_test!(emphasis_needs_word_start, "a*b*\n", []);
inline_test!(emphasis_end_needs_word_end, "*a*b\n", ["0 0 problematic *"]);
inline_test!(emphasis_before_space_is_text, "a * b * c\n", []);
inline_test!(
    unclosed_emphasis_is_problematic,
    "a *b c\n",
    ["0 0 problematic *"]
);
inline_test!(
    emphasis_closed_after_space_is_problematic,
    "*a *\n",
    ["0 0 problematic *"]
);
inline_test!(quoted_star_is_text, "'*' and \"*\" and (*) and [*]\n", []);
inline_test!(
    brackets_around_emphasis,
    "(*a*) [*b*] {*c*}\n",
    ["0 0 emphasis *a*", "0 0 emphasis *b*", "0 0 emphasis *c*"]
);
inline_test!(escaped_star, "\\*a*\n", []);
inline_test!(escaped_end_star, "*a\\*\n", ["0 0 problematic *"]);
inline_test!(star_inside_emphasis, "*a*b*\n", ["0 0 emphasis *a*b*"]);
inline_test!(triple_star, "***a***\n", ["0 0 strong ***a***"]);
inline_test!(
    literal_keeps_backslash,
    "``a\\``\n",
    ["0 0 literal ``a\\``"]
);
inline_test!(
    literal_with_backquote,
    "`` `a` ``\n",
    ["0 0 interpreted `a`"]
);
inline_test!(
    empty_literal_is_problematic,
    "a ```` b\n",
    ["0 0 problematic ``"]
);
inline_test!(emphasis_after_delimiter, "a-*b*-c\n", ["0 0 emphasis *b*"]);
inline_test!(
    emphasis_before_closing_delimiter,
    "*a*. *b*, *c*;\n",
    ["0 0 emphasis *a*", "0 0 emphasis *b*", "0 0 emphasis *c*"]
);
inline_test!(
    emphasis_after_opener_quote,
    "\u{201c}*a*\u{201d}\n",
    ["0 0 emphasis *a*"]
);
inline_test!(
    emphasis_followed_by_letter_is_problematic,
    "*a*x and more\n",
    ["0 0 problematic *"]
);
inline_test!(
    strong_unclosed_is_problematic,
    "**a\n",
    ["0 0 problematic **"]
);
inline_test!(star_at_end_is_text, "a *\n", []);

// Interpreted text and roles.
inline_test!(interpreted, "a `b` c\n", ["0 0 interpreted `b`"]);
inline_test!(role_prefix, "a :r:`b` c\n", ["0 0 interpreted :r:`b`"]);
inline_test!(role_suffix, "a `b`:r: c\n", ["0 0 interpreted `b`:r:"]);
inline_test!(
    role_with_colons,
    ":py:func:`f`\n",
    ["0 0 interpreted :py:func:`f`"]
);
inline_test!(
    both_roles_is_problematic,
    ":a:`b`:c:\n",
    ["0 0 problematic :a:`b`:c:"]
);
inline_test!(
    role_and_reference_is_problematic,
    ":a:`b`_\n",
    ["0 0 problematic :a:`b`_"]
);
inline_test!(
    unclosed_interpreted_is_problematic,
    "a `b\n",
    ["0 0 problematic `"]
);
inline_test!(
    interpreted_spanning_lines,
    "`a\nb`\n",
    ["0 0 interpreted `a b`"]
);
inline_test!(backquote_before_space_is_text, "a ` b\n", []);
inline_test!(role_without_backquote_is_text, ":r: x\n", []);
inline_test!(
    escaped_space_before_closing_backquote,
    "`a\\ `\n",
    ["0 0 interpreted `a\\ `"]
);
inline_test!(
    interpreted_end_after_escape_is_text,
    "`a\\`\n",
    ["0 0 problematic `"]
);

// Hyperlink references.
inline_test!(
    simple_reference,
    "see name_ here\n",
    ["0 0 reference name_"]
);
inline_test!(
    simple_anonymous_reference,
    "see name__ here\n",
    ["0 0 reference name__"]
);
inline_test!(
    simple_reference_with_internal_punctuation,
    "see a.b-c_d+e:f_\n",
    ["0 0 reference a.b-c_d+e:f_"]
);
inline_test!(simple_reference_needs_suffix, "see name_x\n", []);
inline_test!(
    phrase_reference,
    "see `a phrase`_ here\n",
    ["0 0 reference `a phrase`_"]
);
inline_test!(
    anonymous_phrase_reference,
    "see `a phrase`__ here\n",
    ["0 0 reference `a phrase`__"]
);
inline_test!(
    embedded_uri,
    "see `text <http://a.org>`_\n",
    [
        "0 0 reference `text <http://a.org>`_",
        "0 0 target <http://a.org>"
    ]
);
inline_test!(
    embedded_uri_anonymous,
    "see `text <http://a.org>`__\n",
    ["0 0 reference `text <http://a.org>`__"]
);
inline_test!(
    embedded_alias,
    "see `text <name_>`_\n",
    ["0 0 reference `text <name_>`_", "0 0 target <name_>"]
);
inline_test!(
    embedded_uri_only,
    "see `<http://a.org>`_\n",
    [
        "0 0 reference `<http://a.org>`_",
        "0 0 target <http://a.org>"
    ]
);
inline_test!(
    embedded_uri_on_next_line,
    "see `text\n<http://a.org>`_\n",
    [
        "0 0 reference `text <http://a.org>`_",
        "0 0 target <http://a.org>"
    ]
);
inline_test!(
    angle_brackets_mid_text_are_not_embedded,
    "see `a <b> c`_\n",
    ["0 0 reference `a <b> c`_"]
);
inline_test!(
    escaped_angle_bracket,
    "see `a \\<b>`_\n",
    ["0 0 reference `a \\<b>`_"]
);
inline_test!(reference_after_emphasis, "*a*b_\n", ["0 0 problematic *"]);

// Targets and substitutions.
inline_test!(inline_target, "a _`b c` d\n", ["0 0 target _`b c`"]);
inline_test!(
    substitution_reference,
    "a |b| c\n",
    ["0 0 substitution_reference |b|"]
);
inline_test!(
    substitution_as_reference,
    "a |b|_ c\n",
    ["0 0 reference |b|_", "0 1 substitution_reference |b|_"]
);
inline_test!(
    substitution_as_anonymous_reference,
    "a |b|__ c\n",
    ["0 0 reference |b|__", "0 1 substitution_reference |b|__"]
);
inline_test!(double_bar_is_text, "a || b\n", []);
inline_test!(
    unclosed_substitution_is_problematic,
    "a |b c\n",
    ["0 0 problematic |"]
);

// Footnote and citation references.
inline_test!(
    footnote_reference,
    "a [1]_ b\n",
    ["0 0 footnote_reference [1]_"]
);
inline_test!(
    auto_footnote_reference,
    "a [#]_ b [#x]_\n",
    [
        "0 0 footnote_reference [#]_",
        "0 0 footnote_reference [#x]_"
    ]
);
inline_test!(
    symbol_footnote_reference,
    "a [*]_ b\n",
    ["0 0 footnote_reference [*]_"]
);
inline_test!(
    citation_reference,
    "a [CIT2002]_ b\n",
    ["0 0 citation_reference [CIT2002]_"]
);
inline_test!(footnote_reference_needs_underscore, "a [1] b\n", []);
inline_test!(footnote_reference_mid_word, "a[1]_\n", []);

// Standalone hyperlinks.
inline_test!(
    standalone_uri,
    "see http://a.org/b?c=d#e here\n",
    ["0 0 reference http://a.org/b?c=d#e"]
);
inline_test!(
    standalone_uri_trailing_period,
    "see http://a.org.\n",
    ["0 0 reference http://a.org"]
);
inline_test!(
    standalone_uri_in_angle_brackets,
    "see <http://a.org> here\n",
    ["0 0 reference http://a.org"]
);
inline_test!(
    standalone_uri_in_parentheses,
    "(http://a.org)\n",
    ["0 0 reference http://a.org"]
);
inline_test!(
    standalone_email,
    "mail a.b@c.org now\n",
    ["0 0 reference a.b@c.org"]
);
inline_test!(
    mailto_uri,
    "mailto:a@b.org\n",
    ["0 0 reference mailto:a@b.org"]
);
inline_test!(unregistered_scheme_is_text, "foo:bar and baz\n", []);
inline_test!(
    unregistered_scheme_then_uri_deviation,
    "note:this and http://a.org\n",
    ["0 0 reference http://a.org"]
);
inline_test!(uri_needs_word_start, "xhttp://a.org\n", []);
inline_test!(
    uri_only_scheme_and_slashes,
    "see http://\n",
    ["0 0 reference http://"]
);
inline_test!(
    uri_after_inline_construct,
    "*a* http://b.org\n",
    ["0 0 emphasis *a*", "0 0 reference http://b.org"]
);
inline_test!(
    escaped_uri_characters,
    "http://a.org/b\\_c\n",
    ["0 0 reference http://a.org/b\\_c"]
);
inline_test!(email_with_plus, "a+b@c.org\n", ["0 0 reference a+b@c.org"]);
inline_test!(email_needs_host, "a@ b\n", []);

// Text elements.
inline_test!(
    inline_in_section_title,
    "A *b* title\n============\n",
    ["0 0 emphasis *b*"]
);
inline_test!(
    inline_in_term_and_classifier,
    "*t* : ``c``\n   def\n",
    ["2 0 emphasis *t*", "3 0 literal ``c``"]
);
inline_test!(
    classifier_inside_emphasis_is_not_split,
    "*a : b*\n   def\n",
    ["2 0 emphasis *a : b*"]
);
inline_test!(inline_in_field_name, ":*a*: b\n", ["2 0 emphasis *a*"]);
inline_test!(
    inline_in_attribution,
    "   q\n\n   -- *A* B\n",
    ["2 0 emphasis *A*"]
);
inline_test!(
    inline_in_line_block,
    "| *a*\n|   b_\n",
    ["1 0 emphasis *a*", "3 0 reference b_"]
);
inline_test!(
    inline_in_footnote_body,
    ".. [1] *a*\n",
    ["2 0 emphasis *a*"]
);
inline_test!(
    inline_before_literal_marker,
    "*a*::\n\n   lit\n",
    ["0 0 emphasis *a*"]
);
inline_test!(
    inline_before_partial_literal_marker,
    "see `b`_ ::\n\n   lit\n",
    ["0 0 reference `b`_"]
);
inline_test!(
    inline_in_nested_paragraph,
    "- *a*\n\n  > b_\n",
    ["2 0 emphasis *a*", "3 0 reference b_"]
);

// Tokens.

fn tokens(source: &str, kind: SyntaxKind) -> Vec<(SyntaxKind, String)> {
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

fn s(text: &str) -> String {
    text.to_owned()
}

#[test]
fn interpreted_text_tokens() {
    use SyntaxKind::*;
    assert_eq!(
        tokens("a :py:func:`f x` b\n", INTERPRETED_TEXT),
        [
            (ROLE, s(":py:func:")),
            (INLINE_MARKER, s("`")),
            (TEXT, s("f x")),
            (INLINE_MARKER, s("`")),
        ]
    );
}

#[test]
fn embedded_target_tokens() {
    use SyntaxKind::*;
    assert_eq!(
        tokens("`a <http://b.org>`_\n", REFERENCE),
        [
            (INLINE_MARKER, s("`")),
            (TEXT, s("a")),
            (WHITESPACE, s(" ")),
            (INLINE_MARKER, s("<")),
            (TEXT, s("http://b.org")),
            (INLINE_MARKER, s(">")),
            (INLINE_MARKER, s("`")),
            (INLINE_MARKER, s("_")),
        ]
    );
}

#[test]
fn emphasis_across_lines_keeps_indentation_as_whitespace() {
    use SyntaxKind::*;
    assert_eq!(
        tokens("   *a\n   b*\n", EMPHASIS),
        [
            (INLINE_MARKER, s("*")),
            (TEXT, s("a")),
            (NEWLINE, s("\n")),
            (WHITESPACE, s("   ")),
            (TEXT, s("b")),
            (INLINE_MARKER, s("*")),
        ]
    );
}

#[test]
fn substitution_reference_inside_reference() {
    use SyntaxKind::*;
    assert_eq!(
        tokens("|x|__\n", REFERENCE),
        [
            (INLINE_MARKER, s("|")),
            (TEXT, s("x")),
            (INLINE_MARKER, s("|")),
            (INLINE_MARKER, s("__")),
        ]
    );
}

#[test]
fn footnote_reference_tokens() {
    use SyntaxKind::*;
    assert_eq!(
        tokens("a [#x]_\n", FOOTNOTE_REFERENCE),
        [
            (INLINE_MARKER, s("[")),
            (TEXT, s("#x")),
            (INLINE_MARKER, s("]_")),
        ]
    );
}
