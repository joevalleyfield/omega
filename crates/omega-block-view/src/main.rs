//! The block view's first surface: opens a `.md` or `.rst` file in a session
//! and serves a page that shows its blocks and calls the session's operations.
//!
//! `omega-block-view FILE [--port N]`, then open the printed address. Plain
//! standard library, one request at a time. It follows the contract in the
//! README ("Block view"); see `tasks/open/261018-block-view-skeleton.md`.

mod eol;
#[cfg(unix)]
mod watchdog;

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use omega_core::{
    Added, Canon, Change, Clash, Diagnosis, Embed, Enclose, Id, Kind, Meeting, NodeId, Pick, Place,
    ReplaceError, Retype, Session, SettleError, WriteError, compare3, settle3,
};
use omega_md::Panache;
use omega_rst::Rst;
use omega_style::project;

const PAGE: &str = include_str!("index.html");

type Form = Vec<(String, String)>;

/// One undo step: the document as it was before a change.
struct UndoStep {
    text: String,
    /// Where the selection was, as positions in the document's order.
    selected: Vec<usize>,
    /// Edits that name the same group make one step.
    group: String,
    /// For the step that settled a conflict.
    settled: Option<Settled>,
}

/// What undoing a settled conflict goes back to.
enum Settled {
    /// The conflict: the text the page and the file both started from.
    Conflict(String),
    /// The settled text has been saved, so the page's older text alone.
    Saved,
}

impl UndoStep {
    fn new(text: String) -> Self {
        Self {
            text,
            selected: Vec::new(),
            group: String::new(),
            settled: None,
        }
    }
}

/// The page's text was written to the file: undoing past a settled conflict
/// no longer goes back to the conflict.
fn saved(history: &mut [UndoStep]) {
    for step in history {
        if step.settled.is_some() {
            step.settled = Some(Settled::Saved);
        }
    }
}

/// What is read of a request. The `Host` and `Origin` headers are kept, every
/// one of them, to decide whether it is answered ([`allowed`]).
struct Request {
    method: String,
    target: String,
    hosts: Vec<String>,
    origins: Vec<String>,
    body: String,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut path = None;
    let mut port = 7878u16;
    let mut send = None;
    while let Some(arg) = args.next() {
        if arg == "--port" {
            port = args.next().and_then(|p| p.parse().ok()).unwrap_or(port);
        } else if arg == "--send-command" {
            send = args.next();
        } else {
            path = Some(arg);
        }
    }
    let Some(path) = path else {
        eprintln!("usage: omega-block-view FILE.md|FILE.rst [--port N] [--send-command CMD]");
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
        serve(Rst, &path, text, port, "rst", send);
    } else {
        serve(Panache::default(), &path, text, port, "md", send);
    }
}

fn serve<E: Embed + Clone>(
    embedder: E,
    path: &str,
    text: String,
    port: u16,
    format: &str,
    send: Option<String>,
) {
    // `disk` is the file's text as last read or written: what "unsaved" is
    // measured from.
    let mut file = File {
        path,
        format,
        disk: text.clone(),
        send,
        run: Arc::new(Mutex::new(Run::default())),
    };
    let mut session = Session::open(embedder.clone(), text);
    // Said at the start too, where the person who runs the server sees it.
    if let Err(why) = canon_for(path, format) {
        eprintln!("{why}");
    }
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("can't listen on port {port}: {e}");
            std::process::exit(2);
        }
    };
    // The port in use, which `--port 0` leaves to the system.
    let port = listener.local_addr().map_or(port, |address| address.port());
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
    // The document's text before each change, newest last, for Undo.
    let mut history: Vec<UndoStep> = Vec::new();
    for (stream, request) in rx {
        if !allowed(&request, port) {
            respond(stream, "403 Forbidden", "text/plain", "forbidden");
            continue;
        }
        handle(
            stream,
            request,
            &embedder,
            &mut session,
            &mut history,
            &mut file,
        );
    }
}

fn handle<E: Embed + Clone>(
    stream: TcpStream,
    Request {
        method,
        target,
        body,
        ..
    }: Request,
    embedder: &E,
    session: &mut Session<E>,
    history: &mut Vec<UndoStep>,
    file: &mut File,
) {
    let (path, format) = (file.path, file.format);
    let (route, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
    let query = parse_form(query);
    let form = parse_form(&body);
    let (status, kind, out) = match (method.as_str(), route) {
        ("GET", "/") => ("200 OK", "text/html; charset=utf-8", PAGE.to_owned()),
        ("GET", "/state") => ("200 OK", JSON, state(session, path, format, history.len())),
        ("GET", "/probe") => ("200 OK", JSON, probe_drop(embedder, session, &query)),
        ("GET", "/can") => ("200 OK", JSON, can(embedder, session, &get(&query, "ids"))),
        ("POST", "/op") => {
            let before = session.flush().to_owned();
            // Where the selection sits in the document, to restore on undo.
            let positions = positions_of(session, &tokens(&form));
            let (ok, message, select, commands) =
                match run_styled(embedder, session, &form, path, format) {
                    Ok(outcome) => (true, outcome.note, outcome.select, outcome.commands),
                    Err(message) => (false, message, Vec::new(), Vec::new()),
                };
            // Edits made while the caret stays in one place share a group, and
            // make one undo step: the text from before the first of them.
            let group = get(&form, "group");
            let continues = !group.is_empty() && history.last().is_some_and(|h| h.group == group);
            if ok && session.flush() != before && !continues {
                history.push(UndoStep {
                    selected: positions,
                    group,
                    ..UndoStep::new(before)
                });
            }
            let out = reply(
                ok,
                &message,
                &select,
                &commands,
                state(session, path, format, history.len()),
            );
            ("200 OK", JSON, out)
        }
        ("POST", "/undo") => {
            let mut select = Vec::new();
            let mut undo_call = String::new();
            let (ok, message) = match history.pop() {
                Some(step) => {
                    match write_text(session, &step.text) {
                        Ok(call) => {
                            undo_call = call;
                            // The same text gives the same tree, so the old
                            // positions name the blocks that were selected.
                            let order = session.tree().preorder();
                            select = step
                                .selected
                                .iter()
                                .filter_map(|&i| order.get(i))
                                .map(|&n| token(session.id(n)))
                                .collect();
                            let message = match step.settled {
                                None => "Undone.",
                                Some(Settled::Conflict(base)) => {
                                    file.disk = base;
                                    "Undone. The conflict is back, to settle again."
                                }
                                Some(Settled::Saved) => {
                                    "Undone. This is your text from before the conflict was settled, without the file's changes; saving it replaces them."
                                }
                            };
                            (true, message.to_owned())
                        }
                        Err(e) => (false, why(&e)),
                    }
                }
                None => (false, "Nothing to undo.".to_owned()),
            };
            let commands = if ok { vec![undo_call] } else { Vec::new() };
            let out = reply(
                ok,
                &message,
                &select,
                &commands,
                state(session, path, format, history.len()),
            );
            ("200 OK", JSON, out)
        }
        ("POST", "/take") => ("200 OK", JSON, take(session, history, file)),
        ("POST", "/settle") => ("200 OK", JSON, settle(session, history, file, &form)),
        ("POST", "/follow") => ("200 OK", JSON, follow(session, history, file)),
        ("POST", "/send") => (
            "200 OK",
            JSON,
            send(session, history, file, &get(&form, "ids")),
        ),
        ("POST", "/cancel") => ("200 OK", JSON, cancel(file)),
        ("POST", "/save") => {
            // Somebody else wrote the file since it was last read: saving now
            // would overwrite their text, so the page must follow it first.
            let changed = std::fs::read_to_string(path).is_ok_and(|now| now != file.disk);
            let message = if changed {
                "The file changed on disk; the page follows it first, then you can save. In a conflict, settle each place, take the file's version or undo your edits.".to_owned()
            } else {
                match std::fs::write(path, session.flush()) {
                    Ok(()) => {
                        file.disk = session.flush().to_owned();
                        saved(history);
                        String::new()
                    }
                    Err(e) => e.to_string(),
                }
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
    respond(stream, status, kind, &out);
}

fn respond(mut stream: TcpStream, status: &str, kind: &str, out: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
        out.len()
    );
}

/// Whether a request is answered (`docs/block-view-wire.md`, "Which requests
/// it answers"). A browser lets any page send requests to `127.0.0.1`, so the
/// request has to be addressed to this server by one of its own names (not a
/// name another site points here), and a `POST` that says where it comes from
/// has to come from the page at that address.
fn allowed(request: &Request, port: u16) -> bool {
    let [host] = request.hosts.as_slice() else {
        return false;
    };
    let own = ["127.0.0.1", "localhost"].iter().any(|name| {
        host.eq_ignore_ascii_case(&format!("{name}:{port}"))
            || (port == 80 && host.eq_ignore_ascii_case(name))
    });
    let own_origin = match request.origins.as_slice() {
        [] => true,
        [origin] => origin.eq_ignore_ascii_case(&format!("http://{host}")),
        _ => false,
    };
    own && (request.method != "POST" || own_origin)
}

const JSON: &str = "application/json";

/// The file being edited and what is known of it on disk.
struct File<'a> {
    path: &'a str,
    format: &'a str,
    /// Its text as last read or written.
    disk: String,
    /// The shell command the Send action runs, if one was given.
    send: Option<String>,
    run: Arc<Mutex<Run>>,
}

/// The send command's progress: running now, what it shows of the result so
/// far, and how the last one ended. Its standard output is the preview: text
/// to show after the document until the run ends, where a form feed (U+000C)
/// clears what came before it. It is not document text.
#[derive(Default)]
struct Run {
    /// Which run this is, counting from the first.
    number: u64,
    running: bool,
    last: String,
    /// What the command has shown so far of a result still arriving.
    preview: String,
    /// The command's process (and group), while it runs.
    pid: Option<u32>,
    /// Cancel was asked for.
    cancelling: bool,
}

/// Ask the running send command to stop: SIGTERM to its process group (the
/// command is expected to wind down, TOAS's bridge cancels the run on it), and
/// SIGKILL ten seconds later if that same run is still going.
fn cancel(file: &File) -> String {
    let refuse = |message: &str| format!("{{\"ok\":false,\"message\":{}}}", quote(message));
    let (number, pid) = match file.run.lock() {
        Ok(mut run) if run.running && !run.cancelling => {
            run.cancelling = true;
            (run.number, run.pid)
        }
        Ok(run) if run.cancelling => return refuse("Already cancelling."),
        _ => return refuse("Nothing is running."),
    };
    // Before the command has started there is no process yet; the thread that
    // starts it looks at `cancelling` as soon as it has one.
    if let Some(pid) = pid {
        signal_group("TERM", pid);
    }
    let run = Arc::clone(&file.run);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(10));
        let pid = run
            .lock()
            .ok()
            .filter(|run| run.running && run.number == number)
            .and_then(|run| run.pid);
        if let Some(pid) = pid {
            signal_group("KILL", pid);
        }
    });
    "{\"ok\":true,\"message\":\"\"}".to_owned()
}

