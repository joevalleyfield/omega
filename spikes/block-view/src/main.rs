//! Throwaway block view: opens a `.md` or `.rst` file in a session and serves
//! a page that shows its blocks and calls the session's operations.
//!
//! `block-view-spike FILE [--port N]`, then open the printed address. Plain
//! standard library, one request at a time. Not for use beyond trying the
//! contract in the README ("Block view"); see
//! `tasks/open/261018-block-view-skeleton.md`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use omega_core::{Embed, Id, Kind, NodeId, Retype, Session, WriteError};
use omega_md::Panache;
use omega_rst::Rst;

const PAGE: &str = include_str!("index.html");

type Form = Vec<(String, String)>;

fn main() {
    let mut args = std::env::args().skip(1);
    let mut path = None;
    let mut port = 7878u16;
    while let Some(arg) = args.next() {
        if arg == "--port" {
            port = args.next().and_then(|p| p.parse().ok()).unwrap_or(port);
        } else {
            path = Some(arg);
        }
    }
    let Some(path) = path else {
        eprintln!("usage: block-view-spike FILE.md|FILE.rst [--port N]");
        std::process::exit(2);
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("{path}: {e}");
            std::process::exit(2);
        }
    };
    if path.ends_with(".rst") {
        serve(Rst, &path, text, port, "rst");
    } else {
        serve(Panache::default(), &path, text, port, "md");
    }
}

fn serve<E: Embed + Clone>(embedder: E, path: &str, text: String, port: u16, format: &str) {
    let mut session = Session::open(embedder.clone(), text);
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("can't listen on port {port}: {e}");
            std::process::exit(2);
        }
    };
    println!("serving {path} at http://127.0.0.1:{port}/");
    // Browsers open connections that send nothing for a while, so each
    // request is read on its own thread. Only this thread touches the session.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                if let Some(request) = read_request(&stream) {
                    let _ = tx.send((stream, request));
                }
            });
        }
    });
    for (stream, request) in rx {
        handle(stream, request, &embedder, &mut session, path, format);
    }
}

fn handle<E: Embed + Clone>(
    mut stream: TcpStream,
    (method, target, body): (String, String, String),
    embedder: &E,
    session: &mut Session<E>,
    path: &str,
    format: &str,
) {
    let (route, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
    let query = parse_form(query);
    let form = parse_form(&body);
    let (status, kind, out) = match (method.as_str(), route) {
        ("GET", "/") => ("200 OK", "text/html; charset=utf-8", PAGE.to_owned()),
        ("GET", "/state") => ("200 OK", JSON, state(session, path, format)),
        ("GET", "/can") => ("200 OK", JSON, can(embedder, session, &get(&query, "ids"))),
        ("POST", "/op") => {
            let (ok, message, select) = match run(embedder, session, &form) {
                Ok(outcome) => (true, outcome.note, outcome.select),
                Err(message) => (false, message, Vec::new()),
            };
            let select: Vec<String> = select.iter().map(|t| quote(t)).collect();
            let out = format!(
                "{{\"ok\":{ok},\"message\":{},\"select\":[{}],\"state\":{}}}",
                quote(&message),
                select.join(","),
                state(session, path, format)
            );
            ("200 OK", JSON, out)
        }
        ("POST", "/save") => {
            let message = match std::fs::write(path, session.flush()) {
                Ok(()) => String::new(),
                Err(e) => e.to_string(),
            };
            let out = format!(
                "{{\"ok\":{},\"message\":{}}}",
                message.is_empty(),
                quote(&message)
            );
            ("200 OK", JSON, out)
        }
        _ => ("404 Not Found", "text/plain", "not found".to_owned()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
        out.len()
    );
}

const JSON: &str = "application/json";

fn read_request(stream: &TcpStream) -> Option<(String, String, String)> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    let mut length = 0usize;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body).ok()?;
    Some((method, target, String::from_utf8_lossy(&body).into_owned()))
}

fn parse_form(raw: &str) -> Form {
    raw.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(key), decode(value))
        })
        .collect()
}

