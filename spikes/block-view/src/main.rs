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
        ("GET", "/can") => ("200 OK", JSON, can(embedder, session, &get(&query, "id"))),
        ("POST", "/op") => {
            let (ok, message, select) = match run(session, &form) {
                Ok(select) => (true, String::new(), select),
                Err(message) => (false, message, None),
            };
            let out = format!(
                "{{\"ok\":{ok},\"message\":{},\"select\":{},\"state\":{}}}",
                quote(&message),
                select.map_or("null".to_owned(), |s| quote(&s)),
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
        Kind::Section { .. } => node
            .children
            .first()
            .and_then(|&t| session.text(session.id(t)).ok())
            .unwrap_or("")
            .trim()
            .to_owned(),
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
        WriteError::BadIndex(_) => {
            "That position doesn't exist, or it would cross another heading.".to_owned()
        }
    }
}

/// Run one operation. Returns the token of a block to select afterwards, if
/// the operation made a new one.
fn run<E: Embed>(session: &mut Session<E>, form: &Form) -> Result<Option<String>, String> {
    let op = get(form, "op");
    let id = find(session, &get(form, "id")).ok_or("That block no longer exists.")?;
    let node = session.node(id).ok_or("That block no longer exists.")?;
    let number = |key: &str| -> Result<isize, String> {
        get(form, key)
            .parse()
            .map_err(|_| format!("{key} needs a number"))
    };
    let siblings = |session: &Session<E>| -> Result<(Id, Vec<NodeId>, usize), String> {
        let parent = session
            .tree()
            .parent(node)
            .ok_or("The document itself has no siblings.")?;
        let kids = session.tree().node(parent).children.clone();
        let at = kids.iter().position(|&k| k == node).unwrap_or(0);
        Ok((session.id(parent), kids, at))
    };
    let select = |id: Id| Some(token(id));
    match op.as_str() {
        "delete" => session.delete(id).map(|()| None),
        "up" | "down" => {
            let (parent, kids, at) = siblings(session)?;
            let to = if op == "up" {
                at.checked_sub(1).ok_or("Already first.")?
            } else {
                if at + 1 >= kids.len() {
                    return Err("Already last.".to_owned());
                }
                at + 1
            };
            session.move_block(id, parent, to).map(|()| select(id))
        }
        "merge" => {
            let (_, kids, at) = siblings(session)?;
            let next = kids
                .get(at + 1)
                .ok_or("There is no block after this one.")?;
            let next = session.id(*next);
            session.merge(id, next).map(|()| select(id))
        }
        "split" => {
            let at = usize::try_from(number("at")?).map_err(|_| "at must be positive")?;
            session.split(id, at).map(select)
        }
        "retype" => {
            let to = get(form, "to");
            let to = match to.strip_prefix("heading:") {
                Some(level) => Retype::Heading {
                    level: level.parse().map_err(|_| "bad level")?,
                },
                None => Retype::Paragraph,
            };
            session.retype(id, to).map(select)
        }
        "shift" => session
            .shift_heading(id, number("by")?)
            .map(|()| select(id)),
        "insert_after" => {
            let (parent, _, at) = siblings(session)?;
            session
                .insert_source(parent, at + 1, &get(form, "text"))
                .map(|ids| ids.first().and_then(|&i| select(i)))
        }
        "replace" => session.replace(id, &get(form, "text")).map(|()| select(id)),
        other => return Err(format!("unknown operation {other:?}")),
    }
    .map_err(|e| why(&e))
}

/// Which operations would work on the block `token_text` names, found by
/// trying each on a scratch copy of the document.
fn can<E: Embed + Clone>(embedder: &E, session: &Session<E>, token_text: &str) -> String {
    let Some(id) = find(session, token_text) else {
        return "{}".to_owned();
    };
    let Some(node) = session.node(id) else {
        return "{}".to_owned();
    };
    let Some(at) = session.tree().preorder().iter().position(|&n| n == node) else {
        return "{}".to_owned();
    };
    let source = session.flush().to_owned();
    let works = |pairs: &[(&str, &str)]| -> bool {
        let mut scratch = Session::open(embedder.clone(), source.clone());
        let scratch_id = scratch.id(scratch.tree().preorder()[at]);
        let mut form: Form = vec![("id".to_owned(), token(scratch_id))];
        form.extend(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        );
        run(&mut scratch, &form).is_ok()
    };
    let list: Vec<(&str, bool)> = vec![
        ("delete", works(&[("op", "delete")])),
        ("up", works(&[("op", "up")])),
        ("down", works(&[("op", "down")])),
        ("merge", works(&[("op", "merge")])),
        ("shift_up", works(&[("op", "shift"), ("by", "-1")])),
        ("shift_down", works(&[("op", "shift"), ("by", "1")])),
        ("paragraph", works(&[("op", "retype"), ("to", "paragraph")])),
        ("h1", works(&[("op", "retype"), ("to", "heading:1")])),
        ("h2", works(&[("op", "retype"), ("to", "heading:2")])),
        ("h3", works(&[("op", "retype"), ("to", "heading:3")])),
    ];
    let body: Vec<String> = list
        .iter()
        .map(|(name, ok)| format!("{}:{ok}", quote(name)))
        .collect();
    format!("{{{}}}", body.join(","))
}