#[cfg(unix)]
fn signal_group(signal: &str, pid: u32) {
    let _ = std::process::Command::new("kill")
        .args([format!("-{signal}"), "--".to_owned(), format!("-{pid}")])
        .status();
}

#[cfg(not(unix))]
fn signal_group(_signal: &str, pid: u32) {
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .status();
}

/// Run `sh -c COMMAND omega-send FILE`, keeping its standard output as the
/// run's preview while it goes. Returns how it ended. On Unix a watchdog stops
/// the run if the server ends first ([`watchdog`]).
fn run_command(command: &str, path: &str, at: Option<usize>, run: &Mutex<Run>) -> String {
    use std::process::{Command, Stdio};
    const KEEP: usize = 64 * 1024;
    // Started first: with nothing to stop the run, the command isn't run.
    #[cfg(unix)]
    let mut watchdog = match watchdog::Watchdog::start() {
        Ok(watchdog) => watchdog,
        Err(e) => return format!("failed: no watchdog for the run: {e}"),
    };
    let mut shell = Command::new("sh");
    #[cfg(unix)]
    shell
        .args(["-c", watchdog::GATE, "omega-gate", command, path])
        .stdin(Stdio::piped());
    #[cfg(not(unix))]
    shell.args(["-c", command, "omega-send", path]);
    shell.stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(at) = at {
        shell.env("OMEGA_SEND_AT", at.to_string());
    }
    // Its own process group, so that Cancel and the watchdog reach whatever
    // the command started.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut shell, 0);
    let mut child = match shell.spawn() {
        Ok(child) => child,
        Err(e) => {
            // It has no group to watch, so its input closing just ends it.
            #[cfg(unix)]
            watchdog.close();
            return format!("failed: {e}");
        }
    };
    // The watchdog learns the group before the command may start.
    #[cfg(unix)]
    let gate = child.stdin.take();
    #[cfg(unix)]
    if let Err(e) = watchdog.watch(child.id()) {
        // Closing the gate unopened ends the command before it starts.
        drop(gate);
        let _ = child.wait();
        watchdog.close();
        return format!("failed: no watchdog for the run: {e}");
    }
    if let Ok(mut run) = run.lock() {
        run.pid = Some(child.id());
        if run.cancelling {
            signal_group("TERM", child.id());
        }
    }
    #[cfg(unix)]
    if let Some(gate) = gate {
        watchdog::open(gate);
    }
    // Standard error is read on its own thread so neither pipe can fill.
    let stderr = child.stderr.take();
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut pipe) = stderr {
            let _ = pipe.read_to_string(&mut text);
        }
        text
    });
    let mut shown: Vec<u8> = Vec::new();
    if let Some(mut pipe) = child.stdout.take() {
        let mut buf = [0u8; 4096];
        while let Ok(n @ 1..) = pipe.read(&mut buf) {
            shown.extend_from_slice(&buf[..n]);
            if let Some(clear) = shown.iter().rposition(|&b| b == 0x0c) {
                shown.drain(..=clear);
            }
            if shown.len() > KEEP {
                shown.drain(..shown.len() - KEEP);
            }
            if let Ok(mut run) = run.lock() {
                run.preview = String::from_utf8_lossy(&shown).into_owned();
            }
        }
    }
    let status = child.wait();
    let stderr = errors.join().unwrap_or_default();
    // The run is over, so what it may have left behind is not to be stopped.
    #[cfg(unix)]
    watchdog.dismiss();
    let line = stderr.lines().last().unwrap_or("").trim().to_owned();
    match (status.as_ref().is_ok_and(|s| s.success()), line.is_empty()) {
        (true, true) => "done".to_owned(),
        (true, false) => format!("done: {line}"),
        (false, true) => format!(
            "failed ({})",
            status.map_or_else(|e| e.to_string(), |s| s.to_string())
        ),
        (false, false) => format!("failed: {line}"),
    }
}

/// Where a result should land when a run goes only through the block named by
/// `token`: the start of the first line after it that has text, or the end of
/// the text (a byte offset into the text). `None` if no such block.
fn through<E: Embed>(session: &Session<E>, token: &str) -> Option<usize> {
    let node = session.node(find(session, token)?)?;
    let end = session.tree().node(node).extent().end;
    Some(next_line_with_text(session.flush(), end))
}

/// The start of the first line from `end` on that has text, keeping that
/// line's indentation after the offset, or the length of `text` if there is no
/// such line. A line holding only spaces, tabs, form feeds and vertical tabs
/// is blank; LF, CRLF and a lone CR end a line. Text on the rest of the line
/// that `end` is in gives `end` itself. No block has been seen to end that way.
fn next_line_with_text(text: &str, end: usize) -> usize {
    let bytes = text.as_bytes();
    let mut line = end.min(bytes.len());
    for (i, &byte) in bytes.iter().enumerate().skip(line) {
        match byte {
            b'\n' => line = i + 1,
            b'\r' if bytes.get(i + 1) != Some(&b'\n') => line = i + 1,
            b'\r' | b' ' | b'\t' | 0x0b | 0x0c => {}
            _ => return line,
        }
    }
    bytes.len()
}

/// Save the page's text, then run the send command on the file in the
/// background (`sh -c COMMAND omega-send FILE`). With `ids` naming a block the
/// run goes only through it: the command gets the byte offset where the result
/// should land in `OMEGA_SEND_AT`. The command may change the
/// file while it runs; `/follow` carries those changes into the page, and its
/// reply says when the run ends.
fn send<E: Embed + Clone>(
    session: &Session<E>,
    history: &mut [UndoStep],
    file: &mut File,
    ids: &str,
) -> String {
    let refuse = |message: &str| format!("{{\"ok\":false,\"message\":{}}}", quote(message));
    let Some(command) = file.send.clone() else {
        return refuse("No send command was given (--send-command).");
    };
    if file.run.lock().is_ok_and(|run| run.running) {
        return refuse("A run is still going.");
    }
    if std::fs::read_to_string(file.path).is_ok_and(|now| now != file.disk) {
        return refuse("The file changed on disk; the page follows it first, then you can send.");
    }
    let at = if ids.is_empty() {
        None
    } else {
        match through(session, ids.split(',').next().unwrap_or("")) {
            Some(at) => Some(at),
            None => return refuse("No such block."),
        }
    };
    if let Err(e) = std::fs::write(file.path, session.flush()) {
        return refuse(&e.to_string());
    }
    file.disk = session.flush().to_owned();
    saved(history);
    if let Ok(mut run) = file.run.lock() {
        run.number += 1;
        run.running = true;
        run.last.clear();
        run.preview.clear();
        run.cancelling = false;
    }
    let run = Arc::clone(&file.run);
    let path = file.path.to_owned();
    std::thread::spawn(move || {
        let last = run_command(&command, &path, at, &run);
        if let Ok(mut run) = run.lock() {
            run.running = false;
            run.preview.clear();
            run.pid = None;
            run.last = if run.cancelling {
                "cancelled".to_owned()
            } else {
                last
            };
        }
    });
    "{\"ok\":true,\"message\":\"\"}".to_owned()
}

