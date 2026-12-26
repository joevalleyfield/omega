//! Grid and simple tables, following docutils 0.23 (`isolate_grid_table`,
//! `isolate_simple_table`, `GridTableParser`, `SimpleTableParser`). Every
//! expected outline came from docutils' parser, and every expected
//! structure from the table data docutils' table parser handed to
//! `build_table`, recorded while parsing the same input.

use omega_rst::table::{Cell, Table, structure};
use omega_rst::{SyntaxKind, outline, parse};

/// Outline as depth-indented kinds, e.g. `["block_quote", "  table"]`.
fn blocks(source: &str) -> Vec<String> {
    let tree = parse(source);
    assert_eq!(tree.to_string(), source, "lossless");
    outline(&tree)
        .into_iter()
        .map(|e| format!("{}{}", "  ".repeat(e.depth), e.kind))
        .collect()
}

macro_rules! outline_test {
    ($name:ident, $source:expr, [$($kind:expr),* $(,)?]) => {
        #[test]
        fn $name() {
            let expected: Vec<String> = vec![$($kind.to_owned()),*];
            assert_eq!(blocks($source), expected);
        }
    };
}

/// The blank lines after an unclosed table were in the tree twice inside a
/// container, so the tree held more than the text.
#[test]
fn an_unclosed_table_in_a_container_leaves_the_blank_lines_after_it() {
    for source in [
        "    ===  ===\n\n",
        "- ===  ===\n\n\nx\n",
        "- a\n\n  ===  ===\n  b    c\n\n",
    ] {
        assert_eq!(parse(source).to_string(), source);
    }
}

/// Every table's structure, in document order.
fn tables(source: &str) -> Vec<Table> {
    parse(source)
        .descendants()
        .filter(|n| n.kind() == SyntaxKind::TABLE)
        .map(|n| structure(&n).expect("a TABLE node has a structure"))
        .collect()
}

fn cell(more_rows: usize, more_cols: usize, line: usize, text: &[&str]) -> Option<Cell> {
    Some(Cell {
        more_rows,
        more_cols,
        line,
        text: text.iter().map(|t| (*t).to_owned()).collect(),
    })
}

macro_rules! structure_test {
    ($name:ident, $source:expr, [$($table:expr),* $(,)?]) => {
        mod $name {
            use super::*;

            #[test]
            fn structure() {
                let expected: Vec<Table> = vec![$($table),*];
                assert_eq!(tables($source), expected);
            }
        }
    };
}

// Grid tables.
outline_test!(grid_table, "+---+---+\n| a | b |\n+---+---+\n", ["table"]);
outline_test!(
    grid_table_with_header,
    "+---+---+\n| a | b |\n+===+===+\n| c | d |\n+---+---+\n",
    ["table"]
);
outline_test!(
    grid_table_column_span,
    "+---+---+\n| a     |\n+---+---+\n| b | c |\n+---+---+\n",
    ["table"]
);
outline_test!(
    grid_table_row_span,
    "+---+---+\n| a | b |\n+---+   +\n| c |   |\n+---+---+\n",
    ["table"]
);
outline_test!(
    grid_table_multiline_cell,
    "+-----+\n| a   |\n| b   |\n+-----+\n",
    ["table"]
);
outline_test!(
    grid_table_then_paragraph,
    "+---+---+\n| a | b |\n+---+---+\n\nPara\n",
    ["table", "paragraph"]
);
outline_test!(
    grid_table_needs_blank_line_after,
    "+---+---+\n| a | b |\n+---+---+\nPara\n",
    ["table", "paragraph"]
);
outline_test!(
    grid_table_left_edge_cut,
    "+---+\n| a |\n+---+\nx\n",
    ["table", "paragraph"]
);
outline_test!(grid_table_missing_bottom_is_malformed, "+---+\n| a |\n", []);
outline_test!(
    grid_table_bottom_found_higher,
    "+---+\n| a |\n+---+\n| b |\n",
    ["table", "line_block", "  line"]
);
outline_test!(
    grid_table_ragged_right_is_malformed,
    "+---+\n| a  |\n+---+\n",
    []
);
outline_test!(
    grid_table_extra_bottom_corner_adds_a_column,
    "+---+---+\n| a | b |\n+---+-+-+\n",
    ["table"]
);
outline_test!(
    grid_table_two_header_separators,
    "+---+\n| a |\n+===+\n| b |\n+===+\n| c |\n+---+\n",
    []
);
outline_test!(
    grid_table_header_separator_last,
    "+---+\n| a |\n+===+\n",
    []
);
outline_test!(
    grid_table_in_block_quote,
    "   +---+\n   | a |\n   +---+\n",
    ["block_quote", "  table"]
);
outline_test!(
    grid_table_unexpected_indentation,
    "+---+\n| a |\n  x\n+---+\n",
    ["block_quote", "  paragraph", "table"]
);
outline_test!(
    grid_table_wide_characters,
    "+----+\n| \u{65e5} |\n+----+\n",
    ["table"]
);
outline_test!(
    grid_table_wide_characters_misaligned,
    "+---+\n| \u{65e5} |\n+---+\n",
    []
);
outline_test!(
    grid_table_in_list_item,
    "- +---+\n  | a |\n  +---+\n",
    ["bullet_list", "  list_item", "    table"]
);
outline_test!(
    grid_table_after_paragraph_line_is_text,
    "Para\n+---+\n| a |\n+---+\n",
    ["paragraph"]
);
outline_test!(grid_top_needs_inner_dash, "+-+\n| |\n+-+\n", ["paragraph"]);

