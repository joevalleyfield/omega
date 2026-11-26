//! The server's wire contract, exercised through the built binary over HTTP.
//!
//! These are the requests a page makes (see `docs/block-view-wire.md`), sent
//! by hand, so a surface other than the web page can rely on them and the
//! page's behaviour that lives on the server (undo steps, refusals, the
//! smallest-block write) has a test.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

const DOC: &str = "# Title\n\nFirst paragraph.\n\nSecond paragraph.\n";

struct Server {
    child: Child,
    port: u16,
    file: PathBuf,
}

impl Server {
    fn start(name: &str, text: &str) -> Server {
        let file = std::env::temp_dir().join(format!("omega-wire-{}-{name}", std::process::id()));
        std::fs::write(&file, text).unwrap();
        // A port found free by binding to 0 can be taken before the server
        // binds it, when tests run in parallel, so try a few times.
        for _ in 0..5 {
            let port = TcpListener::bind(("127.0.0.1", 0))
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            let mut child = Command::new(env!("CARGO_BIN_EXE_omega-block-view"))
                .arg(&file)
                .args(["--port", &port.to_string()])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            // The server prints one line once it is listening.
            let mut line = String::new();
            BufReader::new(child.stdout.take().unwrap())
                .read_line(&mut line)
                .unwrap();
            if line.starts_with("serving") {
                return Server { child, port, file };
            }
            let _ = child.wait();
        }
        panic!("the server did not start");
    }

    fn request(&self, method: &str, target: &str, body: &str) -> String {
        let host = format!("Host: 127.0.0.1:{}", self.port);
        self.request_with(&[host], method, target, body)
    }

    /// A request with exactly these header lines (and `Content-Length`).
    fn request_with(&self, headers: &[String], method: &str, target: &str, body: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        let headers: String = headers.iter().map(|h| format!("{h}\r\n")).collect();
        write!(
            stream,
            "{method} {target} HTTP/1.1\r\n{headers}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    fn get(&self, target: &str) -> String {
        self.request("GET", target, "")
    }

    /// POST /op with the given form fields, returning the JSON reply.
    fn op(&self, fields: &[(&str, &str)]) -> String {
        let body = fields
            .iter()
            .map(|(k, v)| format!("{}={}", escape(k), escape(v)))
            .collect::<Vec<_>>()
            .join("&");
        self.request("POST", "/op", &body)
    }

    fn undo(&self) -> String {
        self.request("POST", "/undo", "")
    }

    /// The document's text, as the server reports it in `/state`.
    fn text(&self) -> String {
        let state = self.get("/state");
        string_after(&state, "\"text\":")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.file);
    }
}

fn escape(raw: &str) -> String {
    raw.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The JSON string that follows `key` (the first one in the reply), unescaped
/// for the few escapes the server writes.
fn string_after(json: &str, key: &str) -> String {
    let start = json
        .find(key)
        .unwrap_or_else(|| panic!("no {key} in {json}"))
        + key.len();
    let mut chars = json[start..].chars();
    assert_eq!(chars.next(), Some('"'), "{key} is not a string in {json}");
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return out,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => break,
            },
            c => out.push(c),
        }
    }
    panic!("unterminated string after {key}");
}