/// Bring the session up to the file when another writer changed it (an agent
/// appending a result). With no unsaved edits the session takes the file's
/// text. With unsaved edits it takes what was appended, if the change is only
/// an append and reads as both have it, or merges the two if they changed
/// different blocks, and otherwise leaves both alone and reports a conflict.
/// Either way the text is written as the smallest replacement, so the blocks that
/// did not change keep their ids and the selection stays. Taking the file's
/// text starts undo over, because an older text would write over what arrived.
/// Otherwise undo is kept, with what arrived put into each older text, without
/// those that can't take it.
fn follow<E: Embed + Clone>(
    session: &mut Session<E>,
    history: &mut Vec<UndoStep>,
    file: &mut File,
) -> String {
    let (path, format) = (file.path, file.format);
    let (running, last, preview, cancelling) = file
        .run
        .lock()
        .map(|run| {
            (
                run.running,
                run.last.clone(),
                run.preview.clone(),
                run.cancelling,
            )
        })
        .unwrap_or_default();
    let can_send = file.send.is_some();
    let say = |changed: bool, conflict: Option<&str>, message: &str, state: &str, calls: &str| {
        format!(
            "{{\"ok\":{},\"changed\":{changed},\"conflict\":{}{},\"message\":{},\"commands\":[{calls}],\"send\":{can_send},\"running\":{running},\"cancelling\":{cancelling},\"last\":{},\"preview\":{},\"state\":{state}}}",
            conflict.is_none() && message.is_empty(),
            conflict.is_some(),
            conflict.unwrap_or_default(),
            quote(message),
            quote(&last),
            quote(&preview)
        )
    };
    let now = match std::fs::read_to_string(path) {
        Ok(now) => now,
        Err(e) => return say(false, None, &e.to_string(), "null", ""),
    };
    if now == file.disk {
        return say(false, None, "", "null", "");
    }
    let mine = session.flush().to_owned();
    let reader = session.embedder();
    let keeps_edits = mine != file.disk;
    let mut added = now
        .strip_prefix(file.disk.as_str())
        .filter(|_| keeps_edits)
        .map(|added| Added::new(reader, &file.disk, added));
    // Both changes, if what arrived is an append that reads as both have it,
    // or if they are to different blocks. A block that holds changes of both
    // is left for a person to look at, unless it only went on at its end.
    let mut bring = |page: &str| {
        if let Some(text) = added.as_mut().and_then(|added| added.onto(page)) {
            return Ok(text);
        }
        let compared = compare3(reader, &file.disk, page, &now);
        match compared.merge {
            Ok(merged) if compared.places.is_empty() => Ok(merged.text),
            other => Err((compared.places, other.err())),
        }
    };
    let target = if keeps_edits {
        match bring(&mine) {
            Ok(both) => both,
            Err((places, refused)) => {
                let message = if places.is_empty() {
                    let near = refused
                        .and_then(|r| r.conflicts.into_iter().next())
                        .map(|c| c.excerpt)
                        .filter(|e| !e.is_empty())
                        .map_or_else(String::new, |e| format!(", near “{e}”"));
                    format!(
                        "The file and the page both changed. No block was changed by both, but put together the text would read differently than either has it{near}, so there is no place to choose at. Go on editing until the two fit, take the file's version or undo your edits."
                    )
                } else {
                    "The file and the page both changed the same place. Choose what to keep, take the file's version or undo your edits.".to_owned()
                };
                let details = format!(
                    ",\"token\":{},\"places\":[{}]",
                    quote(&situation(&file.disk, &mine, &now)),
                    places.iter().map(place).collect::<Vec<_>>().join(",")
                );
                return say(false, Some(&details), &message, "null", "");
            }
        }
    } else {
        now.clone()
    };
    // What each older text becomes, from the latest back, so that undoing an
    // edit keeps what arrived. One that can't take it is left out, and with
    // the text a settled conflict goes back to, so is all before it: that
    // lacks the file's changes, and nothing would say so.
    let mut older = Vec::new();
    for step in history.iter().rev().filter(|_| keeps_edits) {
        match bring(&step.text) {
            Ok(text) => older.push(Some(text)),
            Err(_) if step.settled.is_some() => break,
            Err(_) => older.push(None),
        }
    }
    match write_text(session, &target) {
        Ok(call) => {
            history.drain(..history.len() - older.len());
            let mut older = older.into_iter().rev();
            history.retain_mut(|step| match older.next().flatten() {
                Some(text) => {
                    step.text = text;
                    true
                }
                None => false,
            });
            file.disk = now;
            let state = state(session, path, format, history.len());
            say(true, None, "", &state, &quote(&call))
        }
        Err(e) => say(false, None, &why(&e), "null", ""),
    }
}

/// Give the session the file's text in place of the page's, the way out of a
/// conflict. The page's text becomes one more undo step, so neither is lost.
/// The file is not written.
fn take<E: Embed + Clone>(
    session: &mut Session<E>,
    history: &mut Vec<UndoStep>,
    file: &mut File,
) -> String {
    let before = session.flush().to_owned();
    let result = match std::fs::read_to_string(file.path) {
        Err(e) => Err(e.to_string()),
        Ok(now) if now == file.disk => Err("The file hasn't changed.".to_owned()),
        Ok(now) => match write_text(session, &now) {
            Ok(call) => {
                if before != now {
                    history.push(UndoStep::new(before));
                }
                file.disk = now;
                Ok(call)
            }
            Err(e) => Err(why(&e)),
        },
    };
    let (ok, message, commands) = match result {
        Ok(call) => (
            true,
            "Took the file's version. Undo brings yours back; saving then replaces the file's."
                .to_owned(),
            vec![call],
        ),
        Err(message) => (false, message, Vec::new()),
    };
    let state = state(session, file.path, file.format, history.len());
    reply(ok, &message, &[], &commands, state)
}

/// A name for a conflict: the same three texts have the same one, so choices
/// made for other texts are told apart without keeping anything.
fn situation(base: &str, page: &str, file: &str) -> String {
    let mut hasher = DefaultHasher::new();
    (base, page, file).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The name of a pick on the wire, where OURS is the page.
fn pick_name(pick: Pick) -> &'static str {
    match pick {
        Pick::Ours => "mine",
        Pick::Theirs => "file",
        Pick::Both => "both",
    }
}

/// The JSON for a place that needs a decision, with what happened there in
/// words for the person at the page.
fn place(place: &Place) -> String {
    let mine = !place.ours.is_empty();
    let what = match place.meeting {
        Meeting::Clash(Clash::ChangedAndDeleted) if mine => {
            "You changed this; the file deleted it."
        }
        Meeting::Clash(Clash::ChangedAndDeleted) => "You deleted this; the file changed it.",
        Meeting::Clash(Clash::BothAdded) => "You and the file each added something here.",
        Meeting::Clash(Clash::AddedAfterDeleted) if mine => {
            "You added this after a block that the file deleted."
        }
        Meeting::Clash(Clash::AddedAfterDeleted) => {
            "The file added this after a block that you deleted."
        }
        Meeting::Clash(Clash::BothChanged | Clash::ReadsDifferently) => {
            "You and the file both changed this."
        }
        Meeting::SameBlock => {
            "You and the file changed different lines of this. Read them together before you accept."
        }
        Meeting::RespellingDropped if place.suggested == Some(Pick::Ours) => {
            "You changed this; the file only wrote the same thing another way."
        }
        Meeting::RespellingDropped if place.suggested == Some(Pick::Theirs) => {
            "The file changed this; you only wrote the same thing another way."
        }
        Meeting::RespellingDropped => "You and the file wrote this in two different ways.",
    };
    let picks: Vec<String> = place.picks.iter().map(|&p| quote(pick_name(p))).collect();
    let or_null = |text: Option<&str>| text.map_or_else(|| "null".to_owned(), quote);
    format!(
        "{{\"code\":{},\"what\":{},\"line\":{},\"base\":{},\"mine\":{},\"file\":{},\"together\":{},\"picks\":[{}],\"suggested\":{}}}",
        quote(place.meeting.code()),
        quote(what),
        place.line,
        quote(&place.base),
        quote(&place.ours),
        quote(&place.theirs),
        or_null(place.together.as_deref()),
        picks.join(","),
        or_null(place.suggested.map(pick_name))
    )
}

/// Merge the file's change into the page with a pick for each place that
/// needs one. The page's text, and the conflict with it, is one more undo
/// step. The file is not written.
fn settle<E: Embed + Clone>(
    session: &mut Session<E>,
    history: &mut Vec<UndoStep>,
    file: &mut File,
    form: &Form,
) -> String {
    let before = session.flush().to_owned();
    let result = std::fs::read_to_string(file.path)
        .map_err(|e| e.to_string())
        .and_then(|now| {
            if get(form, "token") != situation(&file.disk, &before, &now) {
                return Err("Not settled: the file or the page changed after these choices were shown. Look at the places again.".to_owned());
            }
            let picks: Option<Vec<Pick>> = get(form, "picks")
                .split(',')
                .filter(|name| !name.is_empty())
                .map(|name| {
                    let all = [Pick::Ours, Pick::Theirs, Pick::Both];
                    all.into_iter().find(|&p| pick_name(p) == name)
                })
                .collect();
            let settled = picks
                .ok_or(SettleError::Picks)
                .and_then(|picks| settle3(session.embedder(), &file.disk, &before, &now, &picks))
                .map_err(|e| match e {
                    SettleError::Picks => {
                        "Not settled: each place needs one of the choices it offers.".to_owned()
                    }
                    SettleError::Refused(refused) => format!(
                        "Not settled: with these choices the text would read differently near “{}” than the pieces you chose. Choose otherwise, take the file's version or undo your edits.",
                        refused.conflicts[0].excerpt
                    ),
                })?;
            let call = write_text(session, &settled.text).map_err(|e| why(&e))?;
            history.push(UndoStep {
                settled: Some(Settled::Conflict(std::mem::replace(&mut file.disk, now))),
                ..UndoStep::new(before)
            });
            Ok((call, settled.dropped.len()))
        });
    let (ok, message, commands) = match result {
        Ok((call, dropped)) => {
            let mut message = "Settled, in the page only: save to write it to the file. Undo brings your text and the conflict back.".to_owned();
            if dropped > 0 {
                message.push_str(&format!(
                    " In {dropped} place(s) a respelling gave way to a change of the same words."
                ));
            }
            (true, message, vec![call])
        }
        Err(message) => (false, message, Vec::new()),
    };
    let state = state(session, file.path, file.format, history.len());
    reply(ok, &message, &[], &commands, state)
}

