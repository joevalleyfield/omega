//! A tab in the indentation of an rST block that sits in a container, where
//! the tab reaches past the block's own column (task
//! `261201-rst-tab-indent-in-containers`).
//!
//! docutils expands tabs to the next multiple of 8 columns before it parses,
//! so a line indented with such a tab means what the same line indented with
//! spaces means. Each document here is generated both ways, and Ω has to
//! read the two alike: same raw text of every node, and the same text after
//! `rst → md → rst`.

use omega_core::{Embed, Project};
use omega_md::{CommonMark, Flavor, Panache};
use omega_rst::{Rst, RstProjector};

/// Blocks whose second part is indented under their first line. `{}` stands
/// where a line's indentation is the one under test: `base` lines are
/// indented with spaces to the block's column plus 3.
const BLOCKS: &[(&str, &str)] = &[
    (
        "parsed-literal",
        ".. parsed-literal::\n\n{}  deeper\n   base",
    ),
    ("note", ".. container::\n\n{}one\n{}two"),
    ("options", ".. image:: x.png\n{}:alt: y"),
    ("code-language", ".. code:: c\n\n{}  deeper\n   base"),
    ("code-bare", ".. code::\n\n{}  deeper\n   base"),
    ("math", ".. math::\n\n{}  a\n   b"),
    ("csv-table", ".. csv-table::\n\n{}  a, b\n   c, d"),
    ("unknown", ".. nosuch::\n\n{}  deeper\n   base"),
    ("comment", ".. a comment\n{}  deeper\n   base"),
    ("footnote", ".. [1] a\n{}  deeper\n   base"),
    ("target", ".. _a: http://x/\n{}  deeper"),
    ("substitution", ".. |a| replace:: b\n{}  deeper"),
    ("literal-after-paragraph", "p::\n\n{}  deeper\n   base"),
    ("literal-alone", "::\n\n{}  deeper\n   base"),
    ("doctest", ">>> a\n{}  b"),
    ("line-block", "| a\n{}  deeper"),
    ("field-list", ":f: a\n{}  deeper\n   base"),
    ("option-list", "-a  x\n{}  deeper"),
    ("definition-list", "term\n{}  deeper\n   base"),
    ("grid-table", "+----+\n{}| a  |\n   +----+"),
    ("two-tabs", ".. parsed-literal::\n\n{}\tdeeper\n   base"),
    (
        "tab-after-spaces",
        ".. parsed-literal::\n\n {}  deeper\n   base",
    ),
    ("inline-role", ":math:`a\n{}  b`"),
    ("inline-reference", "see `a\n{}b`__"),
];

/// Each container's first line prefix, the prefix of its later lines, and
/// the column its content is at. None is a multiple of 8, so a tab at the
/// start of a line reaches past it.
const CONTAINERS: &[(&str, &str, &str, usize)] = &[
    ("bullet", "- ", "  ", 2),
    ("enumerator", "1. ", "   ", 3),
    ("wide-enumerator", "10. ", "    ", 4),
    ("wide-bullet", "-     ", "      ", 6),
    ("nested-list", "- - ", "    ", 4),
    ("quote-2", "Intro.\n\n  ", "  ", 2),
    ("quote-3", "Intro.\n\n   ", "   ", 3),
    ("quote-4", "Intro.\n\n    ", "    ", 4),
    ("item-in-quote", "Intro.\n\n   - ", "     ", 5),
    ("past-a-tab-stop", "- - - - - ", "          ", 10),
];

/// `block` in a container, its marked lines indented by `tab` for a column
/// under 8 and by two such past it.
fn document(block: &str, first: &str, later: &str, column: usize, spaces: bool) -> String {
    // The column that the tabs reach.
    let stop = (column / 8 + 1) * 8;
    let tabs = "\t".repeat(stop / 8);
    let mut out = String::new();
    for (i, line) in block.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match line.split_once("{}") {
            Some((before, after)) => {
                // `before` puts spaces ahead of the tab.
                let indent = format!("{before}{tabs}");
                if spaces {
                    out.push_str(&" ".repeat(stop));
                    // A further tab in the same indentation reaches the
                    // next stop.
                    match after.strip_prefix('\t') {
                        Some(after) => {
                            out.push_str(&" ".repeat(8));
                            out.push_str(after);
                        }
                        None => out.push_str(after),
                    }
                } else {
                    out.push_str(&indent);
                    out.push_str(after);
                }
            }
            None if i == 0 => {
                out.push_str(first);
                out.push_str(line);
            }
            None if line.is_empty() => {}
            None => {
                out.push_str(later);
                out.push_str(line);
            }
        }
    }
    out.push('\n');
    out
}

