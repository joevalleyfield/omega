//! Tables in every format (README, "Tables"): what the front ends read, what
//! each view writes, and that a table keeps its meaning across every pair of
//! formats and under writes.

use omega_core::{Embed, Id, Kind, Project, ReplaceError, Session, Spec, Via, WriteError, merge3};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};
use proptest::prelude::*;

type Rows = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

fn means(reader: &dyn Embed, text: &str) -> Rows {
    let tree = reader.embed(text);
    tree.check(text.len()).unwrap();
    tree.semantic(text)
}

/// Each format a document can be written in: its name, projector and reader.
fn formats() -> Vec<(&'static str, &'static dyn Project, Box<dyn Embed>)> {
    vec![
        ("rst", &RstProjector, Box::new(Rst)),
        (
            "commonmark",
            &CommonMark,
            Box::new(Panache::new(Flavor::CommonMark)),
        ),
        ("gfm", &Gfm, Box::new(Panache::new(Flavor::Gfm))),
        ("pandoc", &Pandoc, Box::new(Panache::new(Flavor::Pandoc))),
    ]
}

/// Each table of `text`: its alignment, then its rows, a cell as what it says.
/// An inline node other than text is its kind with its value in brackets.
fn tables(reader: &dyn Embed, text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, kind, attrs) in means(reader, text) {
        let last = out.last_mut();
        match (kind, last) {
            (Kind::Table, _) => out.push(attrs.get("align").cloned().unwrap_or_default()),
            (Kind::TableRow, Some(last)) => {
                last.push_str(if attrs.contains_key("header") {
                    "\n="
                } else {
                    "\n"
                });
            }
            (Kind::TableCell, Some(last)) => last.push('|'),
            (Kind::Text, Some(last)) => last.push_str(&attrs["value"]),
            (Kind::InlineCode, Some(last)) => last.push_str(&format!("<{}>", attrs["value"])),
            (Kind::Opaque { kind, .. }, _) if kind.contains("TABLE") => {
                out.push(kind);
            }
            _ => {}
        }
    }
    out
}

fn view(reader: impl Embed, text: &str, writer: &dyn Project) -> String {
    Session::open(reader, text.to_owned()).view(writer)
}

const GFM: Flavor = Flavor::Gfm;

const PIPES: &str = "\
| Name | Count | Note |
|:--|--:|---|
| `a\\|b` | 1 | *big* |
| x \\| y |  |  |
|  | 2 | [l](u) |
";

const SIMPLE: &str = "\
.. omega:align left right none

=======  =====  =========
Name     Count  Note
=======  =====  =========
``a|b``  1      *big*
x | y
\\        2      `l <u>`__
=======  =====  =========
";

#[test]
fn every_format_reads_and_writes_its_own_spelling() {
    let gfm = Panache::new(GFM);
    let said = ["left right none\n=|Name|Count|Note\n|<a|b>|1|big\n|x | y||\n||2|l"];
    assert_eq!(tables(&gfm, PIPES), said);
    assert_eq!(tables(&Rst, SIMPLE), said);
    assert_eq!(view(gfm, PIPES, &RstProjector), SIMPLE);
    assert_eq!(view(Rst, SIMPLE, &Gfm), PIPES);
    assert_eq!(
        view(Rst, SIMPLE, &CommonMark),
        format!("<!-- omega:table -->\n\n{PIPES}")
    );
    // Pandoc lets code hold a pipe, and keeps a backslash there.
    let pandoc = PIPES.replace("`a\\|b`", "`a|b`");
    assert_eq!(view(Rst, SIMPLE, &Pandoc), pandoc);
    assert_eq!(tables(&Panache::new(Flavor::Pandoc), &pandoc), said);
}

