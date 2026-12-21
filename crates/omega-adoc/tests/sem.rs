//! The semantic tree (`omega_core::Embed`): over the corpus's AsciiDoc files
//! and generated documents, the reading is well formed and faithful, so the
//! core never locks AsciiDoc text, and nothing is left out of the tree.

use std::path::Path;

use omega_adoc::Adoc;
use omega_core::{Embed, Kind, Tree};
use omega_roundtrip::{CORPUS, Format, discover};
use proptest::prelude::*;

/// The reading's tree, checked, and the same tree through the core's checks.
fn embedded(source: &str) -> Tree {
    let reading = Adoc.read(source.strip_prefix('\u{feff}').unwrap_or(source));
    let printed: String = reading.blocks.iter().map(|b| b.text.as_str()).collect();
    assert_eq!(printed, source.strip_prefix('\u{feff}').unwrap_or(source));
    let tree = Adoc.embed(source);
    tree.check(source.len()).unwrap();
    let locked = tree
        .preorder()
        .into_iter()
        .any(|n| matches!(tree.node(n).kind, Kind::Locked { .. }));
    assert!(!locked, "{source:?}: {:#?}", tree.outline());
    tree
}

#[test]
fn corpus_asciidoc_embeds_without_locks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let docs = discover(&root, CORPUS).unwrap();
    let mut read = 0;
    for doc in docs.iter().filter(|d| d.format == Format::AsciiDoc) {
        let source = std::fs::read_to_string(root.join(&doc.path)).unwrap();
        let tree = embedded(&source);
        assert!(
            !tree.node(tree.root()).children.is_empty(),
            "{}",
            doc.path.display()
        );
        read += 1;
    }
    assert!(read >= 6);
}

/// Every non-blank line of the source lies inside some node below the root.
#[test]
fn every_line_of_the_fixture_is_held_by_a_node() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source =
        std::fs::read_to_string(root.join("corpus/adoc/handwritten/constructs.adoc")).unwrap();
    let tree = embedded(&source);
    let spans: Vec<_> = tree
        .preorder()
        .into_iter()
        .skip(1)
        .flat_map(|n| tree.node(n).spans.clone())
        .collect();
    let mut at = 0;
    for line in source.split_inclusive('\n') {
        let start = at;
        at += line.len();
        if line.trim().is_empty() {
            continue;
        }
        let content = start + (line.len() - line.trim_start().len());
        assert!(
            spans.iter().any(|s| s.start <= content && content < s.end),
            "line {line:?} is in no node"
        );
    }
}

const LINES: &[&str] = &[
    "= Title",
    "== Section",
    "=== Sub",
    "Title",
    "-----",
    "----",
    "....",
    "====",
    "____",
    "|===",
    "| a | b",
    "// comment",
    "[source,rust]",
    "[[id]]",
    ".Block title",
    ":attr: value",
    "* item",
    "* [x] done",
    "** nested",
    ". ordered",
    "1. numbered",
    "term:: definition",
    "+",
    "NOTE: admonition",
    "plain text",
    "text with *bold* and `mono`",
    "a _b_ c +",
    "see {x}[y] and https://x.org[X]",
    "  *hang* `+lit+` \\*esc*",
    "x <<id>> link:a[] doc@x.test",
    "~sub~ #m# don't -- (C) &amp; &hellip;",
    "**u**nc __e__m `a{u}` *_n_ s*",
    "  indented text",
    "'''",
    "include::a.adoc[]",
    "ifdef::x[]",
    "endif::[]",
    "",
    "trailing  ",
    "a\rb",
];

fn document() -> impl Strategy<Value = String> {
    (
        any::<bool>(),
        prop::collection::vec((0..LINES.len(), 0..3usize), 0..24),
    )
        .prop_map(|(bom, lines)| {
            let mut out = String::new();
            if bom {
                out.push('\u{feff}');
            }
            for (line, ending) in lines {
                out.push_str(LINES[line]);
                out.push_str(["\n", "\r\n", "\n"][ending]);
            }
            out
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn generated_documents_embed_without_locks(source in document()) {
        embedded(&source);
    }

    /// Paragraphs of inline markup characters: the inline reading is well
    /// formed whatever the parser makes of them, and never locks.
    #[test]
    fn inline_markup_embeds(source in "[ab *_`+#^~{}\\[\\]<>:/.'\\\\\n-]{0,60}") {
        embedded(&source);
    }

    #[test]
    fn arbitrary_text_embeds(source in "\\PC*") {
        let tree = Adoc.embed(&source);
        prop_assert_eq!(tree.check(source.len()), Ok(()));
    }
}
