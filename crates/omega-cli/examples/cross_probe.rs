//! The measuring half of `tools/spec_examples.py cross`: for each Markdown
//! document on standard input (NUL-separated), take the trip
//! Markdown → Ω → rST view → Ω → Markdown view, the way `omega view --as rst`
//! and `omega view --as md` do (through `Session`), and say what came back, as
//! one JSON line per document, flushed as it goes.
//!
//! ```sh
//! cargo run --release -p omega-cli --example cross_probe -- commonmark < docs
//! ```
//!
//! Fields: `stage` (`ok`, or the step that panicked: `read`, `rst`, `reread`,
//! `md`), `panic` (where, else null), `locks` (locked blocks in the Markdown
//! reading), `exact` (the returned Markdown is the input, byte for byte),
//! `meaning_rst` (Ω's meaning of the rST text equals that of the Markdown, the
//! L3 corpus test's check), `meaning_back` (the returned Markdown means what
//! the input meant, same flavor), `first_diff` (the first node whose kind
//! differs, as `before -> after`, else empty) and `rst_lines` (the rST text's length).
//! `rst` and `back` hold the two texts only with `--texts`.

use std::cell::RefCell;
use std::io::{Read as _, Write as _};
use std::panic::{AssertUnwindSafe, catch_unwind};

use omega_core::{Embed, Kind, Session};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};

thread_local! {
    static PANICKED: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn main() {
    let mut args = std::env::args().skip(1);
    let flavor = args
        .next()
        .and_then(|name| Flavor::from_name(&name))
        .expect("usage: cross_probe commonmark|gfm|pandoc [--texts] < NUL-separated documents");
    let texts = args.next().as_deref() == Some("--texts");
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
        writeln!(out, "{}", probe(source, flavor, texts)).expect("standard output");
        out.flush().expect("standard output");
    }
}

type Semantic = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

struct Trip {
    locks: usize,
    exact: bool,
    meaning_rst: bool,
    meaning_back: bool,
    first_diff: String,
    rst: String,
    back: String,
}

fn step<T>(stage: &mut &'static str, name: &'static str, f: impl FnOnce() -> T) -> T {
    *stage = name;
    f()
}

fn trip(source: &str, flavor: Flavor, stage: &mut &'static str) -> Trip {
    let panache = Panache::new(flavor);
    let session = step(stage, "read", || Session::open(panache, source.to_owned()));
    let locks = session
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| matches!(session.tree().node(n).kind, Kind::Locked { .. }))
        .count();
    let before: Semantic = session.tree().semantic(source);
    let rst = step(stage, "rst", || session.view(&RstProjector));
    let from_rst = step(stage, "reread", || Session::open(Rst, rst.clone()));
    let meaning_rst = from_rst.tree().semantic(&rst) == before;
    let back = step(stage, "md", || match flavor {
        Flavor::CommonMark => from_rst.view(&CommonMark),
        Flavor::Gfm => from_rst.view(&Gfm),
        Flavor::Pandoc => from_rst.view(&Pandoc),
    });
    let again = step(stage, "reread", || Panache::new(flavor).embed(&back));
    let after = again.semantic(&back);
    let meaning_back = after == before;
    let name = |row: Option<&(usize, Kind, _)>| {
        row.map_or_else(
            || "end".to_owned(),
            |r| {
                let full = format!("{:?}", r.1);
                full.split([' ', '{', '(']).next().unwrap_or("?").to_owned()
            },
        )
    };
    let first_diff = if meaning_back {
        String::new()
    } else {
        let at = before
            .iter()
            .zip(&after)
            .position(|(x, y)| x != y)
            .unwrap_or(before.len().min(after.len()));
        format!("{} -> {}", name(before.get(at)), name(after.get(at)))
    };
    Trip {
        locks,
        exact: back == source,
        meaning_rst,
        meaning_back,
        first_diff,
        rst,
        back,
    }
}

fn probe(source: &str, flavor: Flavor, texts: bool) -> String {
    PANICKED.with(|p| p.borrow_mut().take());
    let mut stage = "ok";
    let done = catch_unwind(AssertUnwindSafe(|| trip(source, flavor, &mut stage)));
    let panic = PANICKED.with(|p| p.borrow_mut().take());
    let quoted = |s: Option<&str>| s.map_or_else(|| "null".to_owned(), json);
    match done {
        Ok(t) => format!(
            "{{\"stage\":\"ok\",\"panic\":null,\"locks\":{},\"exact\":{},\"meaning_rst\":{},\"meaning_back\":{},\"first_diff\":{},\"rst_lines\":{},\"rst\":{},\"back\":{}}}",
            t.locks,
            t.exact,
            t.meaning_rst,
            t.meaning_back,
            json(&t.first_diff),
            t.rst.lines().count(),
            quoted(texts.then_some(t.rst.as_str())),
            quoted(texts.then_some(t.back.as_str())),
        ),
        Err(_) => format!(
            "{{\"stage\":\"{stage}\",\"panic\":{},\"locks\":0,\"exact\":false,\"meaning_rst\":false,\"meaning_back\":false,\"first_diff\":\"\",\"rst_lines\":0,\"rst\":null,\"back\":null}}",
            quoted(panic.as_deref()),
        ),
    }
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