#[test]
fn an_rst_grid_reads_as_a_simple_table_does() {
    let grid = "\
+----------+---------------+
| Name     | Said          |
+==========+===============+
| one      | over two      |
|          | ``li nes``    |
+----------+---------------+
| *a       |               |
| b*       |               |
+----------+---------------+
";
    let said = ["\n=|Name|Said\n|one|over two <li nes>\n|a b|"];
    assert_eq!(tables(&Rst, grid), said);
    let simple = "\
====  ==========
Name  Said
====  ==========
one   over two
      ``li nes``

*a
b*
====  ==========
";
    // A second line with something in the first column is another row.
    assert_eq!(tables(&Rst, simple)[0].lines().count(), 5);
    // A cell of several lines has a span for each.
    let tree = Rst.embed(grid);
    let cells: Vec<usize> = tree
        .preorder()
        .into_iter()
        .filter(|&n| tree.node(n).kind == Kind::TableCell)
        .map(|n| tree.node(n).spans.len())
        .collect();
    assert_eq!(cells, [1, 1, 1, 2, 2, 1]);
    // One column has no simple form.
    let one = "| a |\n|---|\n| b |\n";
    assert_eq!(
        view(Panache::new(GFM), one, &RstProjector),
        "+---+\n| a |\n+===+\n| b |\n+---+\n"
    );
}

#[test]
fn formatting_leaves_an_rst_table_as_it_is() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/styles/drafts/community-rst.toml"
    );
    let style = omega_style::Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = "+----+--------+\n| a  | \\*b    |\n+====+========+\n| c  | ``d    |\n|    | e``    |\n+----+--------+\n";
    let source = format!("+ item\n\n\n{table}\n- x\n");
    let printed = omega_rst::print::print(&source, &style).unwrap().text;
    assert_ne!(printed, source);
    assert!(printed.contains(table), "{printed}");
    // In a CommonMark file a marked table is the paragraph CommonMark reads.
    let path = path.replace("rst", "commonmark");
    let style = omega_style::Config::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let marked = format!("<!-- omega:table -->\n\n{PIPES}\n* x\n");
    let printed = omega_md::print::print(&marked, &style).unwrap().text;
    assert!(printed.contains(PIPES), "{printed}");
    assert!(printed.starts_with("<!-- omega:table -->"), "{printed}");
}

/// Ω's own rST views hold nested markup in a carrier whose nodes share its
/// place, which `omega sem` refused to list.
#[test]
fn sem_lists_a_view_with_nested_markup_in_a_cell() {
    let gfm = "| a |\n|---|\n| *b $c$* |\n";
    let rst = view(Panache::new(GFM), gfm, &RstProjector);
    let path = std::env::temp_dir().join(format!("omega-tables-{}.rst", std::process::id()));
    std::fs::write(&path, &rst).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_omega"))
        .args(["sem", path.to_str().unwrap()])
        .output()
        .unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains(" Math "));
}

#[test]
fn columns_line_up_as_docutils_counts_them() {
    let source = "| a | b |\n|---|---|\n| 漢字 | c |\n| e\u{301} | d |\n";
    let rst = view(Panache::new(GFM), source, &RstProjector);
    assert_eq!(
        rst,
        "====  =\na     b\n====  =\n漢字  c\ne\u{301}     d\n====  =\n"
    );
    assert_eq!(means(&Rst, &rst), means(&Panache::new(GFM), source));
}

#[test]
fn other_shapes_stay_opaque() {
    let (gfm, pandoc) = (GFM, Flavor::Pandoc);
    for (flavor, source) in [
        // No row, too many cells, and a row that GFM divides otherwise.
        (gfm, "| a |\n|---|\n"),
        (gfm, "| a |\n|---|\n| b | c |\n"),
        (gfm, "| a | b |\n|---|---|\n| `x|y` | c |\n"),
        (gfm, "| a | b |\n|---|---|\n| x \\\\| y |\n"),
        // A caption, and a header of another width.
        (pandoc, "| a |\n|---|\n| b |\n\nTable: c\n"),
        (pandoc, "| a | b |\n|---|\n| c | d |\n"),
    ] {
        let reader = Panache::new(flavor);
        assert_eq!(tables(&reader, source), ["PIPE_TABLE"], "{source}");
        let rst = view(reader, source, &RstProjector);
        assert!(rst.contains(".. omega:md:PIPE_TABLE"), "{rst}");
    }
    for source in [
        "=  =\na  b\n=  =\n",
        "=  =\na  b\nc  d\n=  =\ne  f\n=  =\n",
        "====  =\na     b\n====  =\n- x   c\n====  =\n",
        "=  =\na  b\n=  =\nc  d\n\n   e\n=  =\n",
        "=  =\na  b\n=  =\nc d\n----\n=  =\n",
        "=  =\na  b\n=  =\nc\td\n=  =\n",
        "+---+---+\n| a | b |\n+===+===+\n| c     |\n+---+---+\n",
        "+---+\n| a |\n+===+\n| ..|\n+---+\n",
    ] {
        let said = tables(&Rst, source);
        assert!(said.is_empty() || said == ["TABLE"], "{source}{said:?}");
    }
    // CommonMark has no tables.
    assert!(tables(&Panache::new(Flavor::CommonMark), PIPES).is_empty());
}

