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
//! `rst` and `back` hold the two texts only with `--texts`. With `--rows`,
//! `rows` holds Ω's meaning of the input and of what came back, as
//! `[before, after]` lists of `[depth, kind, attributes]`, for a document whose
//! meaning changed (else null).
//!
//! With `--from-rst` the trip runs the other way: the documents are rST, and
//! go rST → Ω → Markdown view (in the flavor) → Ω → rST view. The field names
//! stay: `rst` and `rst_lines` then hold the middle (Markdown) text, `back`
//! the returned rST.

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
    let options: Vec<String> = args.collect();
    let has = |name: &str| options.iter().any(|o| o == name);
    let asked = Asked {
        texts: has("--texts"),
        rows: has("--rows"),
        from_rst: has("--from-rst"),
    };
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
        writeln!(out, "{}", probe(source, flavor, asked)).expect("standard output");
        out.flush().expect("standard output");
    }
}

type Semantic = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

#[derive(Clone, Copy)]
struct Asked {
    texts: bool,
    rows: bool,
    from_rst: bool,
}

struct Trip {
    locks: usize,
    exact: bool,
    meaning_rst: bool,
    meaning_back: bool,
    first_diff: String,
    rst: String,
    back: String,
    before: Semantic,
    after: Semantic,
}

fn step<T>(stage: &mut &'static str, name: &'static str, f: impl FnOnce() -> T) -> T {
    *stage = name;
    f()
}

fn markdown<E: Embed>(session: &Session<E>, flavor: Flavor) -> String {
    match flavor {
        Flavor::CommonMark => session.view(&CommonMark),
        Flavor::Gfm => session.view(&Gfm),
        Flavor::Pandoc => session.view(&Pandoc),
    }
}

fn locked<E: Embed>(session: &Session<E>) -> usize {
    session
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| matches!(session.tree().node(n).kind, Kind::Locked { .. }))
        .count()
}

fn trip(source: &str, flavor: Flavor, from_rst: bool, stage: &mut &'static str) -> Trip {
    let panache = Panache::new(flavor);
    // (locked blocks, meaning of the input, middle text, its meaning, returned
    // text, its meaning)
    let (locks, before, middle, between, back, after) = if from_rst {
        let session = step(stage, "read", || Session::open(Rst, source.to_owned()));
        let before = session.tree().semantic(source);
        let md = step(stage, "md", || markdown(&session, flavor));
        let there = step(stage, "reread", || {
            Session::open(Panache::new(flavor), md.clone())
        });
        let between = there.tree().semantic(&md);
        let back = step(stage, "rst", || there.view(&RstProjector));
        let after = step(stage, "reread", || Rst.embed(&back).semantic(&back));
        (locked(&session), before, md, between, back, after)
    } else {
        let session = step(stage, "read", || Session::open(panache, source.to_owned()));
        let before = session.tree().semantic(source);
        let rst = step(stage, "rst", || session.view(&RstProjector));
        let there = step(stage, "reread", || Session::open(Rst, rst.clone()));
        let between = there.tree().semantic(&rst);
        let back = step(stage, "md", || markdown(&there, flavor));
        let after = step(stage, "reread", || {
            Panache::new(flavor).embed(&back).semantic(&back)
        });
        (locked(&session), before, rst, between, back, after)
    };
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
        meaning_rst: between == before,
        meaning_back,
        first_diff,
        rst: middle,
        back,
        before,
        after,
    }
}

/// Meaning rows as a JSON list of `[depth, kind, {attribute: value}]`.
fn rows(semantic: &Semantic) -> String {
    let rows: Vec<String> = semantic
        .iter()
        .map(|(depth, kind, attrs)| {
            let attrs: Vec<String> = attrs
                .iter()
                .map(|(k, v)| format!("{}:{}", json(k), json(v)))
                .collect();
            format!(
                "[{depth},{},{{{}}}]",
                json(&format!("{kind:?}")),
                attrs.join(",")
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

fn probe(source: &str, flavor: Flavor, asked: Asked) -> String {
    let texts = asked.texts;
    PANICKED.with(|p| p.borrow_mut().take());
    let mut stage = "ok";
    let done = catch_unwind(AssertUnwindSafe(|| {
        trip(source, flavor, asked.from_rst, &mut stage)
    }));
    let panic = PANICKED.with(|p| p.borrow_mut().take());
    let quoted = |s: Option<&str>| s.map_or_else(|| "null".to_owned(), json);
    match done {
        Ok(t) => format!(
            "{{\"stage\":\"ok\",\"panic\":null,\"locks\":{},\"exact\":{},\"meaning_rst\":{},\"meaning_back\":{},\"first_diff\":{},\"rst_lines\":{},\"rst\":{},\"back\":{},\"rows\":{}}}",
            t.locks,
            t.exact,
            t.meaning_rst,
            t.meaning_back,
            json(&t.first_diff),
            t.rst.lines().count(),
            quoted(texts.then_some(t.rst.as_str())),
            quoted(texts.then_some(t.back.as_str())),
            if asked.rows && !t.meaning_back {
                format!("[{},{}]", rows(&t.before), rows(&t.after))
            } else {
                "null".to_owned()
            },
        ),
        Err(_) => format!(
            "{{\"stage\":\"{stage}\",\"panic\":{},\"locks\":0,\"exact\":false,\"meaning_rst\":false,\"meaning_back\":false,\"first_diff\":\"\",\"rst_lines\":0,\"rst\":null,\"back\":null,\"rows\":null}}",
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
