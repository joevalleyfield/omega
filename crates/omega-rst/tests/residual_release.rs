//! Slice 5d for rST (`tasks/closed/261219-residual-writer-release.md`, README
//! "The residual", "The writer as a release"): writing with no entry the style
//! and the writer's rules don't predict keeps the meaning.

use std::collections::BTreeMap;
use std::path::PathBuf;

use omega_core::{Embed, Kind};
use omega_roundtrip::{ALL, Format, discover};
use omega_rst::Rst;
use omega_rst::residual::{residual, write};
use omega_style::Config;
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngAlgorithm, TestRng, TestRunner};

type Meaning = Vec<(usize, Kind, BTreeMap<String, String>)>;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn style() -> Config {
    let path = root().join("docs/styles/drafts/community-rst.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn release(source: &str, style: &Config, exotic: bool) -> Result<Option<String>, (String, String)> {
    let Ok(reading) = residual(source, style) else {
        return Ok(None);
    };
    if exotic && gap(&reading.meaning) {
        return Ok(None);
    }
    // Markup docutils reports as an error is kept as the text it was, and
    // rewriting the text around it can make it right, or another error.
    if reading
        .meaning
        .iter()
        .any(|(_, kind, _)| matches!(kind, Kind::Opaque { kind, .. } if kind == "PROBLEMATIC"))
    {
        return Ok(None);
    }
    // A list item with nothing in it: what follows it, indented, is for the
    // reader to say whether it is in the item.
    let meaning = &reading.meaning;
    if meaning.iter().enumerate().any(|(at, (depth, kind, _))| {
        *kind == Kind::ListItem && meaning.get(at + 1).is_none_or(|next| next.0 <= *depth)
    }) {
        return Ok(None);
    }
    // A title with nothing in it.
    let meaning = &reading.meaning;
    if meaning.iter().enumerate().any(|(at, (depth, kind, _))| {
        *kind == Kind::Title && meaning.get(at + 1).is_none_or(|next| next.0 <= *depth)
    }) {
        return Ok(None);
    }
    // A paragraph that holds nothing (only escaped spaces) has no text to
    // write; it is dropped, and the text before and after it join.
    let meaning = &reading.meaning;
    if meaning.iter().enumerate().any(|(at, (depth, kind, _))| {
        *kind == Kind::Paragraph && meaning.get(at + 1).is_none_or(|next| next.0 <= *depth)
    }) {
        return Ok(None);
    }
    let text = write(&reading.meaning, style, &reading.free)
        .map_err(|why| (why.to_string(), String::new()))?;
    // The residual's own reading also has a link by name and a definition as
    // they are written, which may change.
    let mut was = reading.meaning.clone();
    for (_, kind, attrs) in &mut was {
        if matches!(
            kind,
            Kind::Link | Kind::LinkDefinition | Kind::Image | Kind::Paragraph
        ) {
            attrs.remove("raw");
        }
    }
    let again: Meaning = Rst.embed(&text).semantic(&text);
    if again == was {
        return Ok(Some(text));
    }
    let at = was
        .iter()
        .zip(&again)
        .position(|(a, b)| a != b)
        .unwrap_or(0);
    Err((
        format!("node {at}: {:?} became {:?}", was.get(at), again.get(at)),
        text,
    ))
}

/// What the search leaves out, each recorded in the task (open fronts):
/// - a bare address with a bracket, an angle bracket or punctuation at its
///   end, where it ends is for the reader's rules about punctuation to say,
///   and they differ with what is next to it;
/// - a paragraph ending in a colon, before a literal block, that holds an
///   address or more colons.
fn gap(meaning: &Meaning) -> bool {
    // A title of fewer than three characters, whose overline (when it has one)
    // is as short.
    let short_title = meaning.windows(2).any(|w| {
        w[0].1 == Kind::Title
            && w[1].1 == Kind::Text
            && w[1].2.get("value").is_some_and(|v| v.chars().count() < 3)
    });
    // Opaque or math text over several lines with an indented line in it,
    // which is its container's indentation, or the paragraph's, or its own.
    let indented_raw = meaning.iter().any(|(_, kind, attrs)| {
        matches!(kind, Kind::Math | Kind::Opaque { .. })
            && attrs
                .get("raw")
                .or_else(|| attrs.get("source"))
                .is_some_and(|r| r.contains("\n "))
    });
    short_title
        || indented_raw
        || meaning.iter().any(|(_, kind, attrs)| {
            *kind == Kind::Link
                && attrs.get("target").is_some_and(|t| {
                    t.contains(['[', ']', '<', '>'])
                        || t.ends_with(|c: char| c.is_ascii_punctuation())
                })
        })
        || meaning.windows(2).any(|w| {
            w[1].1 == Kind::CodeBlock
                && w[0].1 == Kind::Text
                && w[0].2.get("value").is_some_and(|v| v.ends_with(':'))
        })
        || meaning
            .iter()
            .zip(meaning.iter().skip(1))
            .any(|(a, b)| a.1 == Kind::Link && b.1 == Kind::CodeBlock)
}

/// Every rST document of the corpus and the project is written with no
/// entry and reads as the meaning it had.
#[test]
fn corpus_and_dogfood_keep_their_meaning_with_no_entry() {
    let style = style();
    let mut kept = 0;
    for d in discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == Format::Rst)
    {
        let source = std::fs::read_to_string(root().join(&d.path)).unwrap();
        match release(&source, &style, false) {
            Ok(Some(_)) => kept += 1,
            Ok(None) => {}
            Err((why, _)) => panic!("{}: {why}", d.path.display()),
        }
    }
    assert!(kept >= 15, "only {kept} documents were checked");
}

