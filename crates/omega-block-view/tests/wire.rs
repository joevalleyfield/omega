//! The server's wire contract, exercised through the built binary over HTTP.
//!
//! These are the requests a page makes (see `docs/block-view-wire.md`), sent
//! by hand, so a surface other than the web page can rely on them and the
//! page's behaviour that lives on the server (undo steps, refusals, the
//! smallest-block write) has a test.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long a server may take to start, to answer or to end. It takes well
/// under a second; the rest is for a busy machine.
const PATIENCE: Duration = Duration::from_secs(60);

const DOC: &str = "# Title\n\nFirst paragraph.\n\nSecond paragraph.\n";

struct Server {
    child: Child,
    port: u16,
    file: PathBuf,
}

impl Server {
    fn start(name: &str, text: &str) -> Server {
        Server::start_with(name, text, &[])
    }

    fn start_with(name: &str, text: &str, extra: &[&str]) -> Server {
        Server::start_by(name, text, extra, || {
            Command::new(env!("CARGO_BIN_EXE_omega-block-view"))
        })
    }

    /// As [`Server::start_with`], started by the command that `program` gives,
    /// to which the server's arguments are added.
    fn start_by(name: &str, text: &str, extra: &[&str], program: impl Fn() -> Command) -> Server {
        let file = std::env::temp_dir().join(format!("omega-wire-{}-{name}", std::process::id()));
        // A port found free by binding to 0 can be taken before the server
        // binds it, when tests run in parallel, so try a few times.
        for _ in 0..5 {
            let port = TcpListener::bind(("127.0.0.1", 0))
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            std::fs::write(&file, text).unwrap();
            let mut command = program();
            // The binary is built with `omega-md`'s `test-failures` feature:
            // these marks make a block holding `- - ` fail to read, so the
            // locked-block tests rest on a mark and not on a parser bug.
            command
                .env(
                    omega_md::FAILURES_ENVIRONMENT,
                    omega_md::encode_failures(&["- - \n", "- - \r\n"], &[]),
                )
                .arg(&file)
                .args(["--port", &port.to_string()])
                .args(extra)
                .stdout(Stdio::piped());
            // Dropping it kills the server and removes the file.
            let mut server = Server {
                child: command.spawn().unwrap(),
                port,
                file: file.clone(),
            };
            if server.first_line().starts_with("serving") {
                return server;
            }
        }
        panic!("the server did not start");
    }

    /// The line the server prints once it is listening, or nothing if it ended
    /// first.
    fn first_line(&mut self) -> String {
        let output: ChildStdout = self.child.stdout.take().unwrap();
        let (sender, receiver) = mpsc::channel();
        // A read of a pipe has no time limit, so another thread does it. It
        // ends with the server, which a panic here kills.
        std::thread::spawn(move || {
            let mut line = String::new();
            let read = BufReader::new(output).read_line(&mut line);
            let _ = sender.send(read.map(|_| line));
        });
        match receiver.recv_timeout(PATIENCE) {
            Ok(line) => line.unwrap(),
            Err(_) => panic!("the server printed nothing in {PATIENCE:?}"),
        }
    }

    /// Wait for the server to end after `cause`. One that doesn't is killed,
    /// and the test fails.
    #[cfg(unix)]
    fn ended_by(&mut self, cause: &str) -> std::process::ExitStatus {
        self.ended_within(PATIENCE, cause)
    }

    #[cfg(unix)]
    fn ended_within(&mut self, limit: Duration, cause: &str) -> std::process::ExitStatus {
        let until = Instant::now() + limit;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            if Instant::now() > until {
                let _ = self.child.kill();
                let _ = self.child.wait();
                panic!("the server was still running {limit:?} after {cause}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn request(&self, method: &str, target: &str, body: &str) -> String {
        let host = format!("Host: 127.0.0.1:{}", self.port);
        self.request_with(&[host], method, target, body)
    }

    /// A request with exactly these header lines (and `Content-Length`).
    fn request_with(&self, headers: &[String], method: &str, target: &str, body: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream.set_write_timeout(Some(PATIENCE)).unwrap();
        let headers: String = headers.iter().map(|h| format!("{h}\r\n")).collect();
        write!(
            stream,
            "{method} {target} HTTP/1.1\r\n{headers}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .unwrap_or_else(|e| panic!("no whole answer to {method} {target}: {e}"));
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

#[test]
fn a_definition_list_shows_its_terms_and_takes_edits_inside() {
    let text = "a : b\n  One.\n\nc\n  Two.\n\nEnd.\n";
    let server = Server::start("definitions.rst", text);
    let state = server.get("/state");
    for (kind, count) in [
        ("definition list", 1),
        ("entry", 2),
        ("term", 2),
        ("classifier", 1),
        ("definition", 2),
    ] {
        let wanted = format!("\"kind\":\"{kind}\"");
        assert_eq!(state.matches(&wanted).count(), count, "{kind}: {state}");
    }
    let term = id_of(&state, "term", 1);
    let reply = server.op(&[("op", "replace"), ("ids", &term), ("text", "c *d*")]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), text.replace("c\n", "c *d*\n"));
    // A block goes into a definition, and not beside an entry's terms.
    let end = id_of(&server.get("/state"), "paragraph", 2);
    let into = |kind: &str| {
        let parent = id_of(&server.get("/state"), kind, 1);
        server.op(&[
            ("op", "drop"),
            ("ids", &end),
            ("parent", &parent),
            ("index", "1"),
        ])
    };
    assert!(!ok(&into("entry")));
    let reply = into("definition");
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "a : b\n  One.\n\nc *d*\n  Two.\n\n  End.\n");
}

#[test]
fn an_admonition_shows_its_kind_and_title_and_takes_edits_inside() {
    let text =
        ".. admonition:: Mind *it*\n   :class: danger\n\n   One.\n\nEnd.\n\n.. note:: Two.\n";
    let server = Server::start("admonitions.rst", text);
    let state = server.get("/state");
    for kind in ["danger", "title", "note"] {
        let wanted = format!("\"kind\":\"{kind}\"");
        assert_eq!(state.matches(&wanted).count(), 1, "{kind}: {state}");
    }
    let title = id_of(&state, "title", 0);
    let reply = server.op(&[("op", "replace"), ("ids", &title), ("text", "Stop")]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), text.replace("Mind *it*", "Stop"));
    // A block goes in after what is there, and never above the title.
    let end = id_of(&server.get("/state"), "paragraph", 1);
    let into = |index: &str| {
        let parent = id_of(&server.get("/state"), "danger", 0);
        server.op(&[
            ("op", "drop"),
            ("ids", &end),
            ("parent", &parent),
            ("index", index),
        ])
    };
    let reply = into("0");
    assert!(
        !ok(&reply) && reply.contains("Nothing goes above the title."),
        "{reply}"
    );
    let reply = into("2");
    assert!(ok(&reply), "{reply}");
    assert_eq!(
        server.text(),
        ".. admonition:: Stop\n   :class: danger\n\n   One.\n\n   End.\n\n.. note:: Two.\n"
    );
    // And out again.
    let end = id_of(&server.get("/state"), "paragraph", 1);
    let reply = server.op(&[("op", "out"), ("ids", &end)]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), text.replace("Mind *it*", "Stop"));
}

#[test]
fn an_image_is_a_block_and_follows_its_definition() {
    let text = ".. image:: a.png\n   :alt: A\n\nSee |i|.\n\n.. |i| image:: i.png\n";
    let server = Server::start("images.rst", text);
    let image = || id_of(&server.get("/state"), "image", 0);
    let definition = || id_of(&server.get("/state"), "substitution_definition", 0);
    let write = |id: &str, text: &str| server.op(&[("op", "replace"), ("ids", id), ("text", text)]);
    let reply = write(&image(), ".. image:: b.png\n   :alt: B");
    assert!(ok(&reply), "{reply}");
    let reply = write(&definition(), ".. |i| image:: j.png");
    assert!(ok(&reply), "{reply}");
    let written = text
        .replace("a.png\n   :alt: A", "b.png\n   :alt: B")
        .replace("i.png", "j.png");
    assert_eq!(server.text(), written);
    // One that is used can't go.
    let reply = server.op(&[("op", "delete"), ("ids", &definition())]);
    assert!(!ok(&reply), "{reply}");
    let reply = server.op(&[("op", "delete"), ("ids", &image())]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "See |i|.\n\n.. |i| image:: j.png\n");
}

#[test]
fn a_table_shows_its_cells_and_takes_edits_in_them() {
    let grid =
        "+-----+----+\n| a   | b  |\n+=====+====+\n| one | 2  |\n| two |    |\n+-----+----+\n";
    let server = Server::start("table.rst", grid);
    let state = server.get("/state");
    for (kind, count) in [("table", 1), ("row", 2), ("cell", 4)] {
        let wanted = format!("\"kind\":\"{kind}\"");
        assert_eq!(state.matches(&wanted).count(), count, "{kind}: {state}");
    }
    // A cell of two lines shows one, and an edit writes one.
    assert!(state.contains("\"text\":\"one two\""), "{state}");
    let cell = |n: usize| id_of(&server.get("/state"), "cell", n);
    let write =
        |n: usize, text: &str| server.op(&[("op", "replace"), ("ids", &cell(n)), ("text", text)]);
    assert!(ok(&write(2, "*x*")));
    let written = grid.replace("one", "*x*").replace("two", "   ");
    assert_eq!(server.text(), written);
    let reply = write(2, "too wide");
    assert!(
        !ok(&reply) && reply.contains("wider than the cell"),
        "{reply}"
    );
    assert_eq!(server.text(), written);
    // Nothing is dropped in beside rows or cells.
    let table = id_of(&server.get("/state"), "table", 0);
    let reply = server.op(&[
        ("op", "drop"),
        ("ids", &table),
        ("parent", &id_of(&server.get("/state"), "row", 0)),
        ("index", "0"),
    ]);
    assert!(!ok(&reply), "{reply}");
}

#[test]
fn a_links_definition_is_a_block_that_can_be_edited() {
    let source = "See [a].\n\n[a]: /1\n[b]: /2\n";
    let server = Server::start("links.md", source);
    let definition = |n: usize| id_of(&server.get("/state"), "link definition", n);
    let write = |n: usize, text: &str| {
        server.op(&[("op", "replace"), ("ids", &definition(n)), ("text", text)])
    };
    assert!(ok(&write(0, "[a]: /new")));
    let written = source.replace("/1", "/new");
    assert_eq!(server.text(), written);
    // The link goes by this name.
    assert!(!ok(&write(0, "[c]: /new")));
    assert!(!ok(&server.op(&[("op", "delete"), ("ids", &definition(0))])));
    assert_eq!(server.text(), written);
    assert!(ok(&server.op(&[("op", "delete"), ("ids", &definition(1))])));
    assert_eq!(server.text(), "See [a].\n\n[a]: /new\n");
}

#[test]
fn a_title_takes_the_links_to_its_address_along() {
    let text = "See [a](#setup) <a href=\"#setup\">b</a>.\n\n# Setup\n\nx\n\n# End\n\ny\n";
    let server = Server::start("addresses.md", text);
    let section = id_of(&server.get("/state"), "section", 0);
    let refused = server.op(&[("op", "delete"), ("ids", &section)]);
    assert!(!ok(&refused), "{refused}");
    assert!(refused.contains("1 link elsewhere"), "{refused}");
    let done = server.op(&[("op", "title"), ("ids", &section), ("text", "Set it up")]);
    assert!(ok(&done), "{done}");
    let message = string_after(&done, "\"message\":");
    assert!(message.contains("#set-it-up now, and 1 place"), "{message}");
    let want = text
        .replace("(#setup)", "(#set-it-up)")
        .replace("# Setup", "# Set it up");
    assert_eq!(server.text(), want);
    // One step back undoes both.
    server.undo();
    assert_eq!(server.text(), text);
}

#[test]
fn a_heading_goes_with_the_links_to_it_in_one_action() {
    let text = "Top\n\n# A\n\n[b](#b)\n\n# B\n\nx\n\n# C\n\ny\n";
    let server = Server::start("addresses-gone.md", text);
    let state = server.get("/state");
    let ids = [0, 1].map(|n| id_of(&state, "section", n));
    let one = server.op(&[("op", "delete"), ("ids", &ids[1])]);
    assert!(!ok(&one), "{one}");
    let both = server.op(&[("op", "delete"), ("ids", &ids.join(","))]);
    assert!(ok(&both), "{both}");
    assert_eq!(server.text(), "Top\n\n# C\n\ny\n");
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

fn append(server: &Server, text: &str) {
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&server.file)
        .unwrap();
    f.write_all(text.as_bytes()).unwrap();
}

#[test]
fn follow_takes_in_a_change_made_to_the_file() {
    let server = Server::start("follow.md", DOC);
    let quiet = server.request("POST", "/follow", "");
    assert!(quiet.contains("\"changed\":false"), "{quiet}");
    let first = id_of(&server.get("/state"), "paragraph", 0);
    append(&server, "\n## RESULT\n\nDone.\n");
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"changed\":true"), "{reply}");
    let want = format!("{DOC}\n## RESULT\n\nDone.\n");
    assert_eq!(server.text(), want);
    // The blocks that did not change keep their ids.
    assert_eq!(id_of(&server.get("/state"), "paragraph", 0), first);
    assert_eq!(undo_steps(&server.get("/state")), 0);
}