/// The `undo` count in a reply or `/state`.
fn undo_steps(json: &str) -> usize {
    let start = json.find("\"undo\":").expect("no undo count") + "\"undo\":".len();
    json[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

/// The id of the `n`th block of `kind` in a reply's tree, in document order.
fn id_of(json: &str, kind: &str, n: usize) -> String {
    let marker = format!("\"kind\":\"{kind}\"");
    let at = json
        .match_indices(&marker)
        .nth(n)
        .unwrap_or_else(|| panic!("no {kind} #{n} in {json}"))
        .0;
    // A block's id is written just before its kind, so take the last one.
    let key = "\"id\":";
    let start = json[..at].rfind(key).expect("no id before the kind");
    string_after(&json[start..], key)
}

fn ok(json: &str) -> bool {
    json.contains("\"ok\":true")
}

#[test]
fn state_shows_the_file_its_format_and_the_blocks() {
    let server = Server::start("state.md", DOC);
    let state = server.get("/state");
    assert!(state.contains("\"format\":\"md\""), "{state}");
    assert_eq!(undo_steps(&state), 0);
    assert_eq!(server.text(), DOC);
    assert!(state.contains("\"kind\":\"section\""), "{state}");
    assert_eq!(
        state.matches("\"kind\":\"paragraph\"").count(),
        2,
        "{state}"
    );
}

/// The `POST`s that change the document or the file, as a body that would
/// replace the whole text.
fn changing_posts(server: &Server) -> [(&'static str, String); 3] {
    let root = id_of(&server.get("/state"), "document", 0);
    let replace_all = format!("op=text&ids={root}&text=Overwritten.%0A");
    [
        ("/op", replace_all),
        ("/undo", String::new()),
        ("/save", String::new()),
    ]
}

/// One unsaved edit, so that `/undo` and `/save` would both have an effect.
fn with_an_unsaved_edit(server: &Server) -> String {
    let first = id_of(&server.get("/state"), "paragraph", 0);
    let reply = server.op(&[("op", "replace"), ("ids", &first), ("text", "Edited.")]);
    assert!(ok(&reply), "{reply}");
    server.text()
}

#[test]
fn another_sites_post_changes_nothing() {
    let server = Server::start("origin.md", DOC);
    let before = with_an_unsaved_edit(&server);
    let port = server.port;
    let host = format!("Host: 127.0.0.1:{port}");
    for origin in [
        "http://evil.example".to_owned(),
        "null".to_owned(),
        format!("https://127.0.0.1:{port}"),
        format!("http://127.0.0.1:{}", port.wrapping_add(1)),
        // The server's other name is another origin than the one addressed.
        format!("http://localhost:{port}"),
        format!("http://127.0.0.1:{port}.evil.example"),
    ] {
        for (route, body) in changing_posts(&server) {
            let headers = [
                host.clone(),
                format!("Origin: {origin}"),
                "Content-Type: text/plain".to_owned(),
            ];
            let reply = server.request_with(&headers, "POST", route, &body);
            assert!(
                reply.starts_with("HTTP/1.1 403"),
                "{origin} {route}: {reply}"
            );
            assert!(!reply.contains("paragraph"), "{origin} {route}: {reply}");
        }
    }
    // A second Origin doesn't get a foreign one through.
    let (route, body) = &changing_posts(&server)[0];
    let headers = [
        host.clone(),
        format!("Origin: http://127.0.0.1:{port}"),
        "Origin: http://evil.example".to_owned(),
    ];
    let reply = server.request_with(&headers, "POST", route, body);
    assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
    assert_eq!(server.text(), before);
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), DOC);
}

#[test]
fn a_request_for_another_host_is_refused() {
    let server = Server::start("host.md", DOC);
    let before = with_an_unsaved_edit(&server);
    let port = server.port;
    let own = format!("Host: 127.0.0.1:{port}");
    let cases: [Vec<String>; 7] = [
        vec![],
        vec!["Host: evil.example".to_owned()],
        vec![format!("Host: evil.example:{port}")],
        vec!["Host: localhost".to_owned()],
        vec![format!("Host: 127.0.0.1:{}", port.wrapping_add(1))],
        vec![own.clone(), "Host: evil.example".to_owned()],
        // The page and its Origin agree, under a name that isn't ours.
        vec![
            format!("Host: evil.example:{port}"),
            format!("Origin: http://evil.example:{port}"),
        ],
    ];
    let posts = changing_posts(&server);
    for headers in cases {
        for target in ["/", "/state", "/can?ids=0"] {
            let reply = server.request_with(&headers, "GET", target, "");
            assert!(
                reply.starts_with("HTTP/1.1 403"),
                "{headers:?} {target}: {reply}"
            );
            assert!(
                !reply.contains("paragraph"),
                "{headers:?} {target}: {reply}"
            );
        }
        for (route, body) in &posts {
            let reply = server.request_with(&headers, "POST", route, body);
            assert!(
                reply.starts_with("HTTP/1.1 403"),
                "{headers:?} {route}: {reply}"
            );
        }
    }
    assert_eq!(server.text(), before);
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), DOC);
}

#[test]
fn the_pages_own_requests_are_accepted_under_either_name() {
    let server = Server::start("own.md", DOC);
    let port = server.port;
    for name in ["127.0.0.1", "localhost", "LocalHost"] {
        let headers = [
            format!("Host: {name}:{port}"),
            format!("Origin: http://{name}:{port}"),
        ];
        let state = server.request_with(&headers[..1], "GET", "/state", "");
        assert!(state.starts_with("HTTP/1.1 200"), "{name}: {state}");
        let reply = server.request_with(&headers, "POST", "/save", "");
        assert!(ok(&reply), "{name}: {reply}");
    }
}

#[test]
fn unknown_routes_are_not_found() {
    let server = Server::start("route.md", DOC);
    assert!(server.get("/nowhere").starts_with("HTTP/1.1 404"));
}

#[test]
fn a_block_edit_rewrites_only_that_block() {
    let server = Server::start("edit.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    let reply = server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "First, revised."),
    ]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(
        server.text(),
        "# Title\n\nFirst, revised.\n\nSecond paragraph.\n"
    );
    assert!(
        reply.contains("replace(#"),
        "the command names the block: {reply}"
    );
}

#[test]
fn edits_in_one_group_are_one_undo_step() {
    let server = Server::start("group.md", DOC);
    let state = server.get("/state");
    let (first, second) = (id_of(&state, "paragraph", 0), id_of(&state, "paragraph", 1));
    for text in ["First,", "First, again", "First, again and again"] {
        let reply = server.op(&[
            ("op", "replace"),
            ("ids", &first),
            ("text", text),
            ("group", "g1"),
        ]);
        assert!(ok(&reply), "{reply}");
        assert_eq!(undo_steps(&reply), 1, "same group, same step: {reply}");
    }
    // A different block, in a different group, is a second step.
    let reply = server.op(&[
        ("op", "replace"),
        ("ids", &second),
        ("text", "Second, revised."),
        ("group", "g2"),
    ]);
    assert_eq!(undo_steps(&reply), 2, "{reply}");
    assert!(ok(&server.undo()));
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), DOC, "two undos restore the file exactly");
    let reply = server.undo();
    assert!(!ok(&reply), "nothing left to undo: {reply}");
    assert!(reply.contains("Nothing to undo."), "{reply}");
}

