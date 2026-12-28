//! Slice 5d (`tasks/closed/261219-residual-writer-release.md`, README "The
//! residual", "The writer as a release"): writing with no entry at all keeps
//! the meaning. The residual of a document says how the source departs from
//! the style and from the writer's rules; dropping it (a release of what it
//! holds) must leave a document that reads as the same meaning, the writer
//! escaping what needs escaping.

use std::collections::BTreeMap;
use std::path::PathBuf;

use omega_core::{Embed, Kind};
use omega_md::residual::{residual, write};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{ALL, Format, discover};
use omega_style::Config;
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngAlgorithm, TestRng, TestRunner};

type Meaning = Vec<(usize, Kind, BTreeMap<String, String>)>;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn style() -> Config {
    let path = root().join("docs/styles/drafts/community-commonmark.toml");
    Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The meaning with the line endings of opaque text made `\n`, and the last
/// one left off: a line ending is trivia the release lets go of (a document
/// with none at its end gains one), and an opaque node holds its text with
/// whichever endings it was written with.
fn plain(meaning: &Meaning) -> Meaning {
    meaning
        .iter()
        .map(|(depth, kind, attrs)| {
            let mut attrs = attrs.clone();
            if let Some(raw) = attrs.get_mut("raw") {
                let lf = raw.replace("\r\n", "\n");
                *raw = lf.strip_suffix('\n').unwrap_or(&lf).to_owned();
            }
            (*depth, kind.clone(), attrs)
        })
        .collect()
}

/// A node the writer can't be checked on, because of what its text holds.
/// First, an HTML block that starts as a comment (or a processing instruction, or
/// `<script`, `<style`, `<pre`, `<textarea`) and never ends: it runs to the
/// end of its container, blank lines included, so the blank line the writer
/// puts between it and a block after it becomes part of its text. Recorded in
/// the task.
fn unclosed((_, kind, attrs): &(usize, Kind, BTreeMap<String, String>)) -> bool {
    let Kind::Opaque { kind: name, .. } = kind else {
        return false;
    };
    let raw = attrs
        .get("raw")
        .map_or("", String::as_str)
        .to_ascii_lowercase();
    // An opaque heading over several lines holds its lines as they were
    // written, a container's indentation or a lazy line's lack of it among
    // them, which no other prefix reproduces.
    (*name == "HEADING" && raw.trim_end().contains('\n'))
        || *name == "HTML_BLOCK"
            && [
                ("<!--", "-->"),
                ("<?", "?>"),
                ("<![cdata[", "]]>"),
                ("<!", ">"),
                ("<script", "</script>"),
                ("<style", "</style>"),
                ("<pre", "</pre>"),
                ("<textarea", "</textarea>"),
            ]
            .iter()
            .any(|(open, close)| raw.starts_with(open) && !raw.contains(close))
}

/// Emphasis directly inside emphasis, as `*_a_b*`: the inner one is written
/// with the other delimiter so that the two don't run together, and an
/// underscore can't close next to a letter. Recorded in the task.
fn nested_emphasis(meaning: &Meaning) -> bool {
    meaning.windows(2).any(|pair| {
        pair[1].0 == pair[0].0 + 1 && pair[0].1 == Kind::Emphasis && pair[1].1 == Kind::Emphasis
    })
}

/// `Ok(None)` for a document the walk doesn't cover; `Ok(Some(text))` is the
/// document written with no entry, when it reads as the meaning it was.
fn release(source: &str, style: &Config) -> Result<Option<String>, (String, String)> {
    let Ok(reading) = residual(source, style) else {
        return Ok(None);
    };
    if reading.meaning.iter().any(unclosed) || nested_emphasis(&reading.meaning) {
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
    let again = Panache::new(Flavor::CommonMark)
        .embed(&text)
        .semantic(&text);
    if plain(&again) == plain(&was) {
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

/// Every Markdown document of the corpus and the project is written with no
/// entry and reads as the meaning it had.
#[test]
fn corpus_and_dogfood_keep_their_meaning_with_no_entry() {
    let style = style();
    let mut kept = 0;
    for d in discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == Format::Markdown)
    {
        let source = std::fs::read_to_string(root().join(&d.path)).unwrap();
        match release(&source, &style) {
            Ok(Some(_)) => kept += 1,
            Ok(None) => {}
            Err((why, _)) => panic!("{}: {why}", d.path.display()),
        }
    }
    assert!(kept >= 150, "only {kept} documents were checked");
}

/// Each construct that needs an escape, in a place it matters, as its own
/// document; what is written is the escaped form.
#[test]
fn what_needs_escaping_is_escaped() {
    let style = style();
    let cases: &[(&str, &str)] = &[
        // text that would be read as inline markup
        ("a \\* b \\*c\\* d\n", "a * b \\*c\\* d\n"),
        ("snake\\_case and \\_x\\_\n", "snake_case and \\_x\\_\n"),
        ("a \\` b\n", "a \\` b\n"),
        (
            "\\<b> and \\<https://x.y> and a<3\n",
            "\\<b> and \\<https://x.y> and a<3\n",
        ),
        ("\\[a](b) and \\[x]\n", "\\[a](b) and \\[x]\n"),
        ("\\&amp; and a & b\n", "\\&amp; and a & b\n"),
        ("tail\\\\\n", "tail\\\n"),
        ("a\\\\b and \\\\\\*c\n", "a\\b and \\\\\\*c\n"),
        // text that would be read as the start of a block
        ("\\# a\n", "\\# a\n"),
        ("a\n\\- b\n\\+ c\n\\> d\n", "a\n\\- b\n\\+ c\n\\> d\n"),
        ("1\\. a\n\n2\\) b\n", "1\\. a\n\n2\\) b\n"),
        ("a\n\\=== \n", "a\n\\===\n"),
        ("\\~~~\n", "\\~~~\n"),
        ("- \\- a\n", "- \\- a\n"),
        ("> \\# a\n", "> \\# a\n"),
    ];
    for (source, written) in cases {
        let released = release(source, &style);
        match released {
            Ok(Some(text)) => assert_eq!(&text, written, "{source:?}"),
            Ok(None) => panic!("{source:?} is refused"),
            Err((why, text)) => panic!("{source:?}: {why}; wrote {text:?}"),
        }
    }
}

fn pieces() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => Just("a".to_owned()),
        2 => Just(" ".to_owned()),
        2 => Just("\n".to_owned()),
        1 => Just("1".to_owned()),
        6 => prop::sample::select(vec![
            "*", "_", "`", "#", ">", "[", "]", "(", ")", "<", "!", "\\", "&", ";", "=", "~", ".",
            "-", "+", "**", "---", "###", "```", "~~~", "&amp;", "&#35;", "1.", "](x)", "<b>",
            "  ", "\\*", "> ", "- ", "\n\n", "    ", "[a]: /u\n", "![a](b)", "[a][b]",
            "<https://a.b>", "[ ]", "1) ", "<!--", "-->", "$", "^", "@", "|", "{", "}", ":::",
            "'", "\"", "* * *", "___", "\\\n", "  \n", "é",
        ])
        .prop_map(str::to_owned),
    ];
    prop::collection::vec(piece, 1..14).prop_map(|p| p.concat())
}

/// A document the writer can't be checked on, or that the parser reads
/// differently from CommonMark: after a list item whose marker is alone on
/// its line, a line that is only an HTML tag is inline HTML in a paragraph
/// (CommonMark: an HTML block), and an indented line after a reference
/// definition is a paragraph (CommonMark: indented code). Recorded in the
/// task.
fn parser_gap(source: &str) -> bool {
    // An HTML tag on the line after a reference definition continues the
    // paragraph the definition is in; after a blank line it is an HTML block.
    let after_definition = source.lines().zip(source.lines().skip(1)).any(|(a, b)| {
        let a = a.trim_start_matches(|c: char| ">-+*.) ".contains(c) || c.is_ascii_digit());
        a.starts_with('[')
            && a.contains("]:")
            && b.trim_start_matches(['>', ' ', '-', '+', '*'])
                .starts_with('<')
    });
    // A second definition, indented, after a list marker or a definition is
    // a paragraph's line to the parser.
    let indented_definition = source
        .lines()
        .any(|l| l.starts_with(' ') && l.trim_start().starts_with('[') && l.contains("]:"));
    after_definition || indented_definition ||
    // A line indented by four spaces or a tab after a reference definition
    // is a paragraph to the parser, with whatever markup is in it.
    (source.contains("]: ")
        && source
            .lines()
            .any(|l| l.starts_with(['\t']) || l.starts_with("    ")))
        || source.lines().any(|line| {
            let line = line.trim_start_matches(['>', ' ']).trim_end();
            matches!(line, "-" | "+" | "*")
                || line
                    .strip_suffix(['.', ')'])
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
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
            TestRng::from_seed(RngAlgorithm::ChaCha, &rand_seed()),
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
        prop_assume!(!parser_gap(&source));
        if let Err((why, text)) = release(&source, &style) {
            prop_assert!(false, "{source:?} -> {text:?}: {why}");
        }
        Ok(())
    });
    if let Err(failure) = result {
        panic!("{failure}");
    }
}

/// A seed from the clock, for a search over more than the fixed one.
fn rand_seed() -> [u8; 32] {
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
