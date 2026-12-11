//! The measuring half of `tools/md_parse_check.py`: for each document on
//! standard input (NUL-separated), say what the Markdown front end and
//! `omega-core` make of it, as one JSON line, flushed as it goes, so that a
//! crash that can't be caught shows which document it was.
//!
//! ```sh
//! cargo run --release -p omega-md --example parse_probe -- commonmark < docs
//! ```
//!
//! Fields: `lossless` (the concrete tree prints the source; false after a
//! panic), `panic` (where the parser panicked on the document, else null),
//! `trial_panic` (where it panicked only while the core read a part apart),
//! `locks` (`[start, end, cause code, first mismatch or null]` as
//! `Session::open` gives them, in bytes) and `outline` (the concrete tree's
//! block structure: containers with their children, leaves with their first
//! and last source line; null unless the document prints back).

use std::cell::RefCell;
use std::io::{Read as _, Write as _};
use std::panic::{AssertUnwindSafe, catch_unwind};

use omega_core::{Kind, Session};
use omega_md::{Flavor, Panache, SyntaxNode, parse};
use panache_parser::syntax::SyntaxKind as Md;

thread_local! {
    static PANICKED: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn main() {
    let flavor = std::env::args()
        .nth(1)
        .and_then(|name| Flavor::from_name(&name))
        .expect("usage: parse_probe commonmark|gfm|pandoc < NUL-separated documents");
    // Only the place is kept: a panic's message may quote the document.
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map_or_else(
            || "?".to_owned(),
            |at| {
                let file = at.file().rsplit("crates/").next().unwrap_or("?");
                format!("{file}:{}", at.line())
            },
        );
        PANICKED.with(|p| *p.borrow_mut() = Some(place));
    }));
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .expect("UTF-8 on standard input");
    let mut out = std::io::stdout().lock();
    for source in input.split_terminator('\0') {
        writeln!(out, "{}", probe(source, flavor)).expect("standard output");
        out.flush().expect("standard output");
    }
}

fn take_panic() -> Option<String> {
    PANICKED.with(|p| p.borrow_mut().take())
}

fn probe(source: &str, flavor: Flavor) -> String {
    take_panic();
    let cst = catch_unwind(AssertUnwindSafe(|| parse(source, flavor))).ok();
    let panic = take_panic();
    let lossless = cst.as_ref().is_some_and(|c| c.to_string() == source);
    let outline = cst
        .as_ref()
        .filter(|_| lossless)
        .map(|c| outline(c, source));
    let session = Session::open(Panache::new(flavor), source.to_owned());
    let causes = session.lock_causes();
    let mut locks = Vec::new();
    for node in session.tree().preorder() {
        if !matches!(session.tree().node(node).kind, Kind::Locked { .. }) {
            continue;
        }
        let extent = session.tree().node(node).extent();
        let id = session.id(node);
        let (code, mismatch) = causes
            .iter()
            .find(|(i, _)| *i == id)
            .map_or(("?", None), |(_, d)| (d.cause.code(), d.mismatch));
        let mismatch = mismatch.map_or_else(|| "null".to_owned(), |m| m.to_string());
        locks.push(format!(
            "[{},{},\"{code}\",{mismatch}]",
            extent.start, extent.end
        ));
    }
    assert_eq!(
        session.flush(),
        source,
        "an unedited session changed its text"
    );
    let trial_panic = take_panic().filter(|_| panic.is_none());
    let quoted = |s: Option<String>| s.map_or_else(|| "null".to_owned(), |s| json(&s));
    format!(
        "{{\"lossless\":{lossless},\"panic\":{},\"trial_panic\":{},\"locks\":[{}],\"outline\":{}}}",
        quoted(panic),
        quoted(trial_panic),
        locks.join(","),
        quoted(outline),
    )
}

fn json(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn outline(cst: &SyntaxNode, source: &str) -> String {
    // A line ends at LF, CRLF or a lone CR, as the references read them.
    let bytes = source.as_bytes();
    let starts: Vec<usize> = std::iter::once(0)
        .chain(bytes.iter().enumerate().filter_map(|(i, &b)| {
            let ends = b == b'\n' || (b == b'\r' && bytes.get(i + 1) != Some(&b'\n'));
            ends.then_some(i + 1)
        }))
        .collect();
    children(cst, &starts).join(",")
}

fn children(node: &SyntaxNode, starts: &[usize]) -> Vec<String> {
    let mut out = Vec::new();
    for child in node.children() {
        describe(&child, starts, &mut out);
    }
    out
}

fn describe(node: &SyntaxNode, starts: &[usize], out: &mut Vec<String>) {
    let container = |name: &str| format!("{name}({})", children(node, starts).join(","));
    let leaf = |name: &str| format!("{name}@{}", lines(node, starts));
    match node.kind() {
        Md::BLANK_LINE | Md::REFERENCE_DEFINITION => {}
        // GFM's alert is a wrapper inside its quote; the references read the
        // quote alone.
        Md::ALERT => {
            for child in node.children() {
                describe(&child, starts, out);
            }
        }
        Md::BLOCK_QUOTE => out.push(container("quote")),
        Md::LIST => {
            let ordered = node
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == Md::LIST_MARKER)
                .is_some_and(|t| !matches!(t.text(), "-" | "*" | "+"));
            out.push(container(if ordered { "ol" } else { "ul" }));
        }
        Md::LIST_ITEM => out.push(container("li")),
        // An empty item has a `PLAIN` holding its line ending, which Ω's
        // tree and the references don't count as a paragraph.
        Md::PLAIN if node.text().to_string().trim().is_empty() => {}
        Md::PARAGRAPH | Md::PLAIN => out.push(leaf("p")),
        Md::HEADING => out.push(leaf(&format!("h{}", level(node)))),
        Md::CODE_BLOCK => out.push(leaf("code")),
        Md::HORIZONTAL_RULE => out.push(leaf("hr")),
        Md::HTML_BLOCK | Md::HTML_BLOCK_RAW | Md::HTML_BLOCK_DIV | Md::COMMENT => {
            out.push(leaf("html"));
        }
        Md::PIPE_TABLE | Md::SIMPLE_TABLE | Md::MULTILINE_TABLE | Md::GRID_TABLE => {
            out.push(leaf("table"));
        }
        other => out.push(leaf(&format!("{other:?}").to_lowercase())),
    }
}

fn level(heading: &SyntaxNode) -> usize {
    for token in heading
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
    {
        match token.kind() {
            Md::ATX_HEADING_MARKER => return token.text().len(),
            Md::SETEXT_HEADING_UNDERLINE => {
                return if token.text().starts_with('=') { 1 } else { 2 };
            }
            _ => {}
        }
    }
    0
}

/// The first and last lines (from 0) holding a node's own text: line endings,
/// indentation and quote markers aside.
fn lines(node: &SyntaxNode, starts: &[usize]) -> String {
    let own: Vec<_> = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| {
            // A quoted paragraph can end with the next line's `> `.
            !matches!(
                t.kind(),
                Md::BLOCK_QUOTE_MARKER | Md::LINE_PREFIX | Md::BLANK_LINE
            ) && !t.text().trim().is_empty()
        })
        .collect();
    let line = |at: usize| starts.partition_point(|&s| s <= at) - 1;
    match (own.first(), own.last()) {
        (Some(first), Some(last)) => {
            let first = usize::from(first.text_range().start());
            let end = usize::from(last.text_range().start()) + last.text().trim_end().len();
            format!("{}-{}", line(first), line(end.saturating_sub(1)))
        }
        _ => "?".to_owned(),
    }
}
