//! Losslessness: every input comes back byte for byte, and every byte is in
//! exactly one token.

use std::path::{Path, PathBuf};

use omega_roundtrip::{ALL, Format, discover, run};
use omega_rst::{Rst, SyntaxKind, parse};
use proptest::prelude::*;

fn token_text_concat(source: &str) -> String {
    parse(source)
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .map(|t| t.text().to_owned())
        .collect()
}

proptest! {
    #[test]
    fn any_string_round_trips(source in any::<String>()) {
        prop_assert_eq!(parse(&source).to_string(), source);
    }

    /// Strings built from the characters that matter to line splitting and
    /// indentation, so the interesting cases come up often.
    #[test]
    fn line_and_indent_heavy_strings_round_trip(source in "[ \t\r\na*:.-]{0,40}") {
        prop_assert_eq!(parse(&source).to_string(), source.clone());
        prop_assert_eq!(token_text_concat(&source), source);
    }

    /// Strings built from every character that starts or shapes a construct
    /// (bullets, enumerators, field and option markers, bars, prompts,
    /// explicit markup, adornments, quotes), so every block parser runs on
    /// malformed and boundary input.
    #[test]
    fn markup_heavy_strings_round_trip(source in "[ \t\na1iI#|>*:.\\-+=_`()\\[\\]/,<]{0,60}") {
        prop_assert_eq!(parse(&source).to_string(), source.clone());
        prop_assert_eq!(token_text_concat(&source), source);
    }

    /// Strings built from inline-markup characters (start- and end-strings,
    /// roles, references, URIs, escapes) and a few letters, so the inline
    /// parser's matchers run on near-misses as well as hits.
    #[test]
    fn inline_heavy_strings_round_trip(source in "[ \na-c*`_|\\[\\]<>:/@.#\\\\-]{0,60}") {
        prop_assert_eq!(parse(&source).to_string(), source.clone());
        prop_assert_eq!(token_text_concat(&source), source);
    }

    #[test]
    fn no_empty_tokens(source in "[ \t\r\nab]{0,40}") {
        for token in parse(&source).descendants_with_tokens().filter_map(|e| e.into_token()) {
            prop_assert!(!token.text().is_empty(), "empty {:?}", token.kind());
        }
    }
}

#[test]
fn every_rst_corpus_document_is_exact() {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let docs = discover(&root, ALL).unwrap();
    let report = run(&Rst, &root, &docs).unwrap();
    let rst = docs.iter().filter(|d| d.format == Format::Rst).count();
    assert!(rst >= 14);
    assert_eq!(report.exact(), rst, "{report}");
}

#[test]
fn crlf_is_one_newline_token() {
    let kinds: Vec<_> = parse("a\r\nb")
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .map(|t| (t.kind(), t.text().to_owned()))
        .collect();
    assert_eq!(
        kinds,
        [
            (SyntaxKind::TEXT, "a".to_owned()),
            (SyntaxKind::NEWLINE, "\r\n".to_owned()),
            (SyntaxKind::TEXT, "b".to_owned()),
        ]
    );
}