#[test]
fn follow_keeps_unsaved_edits_when_the_change_is_an_append() {
    let server = Server::start("follow-edit.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Mine.")
    ])));
    append(&server, "\n## RESULT\n\nDone.\n");
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"changed\":true"), "{reply}");
    assert_eq!(
        server.text(),
        "# Title\n\nMine.\n\nSecond paragraph.\n\n## RESULT\n\nDone.\n"
    );
    // The edit can still be undone, and what arrived stays.
    assert_eq!(undo_steps(&server.get("/state")), 1);
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), format!("{DOC}\n## RESULT\n\nDone.\n"));
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Mine.")
    ])));
    // Following again finds nothing new, and saving now writes both.
    let again = server.request("POST", "/follow", "");
    assert!(again.contains("\"changed\":false"), "{again}");
    assert!(ok(&server.request("POST", "/save", "")));
    assert_eq!(
        std::fs::read_to_string(&server.file).unwrap(),
        "# Title\n\nMine.\n\nSecond paragraph.\n\n## RESULT\n\nDone.\n"
    );
}

#[test]
fn follow_merges_a_change_to_another_block_and_undo_keeps_it() {
    let server = Server::start("follow-merge.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Mine.")
    ])));
    let theirs = DOC.replace("Second paragraph.", "Theirs.");
    std::fs::write(&server.file, &theirs).unwrap();
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":false"), "{reply}");
    assert!(reply.contains("\"changed\":true"), "{reply}");
    let both = "# Title\n\nMine.\n\nTheirs.\n";
    assert_eq!(server.text(), both);
    // Nothing is written until the user saves.
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), theirs);
    assert_eq!(undo_steps(&server.get("/state")), 1);
    assert!(ok(&server.undo()));
    assert_eq!(
        server.text(),
        theirs,
        "undo takes back the page's edit alone"
    );
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Mine.")
    ])));
    assert!(ok(&server.request("POST", "/save", "")));
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), both);
}

#[test]
fn follow_reports_a_conflict_and_save_refuses_to_overwrite() {
    let server = Server::start("follow-conflict.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Mine.")
    ])));
    let theirs = "# Title\n\nTheirs.\n\nSecond paragraph.\n";
    std::fs::write(&server.file, theirs).unwrap();
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":true"), "{reply}");
    assert_eq!(
        server.text(),
        "# Title\n\nMine.\n\nSecond paragraph.\n",
        "the page's text is untouched"
    );
    let save = server.request("POST", "/save", "");
    assert!(!ok(&save), "{save}");
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), theirs);
}

#[test]
fn a_conflict_can_be_left_by_taking_the_files_version_and_undo_brings_the_pages_back() {
    let server = Server::start("follow-take.md", DOC);
    let nothing = server.request("POST", "/take", "");
    assert!(!ok(&nothing), "the file hasn't changed: {nothing}");
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Mine.")
    ])));
    let mine = server.text();
    let theirs = "# Title\n\nTheirs.\n\nSecond paragraph.\n";
    std::fs::write(&server.file, theirs).unwrap();
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":true"), "{reply}");
    let taken = server.request("POST", "/take", "");
    assert!(ok(&taken), "{taken}");
    assert_eq!(server.text(), theirs);
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), theirs);
    let after = server.request("POST", "/follow", "");
    assert!(after.contains("\"conflict\":false"), "{after}");
    assert_eq!(undo_steps(&server.get("/state")), 2);
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), mine);
    // The user's own text can now replace the file's, by saving.
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), theirs);
    assert!(ok(&server.request("POST", "/save", "")));
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), mine);
}

/// The page changes its first paragraph to `mine`, another writer makes the
/// file `theirs`, and `/follow` answers with the conflict.
fn conflict(server: &Server, mine: &str, theirs: &str) -> String {
    let first = id_of(&server.get("/state"), "paragraph", 0);
    let edit = [("op", "replace"), ("ids", &first), ("text", mine)];
    assert!(ok(&server.op(&edit)));
    follow_conflict(server, theirs)
}

fn follow_conflict(server: &Server, theirs: &str) -> String {
    std::fs::write(&server.file, theirs).unwrap();
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":true"), "{reply}");
    reply
}

fn settle(server: &Server, reply: &str, picks: &str) -> String {
    let token = string_after(reply, "\"token\":");
    server.request("POST", "/settle", &format!("token={token}&picks={picks}"))
}

fn on_disk(server: &Server) -> String {
    std::fs::read_to_string(&server.file).unwrap()
}

#[test]
fn a_conflict_names_its_places_and_settling_merges_the_rest() {
    let server = Server::start("settle.md", DOC);
    let theirs = "# Title\n\nTheirs.\n\nSecond paragraph, by them.\n";
    let reply = conflict(&server, "Mine.", theirs);
    for want in [
        "\"code\":\"merge/both-changed\"",
        "\"what\":\"You and the file both changed this.\"",
        "\"line\":3",
        "\"base\":\"First paragraph.\",\"mine\":\"Mine.\",\"file\":\"Theirs.\",\"together\":null",
        "\"picks\":[\"mine\",\"file\",\"both\"],\"suggested\":null",
    ] {
        assert!(reply.contains(want), "{want} in {reply}");
    }
    let page = server.text();
    for (picks, first) in [
        ("mine", "Mine."),
        ("file", "Theirs."),
        ("both", "Mine.\n\nTheirs."),
    ] {
        let settled = settle(&server, &reply, picks);
        assert!(ok(&settled), "{settled}");
        let want = format!("# Title\n\n{first}\n\nSecond paragraph, by them.\n");
        assert_eq!(server.text(), want);
        assert_eq!(on_disk(&server), theirs, "settling writes no file");
        assert_eq!(undo_steps(&settled), 2, "one step more");
        let after = server.request("POST", "/follow", "");
        assert!(after.contains("\"conflict\":false"), "{after}");
        // Undo brings the page's text back, and the conflict, so that a save
        // can't undo the file's change unnoticed.
        assert!(ok(&server.undo()));
        assert_eq!(server.text(), page);
        assert!(!ok(&server.request("POST", "/save", "")));
        let again = server.request("POST", "/follow", "");
        assert_eq!(
            string_after(&again, "\"token\":"),
            string_after(&reply, "\"token\":")
        );
    }
    // Saving after settling writes both changes.
    assert!(ok(&settle(&server, &reply, "mine")));
    assert!(ok(&server.request("POST", "/save", "")));
    let both = "# Title\n\nMine.\n\nSecond paragraph, by them.\n";
    assert_eq!(on_disk(&server), both);
    // Past a save, undo is an ordinary one, and says what it leaves out.
    let undone = server.undo();
    assert!(ok(&undone) && undone.contains("without the file's changes"));
    assert_eq!(server.text(), page);
    let after = server.request("POST", "/follow", "");
    assert!(after.contains("\"conflict\":false"), "{after}");
    assert_eq!(server.text(), page, "following doesn't settle it again");
}

