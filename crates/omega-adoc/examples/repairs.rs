//! Measure `omega-adoc` over a directory of `.adoc` files: how many print
//! back byte for byte, and where the crate's tree had to be repaired.
//!
//! `cargo run --release -p omega-adoc --example repairs -- DIR [-v] [--variants] [--sem]`
//!
//! `--sem` also reads each file into Ω's semantic tree (`omega sem`) and
//! counts malformed trees, locked text, files whose text is unread from a
//! two-line heading on, and the semantic node kinds.
//!
//! `--variants` also reads each file with CRLF line endings, with a byte
//! order mark, and without its final newline, and checks that each variant
//! prints back exactly and has the same nodes as the file itself.
//!
//! For a corpus that isn't in the repository, such as git's documentation
//! (`tasks/closed/261220-omega-adoc-stage-0.md`). `omega roundtrip --root DIR
//! adoc` gives the same exactness figure; this adds the repairs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use omega_adoc::{Repair, parse_with_repairs};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let variants = args.iter().any(|a| a == "--variants");
    let sem = args.iter().any(|a| a == "--sem");
    let mut sem_kinds: BTreeMap<String, usize> = BTreeMap::new();
    let (mut malformed, mut locked, mut unread) = (0, 0, 0);
    let Some(dir) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("usage: repairs DIR [-v] [--variants] [--sem]");
        std::process::exit(2);
    };
    let mut files = Vec::new();
    walk(Path::new(dir), &mut files);
    files.sort();

    let (mut exact, mut total, mut repaired_files) = (0, 0, 0);
    let mut variant_failures = 0;
    let (mut directives, mut nested) = (0, 0);
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let started = Instant::now();
    for path in &files {
        let Ok(source) = std::fs::read_to_string(path) else {
            eprintln!("{}: not UTF-8 or unreadable", path.display());
            continue;
        };
        total += 1;
        let (tree, repairs) = parse_with_repairs(&source);
        if tree.to_string() == source {
            exact += 1;
        } else {
            println!("MISMATCH {}", path.display());
        }
        if !repairs.is_empty() {
            repaired_files += 1;
        }
        for node in tree.descendants() {
            if node.kind() == omega_adoc::SyntaxKind::DIRECTIVE {
                directives += 1;
                use omega_adoc::SyntaxKind::{DOCUMENT, PREAMBLE, SECTION};
                if node
                    .parent()
                    .is_some_and(|p| !matches!(p.kind(), DOCUMENT | SECTION | PREAMBLE))
                {
                    nested += 1;
                }
            }
        }
        if sem {
            use omega_core::{Embed, Kind};
            let tree = omega_adoc::Adoc.embed(&source);
            if tree.check(source.len()).is_err() {
                malformed += 1;
                println!("MALFORMED {}", path.display());
            }
            let mut file_locked = false;
            for id in tree.preorder() {
                let key = match &tree.node(id).kind {
                    Kind::Opaque { kind, .. } => {
                        if kind == omega_adoc::TWO_LINE_HEADING {
                            unread += 1;
                        }
                        format!("Opaque:{kind}")
                    }
                    Kind::Locked { .. } => {
                        file_locked = true;
                        "Locked".to_owned()
                    }
                    Kind::Section { level } => format!("Section:{level}"),
                    other => format!("{other:?}"),
                };
                *sem_kinds.entry(key).or_default() += 1;
            }
            if file_locked {
                locked += 1;
                println!("LOCKED {}", path.display());
            }
        }
        if variants {
            let nodes = shape(&tree);
            let crlf = source.replace('\n', "\r\n");
            let bom = format!("\u{feff}{source}");
            let bare = source.strip_suffix('\n').unwrap_or(&source).to_owned();
            for (name, text) in [("crlf", crlf), ("bom", bom), ("no final newline", bare)] {
                let tree = parse_with_repairs(&text).0;
                if tree.to_string() != text || shape(&tree) != nodes {
                    variant_failures += 1;
                    println!("VARIANT {name} {}", path.display());
                }
            }
        }
        for repair in &repairs {
            let key = match repair {
                Repair::Unanchored { context } => format!("unanchored {context}"),
                Repair::Panicked => "parser panicked".to_owned(),
                Repair::Clamped { kind, .. } => format!("clamped {kind:?}"),
                Repair::Dropped { kind, .. } => format!("dropped {kind:?}"),
            };
            *kinds.entry(key).or_default() += 1;
            if verbose {
                println!("{}: {repair:?}", path.display());
            }
        }
    }
    println!(
        "{exact}/{total} exact; {repaired_files} files with repairs; {:.0?}",
        started.elapsed()
    );
    println!("{directives} directive lines, {nested} of them inside a block other than a section");
    for (kind, count) in kinds {
        println!("  {count:6} {kind}");
    }
    if variants {
        println!("variants (CRLF, BOM, no final newline): {variant_failures} failed");
    }
    if sem {
        println!(
            "sem: {malformed} malformed, {locked} with locked text, {unread} unread from a two-line heading on"
        );
        for (kind, count) in sem_kinds {
            println!("  {count:6} {kind}");
        }
    }
}

/// The nodes of `tree`, by kind and depth, in order. Blank lines are left
/// out: taking the final newline off a file that ends in a blank line takes
/// that line away.
fn shape(tree: &omega_adoc::SyntaxNode) -> Vec<(usize, omega_adoc::SyntaxKind)> {
    let mut out = Vec::new();
    let mut depth = 0;
    for event in tree.preorder() {
        match event {
            rowan::WalkEvent::Enter(node) => {
                if node.kind() != omega_adoc::SyntaxKind::BLANK_LINE {
                    out.push((depth, node.kind()));
                }
                depth += 1;
            }
            rowan::WalkEvent::Leave(_) => depth -= 1,
        }
    }
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e == "adoc") {
            out.push(path);
        }
    }
}
