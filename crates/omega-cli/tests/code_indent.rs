//! Code text that an rST literal block can't hold, through rST: shared
//! indentation (task `261130-rst-literal-shared-indent`), tabs and blank
//! lines at the ends (task `261130-rst-code-text-lost`). README, "Code with
//! shared indentation in rST" and what follows it.
//!
//! Documents are generated here: each such code text, spelled each way
//! Markdown can, in each container, with LF and CRLF line endings, through
//! `md → rst → md`. Each code block's text is compared with the text it was
//! written from, so that a loss at any reading shows, the first included.

use omega_core::{Embed, Kind, Project};
use omega_md::{CommonMark, Flavor, Panache};
use omega_rst::{Rst, RstProjector};

/// Code texts whose non-blank lines all begin with a space.
const CODE: &[(&str, &str)] = &[
    ("two-and-four", "  a\n    b"),
    ("one-line", " a"),
    ("deeper-first", "      a\n  b"),
    ("blank-inside", "  a\n\n    b\n\n\n  c"),
    ("four", "    def f():\n        return 1"),
    ("eight", "        deep\n        er"),
    ("rst-like", "  .. note::\n  :a: b\n    ::"),
    ("markdown-like", "  - a\n  > b\n  -->"),
    ("diff-context", " unchanged\n    unchanged too"),
];

/// Code texts with tabs, none of them at the end of a line.
const TABS: &[(&str, &str)] = &[
    ("makefile", "all: app\n\tcc -o app main.o\n\t@echo done"),
    ("go", "func f() {\n\tif x {\n\n\t\treturn\n\t}\n}"),
    ("every-line", "\ta\n\t\tb"),
    ("inside", "a\tb\t\tc"),
    ("spaces-then-tab", "  \ta\n    b"),
    ("shared-and-inside", "  a\tb\n    c"),
    ("tab-then-spaces", "x\n\t    y\n        z"),
    ("rst-like", "..\tnote::\n\t::\n\t:class: omega-code"),
];

/// Code texts with blank lines at an end: only a fence can write them.
const BLANK_ENDS: &[(&str, &str)] = &[
    ("after", "a\n"),
    ("before", "\na"),
    ("both", "\n\na\nb\n\n\n"),
    ("shared", "\n  a\n    b\n"),
    ("tabs", "\n\ta\n"),
];