#[test]
fn a_change_against_a_deletion_is_kept_or_deleted() {
    let server = Server::start("settle-deleted.md", DOC);
    let deleted = "# Title\n\nSecond paragraph.\n";
    let reply = conflict(&server, "Mine.", deleted);
    assert!(
        reply.contains("You changed this; the file deleted it."),
        "{reply}"
    );
    assert!(reply.contains("\"file\":\"\""), "{reply}");
    assert!(
        !ok(&settle(&server, &reply, "both")),
        "there is no other text to keep"
    );
    assert!(ok(&settle(&server, &reply, "file")));
    assert_eq!(server.text(), deleted);
    assert!(ok(&server.undo()));
    assert!(ok(&settle(&server, &reply, "mine")));
    assert_eq!(server.text(), "# Title\n\nMine.\n\nSecond paragraph.\n");
}

#[test]
fn a_deletion_against_a_change_and_two_additions_are_places_too() {
    let server = Server::start("settle-added.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.op(&[("op", "delete"), ("ids", &first)])));
    let second = id_of(&server.get("/state"), "paragraph", 0);
    let add = [("op", "insert_after"), ("ids", &second), ("text", "Mine.")];
    assert!(ok(&server.op(&add)));
    let theirs = "# Title\n\nFirst paragraph, by them.\n\nSecond paragraph.\n\nTheirs.\n";
    let reply = follow_conflict(&server, theirs);
    let deleted = reply.find("You deleted this; the file changed it.");
    let added = reply.find("You and the file each added something here.");
    assert!(deleted.is_some() && deleted < added, "{reply}");
    assert!(!ok(&settle(&server, &reply, "file")), "one pick for two");
    // One place the file's and the other mine.
    assert!(ok(&settle(&server, &reply, "file,mine")));
    assert_eq!(server.text(), theirs.replace("Theirs.", "Mine."));
    assert!(ok(&server.undo()));
    assert!(ok(&settle(&server, &reply, "mine,both")));
    let want = "# Title\n\nSecond paragraph.\n\nMine.\n\nTheirs.\n";
    assert_eq!(server.text().trim_end(), want.trim_end());
}

#[test]
fn a_block_with_changes_of_both_is_shown_put_together() {
    let server = Server::start("settle-woven.md", "a\nb\nc\nd\n\nEnd.\n");
    let reply = conflict(&server, "A\nb\nc\nd", "a\nb\nc\nD\n\nEnd.\n");
    assert!(reply.contains("\"code\":\"merge/same-block\""), "{reply}");
    assert!(reply.contains("\"together\":\"A\\nb\\nc\\nD\""), "{reply}");
    assert!(reply.contains("\"suggested\":\"both\""), "{reply}");
    assert!(ok(&settle(&server, &reply, "both")));
    assert_eq!(server.text(), "A\nb\nc\nD\n\nEnd.\n");
}

#[test]
fn choices_made_before_another_change_are_not_applied() {
    let server = Server::start("settle-stale.md", DOC);
    let old = conflict(&server, "Mine.", &DOC.replace("First paragraph.", "One."));
    let page = server.text();
    // The file changes again, before the page has asked.
    let now = DOC.replace("First paragraph.", "Two.");
    std::fs::write(&server.file, &now).unwrap();
    let late = settle(&server, &old, "file");
    assert!(!ok(&late) && late.contains("changed after these choices"));
    assert_eq!(server.text(), page);
    assert_eq!(undo_steps(&late), 1);
    let new = server.request("POST", "/follow", "");
    assert!(new.contains("\"file\":\"Two.\""), "{new}");
    // The page's text changes: the same.
    let second = id_of(&server.get("/state"), "paragraph", 1);
    let edit = [("op", "replace"), ("ids", &second), ("text", "More.")];
    assert!(ok(&server.op(&edit)));
    assert!(!ok(&settle(&server, &new, "file")));
    let new = server.request("POST", "/follow", "");
    assert!(ok(&settle(&server, &new, "file")));
    assert_eq!(server.text(), now.replace("Second paragraph.", "More."));
    // And with no conflict at all there is nothing to settle.
    assert!(!ok(&settle(&server, &new, "file")));
}

#[test]
fn a_conflict_with_no_place_says_so_and_offers_the_files_version() {
    let server = Server::start("settle-nowhere.md", "- one\n- two\n");
    let whole = id_of(&server.get("/state"), "document", 0);
    let edit = [("op", "text"), ("ids", &whole), ("text", "* one\n* two\n")];
    assert!(ok(&server.op(&edit)));
    let reply = follow_conflict(&server, "- zero\n- one\n- two\n");
    assert!(reply.contains("\"places\":[]"), "{reply}");
    assert!(reply.contains("there is no place to choose at"), "{reply}");
    assert!(!ok(&settle(&server, &reply, "")));
    assert!(ok(&server.request("POST", "/take", "")));
}

#[test]
fn a_choice_that_would_read_differently_is_refused_and_changes_nothing() {
    let server = Server::start("settle-refused.md", "P.\n\n- one\n- two\n");
    let whole = id_of(&server.get("/state"), "document", 0);
    let text = "P mine.\n\n* one\n* two\n";
    assert!(ok(&server.op(&[
        ("op", "text"),
        ("ids", &whole),
        ("text", text)
    ])));
    let theirs = "P theirs.\n\n- one\n- two\n- three\n";
    let reply = follow_conflict(&server, theirs);
    let refused = settle(&server, &reply, "mine");
    assert!(
        !ok(&refused) && refused.contains("read differently near"),
        "{refused}"
    );
    assert_eq!(server.text(), text);
    assert_eq!(undo_steps(&refused), 1);
}

#[test]
fn a_settled_crlf_file_stays_crlf() {
    let crlf = |text: &str| text.replace('\n', "\r\n");
    let server = Server::start("settle-crlf.md", &crlf(DOC));
    let theirs = crlf("# Title\n\nTheirs.\n\nSecond paragraph, by them.\n");
    let reply = conflict(&server, "Mine.", &theirs);
    assert!(ok(&settle(&server, &reply, "both")));
    assert!(ok(&server.request("POST", "/save", "")));
    let want = "# Title\n\nMine.\n\nTheirs.\n\nSecond paragraph, by them.\n";
    assert_eq!(on_disk(&server), crlf(want));
}

#[test]
fn another_site_cannot_settle() {
    let server = Server::start("settle-origin.md", DOC);
    let reply = conflict(
        &server,
        "Mine.",
        "# Title\n\nTheirs.\n\nSecond paragraph.\n",
    );
    let page = server.text();
    let token = string_after(&reply, "\"token\":");
    let headers = [
        format!("Host: 127.0.0.1:{}", server.port),
        "Origin: http://example.invalid".to_owned(),
    ];
    let body = format!("token={token}&picks=file");
    let refused = server.request_with(&headers, "POST", "/settle", &body);
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    assert_eq!(server.text(), page);
}

#[test]
fn a_rewrite_after_a_merged_append_can_be_left_by_undoing() {
    let server = Server::start("follow-append-rewrite.md", DOC);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Mine.")
    ])));
    append(&server, "\nAppended.\n");
    server.request("POST", "/follow", "");
    let theirs = "# Title\n\nRewritten.\n";
    std::fs::write(&server.file, theirs).unwrap();
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":true"), "{reply}");
    assert!(ok(&server.undo()), "there is still something to undo");
    // With no unsaved edit left, the page takes the file's text.
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"changed\":true"), "{reply}");
    assert_eq!(server.text(), theirs);
}

/// Put `text` in the page as one edit of the whole document.
fn retype(server: &Server, text: &str) {
    let whole = id_of(&server.get("/state"), "document", 0);
    let reply = server.op(&[("op", "text"), ("ids", &whole), ("text", text)]);
    assert!(ok(&reply), "{reply}");
}

#[test]
fn an_append_that_would_split_a_list_is_a_conflict_that_changes_nothing() {
    let base = "Intro.\n\n- one\n- two\n";
    for name in ["append-list.md", "append-list.rst"] {
        let server = Server::start(name, base);
        let mine = "Intro.\n\n* one\n* two\n";
        retype(&server, mine);
        append(&server, "- three\n");
        let reply = server.request("POST", "/follow", "");
        assert!(reply.contains("\"conflict\":true"), "{reply}");
        assert!(reply.contains("\"changed\":false"), "{reply}");
        assert!(reply.contains("read differently"), "{reply}");
        assert!(reply.contains("- three"), "{reply}");
        assert_eq!(server.text(), mine);
        assert_eq!(undo_steps(&server.get("/state")), 1);
        assert_eq!(on_disk(&server), format!("{base}- three\n"));
        assert!(!ok(&server.request("POST", "/save", "")));
        // The way out: without the edit, the file's text comes in.
        assert!(ok(&server.undo()));
        server.request("POST", "/follow", "");
        assert_eq!(server.text(), format!("{base}- three\n"));
    }
}