#[test]
fn a_comment_that_does_not_fit_is_a_comment() {
    let md = Panache::new(Flavor::CommonMark);
    for after in [
        "text\n",
        "| a |\n",
        "- a\n",
        "| a |\n|---|\n| b | c |\n",
        "",
    ] {
        let source = format!("<!-- omega:table -->\n\n{after}");
        assert!(tables(&md, &source).is_empty(), "{source}");
        let kinds = means(&md, &source);
        assert!(matches!(&kinds[1].1, Kind::Opaque { kind, .. } if kind == "HTML_BLOCK"));
    }
    let table = "=  =\na  b\n=  =\nc  d\n=  =\n";
    for (names, applies) in [
        ("left none", true),
        ("left", false),
        ("left none none", false),
        ("none none", false),
        ("left middle", false),
    ] {
        let source = format!(".. omega:align {names}\n\n{table}");
        let comment = means(&Rst, &source)
            .iter()
            .any(|(_, kind, _)| matches!(kind, Kind::Opaque { .. }));
        assert_eq!(comment, !applies, "{names}");
    }
    // GFM itself needs no comment, and one there belongs to the table.
    let marked = format!("<!-- omega:table -->\n\n{PIPES}");
    assert_eq!(
        means(&Panache::new(GFM), &marked),
        means(&Panache::new(GFM), PIPES)
    );
}

#[test]
fn a_paragraph_beside_a_table_is_no_caption() {
    let source = "Table: one\n\n| a |\n|---|\n| b |\n\nTable: two\n";
    let rst = view(Panache::new(GFM), source, &RstProjector);
    let pandoc = view(Rst, &rst, &Pandoc);
    assert_eq!(
        means(&Panache::new(Flavor::Pandoc), &pandoc),
        means(&Panache::new(GFM), source),
        "{pandoc}"
    );
}

// Generated documents.

fn words() -> impl Strategy<Value = Spec> {
    prop::sample::select(vec![
        "one", "-", "- x", "1. n", "a | b", "|", "\\|", "\\", "::", "a::", "+--+", "===", "---",
        "..", ".. x", "*", "`", "<c>", "#h", "x y", ":f: g", "| p |", "漢字", "e\u{301}", "$5",
        "~", "[l]: m", "Table: t", "x\\", ":-:", "a_ b", "http", "@k", ":smile:", "^2^",
    ])
    .prop_map(Spec::text)
}

fn cell() -> impl Strategy<Value = Vec<Spec>> {
    prop_oneof![
        1 => Just(vec![]),
        5 => words().prop_map(|w| vec![w]),
        2 => words().prop_map(|w| vec![Spec::emphasis(vec![w])]),
        2 => prop::sample::select(vec!["-f", "a|b", "|", "a\\|b", "x`y", "\\", "a b"])
            .prop_map(|c| vec![Spec::inline_code(c)]),
        1 => words().prop_map(|w| vec![Spec::text("see "), Spec::strong(vec![w])]),
        1 => prop::sample::select(vec!["u", "a|b", "http://x.y/z"]).prop_map(|t| {
            vec![Spec::new(Kind::Link).attr("target", t).child(Spec::text("l | m"))]
        }),
        1 => prop::sample::select(vec!["x^2", "|a|", "\\|x\\|"])
            .prop_map(|m| vec![Spec::new(Kind::Math).attr("source", m)]),
        1 => Just(vec![Spec::new(Kind::Opaque { format: "rst", kind: "INTERPRETED_TEXT".into() })
            .attr("raw", ":ref:`a|b`")]),
        1 => Just(vec![Spec::new(Kind::Opaque { format: "md", kind: "INLINE_HTML".into() })
            .attr("raw", "<br>")]),
    ]
}

