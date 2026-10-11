//! Spike: how much of real rST does tree-sitter-rst actually recognize?
//!
//! A tree-sitter tree records byte ranges, not every byte, so rebuilding a
//! file from its leaves plus the gaps between them is always exact. The
//! harness round trip therefore only catches overlapping or out-of-order
//! ranges. The real measures are structural: ERROR and MISSING nodes, and
//! non-whitespace bytes that fall outside every leaf (content the grammar
//! never recognized).
//!
//! Usage, from the repo root:
//! - `cargo run -p spike-tree-sitter-rst`: harness report plus per-file metrics
//! - `cargo run -p spike-tree-sitter-rst -- --tree FILE`: dump the tree

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use omega_roundtrip::{ALL, Format, RoundTrip, discover, run};
use tree_sitter::{Node, Parser, Tree};

fn parse(source: &str) -> Tree {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rst::LANGUAGE.into())
        .expect("grammar loads");
    parser.parse(source, None).expect("parse returns a tree")
}

/// Leaves (nodes without children), in document order.
fn leaves(tree: &Tree) -> Vec<Node<'_>> {
    let mut out = Vec::new();
    let mut cursor = tree.walk();
    'walk: loop {
        let node = cursor.node();
        if node.child_count() == 0 {
            out.push(node);
        } else if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'walk;
            }
        }
    }
    out
}

struct TreeSitterRst;

impl RoundTrip for TreeSitterRst {
    fn name(&self) -> &str {
        "tree-sitter-rst"
    }

    fn handles(&self, format: Format) -> bool {
        format == Format::Rst
    }

    /// Rebuild from leaves and the gaps between them.
    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        let tree = parse(source);
        let mut out = String::with_capacity(source.len());
        let mut pos = 0;
        for leaf in leaves(&tree) {
            let (start, end) = (leaf.start_byte(), leaf.end_byte());
            if start < pos {
                return Err(format!(
                    "leaf {} at {start}..{end} overlaps or precedes byte {pos}",
                    leaf.kind()
                ));
            }
            out.push_str(&source[pos..start]);
            out.push_str(&source[start..end]);
            pos = end;
        }
        out.push_str(&source[pos..]);
        Ok(out)
    }
}

#[derive(Default)]
struct Metrics {
    errors: usize,
    missing: usize,
    uncovered: usize,
    total: usize,
    error_lines: Vec<usize>,
}

fn metrics(source: &str) -> Metrics {
    let tree = parse(source);
    let mut m = Metrics {
        total: source.bytes().filter(|b| !b.is_ascii_whitespace()).count(),
        ..Metrics::default()
    };
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.is_error() {
            m.errors += 1;
            m.error_lines.push(node.start_position().row + 1);
        }
        if node.is_missing() {
            m.missing += 1;
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    let mut pos = 0;
    for leaf in leaves(&tree) {
        let start = leaf.start_byte().max(pos);
        m.uncovered += source[pos..start]
            .bytes()
            .filter(|b| !b.is_ascii_whitespace())
            .count();
        pos = pos.max(leaf.end_byte());
    }
    m.uncovered += source[pos..]
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .count();
    m.error_lines.sort_unstable();
    m.error_lines.dedup();
    m
}

fn dump(node: Node<'_>, source: &str, depth: usize) {
    let indent = "  ".repeat(depth);
    let flag = if node.is_error() {
        " ERROR"
    } else if node.is_missing() {
        " MISSING"
    } else {
        ""
    };
    if node.child_count() == 0 {
        let text: String = source[node.byte_range()].chars().take(40).collect();
        println!(
            "{indent}{}@{}..{}{flag} {:?}",
            node.kind(),
            node.start_byte(),
            node.end_byte(),
            text
        );
    } else {
        println!(
            "{indent}{}@{}..{}{flag}",
            node.kind(),
            node.start_byte(),
            node.end_byte()
        );
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            dump(child, source, depth + 1);
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    // `--counts FILE`: named node kinds and their counts, one per line.
    if let Some(i) = args.iter().position(|a| a == "--counts") {
        let Some(path) = args.get(i + 1) else {
            eprintln!("--counts needs a file");
            return ExitCode::from(2);
        };
        let source = std::fs::read_to_string(path).expect("readable UTF-8 file");
        let tree = parse(&source);
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            if node.is_named() {
                *kinds.entry(node.kind()).or_default() += 1;
            }
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor));
        }
        for (kind, count) in kinds {
            println!("{kind} {count}");
        }
        return ExitCode::SUCCESS;
    }
    if let Some(i) = args.iter().position(|a| a == "--tree") {
        let Some(path) = args.get(i + 1) else {
            eprintln!("--tree needs a file");
            return ExitCode::from(2);
        };
        let source = std::fs::read_to_string(path).expect("readable UTF-8 file");
        dump(parse(&source).root_node(), &source, 0);
        return ExitCode::SUCCESS;
    }

    let root = Path::new(".");
    let docs = match discover(root, ALL) {
        Ok(docs) => docs,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let report = match run(&TreeSitterRst, root, &docs) {
        Ok(report) => report,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    print!("{report}");

    println!(
        "\n{:<52} {:>6} {:>7} {:>11}  error lines",
        "file", "ERROR", "MISSING", "unrecog."
    );
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut all_uncovered, mut all_total) = (0, 0);
    for doc in docs.iter().filter(|d| d.format == Format::Rst) {
        let source = std::fs::read_to_string(root.join(&doc.path)).expect("readable");
        let m = metrics(&source);
        all_uncovered += m.uncovered;
        all_total += m.total;
        let lines: Vec<String> = m.error_lines.iter().take(8).map(usize::to_string).collect();
        println!(
            "{:<52} {:>6} {:>7} {:>5}/{:<5}  {}",
            doc.path.display(),
            m.errors,
            m.missing,
            m.uncovered,
            m.total,
            lines.join(",")
        );
        let tree = parse(&source);
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            if node.is_named() {
                *kinds.entry(node.kind()).or_default() += 1;
            }
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor));
        }
    }
    println!(
        "unrecognized non-whitespace bytes, all rST: {all_uncovered}/{all_total} ({:.1}%)",
        100.0 * all_uncovered as f64 / all_total.max(1) as f64
    );
    println!("named node kinds seen: {}", kinds.len());
    if report.is_clean() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
