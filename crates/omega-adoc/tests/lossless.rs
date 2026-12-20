//! `parse(s).to_string() == s`: over the corpus's AsciiDoc files, and over
//! generated inputs built from AsciiDoc's line forms with every line ending,
//! a byte order mark, directive lines and no final newline.

use std::path::Path;

use omega_roundtrip::{CORPUS, Format, discover};
use proptest::prelude::*;

#[test]
fn corpus_asciidoc_prints_back_with_no_repair() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let docs = discover(&root, CORPUS).unwrap();
    let adoc: Vec<_> = docs
        .iter()
        .filter(|d| d.format == Format::AsciiDoc)
        .collect();
    assert!(adoc.len() >= 6, "{adoc:?}");
    for doc in adoc {
        let source = std::fs::read_to_string(root.join(&doc.path)).unwrap();
        let (tree, repairs) = omega_adoc::parse_with_repairs(&source);
        assert_eq!(tree.to_string(), source, "{}", doc.path.display());
        assert_eq!(repairs, [], "{}", doc.path.display());
    }
}

/// Lines that open, close or fill AsciiDoc's blocks, and the directive
/// forms, so generated documents nest, interleave and leave blocks open.
const LINES: &[&str] = &[
    "= Title",
    "== Section",
    "=== Sub",
    "Title",
    "-----",
    "=====",
    "----",
    "....",
    "====",
    "****",
    "--",
    "____",
    "|===",
    "| a | b",
    "////",
    "// comment",
    "[source,rust]",
    "[NOTE]",
    ".Block title",
    ":attr: value",
    "* item",
    "** nested",
    ". ordered",
    "term:: definition",
    "term::",
    "+",
    "NOTE: admonition",
    "text with *bold* and `mono`",
    "  indented text",
    "\tindented by a tab",
    "'''",
    "<<<",
    "image::a.png[]",
    "include::a.adoc[]",
    "\\include::b.adoc[]",
    "ifdef::x[]",
    "ifndef::x[]",
    "ifeval::[1 > 0]",
    "endif::[]",
    "ifdef::x[one line]",
    "",
    "   ",
    "trailing  ",
    "a\rb",
];

fn document() -> impl Strategy<Value = String> {
    (
        any::<bool>(),
        prop::collection::vec((0..LINES.len(), 0..3usize), 0..24),
        any::<bool>(),
    )
        .prop_map(|(bom, lines, final_newline)| {
            let mut out = String::new();
            if bom {
                out.push('\u{feff}');
            }
            for (line, ending) in lines {
                out.push_str(LINES[line]);
                out.push_str(["\n", "\r\n", "\n"][ending]);
            }
            if !final_newline && out.ends_with('\n') {
                out.pop();
                if out.ends_with('\r') {
                    out.pop();
                }
            }
            out
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn generated_documents_print_back(source in document()) {
        prop_assert_eq!(omega_adoc::parse(&source).to_string(), source);
    }

    #[test]
    fn arbitrary_text_prints_back(source in "\\PC*") {
        prop_assert_eq!(omega_adoc::parse(&source).to_string(), source);
    }
}