fn table() -> impl Strategy<Value = Spec> {
    (1..4usize).prop_flat_map(|columns| {
        let row = prop::collection::vec(cell(), columns);
        let align = prop::sample::select(vec!["left", "center", "right", "none"]);
        (
            prop::collection::vec(row, 2..5),
            prop::collection::vec(align, columns),
        )
            .prop_map(|(rows, align)| {
                let mut table = Spec::new(Kind::Table);
                if align.iter().any(|&a| a != "none") {
                    table = table.attr("align", align.join(" "));
                }
                table.children(rows.into_iter().enumerate().map(|(n, cells)| {
                    let row = Spec::new(Kind::TableRow).children(
                        cells
                            .into_iter()
                            .map(|c| Spec::new(Kind::TableCell).children(c)),
                    );
                    if n == 0 {
                        row.attr("header", "true")
                    } else {
                        row
                    }
                }))
            })
    })
}

fn blocks() -> BoxedStrategy<Spec> {
    let leaf = prop_oneof![
        5 => table(),
        2 => words().prop_map(|w| Spec::paragraph_of(vec![w])),
        1 => Just(Spec::code_block(None, "x\n")),
    ];
    leaf.prop_recursive(2, 12, 3, |inner| {
        let some = prop::collection::vec(inner, 1..3);
        prop_oneof![
            some.clone().prop_map(Spec::block_quote),
            prop::collection::vec(some.clone(), 1..3).prop_map(Spec::bullet_list),
            some.prop_map(|blocks| {
                Spec::new(Kind::DefinitionList).child(
                    Spec::new(Kind::DefinitionItem)
                        .child(Spec::new(Kind::Term).child(Spec::text("t")))
                        .child(Spec::new(Kind::Definition).children(blocks)),
                )
            }),
        ]
    })
    .boxed()
}

fn document(blocks: &[Spec]) -> omega_core::Tree {
    Spec::new(Kind::Section { level: 1 })
        .child(Spec::new(Kind::Title).child(Spec::text("T")))
        .children(blocks.iter().cloned())
        .to_tree()
}

/// The same blocks with each cell a paragraph of its own, and a bullet list for
/// a definition list: what is lost without a table isn't the table's.
fn flat(blocks: &[Spec]) -> Vec<Spec> {
    let mut out = Vec::new();
    for block in blocks {
        if block.kind == Kind::Table {
            let cells = block.children.iter().flat_map(|row| &row.children);
            let cells = cells.filter(|cell| !cell.children.is_empty());
            out.extend(cells.map(|cell| Spec::paragraph_of(cell.children.clone())));
        } else if block.kind == Kind::DefinitionList {
            // Two bullet lists side by side are one to Pandoc.
            let item = &block.children[0].children;
            let term = Spec::paragraph_of(item[0].children.clone());
            let held = std::iter::once(term).chain(flat(&item[1].children));
            out.push(Spec::bullet_list(vec![held.collect()]));
        } else {
            out.push(Spec {
                children: flat(&block.children),
                ..block.clone()
            });
        }
    }
    out
}

fn lost(blocks: &[Spec], writer: &dyn Project, reader: &dyn Embed) -> Option<String> {
    let tree = document(blocks);
    let text = writer.project(&tree, "");
    (means(reader, &text) != tree.semantic("")).then_some(text)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1500))]

    #[test]
    fn generated_tables_keep_their_meaning(blocks in prop::collection::vec(blocks(), 1..4)) {
        for (name, writer, reader) in formats() {
            if let Some(text) = lost(&blocks, writer, &*reader)
                && lost(&flat(&blocks), writer, &*reader).is_none()
            {
                let tree = document(&blocks);
                let (want, got) = (tree.semantic(""), means(&*reader, &text));
                let at = want.iter().zip(&got).position(|(a, b)| a != b);
                let at = at.unwrap_or(want.len().min(got.len()));
                panic!("{name}: {text}\nwanted {:?}\ngot {:?}", want.get(at), got.get(at));
            }
        }
    }
}

// Writes.

/// The ID of the `nth` node of `kind`.
fn nth(session: &Session<impl Embed>, kind: &Kind, nth: usize) -> Id {
    let tree = session.tree();
    let mut found = tree
        .preorder()
        .into_iter()
        .filter(|&n| tree.node(n).kind == *kind);
    session.id(found.nth(nth).expect("that many"))
}