#[test]
fn a_streamed_continuation_arrives_beside_an_edit_with_undo_kept() {
    let server = Server::start("append-stream.md", "One.\n\nThe ans");
    retype(&server, "Mine.\n\nThe ans");
    let mut arrived = "The ans".to_owned();
    for piece in ["wer", " is **4", "2**.\n", "\n- a\n", "- b\n"] {
        append(&server, piece);
        arrived.push_str(piece);
        let reply = server.request("POST", "/follow", "");
        assert!(reply.contains("\"conflict\":false"), "{piece:?}: {reply}");
        assert_eq!(server.text(), format!("Mine.\n\n{arrived}"));
        assert_eq!(undo_steps(&server.get("/state")), 1);
    }
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), format!("One.\n\n{arrived}"));
}

#[test]
fn an_append_lands_after_a_block_the_page_added_at_the_end() {
    let server = Server::start("append-after-mine.md", "One.\n");
    retype(&server, "One.\n\nMine.\n");
    append(&server, "\nThe ans");
    server.request("POST", "/follow", "");
    append(&server, "wer.\n");
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":false"), "{reply}");
    assert_eq!(server.text(), "One.\n\nMine.\n\nThe answer.\n");
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), "One.\n\nThe answer.\n");
}

#[test]
fn an_append_that_an_open_fence_would_swallow_can_be_let_in_by_closing_it() {
    let server = Server::start("append-fence.md", "One.\n\nTwo.\n");
    retype(&server, "One.\n\n```\nTwo.\n");
    append(&server, "\nNew.\n");
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":true"), "{reply}");
    assert_eq!(server.text(), "One.\n\n```\nTwo.\n");
    retype(&server, "One.\n\n```\nTwo.\n```\n");
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":false"), "{reply}");
    assert_eq!(server.text(), "One.\n\n```\nTwo.\n```\n\nNew.\n");
}

#[test]
fn an_older_text_that_cannot_take_an_append_is_left_out_of_the_undo_history() {
    let server = Server::start("append-older.md", "One.\n\nTwo.\n");
    // The page passes through an open fence.
    retype(&server, "Mine.\n\nTwo.\n");
    retype(&server, "Mine.\n\n```\nTwo.\n");
    retype(&server, "Mine.\n\n```\nTwo.\n```\n");
    append(&server, "\nNew.\n");
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":false"), "{reply}");
    assert_eq!(undo_steps(&server.get("/state")), 2);
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), "Mine.\n\nTwo.\n\nNew.\n");
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), "One.\n\nTwo.\n\nNew.\n");
}

#[test]
fn an_older_text_behind_a_settled_conflict_is_left_out_with_it() {
    let server = Server::start("append-settled.md", "One.\n\nTwo.\n");
    retype(&server, "One.\n\n```\nmine\n");
    let reply = follow_conflict(&server, "One.\n\nTheirs.\n");
    let settled = settle(&server, &reply, "file");
    assert!(ok(&settled), "{settled}");
    retype(&server, "Later.\n\nTheirs.\n");
    append(&server, "\nNew.\n");
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"conflict\":false"), "{reply}");
    // The open fence can't take the append. What came before it lacks the
    // file's change, and undoing to it would lose that without a word.
    assert_eq!(undo_steps(&server.get("/state")), 1);
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), "One.\n\nTheirs.\n\nNew.\n");
}

/// Wait until `/follow` reports the send command is no longer running.
fn wait_for_run(server: &Server) -> String {
    for _ in 0..100 {
        let reply = server.request("POST", "/follow", "");
        if reply.contains("\"running\":false") {
            return reply;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the send command did not finish");
}

#[test]
fn send_saves_the_page_then_runs_the_command_on_the_file() {
    let command = "printf '\\n## RESULT\\n\\nDone.\\n' >> \"$1\"";
    let server = Server::start_with("send.md", DOC, &["--send-command", command]);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Mine.")
    ])));
    let sent = server.request("POST", "/send", "");
    assert!(ok(&sent), "{sent}");
    // The page's edit was saved before the command saw the file.
    let reply = wait_for_run(&server);
    assert!(reply.contains("\"send\":true"), "{reply}");
    assert!(reply.contains("\"last\":\"done"), "{reply}");
    let want = "# Title\n\nMine.\n\nSecond paragraph.\n\n## RESULT\n\nDone.\n";
    assert_eq!(std::fs::read_to_string(&server.file).unwrap(), want);
    // What the command appended reached the page by following.
    assert_eq!(server.text(), want);
}

#[test]
fn the_commands_output_is_a_preview_until_it_ends() {
    // A form feed clears what came before it.
    let command = "printf one; sleep 0.3; printf '\\ftwo'; sleep 1";
    let server = Server::start_with("send-preview.md", DOC, &["--send-command", command]);
    assert!(ok(&server.request("POST", "/send", "")));
    let mut seen = Vec::new();
    for _ in 0..100 {
        let reply = server.request("POST", "/follow", "");
        let preview = string_after(&reply, "\"preview\":");
        if !preview.is_empty() && seen.last() != Some(&preview) {
            seen.push(preview);
        }
        if reply.contains("\"running\":false") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(seen, ["one", "two"]);
    let after = wait_for_run(&server);
    assert!(after.contains("\"preview\":\"\""), "{after}");
    assert_eq!(server.text(), DOC, "a preview is not document text");
}

/// The token of the nth block of a kind with the given text, in the state.
fn id_with_text(state: &str, kind: &str, text: &str) -> String {
    assert!(
        state.contains(&format!("\"kind\":\"{kind}\"")),
        "no {kind} block"
    );
    let needle = format!("\"text\":\"{text}\"");
    let found = state
        .find(&needle)
        .unwrap_or_else(|| panic!("no block with text {text:?}"));
    let head = &state[..found];
    let id_at = head.rfind("\"id\":\"").unwrap() + 6;
    let rest = &head[id_at..];
    rest[..rest.find('"').unwrap()].to_owned()
}

#[test]
fn add_puts_the_most_probable_legal_block_at_a_gap() {
    let doc = "# A\n\n## B\n\nb\n\n## C\n\nc\n";
    let server = Server::start("add-gap.md", doc);
    let state = server.get("/state");
    let a = id_with_text(&state, "section", "A");
    // After the section B, among sections: a sibling section.
    let reply = server.op(&[("op", "add"), ("parent", &a), ("index", "2")]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(
        server.text(),
        "# A\n\n## B\n\nb\n\n## \u{b6}\n\n## C\n\nc\n"
    );
    // At the end, after the last section: another sibling section.
    let reply = server.op(&[("op", "add"), ("parent", &a), ("index", "4")]);
    assert!(ok(&reply), "{reply}");
    assert!(
        server.text().ends_with("c\n\n## \u{b6}\n"),
        "{}",
        server.text()
    );
    // After a paragraph, inside its section: a paragraph.
    let b = id_with_text(&server.get("/state"), "section", "B");
    let reply = server.op(&[("op", "add"), ("parent", &b), ("index", "2")]);
    assert!(ok(&reply), "{reply}");
    assert!(
        server.text().contains("## B\n\nb\n\n\u{b6}\n"),
        "{}",
        server.text()
    );
    assert!(reply.contains("Added a paragraph."), "{reply}");
}

#[test]
fn add_among_the_blocks_of_a_section_is_a_paragraph_and_a_bad_gap_is_refused() {
    let server = Server::start("add-para.md", DOC);
    let title = id_with_text(&server.get("/state"), "section", "Title");
    // Between the two paragraphs: a paragraph, though a section was the first guess for neither.
    assert!(ok(&server.op(&[
        ("op", "add"),
        ("parent", &title),
        ("index", "2")
    ])));
    assert_eq!(
        server.text(),
        "# Title\n\nFirst paragraph.\n\n\u{b6}\n\nSecond paragraph.\n"
    );
    let bad = server.op(&[("op", "add"), ("parent", &title), ("index", "99")]);
    assert!(!ok(&bad), "{bad}");
    let none = server.op(&[("op", "add"), ("parent", "nope"), ("index", "0")]);
    assert!(!ok(&none), "{none}");
}

#[test]
fn sending_through_a_block_tells_the_command_where_the_result_goes() {
    // The offset is where the next block starts, in bytes of the saved text.
    let command = "printf '%s' \"$OMEGA_SEND_AT\" > \"$1.at\"";
    let server = Server::start_with("send-through.md", DOC, &["--send-command", command]);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.request(
        "POST",
        "/send",
        &format!("ids={first}")
    )));
    wait_for_run(&server);
    let at = std::fs::read_to_string(format!("{}.at", server.file.display())).unwrap();
    assert_eq!(at, DOC.find("Second").unwrap().to_string());
    // Without a block there is no offset.
    assert!(ok(&server.request("POST", "/send", "")));
    wait_for_run(&server);
    let at = std::fs::read_to_string(format!("{}.at", server.file.display())).unwrap();
    assert_eq!(at, "");
    let bad = server.request("POST", "/send", "ids=nope");
    assert!(!ok(&bad), "{bad}");
    let _ = std::fs::remove_file(format!("{}.at", server.file.display()));
}