fn decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn get(form: &Form, key: &str) -> String {
    form.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The number inside an ID, as the page's handle for it. IDs are session
/// handles; the page only ever passes these back.
fn token(id: Id) -> String {
    format!("{id:?}")
        .chars()
        .filter(char::is_ascii_digit)
        .collect()
}

fn find<E: Embed>(session: &Session<E>, token_text: &str) -> Option<Id> {
    session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .find(|&id| token(id) == token_text)
}

fn state<E: Embed>(session: &Session<E>, path: &str, format: &str) -> String {
    format!(
        "{{\"file\":{},\"format\":{},\"text\":{},\"tree\":{}}}",
        quote(path),
        quote(format),
        quote(session.flush()),
        block(session, session.tree().root())
    )
}

/// The text of a section's title without its markers (`## `, an rST
/// underline): the source between its first and last text run.
fn title_text<E: Embed>(session: &Session<E>, section: NodeId) -> String {
    let tree = session.tree();
    let Some(&title) = tree.node(section).children.first() else {
        return String::new();
    };
    let runs = &tree.node(title).children;
    let (Some(&first), Some(&last)) = (runs.first(), runs.last()) else {
        return String::new();
    };
    let at = tree.node(first).extent().start..tree.node(last).extent().end;
    session.flush()[at]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A node, and below it the blocks it holds. Paragraphs and other leaves show
/// their text; inline content is not shown.
fn block<E: Embed>(session: &Session<E>, n: NodeId) -> String {
    let tree = session.tree();
    let node = tree.node(n);
    let id = session.id(n);
    let (name, level, container) = match &node.kind {
        Kind::Document => ("document".to_owned(), 0, true),
        Kind::Section { level } => ("section".to_owned(), *level, true),
        Kind::Paragraph => ("paragraph".to_owned(), 0, false),
        Kind::BlockQuote => ("quote".to_owned(), 0, true),
        Kind::BulletList => ("bullet list".to_owned(), 0, true),
        Kind::OrderedList => ("ordered list".to_owned(), 0, true),
        Kind::ListItem => ("item".to_owned(), 0, true),
        Kind::CodeBlock => ("code".to_owned(), 0, false),
        Kind::ThematicBreak => ("rule".to_owned(), 0, false),
        Kind::Opaque { kind, .. } => (kind.to_lowercase(), 0, false),
        other => (format!("{other:?}").to_lowercase(), 0, false),
    };
    let text = match &node.kind {
        Kind::Section { .. } => title_text(session, n),
        _ if container => String::new(),
        _ => session
            .text(id)
            .unwrap_or("(in several pieces)")
            .trim()
            .to_owned(),
    };
    let text: String = text.chars().take(400).collect();
    let children: Vec<String> = if container {
        node.children
            .iter()
            .filter(|&&c| tree.node(c).kind != Kind::Title)
            .map(|&c| block(session, c))
            .collect()
    } else {
        Vec::new()
    };
    format!(
        "{{\"id\":{},\"kind\":{},\"level\":{level},\"opaque\":{},\"text\":{},\"children\":[{}]}}",
        quote(&token(id)),
        quote(&name),
        matches!(node.kind, Kind::Opaque { .. }),
        quote(&text),
        children.join(",")
    )
}

fn why(e: &WriteError) -> String {
    match e {
        WriteError::UnknownId(_) => "That block no longer exists.".to_owned(),
        WriteError::NotABlock(_) => "That kind of block can't take this operation.".to_owned(),
        WriteError::NotContiguous(_) => "That block is in several pieces; can't edit it.".to_owned(),
        WriteError::Inexpressible(_) => {
            "Refused: this can't be written in this format without changing something else. Nothing changed."
                .to_owned()
        }
        WriteError::NotAContainer(_) => "Blocks can't go inside that.".to_owned(),
        WriteError::BadIndex(_) => "That position doesn't exist.".to_owned(),
    }
}

/// One session operation, as part of a plan for an action on a group.
enum Step {
    Move { id: Id, parent: Id, index: usize },
    Shift { section: Id, by: isize },
    SectionOut { id: Id },
    SectionIn { id: Id },
    Delete { id: Id },
}

/// What a group action will do, and the session operations that do it.
struct Plan {
    steps: Vec<Step>,
    note: String,
}

/// The selected blocks: their parent, the parent's children, and where the
/// selection sits among them. The selection must be neighbouring siblings.
struct Group {
    parent: NodeId,
    kids: Vec<NodeId>,
    first: usize,
    count: usize,
}

fn group<E: Embed>(session: &Session<E>, tokens: &[String]) -> Result<Group, String> {
    let gone = "That block no longer exists.";
    let nodes: Vec<NodeId> = tokens
        .iter()
        .map(|t| find(session, t).and_then(|id| session.node(id)).ok_or(gone))
        .collect::<Result<_, _>>()?;
    let first = *nodes.first().ok_or("Nothing is selected.")?;
    let parent = session
        .tree()
        .parent(first)
        .ok_or("The document itself can't be moved.")?;
    let kids = session.tree().node(parent).children.clone();
    let mut at: Vec<usize> = nodes
        .iter()
        .map(|n| kids.iter().position(|k| k == n))
        .collect::<Option<_>>()
        .ok_or("Select blocks that share a parent.")?;
    at.sort_unstable();
    if at.windows(2).any(|w| w[1] != w[0] + 1) {
        return Err("Select neighbouring blocks.".to_owned());
    }
    Ok(Group {
        parent,
        kids,
        first: at[0],
        count: at.len(),
    })
}

fn is_section<E: Embed>(session: &Session<E>, n: NodeId) -> bool {
    matches!(session.tree().node(n).kind, Kind::Section { .. })
}

/// A few words naming the selection, for the notes on buttons.
fn describe<E: Embed>(session: &Session<E>, members: &[NodeId]) -> String {
    let Some(&first) = members.first() else {
        return String::new();
    };
    let words = if is_section(session, first) {
        format!("section '{}'", title_text(session, first))
    } else {
        let text = session.text(session.id(first)).unwrap_or("a block");
        let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let short: String = text.chars().take(24).collect();
        format!(
            "'{short}{}'",
            if text.chars().count() > 24 { "…" } else { "" }
        )
    };
    match members.len() {
        1 => words,
        n => format!("{words} and {} more", n - 1),
    }
}

/// The next thing after a run of blocks in reading order, if it is a section
/// heading: the next sibling, or, when the run ends its section, whatever
/// follows that section (and so on up through sections).
fn next_heading<E: Embed>(session: &Session<E>, g: &Group) -> Option<NodeId> {
    let tree = session.tree();
    let (mut parent, mut after) = (g.parent, g.first + g.count);
    loop {
        if let Some(&next) = tree.node(parent).children.get(after) {
            return is_section(session, next).then_some(next);
        }
        if !is_section(session, parent) {
            return None;
        }
        let up = tree.parent(parent)?;
        if !matches!(tree.node(up).kind, Kind::Document | Kind::Section { .. }) {
            return None;
        }
        after = tree.node(up).children.iter().position(|&c| c == parent)? + 1;
        parent = up;
    }
}

/// The section a section's first blocks end up in when they leave it: the
/// last section inside the previous sibling section, or the parent.
fn landing<E: Embed>(session: &Session<E>, section: NodeId) -> String {
    let tree = session.tree();
    let Some(parent) = tree.parent(section) else {
        return "the document".to_owned();
    };
    let kids = &tree.node(parent).children;
    let at = kids.iter().position(|&c| c == section).unwrap_or(0);
    let mut cur = match at.checked_sub(1).map(|i| kids[i]) {
        Some(prev) if is_section(session, prev) => prev,
        _ => parent,
    };
    while let Some(&last) = tree.node(cur).children.last() {
        if is_section(session, last) {
            cur = last;
        } else {
            break;
        }
    }
    if is_section(session, cur) {
        format!("'{}'", title_text(session, cur))
    } else {
        "the document".to_owned()
    }
}

/// What the action `op` (up, down, out, in, delete) does to the selection, as
/// session operations. Moving a section moves everything in it. Depth changes
/// (`out`, `in`) never reorder the text: a block leaves or joins a section by
/// the section's heading moving past it, and leaves a quote or list item by
/// moving to just after it.
fn plan<E: Embed>(session: &Session<E>, tokens: &[String], op: &str) -> Result<Plan, String> {
    let g = group(session, tokens)?;
    let tree = session.tree();
    let pid = session.id(g.parent);
    let members = &g.kids[g.first..g.first + g.count];
    let who = describe(session, members);
    let parent_is_section = is_section(session, g.parent);
    let all_blocks = || members.iter().all(|&m| !is_section(session, m));
    let steps = match op {
        "up" => {
            if g.first <= usize::from(parent_is_section) {
                return Err("Already first.".to_owned());
            }
            if !all_blocks() && !is_section(session, g.kids[g.first - 1]) {
                return Err(
                    "A section comes after its parent's blocks, so it can't go above them."
                        .to_owned(),
                );
            }
            let steps = (0..g.count)
                .map(|k| Step::Move {
                    id: session.id(members[k]),
                    parent: pid,
                    index: g.first + k - 1,
                })
                .collect();
            return Ok(Plan {
                steps,
                note: format!("{who} moves up"),
            });
        }
        "down" => {
            if g.first + g.count >= g.kids.len() {
                return Err("Already last.".to_owned());
            }
            if all_blocks() && is_section(session, g.kids[g.first + g.count]) {
                return Err(
                    "A block can't pass a section on its own. 'In' puts it inside the section below."
                        .to_owned(),
                );
            }
            let steps = (0..g.count)
                .rev()
                .map(|k| Step::Move {
                    id: session.id(members[k]),
                    parent: pid,
                    index: g.first + k + 1,
                })
                .collect();
            return Ok(Plan {
                steps,
                note: format!("{who} moves down"),
            });
        }
        "delete" => {
            let steps = members
                .iter()
                .rev()
                .map(|&m| Step::Delete { id: session.id(m) })
                .collect();
            return Ok(Plan {
                steps,
                note: format!("deletes {who}"),
            });
        }
        "out" if members.iter().all(|&m| is_section(session, m)) => {
            if !parent_is_section {
                return Err("There is no section outside this to go above.".to_owned());
            }
            let title = title_text(session, g.parent);
            let steps = members
                .iter()
                .map(|&m| Step::SectionOut { id: session.id(m) })
                .collect();
            return Ok(Plan {
                steps,
                note: format!("{who} goes out, to just above '{title}'"),
            });
        }
        "in" if members.iter().all(|&m| is_section(session, m)) => {
            let Some(&next) = g
                .kids
                .get(g.first + g.count)
                .filter(|&&n| is_section(session, n))
            else {
                return Err("There is no section below to go into.".to_owned());
            };
            let steps = members
                .iter()
                .rev()
                .map(|&m| Step::SectionIn { id: session.id(m) })
                .collect();
            return Ok(Plan {
                steps,
                note: format!(
                    "{who} goes into '{}', after its blocks",
                    title_text(session, next)
                ),
            });
        }
        "out" | "in" if !all_blocks() => {
            return Err("Select only sections, or only other blocks.".to_owned());
        }
        "out" => match tree.node(g.parent).kind {
            Kind::Section { .. } => {
                if g.first != 1 || !all_blocks() {
                    return Err("Only a section's first blocks can leave it.".to_owned());
                }
                let title = title_text(session, g.parent);
                return Ok(Plan {
                    steps: vec![Step::Shift {
                        section: pid,
                        by: g.count as isize,
                    }],
                    note: format!(
                        "{who} leaves '{title}' and ends up in {}",
                        landing(session, g.parent)
                    ),
                });
            }
            Kind::BlockQuote | Kind::ListItem => {
                if g.first + g.count != g.kids.len() {
                    return Err("Only the last blocks can leave.".to_owned());
                }
                let outer = tree.parent(g.parent).ok_or("Nothing outside it.")?;
                if !matches!(
                    tree.node(outer).kind,
                    Kind::Document | Kind::Section { .. } | Kind::BlockQuote | Kind::ListItem
                ) {
                    return Err("There is no block level outside this.".to_owned());
                }
                let at = tree
                    .node(outer)
                    .children
                    .iter()
                    .position(|&c| c == g.parent)
                    .ok_or("Nothing outside it.")?;
                let steps = (0..g.count)
                    .map(|k| Step::Move {
                        id: session.id(members[k]),
                        parent: session.id(outer),
                        index: at + 1 + k,
                    })
                    .collect();
                return Ok(Plan {
                    steps,
                    note: format!("{who} moves out"),
                });
            }
            _ => return Err("Nothing outside this.".to_owned()),
        },
        "in" => {
            if all_blocks()
                && let Some(next) = next_heading(session, &g)
            {
                return Ok(Plan {
                    steps: vec![Step::Shift {
                        section: session.id(next),
                        by: -(g.count as isize),
                    }],
                    note: format!("{who} joins '{}'", title_text(session, next)),
                });
            }
            let Some(&before) = g.first.checked_sub(1).and_then(|i| g.kids.get(i)) else {
                return Err("Nothing above to go into.".to_owned());
            };
            let into = match tree.node(before).kind {
                Kind::BlockQuote => before,
                Kind::BulletList | Kind::OrderedList => *tree
                    .node(before)
                    .children
                    .last()
                    .ok_or("That list is empty.")?,
                _ => {
                    return Err(
                        "Only a heading, quote or list below can take blocks in.".to_owned()
                    );
                }
            };
            let end = tree.node(into).children.len();
            (0..g.count)
                .map(|k| Step::Move {
                    id: session.id(members[k]),
                    parent: session.id(into),
                    index: end + k,
                })
                .collect()
        }
        other => return Err(format!("unknown action {other:?}")),
    };
    Ok(Plan {
        steps,
        note: format!("{who} goes into the block above"),
    })
}

fn apply<E: Embed>(session: &mut Session<E>, steps: &[Step]) -> Result<(), String> {
    for step in steps {
        match step {
            Step::Move { id, parent, index } => session.move_block(*id, *parent, *index),
            Step::Shift { section, by } => session.shift_heading(*section, *by),
            Step::SectionOut { id } => session.section_out(*id),
            Step::SectionIn { id } => session.section_in(*id),
            Step::Delete { id } => session.delete(*id),
        }
        .map_err(|e| why(&e))?;
    }
    Ok(())
}

/// What an operation did: the blocks to leave selected, and a note.
struct Outcome {
    select: Vec<String>,
    note: String,
}

fn tokens(form: &Form) -> Vec<String> {
    get(form, "ids")
        .split(',')
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Run one action on the selection in the form, directly on `session`.
fn run_plain<E: Embed>(session: &mut Session<E>, form: &Form) -> Result<Outcome, String> {
    let op = get(form, "op");
    let selected = tokens(form);
    if matches!(op.as_str(), "up" | "down" | "out" | "in" | "delete") {
        let plan = plan(session, &selected, &op)?;
        apply(session, &plan.steps)?;
        let select = if op == "delete" { Vec::new() } else { selected };
        return Ok(Outcome {
            select,
            note: plan.note,
        });
    }
    // The rest act on one block.
    let [one] = selected.as_slice() else {
        return Err("Select just one block for this.".to_owned());
    };
    let id = find(session, one).ok_or("That block no longer exists.")?;
    let node = session.node(id).ok_or("That block no longer exists.")?;
    let number = |key: &str| -> Result<isize, String> {
        get(form, key)
            .parse()
            .map_err(|_| format!("{key} needs a number"))
    };
    let after = |session: &Session<E>| -> Result<(Id, usize), String> {
        let parent = session
            .tree()
            .parent(node)
            .ok_or("The document itself has no siblings.")?;
        let at = session
            .tree()
            .node(parent)
            .children
            .iter()
            .position(|&k| k == node)
            .unwrap_or(0);
        Ok((session.id(parent), at))
    };
    let one_block = |id: Id| vec![token(id)];
    let select = match op.as_str() {
        "merge" => {
            let (parent, at) = after(session)?;
            let parent = session.node(parent).ok_or("No parent.")?;
            let next = *session
                .tree()
                .node(parent)
                .children
                .get(at + 1)
                .ok_or("There is no block after this one.")?;
            let next = session.id(next);
            session.merge(id, next).map(|()| one_block(id))
        }
        "split" => {
            let at = usize::try_from(number("at")?).map_err(|_| "at must be positive")?;
            session.split(id, at).map(one_block)
        }
        "retype" => {
            let to = match get(form, "to").strip_prefix("heading:") {
                Some(level) => Retype::Heading {
                    level: level.parse().map_err(|_| "bad level")?,
                },
                None => Retype::Paragraph,
            };
            session.retype(id, to).map(one_block)
        }
        "insert_after" => {
            let (parent, at) = after(session)?;
            session
                .insert_source(parent, at + 1, &get(form, "text"))
                .map(|ids| ids.into_iter().map(token).collect())
        }
        "replace" => session
            .replace(id, &get(form, "text"))
            .map(|()| one_block(id)),
        other => return Err(format!("unknown action {other:?}")),
    }
    .map_err(|e| why(&e))?;
    Ok(Outcome {
        select,
        note: String::new(),
    })
}

/// Run an action. A group action is first run on a scratch copy of the
/// document, so it either happens completely or not at all.
fn run<E: Embed + Clone>(
    embedder: &E,
    session: &mut Session<E>,
    form: &Form,
) -> Result<Outcome, String> {
    if matches!(
        get(form, "op").as_str(),
        "up" | "down" | "out" | "in" | "delete"
    ) {
        let (mut scratch, scratch_form) = scratch_of(embedder, session, form)?;
        run_plain(&mut scratch, &scratch_form)?;
    }
    run_plain(session, form)
}

/// A copy of the document, and the form with its block tokens translated to
/// the copy's.
fn scratch_of<E: Embed + Clone>(
    embedder: &E,
    session: &Session<E>,
    form: &Form,
) -> Result<(Session<E>, Form), String> {
    let scratch = Session::open(embedder.clone(), session.flush().to_owned());
    let live = session.tree().preorder();
    let copy = scratch.tree().preorder();
    let translate = |t: &str| -> Option<String> {
        let node = find(session, t).and_then(|id| session.node(id))?;
        let at = live.iter().position(|&n| n == node)?;
        Some(token(scratch.id(*copy.get(at)?)))
    };
    let mut out = Form::new();
    for (key, value) in form {
        if key == "ids" {
            let moved: Option<Vec<String>> = value
                .split(',')
                .filter(|t| !t.is_empty())
                .map(&translate)
                .collect();
            out.push((
                key.clone(),
                moved.ok_or("That block no longer exists.")?.join(","),
            ));
        } else {
            out.push((key.clone(), value.clone()));
        }
    }
    Ok((scratch, out))
}

/// Which actions would work on the selection, and what each would do or why
/// it can't, found by trying each on a scratch copy of the document.
fn can<E: Embed + Clone>(embedder: &E, session: &Session<E>, ids: &str) -> String {
    let base: Form = vec![("ids".to_owned(), ids.to_owned())];
    let try_op = |pairs: &[(&str, &str)]| -> String {
        let mut form = base.clone();
        form.extend(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        );
        let outcome = scratch_of(embedder, session, &form).and_then(|(mut scratch, form)| {
            let note = match get(&form, "op").as_str() {
                op @ ("up" | "down" | "out" | "in" | "delete") => {
                    plan(&scratch, &tokens(&form), op)?.note
                }
                _ => String::new(),
            };
            run_plain(&mut scratch, &form).map(|_| note)
        });
        match outcome {
            Ok(note) => format!("{{\"ok\":true,\"note\":{}}}", quote(&note)),
            Err(reason) => format!("{{\"ok\":false,\"note\":{}}}", quote(&reason)),
        }
    };
    let list = [
        ("up", try_op(&[("op", "up")])),
        ("down", try_op(&[("op", "down")])),
        ("out", try_op(&[("op", "out")])),
        ("in", try_op(&[("op", "in")])),
        ("delete", try_op(&[("op", "delete")])),
        ("merge", try_op(&[("op", "merge")])),
        (
            "paragraph",
            try_op(&[("op", "retype"), ("to", "paragraph")]),
        ),
        ("h1", try_op(&[("op", "retype"), ("to", "heading:1")])),
        ("h2", try_op(&[("op", "retype"), ("to", "heading:2")])),
        ("h3", try_op(&[("op", "retype"), ("to", "heading:3")])),
    ];
    let body: Vec<String> = list
        .iter()
        .map(|(name, json)| format!("{}:{json}", quote(name)))
        .collect();
    format!("{{{}}}", body.join(","))
}