fn write_cell<E: Embed>(
    reader: E,
    source: &str,
    n: usize,
    text: &str,
) -> Result<String, ReplaceError> {
    let mut session = Session::open(reader, source.to_owned());
    let id = nth(&session, &Kind::TableCell, n);
    session.replace_block(id, text)?;
    assert_eq!(nth(&session, &Kind::TableCell, n), id);
    Ok(session.flush().to_owned())
}

#[test]
fn a_cell_is_written_in_place() {
    let gfm = || Panache::new(GFM);
    // Rows of the same length stay so where the text fits.
    let padded = "| a   | b  |\n|-----|----|\n| one | 2  |\n";
    assert_eq!(
        write_cell(gfm(), padded, 2, "x").unwrap(),
        padded.replace("one", "x  ")
    );
    assert_eq!(
        write_cell(gfm(), padded, 2, "longer").unwrap(),
        padded.replace("one", "longer")
    );
    // Rows of any length: what follows moves over.
    let ragged = "| a | b |\n|---|---|\n| one | 2 |\n| x |\n| | |\n";
    assert_eq!(
        write_cell(gfm(), ragged, 2, "`y`\n").unwrap(),
        ragged.replace("one", "`y`")
    );
    assert_eq!(
        write_cell(gfm(), ragged, 2, "").unwrap(),
        ragged.replace("one", "")
    );
    assert_eq!(
        write_cell(gfm(), ragged, 5, "z").unwrap(),
        ragged.replace("| x |\n", "| x | z\n")
    );
    assert_eq!(
        write_cell(gfm(), ragged, 7, "z").unwrap(),
        ragged.replace("| | |", "| | z |")
    );
    assert_eq!(
        write_cell(gfm(), ragged, 3, "p \\| q").unwrap(),
        ragged.replace('2', "p \\| q")
    );
    for (text, why) in [("p | q", "Cell"), ("a\nb", "CellLines")] {
        let refused = write_cell(gfm(), ragged, 3, text).unwrap_err();
        assert!(format!("{refused:?}").starts_with(why), "{refused:?}");
    }

    let simple = "===  ====\na    b\n===  ====\none  2\nx\n===  ====\n";
    assert_eq!(
        write_cell(Rst, simple, 2, "*y*").unwrap(),
        simple.replace("one", "*y*")
    );
    assert_eq!(
        write_cell(Rst, simple, 2, "x").unwrap(),
        simple.replace("one", "x  ")
    );
    assert_eq!(
        write_cell(Rst, simple, 3, "longer").unwrap(),
        simple.replace('2', "longer")
    );
    assert_eq!(
        write_cell(Rst, simple, 5, "z").unwrap(),
        simple.replace("x\n", "x    z\n")
    );
    assert_eq!(
        write_cell(Rst, simple, 0, "abc").unwrap(),
        simple.replace("a  ", "abc")
    );
    // Too wide, a list, and nothing in the first column, which would be a line
    // of the row above.
    for (n, text) in [(2, "four"), (3, "- x"), (4, "")] {
        assert!(write_cell(Rst, simple, n, text).is_err(), "{text:?}");
    }

    let grid =
        "+-----+----+\n| a   | b  |\n+=====+====+\n| one | 2  |\n| two |    |\n+-----+----+\n";
    let mut session = Session::open(Rst, grid.to_owned());
    let cell = nth(&session, &Kind::TableCell, 2);
    assert_eq!(session.own_text(cell).unwrap(), "one two");
    // What the cell says already changes nothing.
    session.replace_block(cell, "one two").unwrap();
    assert_eq!(session.flush(), grid);
    session.replace_block(cell, "x").unwrap();
    assert_eq!(
        session.flush(),
        grid.replace("one", "x  ").replace("two", "   ")
    );
    assert_eq!(
        write_cell(Rst, grid, 3, "").unwrap(),
        grid.replace('2', " ")
    );
    assert!(write_cell(Rst, grid, 2, "wider").is_err());
}