/// The JSON for the result of an action.
fn reply(ok: bool, message: &str, select: &[String], commands: &[String], state: String) -> String {
    let list = |items: &[String]| items.iter().map(|t| quote(t)).collect::<Vec<_>>().join(",");
    format!(
        "{{\"ok\":{ok},\"message\":{},\"select\":[{}],\"commands\":[{}],\"state\":{state}}}",
        quote(message),
        list(select),
        list(commands)
    )
}

/// Where each block named sits in the document's order, for finding it again
/// in a document with the same text.
fn positions_of<E: Embed>(session: &Session<E>, tokens: &[String]) -> Vec<usize> {
    let order = session.tree().preorder();
    tokens
        .iter()
        .filter_map(|t| find(session, t).and_then(|id| session.node(id)))
        .filter_map(|n| order.iter().position(|&o| o == n))
        .collect()
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    let mut length = 0usize;
    let (mut hosts, mut origins) = (Vec::new(), Vec::new());
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            let value = value.trim();
            if name.eq_ignore_ascii_case("content-length") {
                length = value.parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("host") {
                hosts.push(value.to_owned());
            } else if name.eq_ignore_ascii_case("origin") {
                origins.push(value.to_owned());
            }
        }
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body).ok()?;
    Some(Request {
        method,
        target,
        hosts,
        origins,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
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

fn state<E: Embed>(session: &Session<E>, path: &str, format: &str, undo: usize) -> String {
    // Why each locked block is there, worked out once for the whole tree.
    let causes: HashMap<Id, Diagnosis> = session.lock_causes().into_iter().collect();
    format!(
        "{{\"file\":{},\"format\":{},\"undo\":{undo},\"text\":{},\"tree\":{}}}",
        quote(path),
        quote(format),
        quote(session.flush()),
        block(session, session.tree().root(), &causes)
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
fn block<E: Embed>(session: &Session<E>, n: NodeId, causes: &HashMap<Id, Diagnosis>) -> String {
    let tree = session.tree();
    let node = tree.node(n);
    let id = session.id(n);
    let (name, level, container) = match &node.kind {
        Kind::Document => ("document".to_owned(), 0, true),
        Kind::Section { level } => ("section".to_owned(), *level, true),
        // One that is only an image, in rST a directive.
        Kind::Paragraph if tree.sole_image(n).is_some() => ("image".to_owned(), 0, false),
        Kind::Paragraph => ("paragraph".to_owned(), 0, false),
        Kind::BlockQuote => ("quote".to_owned(), 0, true),
        Kind::BulletList => ("bullet list".to_owned(), 0, true),
        Kind::OrderedList => ("ordered list".to_owned(), 0, true),
        Kind::ListItem => ("item".to_owned(), 0, true),
        Kind::DefinitionList => ("definition list".to_owned(), 0, true),
        Kind::DefinitionItem => ("entry".to_owned(), 0, true),
        Kind::Definition => ("definition".to_owned(), 0, true),
        Kind::Table => ("table".to_owned(), 0, true),
        Kind::TableRow => ("row".to_owned(), 0, true),
        Kind::TableCell => ("cell".to_owned(), 0, false),
        // Which kind it is, or for rST's general one the name of that.
        Kind::Admonition => {
            let kind = node.attrs.get("kind").map_or("admonition", String::as_str);
            (kind.to_owned(), 0, true)
        }
        Kind::AdmonitionTitle => ("title".to_owned(), 0, false),
        Kind::CodeBlock => ("code".to_owned(), 0, false),
        Kind::ThematicBreak => ("rule".to_owned(), 0, false),
        Kind::LinkDefinition => ("link definition".to_owned(), 0, false),
        // Another format's locked text, as an rST file shows it. It is an
        // ordinary opaque block here, so it isn't called locked.
        Kind::Opaque { format: "md", kind } if kind == "LOCKED" => {
            ("verbatim markdown".to_owned(), 0, false)
        }
        Kind::Opaque { kind, .. } => (kind.to_lowercase(), 0, false),
        Kind::Locked { .. } => ("locked".to_owned(), 0, false),
        other => (format!("{other:?}").to_lowercase(), 0, false),
    };
    let text = match &node.kind {
        // Raw, since indentation is part of what is locked.
        Kind::Locked { .. } => RawText::new(session.flush(), &node.extent()).shown,
        Kind::Section { .. } => title_text(session, n),
        _ if container => String::new(),
        // A cell can be several pieces of the file, one for each line.
        Kind::TableCell => session.own_text(id).unwrap_or_default().trim().to_owned(),
        _ => session
            .text(id)
            .unwrap_or("(in several pieces)")
            .trim()
            .to_owned(),
    };
    // A section title is cut for display; a leaf's text is whole, since the
    // page edits it in place.
    let text: String = if container {
        text.chars().take(400).collect()
    } else {
        text
    };
    // Where the block sits in the file text, in the page's own units (UTF-16).
    let source = session.flush();
    let utf16 = |byte: usize| source[..byte.min(source.len())].encode_utf16().count();
    let extent = node.extent();
    let children: Vec<String> = if container {
        node.children
            .iter()
            .filter(|&&c| tree.node(c).kind != Kind::Title)
            .map(|&c| block(session, c, causes))
            .collect()
    } else {
        Vec::new()
    };
    // Only a locked block has this field.
    let lock = match (&node.kind, causes.get(&id)) {
        (Kind::Locked { format }, Some(found)) => {
            format!(",\"lock\":{}", lock_json(source, format, &extent, found))
        }
        _ => String::new(),
    };
    // What the page puts at the start of a line added by Enter, where a line
    // without it would leave the block: indentation in rST, and in code.
    let indent = if container
        || matches!(
            node.kind,
            Kind::Term | Kind::Classifier | Kind::TableCell | Kind::AdmonitionTitle
        ) {
        String::new()
    } else {
        session.continuation_prefix(id)
    };
    let indented = !indent.is_empty()
        && indent.chars().all(|c| c == ' ' || c == '\t')
        && (session.embedder().format() == "rst" || node.kind == Kind::CodeBlock);
    let indent = if indented {
        format!(",\"indent\":{}", quote(&indent))
    } else {
        String::new()
    };
    format!(
        "{{\"id\":{},\"kind\":{},\"level\":{level},\"container\":{},\"offset\":{},\"opaque\":{},\"from\":{},\"to\":{},\"text\":{},\"children\":[{}]{lock}{indent}}}",
        quote(&token(id)),
        quote(&name),
        container,
        usize::from(matches!(node.kind, Kind::Section { .. })),
        matches!(node.kind, Kind::Opaque { .. } | Kind::Locked { .. }),
        utf16(extent.start),
        utf16(extent.end),
        quote(&text),
        children.join(",")
    )
}

/// A locked block's text as a text box holds it, and what it takes to write
/// it back with its bytes kept.
struct RawText {
    /// The text without its last line ending; CRLF as `\n` when the box can
    /// give the CRLFs back.
    shown: String,
    /// The last line ending, or nothing.
    ending: &'static str,
    /// The line ending of the lines inside: the lock's, or else the file's.
    eol: &'static str,
    /// Whether the line endings are all of one kind, `\n` or CRLF. A text
    /// box would change any others.
    editable: bool,
}

impl RawText {
    fn new(source: &str, extent: &Range<usize>) -> Self {
        let raw = &source[extent.clone()];
        let ending = ["\r\n", "\n"]
            .into_iter()
            .find(|e| raw.ends_with(e))
            .unwrap_or("");
        let count = |of: &str| raw.matches(of).count();
        let (returns, pairs, feeds) = (count("\r"), count("\r\n"), count("\n"));
        let editable = returns == 0 || (returns == pairs && pairs == feeds);
        let first = if feeds > 0 { raw } else { source };
        let eol = match first.find('\n') {
            Some(at) if first[..at].ends_with('\r') => "\r\n",
            _ => "\n",
        };
        let body = &raw[..raw.len() - ending.len()];
        let shown = if editable {
            body.replace("\r\n", "\n")
        } else {
            body.to_owned()
        };
        Self {
            shown,
            ending,
            eol,
            editable,
        }
    }

    /// The lock's bytes with `typed` as its text.
    fn written(&self, typed: &str) -> String {
        let lines = typed.replace("\r\n", "\n").replace('\n', self.eol);
        format!("{lines}{}", self.ending)
    }
}

/// What a locked block says about itself (`docs/block-view-wire.md`, "Locked
/// blocks"): why it is there, as far as the checks can tell, how far it
/// reaches, and its text.
fn lock_json(source: &str, format: &str, extent: &Range<usize>, found: &Diagnosis) -> String {
    // Lines and columns count from 1; a column counts characters.
    let line = |byte: usize| source[..byte].matches('\n').count() + 1;
    let mismatch = found.mismatch.map_or_else(
        || "null".to_owned(),
        |at| {
            let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
            format!(
                "{{\"at\":{},\"line\":{},\"column\":{}}}",
                source[..at].encode_utf16().count(),
                line(at),
                source[start..at].chars().count() + 1
            )
        },
    );
    let text = &source[extent.clone()];
    let held = RawText::new(source, extent);
    let (first_line, last_line) = line_range(source, extent);
    let blank = |t: &str| t.trim().is_empty();
    format!(
        "{{\"code\":{},\"format\":{},\"mismatch\":{mismatch},\"first_line\":{},\"last_line\":{},\"bytes\":{},\"whole_file\":{},\"editable\":{},\"eol\":{},\"original\":{}}}",
        quote(found.cause.code()),
        quote(format),
        first_line,
        last_line,
        text.len(),
        blank(&source[..extent.start]) && blank(&source[extent.end..]),
        held.editable,
        quote(held.eol),
        quote(text)
    )
}

fn why(e: &WriteError) -> String {
    match e {
        WriteError::UnknownId(_) => "That block no longer exists.".to_owned(),
        WriteError::Locked(_) => {
            "Refused: a locked block holds text Ω can't read faithfully. It can be moved or deleted whole, but not split, joined, retyped, wrapped, put into a list or quote, or have anything put inside it. Nothing changed."
                .to_owned()
        }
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
    Nest { id: Id },
    Unnest { id: Id },
}

impl Step {
    /// The session call this step makes, with blocks by their handle (`#12`).
    fn render(&self) -> String {
        match self {
            Step::Move { id, parent, index } => format!(
                "move_block(#{}, into #{}, index {index})",
                token(*id),
                token(*parent)
            ),
            Step::Shift { section, by } => format!("shift_heading(#{}, by {by})", token(*section)),
            Step::SectionOut { id } => format!("section_out(#{})", token(*id)),
            Step::SectionIn { id } => format!("section_in(#{})", token(*id)),
            Step::Delete { id } => format!("delete(#{})", token(*id)),
            Step::Nest { id } => format!("nest_item(#{})", token(*id)),
            Step::Unnest { id } => format!("unnest_item(#{})", token(*id)),
        }
    }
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
    let words = if matches!(session.tree().node(first).kind, Kind::Locked { .. }) {
        format!("the locked block on {}", lines_of(session, first))
    } else if is_section(session, first) {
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
    let words = match members.len() {
        1 => words,
        n => format!("{words} and {} more", n - 1),
    };
    // Locked text that goes along is named by its lines, since what it holds
    // may reach well past what its first words suggest.
    let along: Vec<String> = members
        .iter()
        .flat_map(|&m| locks_under(session, m))
        .filter(|&lock| lock != first)
        .map(|lock| lines_of(session, lock))
        .collect();
    if along.is_empty() {
        words
    } else {
        format!("{words}, with the locked text on {}", along.join(" and "))
    }
}

/// The locked blocks at or under `n`, in document order.
fn locks_under<E: Embed>(session: &Session<E>, n: NodeId) -> Vec<NodeId> {
    let node = session.tree().node(n);
    if matches!(node.kind, Kind::Locked { .. }) {
        return vec![n];
    }
    node.children
        .iter()
        .flat_map(|&c| locks_under(session, c))
        .collect()
}

/// The first and last lines of the file, from 1, that `extent` covers, its
/// last line ending counted with the line it ends.
fn line_range(source: &str, extent: &Range<usize>) -> (usize, usize) {
    let line = |byte: usize| source[..byte].matches('\n').count() + 1;
    let text = &source[extent.clone()];
    let body = text.strip_suffix('\n').unwrap_or(text);
    (line(extent.start), line(extent.start + body.len()))
}

/// "line 3", or "lines 3–5 (3 lines)".
fn lines_of<E: Embed>(session: &Session<E>, n: NodeId) -> String {
    match line_range(session.flush(), &session.tree().node(n).extent()) {
        (first, last) if first == last => format!("line {first}"),
        (first, last) => format!("lines {first}\u{2013}{last} ({} lines)", last - first + 1),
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
    let parent_is_list = matches!(
        tree.node(g.parent).kind,
        Kind::BulletList | Kind::OrderedList
    );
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
        "in" if parent_is_list => {
            if g.first == 0 {
                return Err("The first item has no item above it to go into.".to_owned());
            }
            let steps = members
                .iter()
                .map(|&m| Step::Nest { id: session.id(m) })
                .collect();
            return Ok(Plan {
                steps,
                note: format!("{who} nests under the item above"),
            });
        }
        "out" if parent_is_list => {
            let holder = tree
                .parent(g.parent)
                .filter(|&h| tree.node(h).kind == Kind::ListItem);
            let Some(holder) = holder else {
                return Err(
                    "This list isn't inside another item, so there is nothing to go out to."
                        .to_owned(),
                );
            };
            if tree.node(holder).children.last() != Some(&g.parent) {
                return Err("The nested list isn't the last thing in its item, so an item coming out would jump over what follows.".to_owned());
            }
            let steps = members
                .iter()
                .rev()
                .map(|&m| Step::Unnest { id: session.id(m) })
                .collect();
            // Items after the group stay after it in reading order, so they
            // come along as children of the last item to come out.
            let after = g.kids.len() - (g.first + g.count);
            let along = match after {
                0 => String::new(),
                1 => ", taking the item after it along as its child".to_owned(),
                n => format!(", taking the {n} items after it along as its children"),
            };
            return Ok(Plan {
                steps,
                note: format!("{who} comes out to follow the item it was in{along}"),
            });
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
            Kind::BlockQuote | Kind::ListItem | Kind::Admonition => {
                if g.first + g.count != g.kids.len() {
                    return Err("Only the last blocks can leave.".to_owned());
                }
                let outer = tree.parent(g.parent).ok_or("Nothing outside it.")?;
                if !matches!(
                    tree.node(outer).kind,
                    Kind::Document
                        | Kind::Section { .. }
                        | Kind::BlockQuote
                        | Kind::ListItem
                        | Kind::Admonition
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
                Kind::BlockQuote | Kind::Admonition => before,
                Kind::BulletList | Kind::OrderedList => *tree
                    .node(before)
                    .children
                    .last()
                    .ok_or("That list is empty.")?,
                _ => {
                    return Err(
                        "Only a heading, quote, list or admonition below can take blocks in."
                            .to_owned(),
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

/// The reason a drop on the spot the block came from gets.
const HERE: &str = "This is where it already is.";

/// Dropping the selection into the container `parent_token` names, at `gap`
/// (a position among that container's children, a section's title counting as
/// child 0): moving each selected block there, in an order that keeps their own
/// order.
fn plan_drop<E: Embed>(
    session: &Session<E>,
    tokens: &[String],
    parent_token: &str,
    gap: usize,
) -> Result<Plan, String> {
    let g = group(session, tokens)?;
    let tree = session.tree();
    let into = find(session, parent_token)
        .and_then(|id| session.node(id))
        .ok_or("That container no longer exists.")?;
    let into_list = matches!(tree.node(into).kind, Kind::BulletList | Kind::OrderedList);
    if !into_list
        && !matches!(
            tree.node(into).kind,
            Kind::Document
                | Kind::Section { .. }
                | Kind::BlockQuote
                | Kind::ListItem
                | Kind::Definition
                | Kind::Admonition
        )
    {
        return Err("Blocks can't go inside that.".to_owned());
    }
    let members = &g.kids[g.first..g.first + g.count];
    if into_list && members.iter().any(|&m| is_section(session, m)) {
        return Err("A section can't become a list item.".to_owned());
    }
    let mut up = Some(into);
    while let Some(n) = up {
        if members.contains(&n) {
            return Err("A block can't go inside itself.".to_owned());
        }
        up = tree.parent(n);
    }
    let kids = &tree.node(into).children;
    let offset = usize::from(is_section(session, into));
    if gap > kids.len() || gap < offset {
        return Err("Nothing goes above a section's heading.".to_owned());
    }
    if gap == 0
        && kids
            .first()
            .is_some_and(|&c| tree.node(c).kind == Kind::AdmonitionTitle)
    {
        return Err("Nothing goes above the title.".to_owned());
    }
    if matches!(
        tree.node(into).kind,
        Kind::BlockQuote | Kind::ListItem | Kind::Definition | Kind::Admonition
    ) && members.iter().any(|&m| is_section(session, m))
    {
        return Err(
            "A section can't go inside a quote, a list item, a definition or an admonition."
                .to_owned(),
        );
    }
    if matches!(tree.node(into).kind, Kind::ListItem) && gap == 0 {
        return Err(
            "A list item's first block shares the marker's line, so nothing goes before it."
                .to_owned(),
        );
    }
    // What the formats allow in a section: its blocks, then its subsections.
    let holds_sections = matches!(tree.node(into).kind, Kind::Document | Kind::Section { .. });
    let others = |range: std::ops::Range<usize>| -> Vec<NodeId> {
        kids[range]
            .iter()
            .copied()
            .filter(|n| !members.contains(n))
            .collect()
    };
    if holds_sections {
        let moving_block = members.iter().any(|&m| !is_section(session, m));
        let moving_section = members.iter().any(|&m| is_section(session, m));
        if moving_block && others(0..gap).iter().any(|&n| is_section(session, n)) {
            return Err(
                "Blocks come before a section's subsections, so they can't go after one."
                    .to_owned(),
            );
        }
        if moving_section
            && others(gap..kids.len())
                .iter()
                .any(|&n| tree.node(n).kind != Kind::Title && !is_section(session, n))
        {
            return Err(
                "A section can't go in front of blocks: they would become part of it.".to_owned(),
            );
        }
    }
    let pid = session.id(into);
    let id_of = |k: usize| session.id(members[k]);
    let steps: Vec<Step> = if into == g.parent {
        let (p, k) = (g.first, g.count);
        if gap >= p && gap <= p + k {
            return Err(HERE.to_owned());
        }
        (0..k)
            .map(|j| Step::Move {
                id: id_of(j),
                parent: pid,
                index: if gap > p + k { gap - 1 } else { gap + j },
            })
            .collect()
    } else {
        (0..g.count)
            .map(|j| Step::Move {
                id: id_of(j),
                parent: pid,
                index: gap + j,
            })
            .collect()
    };
    // In words: where it lands.
    let blocks: Vec<NodeId> = kids
        .iter()
        .copied()
        .filter(|&c| tree.node(c).kind != Kind::Title)
        .collect();
    let at = gap - offset;
    let name = match tree.node(into).kind {
        Kind::Document => "the document".to_owned(),
        Kind::Section { .. } => format!("'{}'", title_text(session, into)),
        Kind::BlockQuote => "the quote".to_owned(),
        Kind::ListItem => "the list item".to_owned(),
        Kind::Definition => "the definition".to_owned(),
        Kind::Admonition => format!(
            "the {}",
            tree.node(into)
                .attrs
                .get("kind")
                .map_or("admonition", String::as_str)
        ),
        _ => "the list".to_owned(),
    };
    let who = describe(session, members);
    let near = |n: NodeId| describe(session, &[n]);
    let place = match (
        at.checked_sub(1).and_then(|i| blocks.get(i)),
        blocks.get(at),
    ) {
        (None, None) => format!("into {name} (it has no blocks)"),
        (None, Some(&a)) => format!("into {name}, first, before {}", near(a)),
        (Some(&b), None) => format!("into {name}, last, after {}", near(b)),
        (Some(&b), Some(&a)) => format!("into {name}, between {} and {}", near(b), near(a)),
    };
    // Where it lands decides what it becomes.
    let items = members
        .iter()
        .filter(|&&m| tree.node(m).kind == Kind::ListItem)
        .count();
    let becomes = if into_list && items < members.len() {
        " and becomes an item".to_owned()
    } else if !into_list && items > 0 {
        " and becomes plain blocks".to_owned()
    } else {
        // A section takes the level its place gives it.
        let wanted = match tree.node(into).kind {
            Kind::Section { level } => Some(level + 1),
            Kind::Document => Some(1),
            _ => None,
        };
        let moved: Vec<(NodeId, usize)> = members
            .iter()
            .filter_map(|&m| match tree.node(m).kind {
                Kind::Section { level } => Some((m, level)),
                _ => None,
            })
            .collect();
        match (wanted, moved.first()) {
            (Some(new), Some(&(_, old))) if new != old => {
                let mut headings = 0;
                for &(m, _) in &moved {
                    let mut stack = vec![m];
                    while let Some(n) = stack.pop() {
                        headings += usize::from(is_section(session, n));
                        stack.extend(tree.node(n).children.iter());
                    }
                }
                let plural = if headings == 1 { "" } else { "s" };
                format!(" and becomes level {new} ({headings} heading{plural} change level)")
            }
            _ => String::new(),
        }
    };
    Ok(Plan {
        steps,
        note: format!("{who} goes {place}{becomes}"),
    })
}

/// Whether the selection can be dropped at the spot in the query, tried on a
/// scratch copy: `{"ok":…,"here":…,"note":…,"commands":[…]}`. The commands are
/// the ones the drop would run, named with the live document's handles.
fn probe_drop<E: Embed + Clone>(embedder: &E, session: &Session<E>, query: &Form) -> String {
    let form: Form = vec![
        ("ids".to_owned(), get(query, "ids")),
        ("parent".to_owned(), get(query, "parent")),
    ];
    let result = (|| -> Result<(String, Vec<String>), String> {
        let gap: usize = get(query, "index").parse().map_err(|_| "bad position")?;
        let live = plan_drop(session, &tokens(&form), &get(&form, "parent"), gap)?;
        let (mut scratch, f) = scratch_of(embedder, session, &form)?;
        let trial = plan_drop(&scratch, &tokens(&f), &get(&f, "parent"), gap)?;
        apply(&mut scratch, &trial.steps)?;
        Ok((live.note, live.steps.iter().map(Step::render).collect()))
    })();
    match result {
        Ok((note, commands)) => format!(
            "{{\"ok\":true,\"here\":false,\"note\":{},\"commands\":[{}]}}",
            quote(&note),
            commands
                .iter()
                .map(|c| quote(c))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Err(reason) => format!(
            "{{\"ok\":false,\"here\":{},\"note\":{},\"commands\":[]}}",
            reason == HERE,
            quote(&reason)
        ),
    }
}

fn apply<E: Embed>(session: &mut Session<E>, steps: &[Step]) -> Result<(), String> {
    let mut left: std::collections::VecDeque<&Step> = steps.iter().collect();
    // How many deletions in a row waited for the ones after them.
    let mut waited = 0;
    while let Some(step) = left.pop_front() {
        let result = match step {
            Step::Move { id, parent, index } => session.move_block(*id, *parent, *index),
            Step::Shift { section, by } => session.shift_heading(*section, *by),
            Step::SectionOut { id } => session.section_out(*id),
            Step::SectionIn { id } => session.section_in(*id),
            Step::Delete { id } => session.delete(*id),
            Step::Nest { id } => session.nest_item(*id),
            Step::Unnest { id } => session.unnest_item(*id),
        };
        if result.is_ok() {
            waited = 0;
        }
        if let Err(e) = result {
            // What needs this block may go in the same action.
            if let (Step::Delete { id }, WriteError::Inexpressible(_)) = (step, &e)
                && waited < left.len()
                && session.links_by(*id) > 0
            {
                waited += 1;
                left.push_back(step);
                continue;
            }
            let moving_section = matches!(step, Step::Move { id, .. }
                if session.node(*id).is_some_and(|n| is_section(session, n)));
            return Err(match e {
                WriteError::Inexpressible(_) if moving_section => "Refused: the headings in this section would need a level the format can't write there (rST fixes levels by the order its underline styles first appear), or the result doesn't read back as the move.".to_owned(),
                WriteError::Inexpressible(id)
                    if matches!(step, Step::Delete { .. }) && session.links_by(id) > 0 =>
                {
                    let (links, need) = match session.links_by(id) {
                        1 => ("1 link".to_owned(), "needs"),
                        n => (format!("{n} links"), "need"),
                    };
                    format!("Refused: {links} elsewhere in the document {need} a heading or a definition in this. Change or remove what needs it first. Nothing changed.")
                }
                other => why(&other),
            });
        }
    }
    Ok(())
}

/// What an operation did: the blocks to leave selected, and a note.
struct Outcome {
    select: Vec<String>,
    note: String,
    /// The session calls that were made, in order.
    commands: Vec<String>,
}

fn tokens(form: &Form) -> Vec<String> {
    get(form, "ids")
        .split(',')
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Rewrite the heading of `section` to say `text`, through the checked
/// replacement (`Session::replace_block` on its title): the heading's own
/// markers stay, an underline or overline is made as long as the title if it
/// was shorter, and the edit is refused, changing nothing, if the document
/// would not read back as the old one with just that title changed. Returns
/// the call made.
fn retitle<E: Embed>(
    session: &mut Session<E>,
    section: NodeId,
    text: &str,
) -> Result<String, String> {
    let tree = session.tree();
    let Some(&title) = tree
        .node(section)
        .children
        .first()
        .filter(|&&t| tree.node(t).kind == Kind::Title)
    else {
        return Err("Only a section's title can be edited this way.".to_owned());
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err("A heading needs some text.".to_owned());
    }
    let id = session.id(title);
    session
        .replace_block(id, &text)
        .map_err(|e| why_replace(&e))?;
    Ok(format!(
        "replace(#{}, {} characters)",
        token(id),
        text.chars().count()
    ))
}

/// Write what was typed into a block's box (`Session::replace_typed`), and
/// return what to tell the operator: nothing, unless the block is no longer
/// the kind it was.
fn write_typed<E: Embed>(session: &mut Session<E>, id: Id, text: &str) -> Result<String, String> {
    match session.replace_typed(id, text) {
        Ok(change) => Ok(change.as_ref().map(what_changed).unwrap_or_default()),
        Err(ReplaceError::Write(e)) => Err(why(&e)),
        Err(e @ (ReplaceError::CellLines | ReplaceError::Cell(_))) => Err(why_replace(&e)),
        Err(_) => Err(
            "Refused: this would also change the text around this block, not just the block. Nothing changed. (In a list item or quote, later lines need the same indent or > as the lines above.) To change both, edit the whole file text."
                .to_owned(),
        ),
    }
}

/// What a block became, in plain words.
fn what_changed(change: &Change) -> String {
    let subject = match &change.was {
        Kind::Locked { .. } => "locked block",
        kind => noun(kind).1,
    };
    if change.locked {
        return format!("This {subject} is now locked: Ω can't read it faithfully.");
    }
    let became = match change.now.as_slice() {
        [] => return format!("This {subject} was removed."),
        [one] => {
            let (article, name) = noun(one);
            format!("{article} {name}")
        }
        many if many.iter().all(|k| *k == many[0]) => {
            let count = match many.len() {
                2 => "two".to_owned(),
                3 => "three".to_owned(),
                n => n.to_string(),
            };
            format!("{count} {}s", noun(&many[0]).1)
        }
        many => many
            .iter()
            .map(|k| {
                let (article, name) = noun(k);
                format!("{article} {name}")
            })
            .collect::<Vec<_>>()
            .join(", then "),
    };
    if matches!(change.was, Kind::Locked { .. }) {
        format!("This locked block can be read now: it is now {became}.")
    } else {
        format!("This {subject} is now {became}.")
    }
}

/// An article and a name for a kind of block.
fn noun(kind: &Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Section { .. } | Kind::Title => ("a", "heading"),
        Kind::Paragraph => ("a", "paragraph"),
        Kind::BlockQuote => ("a", "quote"),
        Kind::BulletList => ("a", "list"),
        Kind::OrderedList => ("a", "numbered list"),
        Kind::DefinitionList => ("a", "definition list"),
        Kind::Term => ("a", "term"),
        Kind::Classifier => ("a", "classifier"),
        Kind::Table => ("a", "table"),
        Kind::TableCell => ("a", "table cell"),
        Kind::Admonition => ("an", "admonition"),
        Kind::AdmonitionTitle => ("a", "title"),
        Kind::CodeBlock => ("a", "code block"),
        Kind::ThematicBreak => ("a", "rule"),
        Kind::LinkDefinition => ("a", "link definition"),
        Kind::Math => ("an", "equation"),
        _ => ("a", "block"),
    }
}

/// A refused checked replacement, in plain words for the operator.
fn why_replace(e: &ReplaceError) -> String {
    match e {
        ReplaceError::Write(w) => why(w),
        ReplaceError::Unreadable | ReplaceError::Inexpressible(_) | ReplaceError::Heading => {
            "Refused: written as a heading, that text would not read as just this title (it would be read as something else, or change the sections around it). Nothing changed."
                .to_owned()
        }
        ReplaceError::Links(astray) => format!("Refused: {astray}. Nothing changed."),
        ReplaceError::EmptyTitle => "A heading needs some text.".to_owned(),
        ReplaceError::TitleLines => "A heading's text is one line. Nothing changed.".to_owned(),
        ReplaceError::CellLines => {
            "A table cell's text is one line. Nothing changed.".to_owned()
        }
        ReplaceError::Cell(_) => {
            "Refused: that text can't stand in the cell. It would change the table around it, or it is wider than the cell's column. Nothing changed."
                .to_owned()
        }
        ReplaceError::Container(_) | ReplaceError::Empty | ReplaceError::LockedContent => {
            "Refused: that text can't be written there. Nothing changed.".to_owned()
        }
    }
}

/// Make the document's text `new`, by replacing the smallest paragraph, code
/// block, rule or section title that holds the whole change (so the operation is as small as
/// the edit), or the document if no single one does. Returns the call made.
fn write_text<E: Embed>(session: &mut Session<E>, new: &str) -> Result<String, WriteError> {
    let old = session.flush().to_owned();
    if old == new {
        return Ok("nothing changed".to_owned());
    }
    let mut p = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !(old.is_char_boundary(p) && new.is_char_boundary(p)) {
        p -= 1;
    }
    let room = old.len().min(new.len()) - p;
    let mut s = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    while !(old.is_char_boundary(old.len() - s) && new.is_char_boundary(new.len() - s)) {
        s -= 1;
    }
    let old_end = old.len() - s;
    let tree = session.tree();
    let holder = tree.preorder().into_iter().find(|&n| {
        let e = tree.node(n).extent();
        matches!(
            tree.node(n).kind,
            Kind::Paragraph | Kind::CodeBlock | Kind::ThematicBreak | Kind::Title
        ) && e.start <= p
            && old_end <= e.end
            && (old_end > p || p < e.end)
    });
    if let Some(n) = holder {
        let e = tree.node(n).extent();
        let id = session.id(n);
        let end = (e.end + new.len()) - old.len();
        let piece = new[e.start..end].to_owned();
        if session.replace(id, &piece).is_ok() {
            return Ok(format!(
                "replace(#{}, {} characters)",
                token(id),
                piece.chars().count()
            ));
        }
    }
    let root = session.id(session.tree().root());
    session.replace(root, new)?;
    Ok(format!(
        "replace(document, {} characters)",
        new.chars().count()
    ))
}

fn run_plain<E: Embed>(session: &mut Session<E>, form: &Form) -> Result<Outcome, String> {
    let op = get(form, "op");
    let selected = tokens(form);
    if op == "drop" {
        let gap: usize = get(form, "index").parse().map_err(|_| "bad position")?;
        let plan = plan_drop(session, &selected, &get(form, "parent"), gap)?;
        apply(session, &plan.steps)?;
        return Ok(Outcome {
            select: selected,
            note: plan.note,
            commands: plan.steps.iter().map(Step::render).collect(),
        });
    }
    if matches!(op.as_str(), "up" | "down" | "out" | "in" | "delete") {
        let plan = plan(session, &selected, &op)?;
        apply(session, &plan.steps)?;
        let select = if op == "delete" { Vec::new() } else { selected };
        return Ok(Outcome {
            select,
            note: plan.note,
            commands: plan.steps.iter().map(Step::render).collect(),
        });
    }
    if op == "enclose" {
        let g = group(session, &selected)?;
        let ids: Vec<Id> = g.kids[g.first..g.first + g.count]
            .iter()
            .map(|&m| session.id(m))
            .collect();
        let list = ids
            .iter()
            .map(|&i| format!("#{}", token(i)))
            .collect::<Vec<_>>()
            .join(", ");
        let with = get(form, "with");
        if with == "section" {
            let flow = matches!(
                session.tree().node(g.parent).kind,
                Kind::Document | Kind::Section { .. }
            );
            if !flow {
                return Err(
                    "Only blocks directly in a section or the document can go under a heading."
                        .to_owned(),
                );
            }
            if g.kids[g.first..g.first + g.count]
                .iter()
                .any(|&m| is_section(session, m))
            {
                return Err("A section can't be put under a new heading by this action. Select plain blocks.".to_owned());
            }
            if g.kids
                .get(g.first + g.count)
                .is_some_and(|&n| !is_section(session, n))
            {
                return Err("A section runs to the next heading, so it would take the blocks after these too. Select through the last block of the section.".to_owned());
            }
            let title = get(form, "title");
            let title = if title.is_empty() {
                "New section".to_owned()
            } else {
                title
            };
            let outer = session.enclose_section(&ids, &title).map_err(|e| why(&e))?;
            return Ok(Outcome {
                select: vec![token(outer)],
                note: String::new(),
                commands: vec![format!("enclose_section({list}, {title:?})")],
            });
        }
        let kind = match with.as_str() {
            "quote" => Enclose::Quote,
            "item" => Enclose::Item,
            _ => Enclose::List,
        };
        let outer = session.enclose(&ids, kind).map_err(|e| why(&e))?;
        return Ok(Outcome {
            select: vec![token(outer)],
            note: String::new(),
            commands: vec![format!("enclose({list}, {with})")],
        });
    }
    if op == "add" {
        return add_at(session, form);
    }
    if op == "dissolve" {
        let [one] = selected.as_slice() else {
            return Err("Select one quote, list or section to dissolve.".to_owned());
        };
        let id = find(session, one).ok_or("That block no longer exists.")?;
        let node = session.node(id).ok_or("That block no longer exists.")?;
        let tree = session.tree();
        if !matches!(
            tree.node(node).kind,
            Kind::BlockQuote | Kind::BulletList | Kind::OrderedList | Kind::Section { .. }
        ) {
            return Err("Only a quote, a list or a section can be dissolved.".to_owned());
        }
        if is_section(session, node)
            && let Some(parent) = tree.parent(node)
        {
            let kids = &tree.node(parent).children;
            let at = kids.iter().position(|&k| k == node).unwrap_or(0);
            if kids[..at].iter().any(|&k| is_section(session, k)) {
                return Err("This section's blocks would end up inside the section before it. Only a section's first subsection can be dissolved.".to_owned());
            }
        }
        // What it held stays: select it afterwards.
        let held: Vec<String> = tree
            .node(node)
            .children
            .iter()
            .filter(|&&c| tree.node(c).kind != Kind::Title)
            .flat_map(|&c| {
                if tree.node(c).kind == Kind::ListItem {
                    tree.node(c).children.clone()
                } else {
                    vec![c]
                }
            })
            .map(|c| token(session.id(c)))
            .collect();
        session.dissolve(id).map_err(|e| why(&e))?;
        return Ok(Outcome {
            select: held
                .into_iter()
                .filter(|t| find(session, t).is_some())
                .collect(),
            note: String::new(),
            commands: vec![format!("dissolve(#{})", token(id))],
        });
    }
    if op == "title" {
        let [one] = selected.as_slice() else {
            return Err("Select one section.".to_owned());
        };
        let id = find(session, one).ok_or("That block no longer exists.")?;
        let node = session.node(id).ok_or("That block no longer exists.")?;
        let command = retitle(session, node, &get(form, "text"))?;
        return Ok(Outcome {
            select: selected,
            note: String::new(),
            commands: vec![command],
        });
    }
    if op == "text" {
        let mut text = get(form, "text");
        if from_a_box(form) {
            let old = session.flush();
            text = eol::restore(old, &text, eol::first_ending(old));
        }
        let command = write_text(session, &text).map_err(|e| why(&e))?;
        return Ok(Outcome {
            select: selected,
            note: String::new(),
            commands: vec![command],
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
    // What to tell the operator beyond "done".
    let mut note = String::new();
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
    let me = token(id);
    let command = match op.as_str() {
        "merge" => format!("merge(#{me}, the next paragraph)"),
        "split" => format!(
            "split(#{me}, at {})",
            if form.iter().any(|(k, _)| k == "caret") {
                format!("the caret, character {}", get(form, "caret"))
            } else {
                format!("byte {}", get(form, "at"))
            }
        ),
        "retype" => format!("retype(#{me}, {})", get(form, "to")),
        "insert_after" => format!(
            "insert_source(the container of #{me}, just after it, {:?})",
            get(form, "text")
        ),
        "replace" => format!(
            "replace(#{me}, {} characters)",
            get(form, "text").chars().count()
        ),
        _ => String::new(),
    };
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
            let at = if form.iter().any(|(k, _)| k == "caret") {
                // The page's caret is in UTF-16 units of the text it shows (the
                // block's text without surrounding whitespace); the session
                // wants a byte offset into the whole text.
                let caret = usize::try_from(number("caret")?).map_err(|_| "bad caret")?;
                let whole = session.text(id).map_err(|e| why(&e))?;
                let lead = whole.len() - whole.trim_start().len();
                let mut units = 0;
                let mut bytes = 0;
                let mut chars = whole.trim().chars().peekable();
                while let Some(c) = chars.next() {
                    if units >= caret {
                        break;
                    }
                    // A text box holds a CRLF as one character.
                    if !(from_a_box(form) && c == '\r' && chars.peek() == Some(&'\n')) {
                        units += c.len_utf16();
                    }
                    bytes += c.len_utf8();
                }
                lead + bytes
            } else {
                usize::try_from(number("at")?).map_err(|_| "at must be positive")?
            };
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
        "replace" if matches!(session.tree().node(node).kind, Kind::Locked { .. }) => {
            let held = RawText::new(session.flush(), &session.tree().node(node).extent());
            if !held.editable {
                return Err("This locked block's line endings are mixed, and writing its text from a text box would change them. Nothing changed.".to_owned());
            }
            let text = held.written(&get(form, "text"));
            note = write_typed(session, id, &text)?;
            Ok(one_block(id))
        }
        "replace" => {
            // The page shows a block trimmed; the blank lines around it are
            // part of its span, so a block edit keeps them. The whole document
            // is written as given.
            let text = get(form, "text");
            let file = session.flush();
            let endings = |old: &str, new: &str| {
                if from_a_box(form) {
                    eol::restore(old, new, eol::first_ending(file))
                } else {
                    new.to_owned()
                }
            };
            let text = match session.text(id) {
                Ok(old) if session.tree().parent(node).is_some() => {
                    let lead = &old[..old.len() - old.trim_start().len()];
                    let tail = &old[old.trim_end().len()..];
                    format!("{lead}{}{tail}", endings(old.trim(), text.trim()))
                }
                _ => endings(file, &text),
            };
            note = write_typed(session, id, &text)?;
            Ok(one_block(id))
        }
        other => return Err(format!("unknown action {other:?}")),
    }
    .map_err(|e| why(&e))?;
    Ok(Outcome {
        select,
        note,
        commands: vec![command],
    })
}

/// Run an action. A group action is first run on a scratch copy of the
/// document, so it either happens completely or not at all.
/// Whether the text sent comes from a text box, whose line breaks are all
/// `\n`, so that the document's endings are to be restored.
fn from_a_box(form: &Form) -> bool {
    form.iter().any(|(k, v)| k == "lines" && v == "lf")
}

/// The text a block gets when it has to hold some to exist: a synthetic mark
/// that is not words, selected on creation so typing replaces it.
const PLACEHOLDER: &str = "\u{b6}";

/// Add the most probable legal block at a gap (child `index` of `parent`):
/// the kind of the block above it, then of the one below, then a paragraph,
/// each tried on the document itself (a refused write changes nothing) until
/// one is legal. A section can go where nothing but sections follow; a
/// paragraph where no section comes before it.
fn add_at<E: Embed>(session: &mut Session<E>, form: &Form) -> Result<Outcome, String> {
    let parent = find(session, &get(form, "parent")).ok_or("That container no longer exists.")?;
    let node = session
        .node(parent)
        .ok_or("That container no longer exists.")?;
    let index: usize = get(form, "index").parse().map_err(|_| "bad position")?;
    let kids = session.tree().node(node).children.clone();
    let kind_of = |n: NodeId| {
        if is_section(session, n) {
            "section"
        } else {
            "paragraph"
        }
    };
    let mut order: Vec<&str> = Vec::new();
    if let Some(&above) = index.checked_sub(1).and_then(|i| kids.get(i)) {
        order.push(kind_of(above));
    }
    if let Some(&below) = kids.get(index) {
        order.push(kind_of(below));
    }
    order.push("paragraph");
    let mut seen = Vec::new();
    order.retain(|k| {
        let fresh = !seen.contains(k);
        seen.push(*k);
        fresh
    });
    let mut refusal = String::new();
    for kind in order {
        let made = if kind == "section" {
            session
                .insert_section(parent, index, PLACEHOLDER)
                .map(|id| {
                    (
                        id,
                        format!(
                            "insert_section(#{}, {index}, {PLACEHOLDER:?})",
                            token(parent)
                        ),
                    )
                })
        } else {
            session
                .insert_source(parent, index, PLACEHOLDER)
                .map(|ids| {
                    (
                        ids[0],
                        format!(
                            "insert_source(#{}, {index}, {PLACEHOLDER:?})",
                            token(parent)
                        ),
                    )
                })
        };
        match made {
            Ok((id, command)) => {
                return Ok(Outcome {
                    select: vec![token(id)],
                    note: format!("Added a {kind}."),
                    commands: vec![command],
                });
            }
            Err(e) => refusal = why(&e),
        }
    }
    Err(refusal)
}

/// The actions that may spell something a style fixes: a new list, a heading
/// or a section's level.
const SPELLING_OPS: [&str; 8] = [
    "add", "enclose", "retype", "in", "out", "up", "down", "drop",
];

/// The style the project chose for the file, as writes consult it (README,
/// "Writes follow a chosen style").
fn canon_for(path: &str, format: &str) -> Result<Canon, String> {
    let format = if format == "rst" {
        omega_style::Format::Rst
    } else {
        omega_style::Format::Markdown
    };
    project::chosen(std::path::Path::new(path), format, project::user_styles())
        .map(|chosen| chosen.map_or_else(Canon::default, |c| project::canon(&c.name, &c.config)))
        .map_err(|why| format!("The project's style can't be read: {why}"))
}

/// [`run`] under the project's style, which is read for each action, so that
/// a change to the project file takes effect. Where it can't be read, an
/// action that could spell something is refused.
fn run_styled<E: Embed + Clone>(
    embedder: &E,
    session: &mut Session<E>,
    form: &Form,
    path: &str,
    format: &str,
) -> Result<Outcome, String> {
    let canon = match canon_for(path, format) {
        Ok(canon) => canon,
        Err(why) if SPELLING_OPS.contains(&get(form, "op").as_str()) => {
            return Err(format!("{why}. Nothing changed."));
        }
        Err(_) => Canon::default(),
    };
    session.set_canon(canon);
    let result = run(embedder, session, form);
    let notes = session.take_style_notes();
    result.map(|mut outcome| {
        for note in notes {
            if !outcome.note.is_empty() {
                outcome.note.push(' ');
            }
            outcome.note.push_str(&format!("Note: {note}."));
        }
        outcome
    })
}

fn run<E: Embed + Clone>(
    embedder: &E,
    session: &mut Session<E>,
    form: &Form,
) -> Result<Outcome, String> {
    if matches!(
        get(form, "op").as_str(),
        "up" | "down" | "out" | "in" | "delete" | "drop"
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
        } else if key == "parent" {
            out.push((
                key.clone(),
                translate(value).ok_or("That container no longer exists.")?,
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
        ("quote", try_op(&[("op", "enclose"), ("with", "quote")])),
        ("item", try_op(&[("op", "enclose"), ("with", "item")])),
        ("list", try_op(&[("op", "enclose"), ("with", "list")])),
        ("dissolve", try_op(&[("op", "dissolve")])),
        ("section", try_op(&[("op", "enclose"), ("with", "section")])),
        (
            "paragraph",
            try_op(&[("op", "retype"), ("to", "paragraph")]),
        ),
        ("h1", try_op(&[("op", "retype"), ("to", "heading:1")])),
        ("h2", try_op(&[("op", "retype"), ("to", "heading:2")])),
        ("h3", try_op(&[("op", "retype"), ("to", "heading:3")])),
        ("h4", try_op(&[("op", "retype"), ("to", "heading:4")])),
        ("h5", try_op(&[("op", "retype"), ("to", "heading:5")])),
        ("h6", try_op(&[("op", "retype"), ("to", "heading:6")])),
    ];
    let body: Vec<String> = list
        .iter()
        .map(|(name, json)| format!("{}:{json}", quote(name)))
        .collect();
    format!("{{{}}}", body.join(","))
}

#[cfg(test)]
mod tests {
    use super::next_line_with_text;

    #[test]
    fn blank_lines_are_skipped_up_to_the_next_line_with_text() {
        // A lone CR ends a line, as LF and CRLF do.
        assert_eq!(next_line_with_text("a\r\r    b\r", 2), 3);
        // From inside a line whose rest is blank, as from its end.
        assert_eq!(next_line_with_text("a  \r\n\n  b", 1), 6);
        // A no-break space is text.
        assert_eq!(next_line_with_text("a\n\n\u{a0}\nb\n", 2), 3);
        // With text on the rest of the line, the offset stays.
        assert_eq!(next_line_with_text("a  b\n", 1), 1);
        // With no later text, the end.
        assert_eq!(next_line_with_text("a\n \n\t", 2), 5);
        assert_eq!(next_line_with_text("a", 1), 1);
    }
}