// Simple tables.
outline_test!(simple_table, "===  ===\na    b\n===  ===\n", ["table"]);
outline_test!(
    simple_table_with_header,
    "===  ===\na    b\n===  ===\nc    d\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_multiline_row,
    "===  ===\na    b\n     b2\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_blank_line_inside,
    "===  ===\na    b\n\nc    d\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_column_span,
    "===  ===\na    b\n--------\nc    d\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_overflow_last_column,
    "===  ===\na    b long text\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_text_in_margin_is_malformed,
    "===  ===\naaaaa b\n===  ===\n",
    []
);
outline_test!(
    simple_table_border_length_mismatch,
    "===  ===\na    b\n===  ====\n",
    []
);
outline_test!(
    simple_table_unclosed_swallows_the_rest,
    "===  ===\na    b\n\nPara\n",
    []
);
outline_test!(
    simple_table_closed_by_border_then_blank,
    "===  ===\na    b\n===  ===\n\nPara\n",
    ["table", "paragraph"]
);
outline_test!(
    simple_table_border_then_text_continues,
    "===  ===\na    b\n===  ===\nc    d\n===  ===\n\nPara\n",
    ["table", "paragraph"]
);
outline_test!(
    simple_table_span_incomplete,
    "===  ===\na    b\n---\nc    d\n===  ===\n",
    []
);
outline_test!(
    simple_table_in_block_quote,
    "  ===  ===\n  a    b\n  ===  ===\n",
    ["block_quote", "  table"]
);
outline_test!(
    simple_table_single_column_is_transition_like,
    "=====\na\n=====\n",
    ["section_title"]
);
outline_test!(
    simple_table_three_columns,
    "=  =  =\na  b  c\n=  =  =\n",
    ["table"]
);
outline_test!(
    simple_table_first_column_empty_continues_row,
    "===  ===\na    b\n     c\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_indented_cell_text,
    "====  ===\n a    b\n====  ===\n",
    ["table"]
);
outline_test!(
    simple_table_header_then_end,
    "===  ===\na    b\n===  ===\n===  ===\n",
    ["table"]
);

// More grid tables.
outline_test!(
    grid_table_combining_characters,
    "+-----+\n| e\u{301}te |\n+-----+\n",
    ["table"]
);
outline_test!(
    grid_table_in_tab_indented_block_quote,
    "Para\n\n\t+---+\n\t| a |\n\t+---+\n",
    ["paragraph", "block_quote", "  table"]
);
outline_test!(
    grid_table_broken_top_edge,
    "+---+---+\n| a | b |\n+---+-x-+\n",
    []
);
outline_test!(
    grid_table_broken_left_edge,
    "+---+\n+ a |\n+---+\n",
    ["table"]
);
outline_test!(
    grid_table_broken_inner_edge,
    "+---+---+\n| a x b |\n+---+---+\n",
    ["table"]
);
outline_test!(
    grid_table_cell_text_with_border_chars,
    "+-------+\n| a+-|b |\n+-------+\n",
    ["table"]
);
outline_test!(
    grid_table_header_separator_partial,
    "+---+---+\n| a | b |\n+===+---+\n| c | d |\n+---+---+\n",
    ["table"]
);
outline_test!(
    grid_table_mid_border_only_corners,
    "+---+---+\n| a | b |\n+   +---+\n| c | d |\n+---+---+\n",
    ["table"]
);