#[test]
fn a_table_and_its_rows_under_writes() {
    let gfm = "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nend\n";
    let simple = ".. omega:align left none\n\n=  =\na  b\n=  =\n1  2\n3  4\n=  =\n\nend\n";
    let grid =
        "+---+---+\n| a | b |\n+===+===+\n| 1 | 2 |\n+---+---+\n| 3 | 4 |\n+---+---+\n\nend\n";
    let marked = "<!-- omega:table -->\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nend\n";
    fn check<E: Embed + Clone>(reader: E, text: &str, first_row: &str) {
        let open = || Session::open(reader.clone(), text.to_owned());
        // A row goes with its line, the header and the only row stay.
        let mut s = open();
        s.delete(nth(&s, &Kind::TableRow, 1)).unwrap();
        assert_eq!(s.flush(), text.replacen(first_row, "", 1));
        let mut other = open();
        other.delete(nth(&other, &Kind::TableRow, 2)).unwrap();
        let last_row = first_row.replace('1', "3").replace('2', "4");
        assert_eq!(other.flush(), text.replacen(&last_row, "", 1));
        assert!(s.delete(nth(&s, &Kind::TableRow, 1)).is_err());
        assert!(s.delete(nth(&s, &Kind::TableRow, 0)).is_err());
        // The table goes and moves whole, its comment with it.
        let mut s = open();
        s.delete(nth(&s, &Kind::Table, 0)).unwrap();
        assert_eq!(s.flush(), "end\n");
        let mut s = open();
        let (table, root) = (nth(&s, &Kind::Table, 0), s.id(s.tree().root()));
        s.move_block(table, root, 1).unwrap();
        let body = text.strip_suffix("\n\nend\n").unwrap();
        assert_eq!(s.flush().trim_end(), format!("end\n\n{body}"));
        // Nothing goes in beside the rows or the cells, and a row has no place
        // outside its table.
        let mut s = open();
        let (table, row) = (nth(&s, &Kind::Table, 0), nth(&s, &Kind::TableRow, 1));
        let root = s.id(s.tree().root());
        assert!(s.insert_source(table, 1, "x\n").is_err());
        assert!(s.insert_source(row, 1, "x\n").is_err());
        assert!(s.move_block(row, root, 0).is_err());
        assert!(matches!(
            s.replace_block(row, "x\n"),
            Err(ReplaceError::Container(_) | ReplaceError::Write(WriteError::NotABlock(_)))
        ));
        assert_eq!(s.flush(), text);
    }
    check(Panache::new(GFM), gfm, "| 1 | 2 |\n");
    check(Panache::new(Flavor::Pandoc), gfm, "| 1 | 2 |\n");
    check(Panache::new(Flavor::CommonMark), marked, "| 1 | 2 |\n");
    check(Rst, simple, "1  2\n");
    check(Rst, grid, "| 1 | 2 |\n+---+---+\n");
}

#[test]
fn edits_to_different_rows_merge() {
    fn check<E: Embed + Clone>(reader: &E, base: &str) {
        let ours = base.replace("one", "ONE");
        let theirs = base.replace("two", "TWO");
        let merged = merge3(reader, base, &ours, &theirs).map(|m| m.text);
        assert_eq!(merged.ok(), Some(ours.replace("two", "TWO")), "{base}");
        // The same cell on both sides is a conflict.
        let theirs = base.replace("one", "uno");
        assert!(merge3(reader, base, &ours, &theirs).is_err());
    }
    check(
        &Panache::new(GFM),
        "x\n\n| a | b |\n|---|---|\n| one | 2 |\n| two | 4 |\n\ny\n",
    );
    check(
        &Rst,
        "x\n\n===  =\na    b\n===  =\none  2\ntwo  4\n===  =\n\ny\n",
    );
}

#[test]
fn a_table_is_put_through_a_view() {
    let rst = "=  =\na  b\n=  =\n1  2\n=  =\n";
    let mut session = Session::open(Rst, rst.to_owned());
    let id = nth(&session, &Kind::Table, 0);
    let via = Via {
        reader: &Panache::new(GFM),
        writer: &Gfm,
    };
    let view = session.view_blocks(&[id], via).unwrap();
    let edited = view.replace("| 1 |", "| wider than it was |");
    session.put(id, &edited, via, &RstProjector).unwrap();
    assert_eq!(
        session.flush(),
        "=================  =\na                  b\n=================  =\nwider than it was  2\n=================  =\n"
    );
}
