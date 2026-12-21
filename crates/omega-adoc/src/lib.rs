//! AsciiDoc embedding into Ω. Stage 0: a lossless CST, its print-back, and
//! a first semantic tree.
//!
//! Block structure comes from `asciidoc-parser` (decision record:
//! `tasks/closed/261218-choose-asciidoc-parser.md`), unmodified for now, behind
//! an Ω-side [pass](pass) that holds what the crate's own preprocessing
//! would rewrite outside the text it parses: the byte order mark, the
//! preprocessor directive lines (`include::`, `ifdef::`, `ifndef::`,
//! `ifeval::`, `endif::`), and the original line endings. The crate's
//! block spans are mapped back to the original bytes through the pass's line
//! table, directive lines become `DIRECTIVE` nodes (opaque: Ω never
//! evaluates a condition or expands an include, and the crate parses every
//! branch), and every byte no node claims is filled in with generic per-line
//! tokens, as in `omega-rst`: leading `WHITESPACE`, `TEXT`, trailing
//! `WHITESPACE` and `NEWLINE`, and `BLANK_LINE` nodes. So
//! `parse(s).to_string() == s` for every input, whatever the crate reports;
//! where its tree can't be taken as it is, [`parse_with_repairs`] says how.
//!
//! The semantic tree (`omega sem`) is read off the CST by [`Adoc`]'s
//! `omega_core::Embed` implementation (`embed.rs`,
//! `tasks/closed/261220-omega-adoc-sem.md`), conservatively: what it can't
//! map faithfully to Ω's node kinds is opaque.
//!
//! What stage 0 does not do (`tasks/closed/261220-omega-adoc-stage-0.md`):
//! inline structure (paragraph text is one `TEXT` token per line), marks for
//! delimiter lines, list markers, attribute lines, block titles and
//! description-list terms (they are gap text inside their block), and
//! two-line headings (the crate reads them as a paragraph until Ω's fork
//! carries the setext patch; the semantic tree holds the text from the first
//! one on as one opaque node).

mod embed;
mod pass;
mod tree;

pub use embed::TWO_LINE_HEADING;
pub use tree::Repair;

use asciidoc_parser::Parser;
use omega_roundtrip::{Format, RoundTrip};

use tree::Node;