// More simple tables.
outline_test!(
    simple_table_blank_line_before_first_row,
    "===  ===\n\na    b\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_span_misaligned,
    "===  ===\na    b\n------  --\nc    d\n===  ===\n",
    []
);
outline_test!(
    simple_table_span_two_columns_of_three,
    "=  =  =\na  b  c\n----  -\nd     e\n=  =  =\n",
    ["table"]
);
outline_test!(
    simple_table_combining_characters,
    "===  ===\ne\u{301}    b\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_wide_characters,
    "====  ===\n\u{65e5}    b\n====  ===\n",
    ["table"]
);
outline_test!(
    simple_table_head_separator_then_empty_body,
    "===  ===\na    b\n===  ===\n\n===  ===\n",
    ["table"]
);
outline_test!(
    simple_table_text_before_first_column_rows,
    "===  ===\n     b\na    c\n===  ===\n",
    ["table"]
);

// Structures.
structure_test!(
    grid_table,
    "+---+---+\n| a | b |\n+---+---+\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    grid_table_with_header,
    "+---+---+\n| a | b |\n+===+===+\n| c | d |\n+---+---+\n",
    [Table {
        columns: vec![3, 3],
        head: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]],
        body: vec![vec![cell(0, 0, 3, &["c"]), cell(0, 0, 3, &["d"])]]
    }]
);
structure_test!(
    grid_table_column_span,
    "+---+---+\n| a     |\n+---+---+\n| b | c |\n+---+---+\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![
            vec![cell(0, 1, 1, &["a"]), None],
            vec![cell(0, 0, 3, &["b"]), cell(0, 0, 3, &["c"])]
        ]
    }]
);
structure_test!(
    grid_table_row_span,
    "+---+---+\n| a | b |\n+---+   +\n| c |   |\n+---+---+\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![
            vec![cell(0, 0, 1, &["a"]), cell(1, 0, 1, &["b", "", ""])],
            vec![cell(0, 0, 3, &["c"]), None]
        ]
    }]
);
structure_test!(
    grid_table_multiline_cell,
    "+-----+\n| a   |\n| b   |\n+-----+\n",
    [Table {
        columns: vec![5],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a", "b"])]]
    }]
);
structure_test!(
    grid_table_then_paragraph,
    "+---+---+\n| a | b |\n+---+---+\n\nPara\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    grid_table_needs_blank_line_after,
    "+---+---+\n| a | b |\n+---+---+\nPara\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    grid_table_left_edge_cut,
    "+---+\n| a |\n+---+\nx\n",
    [Table {
        columns: vec![3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"])]]
    }]
);
structure_test!(
    grid_table_bottom_found_higher,
    "+---+\n| a |\n+---+\n| b |\n",
    [Table {
        columns: vec![3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"])]]
    }]
);
structure_test!(
    grid_table_extra_bottom_corner_adds_a_column,
    "+---+---+\n| a | b |\n+---+-+-+\n",
    [Table {
        columns: vec![3, 1, 1],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 1, 1, &["b"]), None]]
    }]
);
structure_test!(
    grid_table_in_block_quote,
    "   +---+\n   | a |\n   +---+\n",
    [Table {
        columns: vec![3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"])]]
    }]
);
structure_test!(
    grid_table_unexpected_indentation,
    "+---+\n| a |\n  x\n+---+\n",
    [Table {
        columns: vec![],
        head: vec![],
        body: vec![]
    }]
);
structure_test!(
    grid_table_wide_characters,
    "+----+\n| \u{65e5} |\n+----+\n",
    [Table {
        columns: vec![4],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["\u{65e5}"])]]
    }]
);
structure_test!(
    grid_table_in_list_item,
    "- +---+\n  | a |\n  +---+\n",
    [Table {
        columns: vec![3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"])]]
    }]
);
structure_test!(
    simple_table,
    "===  ===\na    b\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    simple_table_with_header,
    "===  ===\na    b\n===  ===\nc    d\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]],
        body: vec![vec![cell(0, 0, 3, &["c"]), cell(0, 0, 3, &["d"])]]
    }]
);
structure_test!(
    simple_table_multiline_row,
    "===  ===\na    b\n     b2\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a", ""]), cell(0, 0, 1, &["b", "b2"])]]
    }]
);
structure_test!(
    simple_table_blank_line_inside,
    "===  ===\na    b\n\nc    d\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![
            vec![cell(0, 0, 1, &["a", ""]), cell(0, 0, 1, &["b", ""])],
            vec![cell(0, 0, 3, &["c"]), cell(0, 0, 3, &["d"])]
        ]
    }]
);
structure_test!(
    simple_table_column_span,
    "===  ===\na    b\n--------\nc    d\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![
            vec![cell(0, 1, 1, &["a    b"])],
            vec![cell(0, 0, 3, &["c"]), cell(0, 0, 3, &["d"])]
        ]
    }]
);
structure_test!(
    simple_table_overflow_last_column,
    "===  ===\na    b long text\n===  ===\n",
    [Table {
        columns: vec![3, 11],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b long text"])]]
    }]
);
structure_test!(
    simple_table_closed_by_border_then_blank,
    "===  ===\na    b\n===  ===\n\nPara\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    simple_table_border_then_text_continues,
    "===  ===\na    b\n===  ===\nc    d\n===  ===\n\nPara\n",
    [Table {
        columns: vec![3, 3],
        head: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]],
        body: vec![vec![cell(0, 0, 3, &["c"]), cell(0, 0, 3, &["d"])]]
    }]
);
structure_test!(
    simple_table_in_block_quote,
    "  ===  ===\n  a    b\n  ===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    simple_table_three_columns,
    "=  =  =\na  b  c\n=  =  =\n",
    [Table {
        columns: vec![1, 1, 1],
        head: vec![],
        body: vec![vec![
            cell(0, 0, 1, &["a"]),
            cell(0, 0, 1, &["b"]),
            cell(0, 0, 1, &["c"])
        ]]
    }]
);
structure_test!(
    simple_table_first_column_empty_continues_row,
    "===  ===\na    b\n     c\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a", ""]), cell(0, 0, 1, &["b", "c"])]]
    }]
);
structure_test!(
    simple_table_indented_cell_text,
    "====  ===\n a    b\n====  ===\n",
    [Table {
        columns: vec![4, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    simple_table_header_then_end,
    "===  ===\na    b\n===  ===\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]],
        body: vec![vec![cell(0, 0, 3, &[]), cell(0, 0, 3, &[])]]
    }]
);
structure_test!(
    grid_table_combining_characters,
    "+-----+\n| e\u{301}te |\n+-----+\n",
    [Table {
        columns: vec![5],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["e\u{301}te"])]]
    }]
);
structure_test!(
    grid_table_in_tab_indented_block_quote,
    "Para\n\n\t+---+\n\t| a |\n\t+---+\n",
    [Table {
        columns: vec![3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"])]]
    }]
);
structure_test!(
    grid_table_broken_left_edge,
    "+---+\n+ a |\n+---+\n",
    [Table {
        columns: vec![3],
        head: vec![],
        body: vec![vec![cell(1, 0, 1, &["a"])], vec![None]]
    }]
);
structure_test!(
    grid_table_broken_inner_edge,
    "+---+---+\n| a x b |\n+---+---+\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 1, 1, &["a x b"]), None]]
    }]
);
structure_test!(
    grid_table_cell_text_with_border_chars,
    "+-------+\n| a+-|b |\n+-------+\n",
    [Table {
        columns: vec![7],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a+-|b"])]]
    }]
);
structure_test!(
    grid_table_header_separator_partial,
    "+---+---+\n| a | b |\n+===+---+\n| c | d |\n+---+---+\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![
            vec![cell(1, 0, 1, &[" a", "===", " c"]), cell(0, 0, 1, &["b"])],
            vec![None, cell(0, 0, 3, &["d"])]
        ]
    }]
);
structure_test!(
    grid_table_mid_border_only_corners,
    "+---+---+\n| a | b |\n+   +---+\n| c | d |\n+---+---+\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![
            vec![cell(1, 0, 1, &["a", "", "c"]), cell(0, 0, 1, &["b"])],
            vec![None, cell(0, 0, 3, &["d"])]
        ]
    }]
);
structure_test!(
    simple_table_blank_line_before_first_row,
    "===  ===\n\na    b\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 2, &["a"]), cell(0, 0, 2, &["b"])]]
    }]
);
structure_test!(
    simple_table_span_two_columns_of_three,
    "=  =  =\na  b  c\n----  -\nd     e\n=  =  =\n",
    [Table {
        columns: vec![1, 1, 1],
        head: vec![],
        body: vec![
            vec![cell(0, 1, 1, &["a  b"]), cell(0, 0, 1, &["c"])],
            vec![
                cell(0, 0, 3, &["d"]),
                cell(0, 0, 3, &[""]),
                cell(0, 0, 3, &["e"])
            ]
        ]
    }]
);
structure_test!(
    simple_table_combining_characters,
    "===  ===\ne\u{301}    b\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["e\u{301}"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    simple_table_wide_characters,
    "====  ===\n\u{65e5}    b\n====  ===\n",
    [Table {
        columns: vec![4, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["\u{65e5}"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    simple_table_head_separator_then_empty_body,
    "===  ===\na    b\n===  ===\n\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 1, &["a"]), cell(0, 0, 1, &["b"])]]
    }]
);
structure_test!(
    simple_table_text_before_first_column_rows,
    "===  ===\n     b\na    c\n===  ===\n",
    [Table {
        columns: vec![3, 3],
        head: vec![],
        body: vec![vec![cell(0, 0, 2, &["a"]), cell(0, 0, 2, &["c"])]]
    }]
);

// Tokens and structure from a node.

#[test]
fn grid_border_tokens() {
    use SyntaxKind::*;
    let tree = parse("+---+---+\n| a | b |\n+---+   +\n| c |   |\n+---+---+\n");
    let table = tree.descendants().find(|n| n.kind() == TABLE).unwrap();
    let tokens: Vec<(SyntaxKind, String)> = table
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() != NEWLINE)
        .map(|t| (t.kind(), t.text().to_owned()))
        .collect();
    let s = |k, t: &str| (k, t.to_owned());
    assert_eq!(
        tokens,
        [
            s(TABLE_BORDER, "+---+---+"),
            s(TABLE_BORDER, "|"),
            s(WHITESPACE, " "),
            s(TEXT, "a"),
            s(WHITESPACE, " "),
            s(TABLE_BORDER, "|"),
            s(WHITESPACE, " "),
            s(TEXT, "b"),
            s(WHITESPACE, " "),
            s(TABLE_BORDER, "|"),
            // The row-spanning cell's interior is text, not border.
            s(TABLE_BORDER, "+---+"),
            s(WHITESPACE, "   "),
            s(TABLE_BORDER, "+"),
            s(TABLE_BORDER, "|"),
            s(WHITESPACE, " "),
            s(TEXT, "c"),
            s(WHITESPACE, " "),
            s(TABLE_BORDER, "|"),
            s(WHITESPACE, "   "),
            s(TABLE_BORDER, "|"),
            s(TABLE_BORDER, "+---+---+"),
        ]
    );
}

#[test]
fn simple_border_tokens() {
    use SyntaxKind::*;
    let tree = parse("===  ===\na    b\n--------\nc    d\n===  ===\n");
    let table = tree.descendants().find(|n| n.kind() == TABLE).unwrap();
    let borders: Vec<String> = table
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == TABLE_BORDER)
        .map(|t| t.text().to_owned())
        .collect();
    assert_eq!(borders, ["===", "===", "--------", "===", "==="]);
}

#[test]
fn structure_of_a_non_table_is_none() {
    let tree = parse("Para\n");
    assert_eq!(structure(&tree), None);
}

#[test]
fn malformed_table_is_an_error_node() {
    let tree = parse("+---+\n| a  |\n+---+\n");
    assert!(tree.descendants().any(|n| n.kind() == SyntaxKind::ERROR));
    assert!(!tree.descendants().any(|n| n.kind() == SyntaxKind::TABLE));
}