#[test]
fn an_action_outside_the_group_starts_a_new_step() {
    let server = Server::start("ungrouped.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    for text in ["One.", "Two."] {
        let reply = server.op(&[("op", "replace"), ("ids", &first), ("text", text)]);
        assert!(ok(&reply), "{reply}");
    }
    assert_eq!(undo_steps(&server.get("/state")), 2);
}

#[test]
fn adding_a_paragraph_inserts_text_and_undo_removes_it() {
    let server = Server::start("add.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    let reply = server.op(&[
        ("op", "insert_after"),
        ("ids", &first),
        ("text", "New paragraph"),
    ]);
    assert!(ok(&reply), "{reply}");
    assert!(server.text().contains("New paragraph"), "{}", server.text());
    assert_eq!(
        reply.matches("\"kind\":\"paragraph\"").count(),
        3,
        "{reply}"
    );
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), DOC);
}

#[test]
fn a_refused_action_leaves_the_document_and_history_alone() {
    let server = Server::start("refuse.md", DOC);
    let state = server.get("/state");
    let section = id_of(&state, "section", 0);
    // The only section cannot go up: nothing precedes it.
    let reply = server.op(&[("op", "up"), ("ids", &section)]);
    assert!(!ok(&reply), "{reply}");
    assert!(!string_after(&reply, "\"message\":").is_empty(), "{reply}");
    assert_eq!(server.text(), DOC);
    assert_eq!(undo_steps(&server.get("/state")), 0);
}

#[test]
fn an_unknown_action_is_refused_with_its_name() {
    let server = Server::start("unknown.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    let reply = server.op(&[("op", "frobnicate"), ("ids", &first)]);
    assert!(!ok(&reply), "{reply}");
    assert!(reply.contains("frobnicate"), "{reply}");
}

#[test]
fn can_reports_which_actions_would_work() {
    let server = Server::start("can.md", DOC);
    let state = server.get("/state");
    let second = id_of(&state, "paragraph", 1);
    let reply = server.get(&format!("/can?ids={second}"));
    // The second paragraph can move up past the first, but nothing follows it.
    assert!(reply.contains("\"up\":{\"ok\":true"), "{reply}");
    assert!(reply.contains("\"down\":{\"ok\":false"), "{reply}");
    assert_eq!(server.text(), DOC, "asking changes nothing");
    assert_eq!(undo_steps(&server.get("/state")), 0);
}

#[test]
fn save_writes_the_session_text_to_the_file() {
    let server = Server::start("save.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Saved.")
    ])));
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), DOC);
    let reply = server.request("POST", "/save", "");
    assert!(ok(&reply), "{reply}");
    assert_eq!(
        std::fs::read_to_string(&server.file).unwrap(),
        "# Title\n\nSaved.\n\nSecond paragraph.\n"
    );
}

#[test]
fn rst_files_get_the_rst_front_end() {
    let server = Server::start("state.rst", "Title\n=====\n\nA paragraph.\n");
    let state = server.get("/state");
    assert!(state.contains("\"format\":\"rst\""), "{state}");
    assert!(state.contains("\"kind\":\"section\""), "{state}");
}

#[test]
fn out_on_a_middle_item_takes_the_items_after_it_along() {
    let server = Server::start("out.md", "- a\n  - x\n  - y\n  - z\n- b\n");
    let state = server.get("/state");
    // Items in document order: a, x, y, z, b.
    let y = id_of(&state, "item", 2);
    let reply = server.op(&[("op", "out"), ("ids", &y)]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "- a\n  - x\n- y\n  - z\n- b\n");
    assert!(
        string_after(&reply, "\"message\":").contains("taking the item after it along"),
        "the message says what came along: {reply}"
    );
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), "- a\n  - x\n  - y\n  - z\n- b\n");
}

#[test]
fn dropping_a_section_deeper_changes_its_level_and_says_so() {
    let doc = "# A\n\n## A1\n\n### A1a\n\n# B\n\n## B1\n";
    let server = Server::start("level.md", doc);
    let state = server.get("/state");
    // Sections in document order: A, A1, A1a, B, B1.
    let (a1a, b) = (id_of(&state, "section", 2), id_of(&state, "section", 3));
    let reply = server.op(&[
        ("op", "drop"),
        ("ids", &b),
        ("parent", &a1a),
        ("index", "1"),
    ]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(
        server.text(),
        "# A\n\n## A1\n\n### A1a\n\n#### B\n\n##### B1\n"
    );
    let message = string_after(&reply, "\"message\":");
    assert!(
        message.contains("becomes level 4 (2 headings change level)"),
        "{message}"
    );
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), doc);
}