macro_rules! syntax_kinds {
    ($($(#[$meta:meta])* $kind:ident,)*) => {
        /// Node and token kinds. Every byte of the source belongs to exactly
        /// one token; no token is empty.
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u16)]
        pub enum SyntaxKind {
            $($(#[$meta])* $kind,)*
        }

        impl SyntaxKind {
            /// Every kind, in discriminant order.
            const ALL: &'static [Self] = &[$(Self::$kind,)*];
        }
    };
}

syntax_kinds! {
// Tokens.
/// Text with no more specific token: a line's content between its leading
/// and trailing whitespace, or the part of it outside a child node.
TEXT,
/// Spaces and tabs, exact bytes: a line's leading or trailing whitespace.
WHITESPACE,
/// One line ending: `\n` or `\r\n`. A lone `\r` is text, as in Asciidoctor.
NEWLINE,
/// A UTF-8 byte order mark at the start of the file.
BOM,

// Nodes.
/// A whitespace-only or empty line between the blocks of a container.
BLANK_LINE,
/// A preprocessor directive line, whole: `include::`, `ifdef::`,
/// `ifndef::`, `ifeval::` or `endif::` (escaped with `\` or not). Opaque:
/// Ω never evaluates or expands it, and the blocks around it are read with
/// every branch present. It sits in the innermost block whose lines
/// surround it, so a directive between two lines of a paragraph is a child
/// of the paragraph.
DIRECTIVE,
/// The document header: title, author and revision lines, attribute
/// entries.
HEADER,
/// The blocks before the first section of a document with a header.
PREAMBLE,
/// A section: its title line and its blocks. Nested by level.
SECTION,
/// `[discrete]` heading: a title that is not a section.
DISCRETE_HEADING,
PARAGRAPH,
/// A bullet, numbered, description or callout list.
LIST,
/// A list item: its marker and text (as tokens) and attached blocks.
LIST_ITEM,
/// `----` (or `[source]`) verbatim block.
LISTING_BLOCK,
/// `....` or indented verbatim block.
LITERAL_BLOCK,
/// `++++` passthrough block.
PASS_BLOCK,
/// `////` comment block.
COMMENT_BLOCK,
/// `[stem]` block.
STEM_BLOCK,
/// `====` example block.
EXAMPLE_BLOCK,
/// `****` sidebar block.
SIDEBAR_BLOCK,
/// `--` open block.
OPEN_BLOCK,
/// `____` quote block, or a `[quote]` paragraph.
QUOTE_BLOCK,
/// `[verse]` block.
VERSE_BLOCK,
/// `NOTE:` paragraph or `[NOTE]` block, and the other admonitions.
ADMONITION,
/// `|===` table, whole: cells are not nodes at stage 0.
TABLE,
/// `image::`, `video::` or `audio::` block macro.
MEDIA_BLOCK,
/// `'''`.
THEMATIC_BREAK,
/// `<<<`.
PAGE_BREAK,
/// `toc::[]`.
TOC,
/// `:name: value` outside the header.
ATTRIBUTE_ENTRY,
/// A block whose context stage 0 has no kind for.
BLOCK,
DOCUMENT,
}

/// `rowan` language tag for AsciiDoc trees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdocLanguage {}

impl rowan::Language for AdocLanguage {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: rowan::SyntaxKind) -> SyntaxKind {
        SyntaxKind::ALL[usize::from(raw.0)]
    }

    fn kind_to_raw(kind: SyntaxKind) -> rowan::SyntaxKind {
        rowan::SyntaxKind(kind as u16)
    }
}

pub type SyntaxNode = rowan::SyntaxNode<AdocLanguage>;
pub type SyntaxToken = rowan::SyntaxToken<AdocLanguage>;

fn raw(kind: SyntaxKind) -> rowan::SyntaxKind {
    <AdocLanguage as rowan::Language>::kind_to_raw(kind)
}

/// Parse `source` into a lossless CST: `parse(s).to_string() == s` for every
/// input.
pub fn parse(source: &str) -> SyntaxNode {
    parse_with_repairs(source).0
}

/// [`parse`], with every place the crate's tree was not taken as it was.
/// An empty list means each block the crate reported is a node, at the
/// bytes it reported.
pub fn parse_with_repairs(source: &str) -> (SyntaxNode, Vec<Repair>) {
    let bom = if source.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let lines = pass::lines(source, bom);
    let directive = |line: &pass::Line| pass::is_directive(line.content(source));
    let pass = pass::Pass::new(source, &lines, directive);

    let mut repairs = Vec::new();
    // A panic in the crate leaves the file with no block structure, still
    // byte for byte, rather than taking the caller down with it.
    let read = std::panic::catch_unwind(|| {
        let mut repairs = Vec::new();
        let doc = Parser::default().parse(&pass.text);
        let children = if pass.text.starts_with(doc.span().data()) {
            tree::nodes(&doc, &pass, &mut repairs)
        } else {
            repairs.push(Repair::Unanchored {
                context: "document".to_owned(),
            });
            Vec::new()
        };
        (children, repairs)
    });
    let children = match read {
        Ok((children, found)) => {
            repairs = found;
            children
        }
        Err(_) => {
            repairs.push(Repair::Panicked);
            Vec::new()
        }
    };
    let mut root = Node {
        kind: SyntaxKind::DOCUMENT,
        range: 0..source.len(),
        children,
    };
    tree::repair(&mut root, &mut repairs);
    for line in lines.iter().filter(|line| directive(line)) {
        tree::place(&mut root, SyntaxKind::DIRECTIVE, line.start..line.end);
    }
    let green = tree::build(source, &lines, &root);
    (SyntaxNode::new_root(green), repairs)
}

/// The AsciiDoc front end as a round-trip harness adapter.
#[derive(Debug, Default, Clone, Copy)]
pub struct Adoc;

impl RoundTrip for Adoc {
    fn name(&self) -> &str {
        "adoc"
    }

    fn handles(&self, format: Format) -> bool {
        format == Format::AsciiDoc
    }

    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        Ok(parse(source).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nodes of `source`'s tree as `KIND@range` lines, indented by
    /// depth, without blank lines and tokens.
    fn outline(source: &str) -> String {
        let tree = parse(source);
        assert_eq!(tree.to_string(), source);
        let mut out = String::new();
        for node in tree.descendants() {
            if node.kind() != SyntaxKind::BLANK_LINE {
                let depth = node.ancestors().count() - 1;
                out.push_str(&format!("{}{:?}\n", "  ".repeat(depth), node));
            }
        }
        out
    }

    fn tokens(source: &str) -> Vec<(SyntaxKind, String)> {
        parse(source)
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .map(|t| (t.kind(), t.text().to_owned()))
            .collect()
    }

    #[test]
    fn empty_and_tiny_inputs() {
        for source in [
            "",
            "\n",
            "\u{feff}",
            "\u{feff}\n",
            "a",
            "\r",
            "\r\n",
            "=",
            "----",
        ] {
            assert_eq!(parse(source).to_string(), source, "{source:?}");
        }
    }

    #[test]
    fn a_block_owns_its_last_line_ending() {
        assert_eq!(
            outline("= T\n\npara\ngraph\n\n* a\n"),
            "DOCUMENT@0..21\n  HEADER@0..4\n  PARAGRAPH@5..16\n  LIST@17..21\n    LIST_ITEM@17..21\n      PARAGRAPH@19..21\n"
        );
    }

    #[test]
    fn byte_order_mark_is_a_token_and_the_header_follows_it() {
        let source = "\u{feff}= Title\n\ntext\n";
        assert_eq!(tokens(source)[0], (SyntaxKind::BOM, "\u{feff}".to_owned()));
        assert_eq!(
            outline(source),
            "DOCUMENT@0..17\n  HEADER@3..11\n  PARAGRAPH@12..17\n"
        );
    }

    #[test]
    fn crlf_endings_are_whole_tokens_and_change_no_node() {
        let lf = "= T\n\n== S\n\npara\ngraph\n\n----\ncode\n----\n";
        let crlf = lf.replace('\n', "\r\n");
        let kinds = |s: &str| parse(s).descendants().map(|n| n.kind()).collect::<Vec<_>>();
        assert_eq!(kinds(lf), kinds(&crlf));
        let newlines: Vec<_> = tokens(&crlf)
            .into_iter()
            .filter(|(k, _)| *k == SyntaxKind::NEWLINE)
            .map(|(_, t)| t)
            .collect();
        assert_eq!(newlines.len(), 10);
        assert!(newlines.iter().all(|t| t == "\r\n"), "{newlines:?}");
    }

    #[test]
    fn a_lone_carriage_return_is_text() {
        assert_eq!(
            tokens("a\rb\n"),
            [
                (SyntaxKind::TEXT, "a\rb".to_owned()),
                (SyntaxKind::NEWLINE, "\n".to_owned())
            ]
        );
    }

    /// A directive between two lines of a block is inside it; one after a
    /// block's last line is after the block.
    #[test]
    fn directive_lines_sit_in_the_innermost_block_around_them() {
        let source = "\
include::a.adoc[]

one
ifdef::x[]
two
endif::[]

----
code
include::b.rs[]
----

\\ifndef::y[]
";
        assert_eq!(
            outline(source),
            "\
DOCUMENT@0..94
  DIRECTIVE@0..18
  PARAGRAPH@19..38
    DIRECTIVE@23..34
  DIRECTIVE@38..48
  LISTING_BLOCK@49..80
    DIRECTIVE@59..75
  DIRECTIVE@81..94
"
        );
    }

    #[test]
    fn every_branch_of_a_conditional_is_read() {
        // The crate alone would keep one branch; Ω reads both, and the two
        // paragraphs become one around the directive lines.
        let source = "ifdef::a[]\nA\nendif::[]\nifndef::a[]\nB\nendif::[]\n";
        assert_eq!(
            outline(source),
            "\
DOCUMENT@0..47
  DIRECTIVE@0..11
  PARAGRAPH@11..37
    DIRECTIVE@13..23
    DIRECTIVE@23..35
  DIRECTIVE@37..47
"
        );
    }

    /// Pins the unmodified crate's reading of a two-line heading: a
    /// paragraph, and an underline of four or more `-` opens a listing block.
    /// Ω's fork (`docs/upstream/asciidoc-parser/01-setext-headings/`) reads a
    /// section; when it lands, this test changes with it.
    #[test]
    fn two_line_heading_is_not_a_section_until_the_fork() {
        assert_eq!(
            outline("Name\n----\ntext\n"),
            "DOCUMENT@0..15\n  PARAGRAPH@0..5\n  LISTING_BLOCK@5..15\n"
        );
    }

    #[test]
    fn kinds_round_trip_through_rowan() {
        for &kind in SyntaxKind::ALL {
            let raw = <AdocLanguage as rowan::Language>::kind_to_raw(kind);
            assert_eq!(<AdocLanguage as rowan::Language>::kind_from_raw(raw), kind);
        }
    }
}