fn raws(source: &str) -> Vec<(String, String)> {
    Rst.embed(source)
        .semantic(source)
        .into_iter()
        .map(|(_, kind, attrs)| (format!("{kind:?}"), format!("{attrs:?}")))
        .collect()
}

fn through_markdown(source: &str) -> (String, String) {
    let md = CommonMark.project(&Rst.embed(source), source);
    let back = RstProjector.project(&Panache::new(Flavor::CommonMark).embed(&md), &md);
    (md, back)
}

#[test]
fn a_tab_reaching_past_a_containers_column_reads_as_the_spaces_it_stands_for() {
    let mut problems = Vec::new();
    let mut count = 0;
    for (name, block) in BLOCKS {
        for (container, first, later, column) in CONTAINERS {
            let tabbed = document(block, first, later, *column, false);
            let spaced = document(block, first, later, *column, true);
            assert!(
                tabbed.contains('\t') && !spaced.contains('\t'),
                "{tabbed:?}"
            );
            for eol in ["\n", "\r\n"] {
                count += 1;
                let tabbed = tabbed.replace('\n', eol);
                let spaced = spaced.replace('\n', eol);
                if raws(&tabbed) != raws(&spaced) {
                    problems.push(format!(
                        "{name} {container} {eol:?}: reading\n{tabbed:?}\n{:?}\n{:?}",
                        raws(&tabbed),
                        raws(&spaced)
                    ));
                } else if through_markdown(&tabbed) != through_markdown(&spaced) {
                    problems.push(format!("{name} {container} {eol:?}: view\n{tabbed:?}"));
                }
            }
        }
    }
    println!("{count} documents");
    assert!(
        problems.is_empty(),
        "{} of {count}:\n{}",
        problems.len(),
        problems
            .iter()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n\n")
    );
}

/// The reported case. docutils 0.23 reads both the source and the text that
/// comes back as a parsed literal block holding `     deeper` and `base`.
#[test]
fn the_reported_parsed_literal_keeps_its_indentation_through_markdown() {
    let source = "- .. parsed-literal::\n\n\t  deeper\n     base\n";
    let (_, back) = through_markdown(source);
    assert_eq!(
        back,
        "- .. parsed-literal::\n\n          deeper\n     base\n"
    );
}

/// A tab that ends at or before the block's column, or starts after it,
/// stays a tab, so these still come back byte for byte.
#[test]
fn other_tabs_in_a_containers_block_come_back_as_written() {
    for source in [
        ".. parsed-literal::\n\n\tdeeper\n        base\n",
        "- .. parsed-literal::\n\n  \tdeeper\n     base\n",
        "- .. parsed-literal::\n\n    \tdeeper\n     base\n",
        "- .. parsed-literal::\n\n     a\tb\n     abcdef  c\n",
    ] {
        assert_eq!(through_markdown(source).1, source, "{source:?}");
    }
}

/// Ω writes its carriers with spaces, so a comment with such a tab isn't read
/// as one. It stays an rST comment, and Markdown carries it with the
/// indentation docutils reads.
#[test]
fn a_comment_with_such_a_tab_is_not_read_as_a_carrier() {
    for (source, expected) in [
        (
            "- .. omega:md:HTML_BLOCK\n\t<div>\n\t</div>\n",
            "- .. omega:md:HTML_BLOCK\n        <div>\n        </div>\n",
        ),
        (
            "- .. omega:md:HTML_BLOCK\n \t c\n",
            "- .. omega:md:HTML_BLOCK\n         c\n",
        ),
        (
            "10. .. omega:md:LOCKED\n \t::\n\n    x\n",
            "10. .. omega:md:LOCKED\n        ::\n\n    x\n",
        ),
    ] {
        assert!(
            raws(source)
                .iter()
                .any(|(kind, _)| kind.contains("COMMENT")),
            "{source:?}"
        );
        assert_eq!(through_markdown(source).1, expected, "{source:?}");
    }
}