/// `text` with `pad` before each line that isn't empty, and `first` before
/// its first line instead, if given.
fn indent(text: &str, pad: &str, first: Option<&str>) -> String {
    text.split('\n')
        .enumerate()
        .map(|(i, line)| match first {
            Some(first) if i == 0 => format!("{first}{line}"),
            _ if line.is_empty() => line.to_owned(),
            _ => format!("{pad}{line}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The ways Markdown writes a code block holding `code`.
fn spellings(code: &str) -> Vec<(&'static str, String)> {
    vec![
        ("backticks", format!("```\n{code}\n```")),
        ("tildes", format!("~~~\n{code}\n~~~")),
        // A fence's own indentation comes off each line.
        (
            "indented-fence",
            indent(&format!("```\n{code}\n```"), "  ", None),
        ),
        ("indented", indent(code, "    ", None)),
    ]
}

/// Documents holding `block`. An indented code block can't follow a
/// paragraph without a blank line, or start a list item, so containers that
/// need that take fences only.
fn documents(block: &str, indented: bool) -> Vec<(&'static str, String)> {
    let quote = |body: &str| {
        body.split('\n')
            .map(|l| {
                if l.is_empty() {
                    ">".to_owned()
                } else {
                    format!("> {l}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let item = |body: &str| indent(body, "  ", Some("- "));
    let after = |head: &str, body: &str| format!("{head}\n\n{}", indent(body, "  ", None));
    let wrap = |body: String| format!("Intro.\n\n{body}\n\nAfter.\n");
    let mut out = vec![
        ("top", wrap(block.to_owned())),
        ("alone", format!("{block}\n")),
        ("after-colon", format!("See:\n\n{block}\n")),
        ("after-two-colons", format!("See::\n\n{block}\n")),
        ("before-quote", format!("{block}\n\n> quoted\n")),
        ("twice", format!("{block}\n\nBetween.\n\n{block}\n")),
        (
            "adjacent",
            format!("{block}\n\n<!-- between -->\n\n{block}\n"),
        ),
        ("section", format!("# Title\n\n{block}\n\n## Next\n")),
        ("quote", wrap(quote(block))),
        (
            "quote-after-list",
            format!("- a\n\n{}\n\nAfter.\n", quote(block)),
        ),
        ("quote-in-quote", wrap(quote(&quote(block)))),
    ];
    if !indented {
        out.extend([
            ("item", wrap(item(block))),
            ("item-later", wrap(after("- item", block))),
            ("enumerated-10", wrap(indent(block, "    ", Some("10. ")))),
            ("nested", wrap(after("- a", &after("- b", block)))),
            ("nested-first", wrap(after("- a", &item(block)))),
            ("item-in-quote", wrap(quote(&item(block)))),
            ("quote-in-item", wrap(after("- item", &quote(block)))),
        ]);
    } else {
        out.push(("item-later", wrap(after("- item", block))));
    }
    out
}

fn code_texts(source: &str, from: &dyn Embed) -> Vec<String> {
    let tree = from.embed(source);
    tree.preorder()
        .into_iter()
        .filter(|&id| tree.node(id).kind == Kind::CodeBlock)
        .map(|id| tree.node(id).attrs["value"].clone())
        .collect()
}

/// How `source`, whose code blocks should each hold `code`, loses it going
/// `md → rst → md`.
fn lost(source: &str, code: &str, md: &Panache) -> Option<String> {
    let tree = md.embed(source);
    let wanted = tree.semantic(source);
    let rst = RstProjector.project(&tree, source);
    let rst_tree = Rst.embed(&rst);
    let back = CommonMark.project(&rst_tree, &rst);
    let value = format!("{code}\n");
    let readings = [
        ("F", code_texts(source, md)),
        ("G", code_texts(&rst, &Rst)),
        ("F again", code_texts(&back, md)),
    ];
    for (stage, texts) in readings {
        if texts.is_empty() || texts.iter().any(|t| *t != value) {
            return Some(format!(
                "code at {stage}: wanted {value:?}, got {texts:?}\n--- F\n{source:?}\n--- G\n{rst}"
            ));
        }
    }
    if rst_tree.semantic(&rst) != wanted || md.embed(&back).semantic(&back) != wanted {
        return Some(format!(
            "meaning\n--- F\n{source:?}\n--- G\n{rst}\n--- F again\n{back}"
        ));
    }
    None
}

/// Runs each code text, spelled each way Markdown can, in each container,
/// through `md → rst → md`. `fenced` leaves out the indented code block,
/// which can't begin or end with a blank line. `skip` names cases where the
/// Markdown parser doesn't read the code before rST is involved.
fn matrix(codes: &[(&str, &str)], fenced: bool, skip: &[(&str, &str, &str)]) {
    let mut problems = Vec::new();
    let mut count = 0;
    for flavor in [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc] {
        let md = Panache::new(flavor);
        for (name, code) in codes {
            for (spelling, block) in spellings(code) {
                if fenced && spelling == "indented" {
                    continue;
                }
                for (container, source) in documents(&block, spelling == "indented") {
                    if skip.contains(&(*name, spelling, container)) {
                        continue;
                    }
                    for eol in ["\n", "\r\n"] {
                        count += 1;
                        if let Some(how) = lost(&source.replace('\n', eol), code, &md) {
                            problems.push(format!(
                                "{flavor:?} {name} {spelling} {container} {eol:?} {how}"
                            ));
                        }
                    }
                }
            }
        }
    }
    println!("{count} documents");
    assert!(
        problems.is_empty(),
        "{} of {count} cases\n{}",
        problems.len(),
        problems
            .iter()
            .take(6)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n\n")
    );
}

#[test]
fn shared_indentation_survives_rst() {
    // The Markdown parser reads this one as a nested list, not as code,
    // before rST is involved.
    matrix(CODE, false, &[("markdown-like", "indented", "item-later")]);
}

#[test]
fn tabs_survive_rst() {
    matrix(TABS, false, &[]);
}

#[test]
fn blank_lines_at_the_ends_survive_rst() {
    matrix(BLANK_ENDS, true, &[]);
}

fn view_rst(markdown: &str) -> String {
    let md = Panache::default();
    RstProjector.project(&md.embed(markdown), markdown)
}

#[test]
fn the_rst_spelling_is_a_code_directive_only_where_a_literal_block_loses_text() {
    assert_eq!(
        view_rst("See:\n\n```\n  a\n\n    b\n```\n"),
        "See:\n\n.. code::\n   :class: omega-code\n\n     a\n\n       b\n"
    );
    // One line without indentation, and the literal block holds it all.
    assert_eq!(
        view_rst("See:\n\n```\n  a\nb\n```\n"),
        "See::\n\n      a\n    b\n"
    );
}

#[test]
fn the_rst_spelling_of_tabs_and_blank_ends() {
    assert_eq!(
        view_rst("```\nall:\n\tcc x.c\n\n```\n"),
        ".. code::\n        :class: omega-code omega-tabs-1 omega-blank-after-1\n\n        \
         all:\n        \tcc x.c\n"
    );
    assert_eq!(
        view_rst("See:\n\n```\n\n\na\n```\n"),
        "See:\n\n.. code::\n   :class: omega-code omega-blank-before-2\n\n   a\n"
    );
}

const HEAD: &str = ".. code::\n   :class: omega-code\n\n";

/// `source`, an rST document, viewed as Markdown and read back as rST.
fn through_markdown(source: &str) -> String {
    let tree = Rst.embed(source);
    let markdown = CommonMark.project(&tree, source);
    let md = Panache::default();
    RstProjector.project(&md.embed(&markdown), &markdown)
}

/// Hand-written directives spelled as the rST view spells them are code, and
/// come back from Markdown as they were.
#[test]
fn a_hand_written_directive_the_view_would_write_is_code() {
    let cases = [
        (
            "as written",
            format!("{HEAD}     a\n       b\n"),
            "  a\n    b\n",
        ),
        (
            "blank line inside",
            format!("{HEAD}     a\n\n     b\n"),
            "  a\n\n  b\n",
        ),
    ];
    for (name, directive, code) in cases {
        let source = format!("Intro.\n\n{directive}\nAfter.\n");
        assert_eq!(code_texts(&source, &Rst), [code], "{name}: {source:?}");
        assert_eq!(through_markdown(&source), source, "{name}");
    }
    let item = "\u{2022} .. code::\n     :class: omega-code\n\n       a\n";
    assert_eq!(code_texts(item, &Rst), ["  a\n"]);
}

const TAB_HEAD: &str = ".. code::\n        :class: omega-code omega-tabs-1";

#[test]
fn hand_written_tab_and_blank_end_directives_the_view_would_write_are_code() {
    let cases = [
        (
            format!("{TAB_HEAD}\n\n        a\n        \tb\n"),
            "a\n\tb\n",
        ),
        (
            format!("{TAB_HEAD} omega-blank-before-1\n\n        \ta\n"),
            "\n\ta\n",
        ),
        (
            format!("{HEAD}   a\n").replace("omega-code", "omega-code omega-blank-after-2"),
            "a\n\n\n",
        ),
    ];
    for (directive, code) in cases {
        let source = format!("Intro.\n\n{directive}\nAfter.\n");
        assert_eq!(code_texts(&source, &Rst), [code], "{source:?}");
        assert_eq!(through_markdown(&source), source, "{source:?}");
    }
}

/// Near misses of those forms, among them what an editor makes of the view
/// when it converts tabs to spaces or indentation to tabs: Ω reads none of
/// them as code with other text than the view wrote.
#[test]
fn near_misses_of_tab_and_blank_end_directives_stay_opaque() {
    let h = ".. code::\n        :class: omega-code";
    let t = TAB_HEAD;
    let cases = [
        // Tabs converted to spaces, and one more tab than the count.
        format!("{t}\n\n        a\n                b"),
        format!("{h} omega-tabs-2\n\n        a\n        \tb"),
        format!("{t}\n\n        \ta\n        \tb"),
        // The indentation converted to tabs.
        format!("{t}\n\n\ta\n\t\tb"),
        ".. code::\n\t:class: omega-code omega-tabs-1\n\n        \tb".to_owned(),
        ".. code::\n        :class: omega-code omega-tabs-1\n\n\t\tb".to_owned(),
        // No count, a count of none, and other ways to write one.
        format!("{h}\n\n        \tb"),
        format!("{h} omega-tabs-0\n\n        b"),
        format!("{h} omega-tabs-01\n\n        \tb"),
        format!("{h} omega-tabs\n\n        \tb"),
        // Other indentation, with tabs and without.
        ".. code::\n   :class: omega-code omega-tabs-1\n\n   \tb".to_owned(),
        ".. code::\n        :class: omega-code omega-blank-after-1\n\n        a".to_owned(),
        // A tab at the end of a line.
        format!("{t}\n\n        a\t"),
        // Other counts and orders of blank lines.
        ".. code::\n   :class: omega-code omega-blank-after-0\n\n   a".to_owned(),
        ".. code::\n   :class: omega-code omega-blank-after-1001\n\n   a".to_owned(),
        ".. code::\n   :class: omega-code omega-blank-after-99999999999999999999\n\n   a"
            .to_owned(),
        ".. code::\n   :class: omega-code omega-blank-after-+1\n\n   a".to_owned(),
        ".. code::\n   :class: omega-code omega-blank-after-1 omega-blank-before-1\n\n   a"
            .to_owned(),
        ".. code::\n   :class: omega-code omega-blank-before-1 omega-blank-before-1\n\n   a"
            .to_owned(),
        // Blank lines written as well as counted.
        ".. code::\n   :class: omega-code omega-blank-before-1\n\n\n   a".to_owned(),
        // Nothing but blank lines, which docutils refuses.
        ".. code::\n   :class: omega-code omega-blank-after-1".to_owned(),
    ];
    for directive in cases {
        let source = format!("Intro.\n\n{directive}\n\nAfter.\n");
        assert!(code_texts(&source, &Rst).is_empty(), "{source:?}");
        assert_eq!(through_markdown(&source), source, "{directive:?}");
    }
    // A tab that reaches past the indentation of the list item holding the
    // directive: removing it whole would lose columns that docutils keeps.
    let item = "- x\n\n\t        \ta\n";
    let item = format!(
        "- x\n\n  .. code::\n          :class: omega-code omega-tabs-1\n\n{}",
        &item[5..]
    );
    assert!(code_texts(&item, &Rst).is_empty(), "{item:?}");
}

/// A directive the view would not write stays opaque, so Markdown carries it
/// and it comes back from there exactly.
#[test]
fn any_other_code_directive_stays_opaque_and_comes_back_exactly() {
    let cases = [
        ".. code::\n\n     a",
        ".. code:: python\n   :class: omega-code\n\n     a",
        ".. code::\n   :class: other\n\n     a",
        ".. code::\n   :class: omega-code other\n\n     a",
        ".. code::\n   :class: omega-code\n   :name: x\n\n     a",
        ".. code::\n   :name: x\n   :class: omega-code\n\n     a",
        ".. code::\n   :class: omega-code\n     a",
        ".. code::\n   :class: omega-code",
        // docutils doesn't read the option here either.
        ".. code::\n   :class: omega-code\n\n     a\n  b",
        ".. code-block::\n   :class: omega-code\n\n     a",
        // Content that a literal block holds, which the view would write.
        ".. code::\n   :class: omega-code\n\n   plain",
        ".. code::\n   :class: omega-code\n\n   a\n     b",
        ".. code::\n   :class: omega-code\n\n     a\n   b",
        // Spellings of indented code that the view doesn't use.
        ".. code::\n      :class: omega-code\n\n        a",
        ".. code::\n   :class: omega-code\n\n\n     a",
        ".. code::\n   :class: omega-code\n\n     a  ",
        ".. code::\n   :class: omega-code\n\n     a  \n     b",
        ".. code::\n   :class: omega-code\n\n     a\n   \n     b",
        ".. code::\n   :class: omega-code\n\n     a\tb",
        ".. code::\n   :class: omega-code\n\n   \ta",
        ".. code::  \n   :class: omega-code\n\n     a",
    ];
    for directive in cases {
        let source = format!("Intro.\n\n{directive}\n\nAfter.\n");
        assert!(code_texts(&source, &Rst).is_empty(), "{source:?}");
        assert_eq!(through_markdown(&source), source, "{directive:?}");
    }
}

/// Code with shared indentation that also holds something rST doesn't keep
/// (task `261130-rst-code-text-lost`) is still written as a directive Ω reads
/// as code: the indentation and any tabs inside lines stay, and the rest is
/// changed as docutils would change it.
#[test]
fn indented_code_with_text_rst_loses_stays_code() {
    for (name, code, held) in [
        ("trailing tab", "  a\t\n", "  a\n"),
        ("tab inside, trailing space", "  a\tb \n", "  a\tb\n"),
        ("trailing space", "  a  \n    b\n", "  a\n    b\n"),
        ("line of spaces", "  a\n  \n  b\n", "  a\n\n  b\n"),
    ] {
        let source = format!("```\n{code}```\n");
        let rst = view_rst(&source);
        assert!(rst.starts_with(".. code::"), "{name}:\n{rst}");
        assert_eq!(code_texts(&rst, &Rst), [held], "{name}:\n{rst}");
    }
}

/// The text of each node that holds some exactly: carried or locked text,
/// and math.
fn held_texts(tree: &omega_core::Tree, source: &str) -> Vec<String> {
    tree.semantic(source)
        .into_iter()
        .filter_map(|(_, _, mut attrs)| attrs.remove("raw").or_else(|| attrs.remove("source")))
        .collect()
}

/// Carried text, math and locked text keep indentation that all their lines
/// share: Ω reads them from their carrier's column, and displayed math that
/// `.. math::` can't hold is carried.
#[test]
fn carried_math_and_locked_text_keep_shared_indentation() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc] {
        let md = Panache::new(flavor);
        for source in [
            "<pre>\n  a\n    b\n  </pre>\n",
            "$$\n  a\n    b\n$$\n",
            "- - >     quoted text\n      more\n",
        ] {
            let tree = md.embed(source);
            let wanted = tree.semantic(source);
            let rst = RstProjector.project(&tree, source);
            let rst_tree = Rst.embed(&rst);
            let back = CommonMark.project(&rst_tree, &rst);
            let texts = held_texts(&rst_tree, &rst);
            assert_eq!(texts, held_texts(&tree, source), "{flavor:?}\n{rst}");
            assert_eq!(
                md.embed(&back).semantic(&back),
                wanted,
                "{flavor:?}\n{back}"
            );
        }
    }
}

/// What neither rST spelling holds (task `261130-rst-code-text-lost`). Each
/// still changes the code with nothing reported. When one is fixed this
/// fails, and the case belongs above.
#[test]
fn code_text_that_rst_still_loses() {
    let md = Panache::default();
    for (name, code) in [
        ("tab at the end of a line", "a\t\n"),
        ("line of a tab", "a\n\t\nb\n"),
        ("trailing space", "a  \n"),
        ("line of spaces", "a\n  \nb\n"),
        ("nothing but a blank line", "\n"),
        ("empty", ""),
    ] {
        let source = format!("```\n{code}```\n");
        assert_eq!(code_texts(&source, &md), [code], "{name}");
        let rst = view_rst(&source);
        assert_ne!(code_texts(&rst, &Rst), [code], "{name}:\n{rst}");
    }
}