fn pieces() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => Just("a".to_owned()),
        2 => Just(" ".to_owned()),
        2 => Just("\n".to_owned()),
        1 => Just("1".to_owned()),
        6 => prop::sample::select(vec![
            "*", "**", "_", "__", "`", "``", "|", ":", "::", "\\", "\\ ", ".. ", "- ", "* ", "+ ",
            "1. ", "(a) ", "a) ", "#. ", ">", ">>> ", "<", "[", "]", "#", "=", "====", "----",
            "~~~~", ".", ")", "(", "\n\n", "  ", "    ", ":a: b", ":role:`x`", "`a`_", "`a <b>`__",
            "a_", "[1]_", "|a|", "http://x.y", "*a*", "**b**", "``c``", "x::", ":math:`x`",
            "_x: y", "\\*", "\\\n",
        ])
        .prop_map(str::to_owned),
    ];
    prop::collection::vec(piece, 1..14).prop_map(|p| p.concat())
}

/// Whatever the text, if it is written with no entry it means the same. The
/// seed is fixed, so that a failure is the same one on every run; a search
/// with other seeds is `OMEGA_RELEASE_CASES=N`, which draws its own.
#[test]
fn any_text_keeps_its_meaning_with_no_entry() {
    let style = style();
    let (cases, rng) = match std::env::var("OMEGA_RELEASE_CASES") {
        Ok(n) => (
            n.parse().unwrap(),
            TestRng::from_seed(RngAlgorithm::ChaCha, &clock_seed()),
        ),
        Err(_) => (20_000, TestRng::from_seed(RngAlgorithm::ChaCha, &[7; 32])),
    };
    let config = ProptestConfig {
        cases,
        max_global_rejects: 1_000_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let mut runner = TestRunner::new_with_rng(config, rng);
    let result = runner.run(&pieces(), |source| {
        if let Err((why, text)) = release(&source, &style, true) {
            prop_assert!(false, "{source:?} -> {text:?}: {why}");
        }
        Ok(())
    });
    if let Err(failure) = result {
        panic!("{failure}");
    }
}

/// A seed from the clock, for a search over more than the fixed one.
fn clock_seed() -> [u8; 32] {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let mut seed = [0u8; 32];
    for (i, b) in seed.iter_mut().enumerate() {
        *b = (nanos >> ((i % 16) * 8)) as u8 ^ (i as u8).wrapping_mul(31);
    }
    seed
}

/// Each construct that needs an escape, in a place it matters, as its own
/// document; what is written is the escaped form.
#[test]
fn what_needs_escaping_is_escaped() {
    let style = style();
    let cases: &[(&str, &str)] = &[
        // text that would be read as inline markup
        ("a \\* b \\*c\\* d\n", "a * b \\*c\\* d\n"),
        (
            "snake\\_case and \\_x\\_ and word\\_\n",
            "snake_case and _x\\_ and word\\_\n",
        ),
        (
            "a \\`b\\` and \\|c\\| and a|b\n",
            "a \\`b\\` and \\|c\\| and a|b\n",
        ),
        ("\\*\\*a\n", "\\**a\n"),
        ("a\\\\b\n", "a\\\\b\n"),
        (
            "see \\http://x.y and a\\@b.c\n",
            "see \\http://x.y and a\\@b.c\n",
        ),
        ("\\:math:\\`x\\`\n", "\\:math:\\`x\\`\n"),
        ("x\\::\n", "x:\\:\n"),
        // text that would be read as the start of a block
        ("\\- a\n\n\\* b\n\n\\+ c\n", "\\- a\n\n\\* b\n\n\\+ c\n"),
        (
            "\\.. a\n\n\\:a: b\n\n\\>>> c\n\n\\| d\n",
            "\\.. a\n\n\\:a: b\n\n\\>>> c\n\n\\| d\n",
        ),
        (
            "1\\. a\n\n\\(a) b\n\n#\\. c\n",
            "1\\. a\n\n\\(a) b\n\n#\\. c\n",
        ),
        ("a\n\\-\\-\\-\\-\n", "a\n\\----\n"),
        // spaces at the start of a line, and next to markup
        ("a\n\\  b\n", "a\n\\  b\n"),
        ("*a*\\ b and c\\ *d*\n", "*a*\\ b and c\\ *d*\n"),
    ];
    for (source, written) in cases {
        let released = release(source, &style, false);
        match released {
            Ok(Some(text)) => assert_eq!(&text, written, "{source:?}"),
            Ok(None) => panic!("{source:?} is refused"),
            Err((why, text)) => panic!("{source:?}: {why}; wrote {text:?}"),
        }
    }
}