/// `OMEGA_SEND_AT` for a run through the `n`th block of `kind`.
fn offset_through(server: &Server, kind: &str, n: usize) -> usize {
    let block = id_of(&server.get("/state"), kind, n);
    let sent = server.request("POST", "/send", &format!("ids={block}"));
    assert!(ok(&sent), "{sent}");
    wait_for_run(server);
    let at = format!("{}.at", server.file.display());
    let offset = std::fs::read_to_string(&at).unwrap().parse().unwrap();
    std::fs::remove_file(&at).unwrap();
    offset
}

#[test]
fn the_offset_is_the_start_of_the_next_line_that_has_text() {
    // For each document and block: the line the offset has to be the start of,
    // given as the text from there on ("" for the end of the text).
    type Case = (
        &'static str,
        &'static str,
        &'static str,
        usize,
        &'static str,
    );
    let cases: &[Case] = &[
        (
            "code.md",
            "para\n\n    code line\n",
            "paragraph",
            0,
            "    code line\n",
        ),
        (
            "spaces.md",
            "para   \n   \n\t\n\u{c}\n    code\n",
            "paragraph",
            0,
            "    code\n",
        ),
        (
            "crlf.md",
            "para\r\n\r\n    code\r\n",
            "paragraph",
            0,
            "    code\r\n",
        ),
        (
            "crlf-item.md",
            "- a\r\n\r\n  b\r\n",
            "paragraph",
            0,
            "  b\r\n",
        ),
        (
            "fence.md",
            "p\n\n  ```\n  x\n  ```\n",
            "paragraph",
            0,
            "  ```\n  x\n  ```\n",
        ),
        ("items.md", "- a\n- b\n", "item", 0, "- b\n"),
        (
            "item-paras.md",
            "- a\n\n  second\n\n- b\n",
            "paragraph",
            0,
            "  second\n\n- b\n",
        ),
        (
            "item-code.md",
            "- a\n\n      code\n\n- b\n",
            "paragraph",
            0,
            "      code\n\n- b\n",
        ),
        (
            "nested.md",
            "- a\n  - x\n  - y\n- b\n",
            "paragraph",
            0,
            "  - x\n  - y\n- b\n",
        ),
        (
            "nested-in.md",
            "- a\n  - x\n  - y\n- b\n",
            "item",
            1,
            "  - y\n- b\n",
        ),
        ("one-line.md", "- - x\n  - y\n", "paragraph", 0, "  - y\n"),
        ("quote.md", "> a\n>\n> b\n", "paragraph", 0, ">\n> b\n"),
        (
            "quote-then.md",
            "> a\n\n    code\n",
            "quote",
            0,
            "    code\n",
        ),
        ("last.md", "a\n\nlast\n\n  \n", "paragraph", 1, ""),
        ("no-newline.md", "a\n\nlast", "paragraph", 1, ""),
        (
            "quote.rst",
            "para\n\n   quoted\n\nafter\n",
            "paragraph",
            0,
            "   quoted\n\nafter\n",
        ),
        (
            "literal.rst",
            "para::\n\n    literal\n",
            "paragraph",
            0,
            "    literal\n",
        ),
        (
            "item.rst",
            "- a\n\n  second\n\n- b\n",
            "paragraph",
            0,
            "  second\n\n- b\n",
        ),
        (
            "nested.rst",
            "- a\n\n  - x\n\n  - y\n\n- b\n",
            "item",
            1,
            "  - y\n\n- b\n",
        ),
        (
            "quotes.rst",
            "p\n\n    one\n\n    two\n\n  three\n",
            "paragraph",
            1,
            "    two\n\n  three\n",
        ),
        (
            "crlf.rst",
            "para\r\n\r\n    quoted\r\n",
            "paragraph",
            0,
            "    quoted\r\n",
        ),
    ];
    let command = "printf '%s' \"$OMEGA_SEND_AT\" > \"$1.at\"";
    let mut wrong = Vec::new();
    for &(name, doc, kind, n, rest) in cases {
        let server =
            Server::start_with(&format!("offset-{name}"), doc, &["--send-command", command]);
        assert!(doc.ends_with(rest), "{name}");
        let (got, want) = (offset_through(&server, kind, n), doc.len() - rest.len());
        if got != want {
            wrong.push(format!("{name}: {got}, not {want}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_result_inserted_at_the_offset_leaves_the_code_after_it_alone() {
    // A stand-in command that puts a paragraph where it is told to.
    let command = "{ head -c \"$OMEGA_SEND_AT\" \"$1\"; printf 'RESULT\\n\\n'; \
         tail -c \"+$((OMEGA_SEND_AT + 1))\" \"$1\"; } > \"$1.new\" && mv \"$1.new\" \"$1\"";
    let doc = "para\n\n    code line\n";
    let server = Server::start_with("send-insert.md", doc, &["--send-command", command]);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    assert!(ok(&server.request(
        "POST",
        "/send",
        &format!("ids={first}")
    )));
    let reply = wait_for_run(&server);
    assert!(reply.contains("\"last\":\"done\""), "{reply}");
    assert_eq!(
        std::fs::read_to_string(&server.file).unwrap(),
        "para\n\nRESULT\n\n    code line\n"
    );
    let state = server.get("/state");
    assert_eq!(state.matches("\"kind\":\"code\"").count(), 1, "{state}");
    id_with_text(&state, "paragraph", "RESULT");
}

#[test]
fn cancel_stops_the_running_command_and_its_children() {
    // The command starts children of its own; all must go. It says when they
    // are up: a SIGTERM that arrives while a shell is starting a child can miss
    // that child, which then lasts until the SIGKILL.
    let command = "sleep 30 & sleep 30 & touch \"$1.up\"; wait";
    let server = Server::start_with("send-cancel.md", DOC, &["--send-command", command]);
    let up = std::path::PathBuf::from(format!("{}.up", server.file.display()));
    let _ = std::fs::remove_file(&up);
    let none = server.request("POST", "/cancel", "");
    assert!(!ok(&none), "nothing is running yet: {none}");
    assert!(ok(&server.request("POST", "/send", "")));
    for _ in 0..100 {
        if up.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(up.exists(), "the command did not start");
    // Let `touch` exit, so the shell is only waiting.
    std::thread::sleep(Duration::from_millis(200));
    let cancelled = server.request("POST", "/cancel", "");
    assert!(ok(&cancelled), "{cancelled}");
    let twice = server.request("POST", "/cancel", "");
    assert!(!ok(&twice), "{twice}");
    let started = std::time::Instant::now();
    let reply = wait_for_run(&server);
    assert!(started.elapsed().as_secs() < 5, "stopped promptly");
    assert!(reply.contains("\"last\":\"cancelled\""), "{reply}");
    assert_eq!(server.text(), DOC);
    let _ = std::fs::remove_file(&up);
}

#[test]
fn cancels_delayed_kill_leaves_a_later_run_alone() {
    let server = Server::start_with(
        "send-cancel-later.md",
        DOC,
        &["--send-command", "exec sleep 30"],
    );
    assert!(ok(&server.request("POST", "/send", "")));
    assert!(ok(&server.request("POST", "/cancel", "")));
    wait_for_run(&server);
    assert!(ok(&server.request("POST", "/send", "")));
    // Past the ten seconds after which the first run would have been killed.
    std::thread::sleep(Duration::from_millis(10_800));
    let reply = server.request("POST", "/follow", "");
    assert!(reply.contains("\"running\":true"), "{reply}");
    assert!(ok(&server.request("POST", "/cancel", "")));
    wait_for_run(&server);
}

/// What happens to a run when the server ends (`docs/block-view-wire.md`,
/// "When the server stops"). Unix only, like what it tests.
#[cfg(unix)]
mod server_end {
    use super::*;
    use std::os::unix::process::{CommandExt, ExitStatusExt};

    const INT: i32 = 2;
    const KILL: i32 = 9;
    const TERM: i32 = 15;
    const HUP: i32 = 1;

    /// `kill -s SIGNAL -- TARGET`: whether it succeeded. A negative target is
    /// a process group, and signal `0` only asks whether anything is there.
    fn kill(signal: &str, target: &str) -> bool {
        Command::new("kill")
            .args(["-s", signal, "--", target])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    }

    /// A run's process group, killed when the test is done with it, so a
    /// failing test leaves nothing behind.
    struct Group(String);

    impl Group {
        fn alive(&self) -> bool {
            kill("0", &self.0)
        }

        fn gone_within(&self, limit: Duration) -> bool {
            within(limit, || !self.alive())
        }
    }

    impl Drop for Group {
        fn drop(&mut self) {
            kill("KILL", &self.0);
        }
    }

    fn within(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
        let until = Instant::now() + limit;
        while !done() {
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        true
    }

    fn beside(server: &Server, suffix: &str) -> PathBuf {
        PathBuf::from(format!("{}.{suffix}", server.file.display()))
    }

    /// The server's command, leading a process group of its own and ending on
    /// SIGINT, as one started from a terminal does.
    ///
    /// A shell without job control starts `cargo test &` with SIGINT ignored,
    /// and the server would inherit that and go on, as documented. A shell
    /// can't undo it (POSIX), nor can the standard library, so Perl does.
    fn from_a_terminal() -> Command {
        let mut perl = Command::new("perl");
        perl.args([
            "-e",
            "$SIG{INT} = 'DEFAULT'; exec { $ARGV[0] } @ARGV or die",
        ])
        .arg(env!("CARGO_BIN_EXE_omega-block-view"))
        .process_group(0);
        perl
    }

    /// The server's command, started with `signal` ignored: SIGHUP as `nohup`
    /// does, SIGINT as a shell does for `&`.
    fn ignoring(signal: &str) -> Command {
        let mut sh = Command::new("sh");
        sh.args(["-c", &format!("trap '' {signal}; exec \"$0\" \"$@\"")])
            .arg(env!("CARGO_BIN_EXE_omega-block-view"))
            .process_group(0);
        sh
    }

    fn start(name: &str, command: &str) -> Server {
        start_by(name, command, from_a_terminal)
    }

    fn start_by(name: &str, command: &str, program: impl Fn() -> Command) -> Server {
        let server = Server::start_by(name, DOC, &["--send-command", command], program);
        for suffix in ["up", "term", "late", "pid"] {
            let _ = std::fs::remove_file(beside(&server, suffix));
        }
        server
    }

    /// Send, and wait for the command to write its process id (its group's
    /// too) to `FILE.up`.
    fn send_and_wait_until_up(server: &Server) -> Group {
        assert!(ok(&server.request("POST", "/send", "")));
        let mut pid = String::new();
        assert!(
            within(Duration::from_secs(5), || {
                pid = std::fs::read_to_string(beside(server, "up")).unwrap_or_default();
                pid.ends_with('\n')
            }),
            "the command did not start"
        );
        // Let the shell finish starting its children, so it is only waiting.
        std::thread::sleep(Duration::from_millis(200));
        let group = Group(format!("-{}", pid.trim()));
        assert!(group.alive(), "the check can't see the run");
        group
    }

    #[test]
    fn ending_the_server_stops_the_run_with_sigterm() {
        let command = "trap 'touch \"$1.term\"; exit 0' TERM; sleep 30 & sleep 30 & \
             echo $$ > \"$1.up\"; wait";
        let mut wrong = Vec::new();
        // Ctrl-C signals the whole foreground group; the others, the server.
        for (name, signal, number, whole_group) in [
            ("ctrl-c", "INT", INT, true),
            ("term", "TERM", TERM, false),
            ("hup", "HUP", HUP, true),
            ("kill", "KILL", KILL, false),
        ] {
            let mut server = start(&format!("end-{name}.md"), command);
            let run = send_and_wait_until_up(&server);
            let sign = if whole_group { "-" } else { "" };
            let began = Instant::now();
            assert!(kill(signal, &format!("{sign}{}", server.child.id())));
            let status = server.ended_by(&format!("SIG{signal}"));
            // It ends at once, by the signal.
            assert_eq!(status.signal(), Some(number), "{name}: {status}");
            assert!(began.elapsed() < Duration::from_secs(3), "{name}");
            if !run.gone_within(Duration::from_secs(5)) {
                wrong.push(format!("{name}: the run is still going"));
            } else if !beside(&server, "term").exists() {
                wrong.push(format!("{name}: the run didn't get SIGTERM"));
            }
            for suffix in ["up", "term"] {
                let _ = std::fs::remove_file(beside(&server, suffix));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_run_that_ignores_sigterm_is_killed_ten_seconds_after_the_server_ends() {
        let command = "trap '' TERM; echo $$ > \"$1.up\"; sleep 30";
        let mut server = start("end-stubborn.md", command);
        let run = send_and_wait_until_up(&server);
        assert!(kill("INT", &format!("-{}", server.child.id())));
        server.ended_by("SIGINT");
        // A second Ctrl-C has no server to reach, and doesn't reach the run.
        kill("INT", &format!("-{}", server.child.id()));
        std::thread::sleep(Duration::from_secs(8));
        assert!(run.alive(), "killed too soon");
        assert!(run.gone_within(Duration::from_secs(7)), "not killed");
        let _ = std::fs::remove_file(beside(&server, "up"));
    }

    #[test]
    fn a_signal_right_after_send_leaves_no_run_behind() {
        let mut servers = Vec::new();
        for wait in [0, 1, 2, 5, 10, 20, 50] {
            let mut server = start(
                &format!("end-early-{wait}.md"),
                "sleep 1; touch \"$1.late\"",
            );
            assert!(ok(&server.request("POST", "/send", "")));
            std::thread::sleep(Duration::from_millis(wait));
            assert!(kill("TERM", &server.child.id().to_string()));
            server.ended_by("SIGTERM");
            servers.push((wait, server));
        }
        std::thread::sleep(Duration::from_millis(2500));
        let ran_on: Vec<u64> = servers
            .iter()
            .filter(|(_, server)| beside(server, "late").exists())
            .map(|&(wait, _)| wait)
            .collect();
        for (_, server) in &servers {
            let _ = std::fs::remove_file(beside(server, "late"));
        }
        assert!(
            ran_on.is_empty(),
            "ran on after a signal {ran_on:?} ms after Send"
        );
    }

    #[test]
    fn ending_the_server_leaves_alone_what_a_finished_run_left_behind() {
        let command = "sleep 20 > /dev/null 2>&1 & echo $! > \"$1.pid\"";
        let mut server = start("end-finished.md", command);
        assert!(ok(&server.request("POST", "/send", "")));
        wait_for_run(&server);
        let left = std::fs::read_to_string(beside(&server, "pid")).unwrap();
        let left = left.trim();
        assert!(kill("TERM", &server.child.id().to_string()));
        server.ended_by("SIGTERM");
        std::thread::sleep(Duration::from_millis(1500));
        let alive = kill("0", left);
        kill("KILL", left);
        let _ = std::fs::remove_file(beside(&server, "pid"));
        assert!(alive, "what the run left behind was stopped");
    }

    #[test]
    fn a_signal_the_server_was_started_ignoring_ends_neither_it_nor_the_run() {
        for signal in ["HUP", "INT"] {
            let command = "echo $$ > \"$1.up\"; sleep 30";
            let name = format!("end-ignoring-{signal}.md");
            let mut server = start_by(&name, command, || ignoring(signal));
            let run = send_and_wait_until_up(&server);
            assert!(kill(signal, &format!("-{}", server.child.id())));
            std::thread::sleep(Duration::from_millis(1500));
            let ended = server.child.try_wait().unwrap();
            assert!(ended.is_none(), "SIG{signal}: server ended");
            assert!(run.alive(), "SIG{signal}: the run ended");
            assert!(server.get("/state").contains("\"format\":\"md\""));
            let _ = std::fs::remove_file(beside(&server, "up"));
        }
    }

    #[test]
    fn a_server_that_goes_on_fails_its_test_and_is_killed() {
        let mut server = start("end-never.md", "true");
        let pid = server.child.id().to_string();
        let wait = std::panic::AssertUnwindSafe(|| {
            server.ended_within(Duration::from_millis(100), "nothing");
        });
        let failure = std::panic::catch_unwind(wait).unwrap_err();
        let said = failure.downcast_ref::<String>().unwrap();
        assert_eq!(said, "the server was still running 100ms after nothing");
        assert!(!kill("0", &pid), "it is still there");
    }

    #[test]
    fn the_commands_standard_input_is_empty() {
        let mut server = Server::start_by(
            "end-stdin.md",
            DOC,
            &["--send-command", "echo \"read [$(cat)]\" >&2"],
            || {
                let mut server = Command::new(env!("CARGO_BIN_EXE_omega-block-view"));
                server.stdin(Stdio::piped());
                server
            },
        );
        let mut stdin = server.child.stdin.take().unwrap();
        stdin.write_all(b"the server's own input\n").unwrap();
        drop(stdin);
        assert!(ok(&server.request("POST", "/send", "")));
        let reply = wait_for_run(&server);
        assert!(reply.contains("\"last\":\"done: read []\""), "{reply}");
    }
}

#[test]
fn send_without_a_command_or_with_a_failing_one_says_so() {
    let server = Server::start("send-none.md", DOC);
    let reply = server.request("POST", "/send", "");
    assert!(!ok(&reply), "{reply}");
    assert!(
        server
            .request("POST", "/follow", "")
            .contains("\"send\":false")
    );
    let failing = Server::start_with(
        "send-fail.md",
        DOC,
        &["--send-command", "echo broken >&2; exit 3"],
    );
    assert!(ok(&failing.request("POST", "/send", "")));
    let reply = wait_for_run(&failing);
    assert!(reply.contains("\"last\":\"failed: broken\""), "{reply}");
    assert_eq!(failing.text(), DOC);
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

/// A file the Markdown parser reads wrongly: its tree drops bytes, so the
/// paragraph used to show as `uoted` and an edit of it rewrote line 1.
const UNFAITHFUL: &str = "- - \n  quoted text\n\nafter\n\n\n\n\n\n\n\n\n\n\n\n";

#[test]
fn an_edit_beside_a_locked_block_changes_only_what_is_shown() {
    let server = Server::start("locked.md", UNFAITHFUL);
    let state = server.get("/state");
    assert!(state.contains("\"kind\":\"locked\""), "{state}");
    assert!(state.contains("\"text\":\"after\""), "{state}");
    let paragraph = id_of(&state, "paragraph", 0);
    let reply = server.op(&[("op", "replace"), ("ids", &paragraph), ("text", "uotedZ")]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), UNFAITHFUL.replace("after", "uotedZ"));
    // Nothing writes inside the locked block.
    let lock = id_of(&server.get("/state"), "locked", 0);
    let before = server.text();
    for fields in [
        [("op", "split"), ("ids", lock.as_str()), ("at", "4")],
        [("op", "enclose"), ("ids", lock.as_str()), ("with", "quote")],
        [
            ("op", "retype"),
            ("ids", lock.as_str()),
            ("to", "heading:1"),
        ],
    ] {
        let reply = server.op(&fields);
        assert!(!ok(&reply), "{reply}");
        assert!(reply.contains("a locked block holds text"), "{reply}");
        assert_eq!(server.text(), before);
    }
    // Editing the file text is how it is repaired.
    let repaired = before.replace("- - \n  quoted text", "- > quoted text");
    let reply = server.op(&[("op", "text"), ("text", &repaired)]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), repaired);
    assert!(!server.get("/state").contains("\"kind\":\"locked\""));
}

/// A locked block moves and is deleted whole through the view, its bytes
/// unchanged, and its whole text can be written over the wire (the page
/// itself doesn't offer that yet).
#[test]
fn a_locked_block_moves_is_rewritten_and_is_deleted_whole() {
    let doc = "Before.\n\n- - \n  quoted text\n\nAfter.\n";
    let server = Server::start("locked-whole.md", doc);
    let lock = id_of(&server.get("/state"), "locked", 0);
    let reply = server.op(&[("op", "down"), ("ids", &lock)]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "Before.\n\nAfter.\n\n- - \n  quoted text\n");
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), doc);
    let lock = id_of(&server.get("/state"), "locked", 0);
    let reply = server.op(&[("op", "delete"), ("ids", &lock)]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "Before.\n\nAfter.\n");
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), doc);
    // As with any block the page shows trimmed, the line ending is kept.
    let lock = id_of(&server.get("/state"), "locked", 0);
    let reply = server.op(&[("op", "replace"), ("ids", &lock), ("text", "- quoted text")]);
    assert_eq!(
        string_after(&reply, "\"message\":"),
        "This locked block can be read now: it is now a list.",
        "{reply}"
    );
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "Before.\n\n- quoted text\n\nAfter.\n");
    assert!(!server.get("/state").contains("\"kind\":\"locked\""));
}

/// A locked block says why it is there and how far it reaches
/// (`docs/block-view-wire.md`, "Locked blocks").
#[test]
fn a_locked_block_carries_its_cause_and_extent() {
    // Non-ASCII text before it, so bytes, UTF-16 units and columns differ.
    let doc = "Caf\u{e9} \u{1f600}.\r\n\r\n- - \r\n  quoted text\r\n\r\nAfter.\r\n";
    let server = Server::start("lock-cause.md", doc);
    let state = server.get("/state");
    assert_eq!(state.matches("\"lock\":{").count(), 1, "{state}");
    let lock = &state[state.find("\"lock\":{").unwrap()..];
    assert_eq!(string_after(lock, "\"code\":"), "lock-print-back");
    assert_eq!(string_after(lock, "\"format\":"), "md");
    assert_eq!(
        string_after(lock, "\"original\":"),
        "- - \r\n  quoted text\r\n"
    );
    for field in ["\"first_line\":3,", "\"last_line\":4,", "\"bytes\":21,"] {
        assert!(lock.contains(field), "no {field} in {lock}");
    }
    assert!(lock.contains("\"whole_file\":false"), "{lock}");
    let mismatch = &lock[lock.find("\"mismatch\":{").expect("a mismatch")..];
    assert!(mismatch.contains("\"line\":3,"), "{mismatch}");
    // `Café 😀.` and a blank line are 8 + 2 + 2 UTF-16 units; the mismatch
    // is at or after the lock's start.
    let at: usize = mismatch[mismatch.find("\"at\":").unwrap() + 5..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap();
    let column: usize = mismatch[mismatch.find("\"column\":").unwrap() + 9..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap();
    assert_eq!(at, 12 + column - 1, "{mismatch}");
}

#[test]
fn a_file_that_is_all_locked_says_so() {
    let server = Server::start("lock-whole.md", "\n- - \n  quoted text\n\n");
    let state = server.get("/state");
    assert!(state.contains("\"whole_file\":true"), "{state}");
    assert!(
        state.contains("\"first_line\":2,\"last_line\":3,"),
        "{state}"
    );
    // A file without a lock has no such field.
    let server = Server::start("lock-none.md", DOC);
    assert!(!server.get("/state").contains("\"lock\""));
}

/// What the view says it will do, and did, to locked text names its lines.
#[test]
fn a_delete_or_move_that_takes_locked_text_says_which_lines() {
    let doc = "# A\n\n- item\n\n- - \n  quoted text\n\nAfter.\n\n## B\n\nb\n";
    let server = Server::start("lock-notes.md", doc);
    let state = server.get("/state");
    let lock = id_of(&state, "locked", 0);
    let can = server.get(&format!("/can?ids={lock}"));
    assert!(
        can.contains("deletes the locked block on lines 3\u{2013}6 (4 lines)"),
        "{can}"
    );
    let section = id_of(&state, "section", 0);
    let can = server.get(&format!("/can?ids={section}"));
    assert!(
        can.contains("deletes section 'A', with the locked text on lines 3\u{2013}6 (4 lines)"),
        "{can}"
    );
    let reply = server.op(&[("op", "delete"), ("ids", &lock)]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(
        string_after(&reply, "\"message\":"),
        "deletes the locked block on lines 3\u{2013}6 (4 lines)"
    );
}

/// A locked block's text is raw: shown whole without its last line ending,
/// and written back untrimmed with the file's line endings.
#[test]
fn a_locked_blocks_text_is_raw_and_keeps_its_line_endings() {
    // Its first line is indented, which a trimmed text would lose.
    let doc = "  - - \r\n    quoted text\r\nmore\r\n\r\nAfter.\r\n";
    let server = Server::start("lock-raw.md", doc);
    let state = server.get("/state");
    let at = state.find("\"kind\":\"locked\"").expect("a lock");
    let shown = string_after(&state[at..], "\"text\":");
    assert_eq!(shown, "  - - \n    quoted text\nmore");
    assert!(state.contains("\"editable\":true"), "{state}");
    let lock = id_of(&state, "locked", 0);
    let new = "  - - \n    quoted words\nmore\nand a third";
    let reply = server.op(&[("op", "replace"), ("ids", &lock), ("text", new)]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(
        server.text(),
        "  - - \r\n    quoted words\r\nmore\r\nand a third\r\n\r\nAfter.\r\n"
    );
    // A lock with no final line ending (here the whole file) doesn't gain one.
    let server = Server::start("lock-raw-end.md", "A.\r\n\r\n- - \r\n  q");
    let lock = id_of(&server.get("/state"), "locked", 0);
    let reply = server.op(&[
        ("op", "replace"),
        ("ids", &lock),
        ("text", "A.\n\n- - \n  q\nr"),
    ]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "A.\r\n\r\n- - \r\n  q\r\nr");
}

#[test]
fn a_lock_with_mixed_line_endings_is_not_rewritten_in_place() {
    let doc = "- - \r\n  quoted text\r\nmore\n\nAfter.\n";
    let server = Server::start("lock-mixed.md", doc);
    let state = server.get("/state");
    assert!(state.contains("\"editable\":false"), "{state}");
    let lock = id_of(&state, "locked", 0);
    let reply = server.op(&[("op", "replace"), ("ids", &lock), ("text", "x")]);
    assert!(!ok(&reply), "{reply}");
    assert!(reply.contains("line endings"), "{reply}");
    assert_eq!(server.text(), doc);
}

#[test]
fn text_from_a_box_keeps_the_files_line_endings() {
    let doc = "One.\r\n\nTwo\r\nlines.\n";
    let server = Server::start("eol.md", doc);
    let root = id_of(&server.get("/state"), "document", 0);
    let typed = "One!\n\nTwo\nlines.\nMore.\n";
    let reply = server.op(&[
        ("op", "text"),
        ("ids", &root),
        ("text", typed),
        ("lines", "lf"),
    ]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "One!\r\n\nTwo\r\nlines.\nMore.\n");
    assert!(ok(&server.undo()));
    assert_eq!(server.text(), doc);

    // A block of one line has no ending of its own: a new line gets the file's.
    let first = id_of(&server.get("/state"), "paragraph", 0);
    let reply = server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "One\nand."),
        ("lines", "lf"),
    ]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "One\r\nand.\r\n\nTwo\r\nlines.\n");
}

#[test]
fn text_not_said_to_come_from_a_box_is_written_as_sent() {
    let server = Server::start("eol-raw.md", "One.\r\n\r\nTwo.\r\n");
    let root = id_of(&server.get("/state"), "document", 0);
    let reply = server.op(&[("op", "text"), ("ids", &root), ("text", "One.\n\nTwo.\n")]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "One.\n\nTwo.\n");
}

#[test]
fn a_caret_from_a_box_counts_a_crlf_once() {
    let server = Server::start("eol-split.md", "ab\r\ncd ef\r\n");
    let paragraph = id_of(&server.get("/state"), "paragraph", 0);
    // In the box the text is "ab\ncd ef": 5 is just after "cd".
    let reply = server.op(&[
        ("op", "split"),
        ("ids", &paragraph),
        ("caret", "5"),
        ("lines", "lf"),
    ]);
    assert!(ok(&reply), "{reply}");
    let text = server.text();
    assert!(
        text.starts_with("ab\r\ncd") && text.replace('\r', "").starts_with("ab\ncd\n\n"),
        "{text:?}"
    );
}

#[test]
fn the_pages_actions_end_their_lines_in_crlf_on_a_crlf_file() {
    let doc = "# T\r\n\r\nOne two\r\nthree.\r\n\r\nFour.\r\n";
    let server = Server::start("eol-actions.md", doc);
    let bare = |text: &str| text.matches('\n').count() - text.matches("\r\n").count();
    let check = |fields: &[(&str, &str)]| {
        let reply = server.op(fields);
        assert!(ok(&reply), "{fields:?}: {reply}");
        let text = server.text();
        assert_eq!(bare(&text), 0, "{fields:?}: {text:?}");
    };
    let paragraph = |n| id_of(&server.get("/state"), "paragraph", n);
    check(&[("op", "down"), ("ids", &paragraph(0))]);
    check(&[("op", "enclose"), ("ids", &paragraph(0)), ("with", "quote")]);
    let section = id_of(&server.get("/state"), "section", 0);
    check(&[("op", "add"), ("parent", &section), ("index", "1")]);
    check(&[
        ("op", "retype"),
        ("ids", &paragraph(0)),
        ("to", "heading:2"),
    ]);
    check(&[
        ("op", "title"),
        ("ids", &id_of(&server.get("/state"), "section", 1)),
        ("text", "Renamed"),
        ("lines", "lf"),
    ]);
}

#[test]
fn a_longer_title_lengthens_a_crlf_underline() {
    for (name, doc) in [
        ("eol-title.rst", "===\r\nOld\r\n===\r\n\r\nText.\r\n"),
        ("eol-title.md", "Old\r\n===\r\n\r\nText.\r\n"),
    ] {
        let server = Server::start(name, doc);
        let section = id_of(&server.get("/state"), "section", 0);
        let reply = server.op(&[
            ("op", "title"),
            ("ids", &section),
            ("text", "A longer one"),
            ("lines", "lf"),
        ]);
        assert!(ok(&reply), "{name}: {reply}");
        assert_eq!(
            server.text(),
            doc.replace("Old", "A longer one")
                .replace("===", &"=".repeat(12)),
            "{name}"
        );
    }
}

/// A title edit is checked like `omega replace` on a title row: the text of a
/// setext or rST title that would read as a list, a quote or a rule instead
/// of a title is refused, and nothing changes (docs/block-view-wire.md).
#[test]
fn a_title_that_would_not_read_as_a_title_is_refused_and_changes_nothing() {
    for (name, doc, refused) in [
        (
            "title-setext.md",
            "Old\n===\n\nText.\n",
            &["- x", "> x", "---"][..],
        ),
        ("title-setext.rst", "Old\n===\n\nText.\n", &["- x"][..]),
    ] {
        let server = Server::start(name, doc);
        let section = id_of(&server.get("/state"), "section", 0);
        for text in refused {
            let reply = server.op(&[
                ("op", "title"),
                ("ids", &section),
                ("text", text),
                ("lines", "lf"),
            ]);
            assert!(!ok(&reply), "{name} {text:?}: {reply}");
            let message = string_after(&reply, "\"message\":");
            assert!(
                message.contains("title") && message.contains("Nothing changed"),
                "{name} {text:?}: {message}"
            );
            assert_eq!(server.text(), doc, "{name} {text:?}");
        }
        assert_eq!(undo_steps(&server.get("/state")), 0, "{name}");
        // A title that reads as a title is still written.
        let reply = server.op(&[
            ("op", "title"),
            ("ids", &section),
            ("text", "Fine"),
            ("lines", "lf"),
        ]);
        assert!(ok(&reply), "{name}: {reply}");
        assert!(server.text().starts_with("Fine\n===="), "{name}");
    }
}

/// A block edit that leaves the block the same kind is checked: one that
/// would change something else is refused (docs/block-view-wire.md).
#[test]
fn a_block_edit_that_would_change_its_neighbours_is_refused() {
    let doc = "Intro.\n\n    Quoted.\n";
    let server = Server::start("collateral.rst", doc);
    let first = id_of(&server.get("/state"), "paragraph", 0);
    let reply = server.op(&[
        ("op", "replace"),
        ("ids", &first),
        ("text", "Intro::"),
        ("lines", "lf"),
    ]);
    assert!(!ok(&reply), "{reply}");
    let message = string_after(&reply, "\"message\":");
    assert!(message.contains("Nothing changed"), "{message}");
    assert_eq!(server.text(), doc);
    assert_eq!(undo_steps(&server.get("/state")), 0);
}

/// An edit that changes what the block is, is accepted, and the reply says in
/// plain words what it became.
#[test]
fn a_block_edit_that_changes_the_kind_is_accepted_and_says_so() {
    let doc = "# T\n\nOne.\n\nTwo.\n";
    for (typed, said, written) in [
        ("One, edited.", "", "# T\n\nOne, edited.\n\nTwo.\n"),
        ("**bol", "", "# T\n\n**bol\n\nTwo.\n"),
        (
            "## One",
            "This paragraph is now a heading.",
            "# T\n\n## One\n\nTwo.\n",
        ),
        (
            "- One",
            "This paragraph is now a list.",
            "# T\n\n- One\n\nTwo.\n",
        ),
        (
            "On\n\ne.",
            "This paragraph is now two paragraphs.",
            "# T\n\nOn\n\ne.\n\nTwo.\n",
        ),
        ("", "This paragraph was removed.", "# T\n\n\n\nTwo.\n"),
        (
            "- - \n  x",
            "This paragraph is now locked: \u{3a9} can't read it faithfully.",
            "# T\n\n- - \n  x\n\nTwo.\n",
        ),
    ] {
        let server = Server::start("kinds.md", doc);
        let first = id_of(&server.get("/state"), "paragraph", 0);
        let reply = server.op(&[
            ("op", "replace"),
            ("ids", &first),
            ("text", typed),
            ("lines", "lf"),
        ]);
        assert!(ok(&reply), "{typed:?}: {reply}");
        assert_eq!(string_after(&reply, "\"message\":"), said, "{typed:?}");
        assert_eq!(server.text(), written, "{typed:?}");
    }
}

/// The text of a block in a quote or an item carries the container's prefixes
/// on its later lines; an edit that keeps them is a same-kind edit.
#[test]
fn a_block_edit_inside_a_container_is_checked_and_written_as_sent() {
    for (doc, typed, written) in [
        ("> a\n> b\n", "a\n> b c", "> a\n> b c\n"),
        ("- a\n  b\n", "a\n  b c", "- a\n  b c\n"),
        ("> a\r\n> b\r\n", "a\n> b c", "> a\r\n> b c\r\n"),
    ] {
        let server = Server::start("contained.md", doc);
        let paragraph = id_of(&server.get("/state"), "paragraph", 0);
        let reply = server.op(&[
            ("op", "replace"),
            ("ids", &paragraph),
            ("text", typed),
            ("lines", "lf"),
        ]);
        assert!(ok(&reply), "{doc:?}: {reply}");
        assert_eq!(string_after(&reply, "\"message\":"), "", "{doc:?}");
        assert_eq!(server.text(), written, "{doc:?}");
    }
}

/// A leaf says what a new line must start with only where a line without it
/// would leave the block (docs/block-view-wire.md, `indent`).
#[test]
fn a_leaf_carries_the_indent_a_new_line_needs() {
    for (name, doc, kind, indent) in [
        ("indent.rst", "- One.\n- Two.\n", "paragraph", Some("  ")),
        ("indent-flow.rst", "One.\n", "paragraph", None),
        ("indent.md", "- One.\n- Two.\n", "paragraph", None),
        ("indent-code.md", "- ```\n  a\n  ```\n", "code", Some("  ")),
    ] {
        let server = Server::start(name, doc);
        let state = server.get("/state");
        assert!(state.contains(&format!("\"kind\":\"{kind}\"")), "{state}");
        match indent {
            Some(indent) => assert!(
                state.contains(&format!("\"indent\":\"{indent}\"")),
                "{name}: {state}"
            ),
            None => assert!(!state.contains("\"indent\""), "{name}: {state}"),
        }
    }
}

/// The verbatim form of another format's locked text is an ordinary opaque
/// block here, so it isn't given the name a real lock has.
#[test]
fn an_rst_files_verbatim_markdown_is_not_called_locked() {
    let server = Server::start(
        "verbatim.rst",
        "Before.\n\n.. omega:locked md\n\n::\n\n   - - \n     q\n",
    );
    let state = server.get("/state");
    assert!(state.contains("\"kind\":\"verbatim markdown\""), "{state}");
    assert!(!state.contains("\"kind\":\"locked\""), "{state}");
}

#[test]
fn actions_that_spell_follow_the_projects_style() {
    let dir = format!("omega-wire-{}-styled", std::process::id());
    let config = std::env::temp_dir().join(&dir).join(".omega");
    std::fs::create_dir_all(&config).unwrap();
    let project = config.join("config.toml");
    std::fs::write(
        &project,
        "[[files]]\nmatch = \"*.md\"\nstyle = \"community-commonmark\"\n",
    )
    .unwrap();
    let doc = "Top\n===\n\nmake me\n";
    // The server names its file `omega-wire-PID-` and this, so it is inside
    // the directory made above.
    let server = Server::start("styled/a.md", doc);
    let paragraph = id_of(&server.get("/state"), "paragraph", 0);
    let reply = server.op(&[("op", "retype"), ("ids", &paragraph), ("to", "heading:2")]);
    assert!(ok(&reply), "{reply}");
    assert_eq!(server.text(), "Top\n===\n\n## make me\n");
    // A project file that can't be used stops an action that could spell.
    assert!(ok(&server.undo()));
    std::fs::write(&project, "styles = 1\n").unwrap();
    let paragraph = id_of(&server.get("/state"), "paragraph", 0);
    let reply = server.op(&[("op", "retype"), ("ids", &paragraph), ("to", "heading:2")]);
    assert!(!ok(&reply), "{reply}");
    assert!(reply.contains("unknown key `styles`"), "{reply}");
    assert_eq!(server.text(), doc);
    drop(server);
    let _ = std::fs::remove_dir_all(config.parent().unwrap());
}
