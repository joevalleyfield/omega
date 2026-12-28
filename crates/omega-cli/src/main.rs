//! `omega`: thin command-line front end.

// The standard print macros panic when the reader has gone away; `out!`,
// `outln!` and `note!` are used instead.
#![deny(clippy::print_stdout, clippy::print_stderr)]

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use omega_adoc::Adoc;
use omega_core::{Canon, Via};
use omega_md::{Flavor, Panache};
use omega_roundtrip::Format;
use omega_roundtrip::adapters::{Exec, Identity, Lossy};
use omega_roundtrip::{ALL, CORPUS, DOGFOOD, RoundTrip, discover, run};
use omega_rst::Rst;
use omega_style::{Config, Format as StyleFormat, Value as StyleValue, project};

/// Writes to standard output, as `print!` does, but stays quiet when the
/// reader has closed the pipe (README, "Reading a block").
macro_rules! out {
    ($($arg:tt)*) => {
        emit(&mut std::io::stdout().lock(), format_args!($($arg)*))
    };
}

/// [`out!`] with a line ending.
macro_rules! outln {
    ($($arg:tt)*) => {
        out!("{}\n", format_args!($($arg)*))
    };
}

/// [`outln!`] to standard error.
macro_rules! note {
    ($($arg:tt)*) => {
        emit(&mut std::io::stderr().lock(), format_args!("{}\n", format_args!($($arg)*)))
    };
}

// After the macros, which they use.
mod format;
mod merge;
mod style;

/// Writes to a standard stream. When its reader has gone away
/// (`omega sem FILE | head`) the rest is dropped without a word, and the
/// command ends with the status it would have had. Any other failure to
/// write ends it with status 2.
fn emit(stream: &mut dyn std::io::Write, args: std::fmt::Arguments<'_>) {
    let written = stream.write_fmt(args).and_then(|()| stream.flush());
    if let Err(error) = written
        && error.kind() != std::io::ErrorKind::BrokenPipe
    {
        // Standard error may be the stream that failed.
        let _ = writeln!(std::io::stderr(), "omega: can't write: {error}");
        std::process::exit(2);
    }
}

const USAGE: &str = "\
usage: omega roundtrip [--root DIR] [--only corpus|dogfood] [-v] ADAPTER
       omega tree [--flavor FLAVOR] FILE.md|FILE.rst|FILE.adoc
       omega sem [--flavor FLAVOR] [--values] [--text] FILE.md|FILE.rst|FILE.adoc
       omega delete [--flavor FLAVOR] FILE.md|FILE.rst N
       omega insert [--flavor FLAVOR] FILE PARENT_ROW INDEX|end TEXT
       omega insert [--flavor FLAVOR] FILE ITEM_ROW sub TEXT
       omega insert-section [--flavor FLAVOR] FILE ROW INDEX|end TITLE [TEXT]
       omega move [--flavor FLAVOR] FILE ROW PARENT_ROW INDEX
       omega split [--flavor FLAVOR] FILE ROW AT
       omega merge [--flavor FLAVOR] FILE ROW NEXT_ROW
       omega retype [--flavor FLAVOR] FILE ROW heading:LEVEL|paragraph
       omega shift [--flavor FLAVOR] FILE ROW BY
       omega replace [--flavor FLAVOR] FILE ROW TEXT|-
       omega task [--flavor FLAVOR] FILE ROW open|done
       omega show [--flavor FLAVOR] FILE.md|FILE.rst ROW
       omega view --as md|rst [--flavor FLAVOR] FILE.md|FILE.rst|FILE.adoc
       omega spellings [--flavor FLAVOR] FILE.md|FILE.rst
       omega residual STYLE|STYLE.toml FILE.md|FILE.rst...
       omega style [-v] [--flavor FLAVOR] FILE.md|FILE.rst
       omega format [--style NAME] FILE.md|FILE.rst
       omega save-view [--flavor FLAVOR] [--base BASE] FILE EDITED
       omega merge3 [--flavor FLAVOR] [--markers] [--output FILE] BASE OURS THEIRS
       omega merge-driver BASE OURS THEIRS PATH [MARKER_SIZE]
       omega get [--flavor FLAVOR] FILE ROW
       omega put [--flavor FLAVOR] FILE ROW CONTENT_FILE|-
       omega put-insert [--flavor FLAVOR] FILE PARENT_ROW INDEX CONTENT_FILE|-
       omega outline FILE.rst
       omega tables FILE.rst
       omega inlines FILE.rst
       omega --version

--write (-w), before FILE, on delete, insert, insert-section, move, split, merge, retype,
shift, replace, task, put, put-insert, save-view and merge3 (OURS) replaces FILE with the result instead of
printing it, only if the write was accepted: atomically (a temporary file in
the same directory, renamed over it), keeping its permissions, and refusing
(exit 2) if FILE changed since it was read. It prints no document, and says
on standard error what it did. README, \"Writing the file\".

ADAPTER:
  identity              returns input unchanged (everything must pass)
  lossy                 normalizes line endings and whitespace (must fail on adversarial files)
  panache[:FLAVOR]      Markdown front end (panache-parser); FLAVOR is
                        commonmark (default), gfm or pandoc
  rst                   reStructuredText front end (omega-rst)
  adoc                  AsciiDoc front end (omega-adoc; stage 0: print-back, tree, sem and view)
  exec -- PROGRAM ARGS  runs PROGRAM as a stdin -> stdout filter

tree prints the lossless CST of a .md (default flavor commonmark), .rst or
.adoc file. AsciiDoc is at stage 0: roundtrip, tree, sem and view read .adoc
files, and every other command refuses them (exit 2). README, \"AsciiDoc (proposed)\".
sem prints the semantic tree (Ω stage 0) of a .md, .rst or .adoc file, one node per
line as `depth kind spans`: kind is e.g. `Paragraph`, `Section:2` or
`Opaque:rst:DIRECTIVE`, spans are comma-separated byte ranges; --values adds
each node's attributes as key=JSON-string pairs. --text prints
`row depth kind spans excerpt` instead: row is the number the editing commands
take, excerpt a one-line JSON string of the node's source text (cut at 72
characters; `<locked>` or `<opaque>` for those, nothing for containers, but
`\"[ ]\"` or `\"[x]\"` for a list item with a checkbox).
README, \"Listing rows with text\". `Locked:md` is text the
front end can't read faithfully, kept verbatim. delete and move take such a
block whole, its bytes unchanged; nothing looks or writes inside it, and it
can't go into a list or quote.
delete removes the block that row N of `omega sem FILE` names (rows count
from 0) through a session, and prints the resulting document; if no spelling
of the rest means the same as the tree without that block, it says so and
exits 1.
insert writes TEXT (spelled in the file's own format) as child INDEX of the
document, section, quote or list item at row PARENT_ROW. When that row is a
list, TEXT is one new item, without its marker (`[ ] ship it` for a task), and
INDEX counts items; it takes the list's marker, numbering and spacing. With
`sub` on a list item's row, TEXT is a new item under it. end is the position
after the last child. insert-section adds a section headed TITLE as child INDEX
of the document or section at ROW, with TEXT as its first blocks if given.
README, \"Adding items and sections\". move relocates the block at ROW to be
child INDEX of the container at PARENT_ROW (counted after it has left). Each
prints the resulting document, or says why not and exits 1.
split cuts the paragraph at ROW at byte AT of its text; merge joins the
paragraph at NEXT_ROW onto the one at ROW. They refuse any cut or join that
would change what the paragraph says (through emphasis or a link).
retype turns the paragraph at ROW into a heading of LEVEL (taking the blocks
after it, up to the next heading of its level or higher), or the heading at
ROW into a paragraph.
show prints what the block at ROW holds, whole, from the file's own bytes and
in the form replace takes: without the prefixes of the quotes and list items
around it, and for a section's Title row without the heading's markers. Every
row can be shown. README, \"Reading a block\".
replace writes TEXT (`-` for standard input), spelled in the file's own
format, in place of the block at ROW: a paragraph, list, quote, code block or
other block, one block of a list item (the item's paragraph row) included. On a
section's Title row TEXT is the heading's new inline text on one line, and the
heading's markers stay (an underline or overline is grown to fit). On a
TableCell row TEXT is what the cell says, on one line. Elsewhere TEXT must
hold no heading and be readable on its own. It prints the resulting document;
it is accepted only if re-reading it gives the old document with that block
replaced by what TEXT says and no byte changed outside the block; otherwise it
says why and exits 1. Sections, list items and table rows themselves, locked blocks and
inline rows are refused. README, \"Replacing a block in the file's own format\".
task ticks (`done`) or clears (`open`) the checkbox of the list item at ROW,
or at the item whose first paragraph is at ROW. Only the byte inside the box
changes. README, \"Task items\".
shift moves the heading of the section at ROW up (BY negative) or down past
BY blocks, changing which blocks the section holds. It stops at any other
heading.
view prints a document as viewed in another format through Ω (a projection
in that format's default spelling, with carriers for what it can't express);
viewing a document in its own format prints it unchanged. An .adoc file can be
viewed as Markdown or rST but not written back; what Ω doesn't read of it is
shown as its AsciiDoc text. README, \"AsciiDoc in a view\".
spellings reports how a document spells some choices (its bullets, heading
forms and so on): each spelling used, how often, and the first line that has
it, with `mixed` where a choice has more than one. In an ordered delimiter,
`1` stands for any number. It changes nothing, and no write follows it.
README, \"Spelling inventory\", lists the choices and what it doesn't see.
A project chooses a style for its files in .omega/config.toml above them, as
[[files]] entries of `match = \"*.md\"` and `style = \"community-commonmark\"`
(the last entry that matches decides). insert, insert-section, move, retype,
shift, put, put-insert and save-view then spell what they write as that style
says, where it fixes the choice, and say on standard error where they could
not. A project file that can't be used stops those commands (exit 2). Without
one, a write copies the document. README, \"Choosing a style for a project's
files\".
style says which of the styles Ω can name FILE is closest to, and why: for
each, how many items it would have to remember besides the style and the
content to give the file back, then where the file differs from the chosen
one (the project's, if its .omega/config.toml chooses one for FILE), with line numbers (-v lists every line). Styles are built in, or are
.toml files in .omega/styles/ above the file, or in ~/.config/omega/styles/
(under $XDG_CONFIG_HOME if set). It changes no file. Exit 1 if no style
applies. README, \"Inferring a document's style\".
format prints FILE in the style --style names, or else the one the project
chose for it, keeping what the style has no say in (escapes, item numbers,
whether lists are loose). It changes no file. It prints nothing, and exits 1,
if it can't print the document with the same meaning (for Markdown, read as
CommonMark and as GFM). Standard error says how many places it rewrote.
README, \"Printing a document in a style\".
get, put and put-insert read and write one document through a view in the
other format: rST for a .md file, Markdown for an .rst file (FLAVOR picks the
Markdown front end and projector, for either). get prints the block at ROW as
that view shows it. put replaces that block with what CONTENT_FILE (`-` for
standard input), spelled in the view's format, says; put-insert adds it as
child INDEX of the container at PARENT_ROW. Both print the resulting document
in its own format, and say on standard error whether the view now shows the
written blocks byte for byte as given or only with the same meaning. A refused
write prints its reason and exits 1. Sections, headings and list items can't
be written this way. No file is changed without --write. README, \"Writes through a foreign
view\".
save-view [--flavor FLAVOR] FILE EDITED saves a whole edited view: EDITED
(`-` for standard input) is the text `view` printed for FILE, in the other
format (rST for a .md file, Markdown for an .rst file), after an edit. Its
blocks are aligned with the view FILE gives; each block that differs is put,
inserted or deleted as `put`, `put-insert` and `delete` would do, and no byte
outside those blocks changes. It prints the resulting document in its own
format, and says on standard error how many blocks it left, replaced,
inserted and deleted. A run of blocks that changed in count is paired by
similarity where that is unique, and otherwise replaced as a region; no save
is refused for its size. Headings may be changed, added and removed too. One
write being refused refuses the whole save with the reason, exit 1, nothing
printed. No file is changed without --write. README, \"Saving a
whole edited view\".
Without --base, save-view takes FILE to be what the view was printed from, so
a change made to FILE since is undone. --base BASE names the text the view was
printed from, and then both the edit and FILE's own changes are kept, as
merge3 does with FILE as OURS and EDITED as THEIRS.
merge3 merges OURS and THEIRS, two edits of BASE, block by block (each list
item is a place of its own), and prints the document in OURS's format; each
may be a .md or an .rst file. A block that one side changed is taken from that
side byte for byte. Where both changed one block differently, or one deleted
what the other changed, it names the place and the reason on standard error,
prints nothing and exits 1; --markers prints the text then too, with conflict
markers around those places. The result is read again, and refused if it would
not say what the edits said. --output writes the text to FILE.
merge-driver is merge3 for git: PATH names the format, the result or the
text with markers replaces OURS, and what Ω can't merge goes to git
merge-file. README, \"Merging two edits of one document\".
outline prints an .rst file's block outline as `depth kind line` lines, for
tools/rst_oracle.py to compare with docutils.
tables prints the cell structure of each table in an .rst file, one JSON
object per line with columns, head and body, each cell [more_rows,
more_cols, line, [text lines]] or null: docutils' table-data shape.
inlines prints an .rst file's inline outline as `block depth kind raw`
lines (block is the outline index of the text element, raw a JSON string).

Exit status: 0 if every attempted document round-trips exactly, 1 if not,
2 on usage or I/O errors.";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(command) = args.first()
        && EDITING.contains(&command.as_str())
    {
        take_write_flag(&mut args);
    }
    if let Some(command) = args.first()
        && command != "roundtrip"
        && command != "tree"
        && command != "sem"
        && command != "view"
        && command != "style"
        && command != "merge-driver"
        && args[1..]
            .iter()
            .any(|arg| Format::from_path(std::path::Path::new(arg)) == Some(Format::AsciiDoc))
    {
        return asciidoc_not_yet(command);
    }
    match args.first().map(String::as_str) {
        Some("roundtrip") => roundtrip(&args[1..]),
        Some("tree") => tree(&args[1..]),
        Some("sem") => sem(&args[1..]),
        Some("view") => view(&args[1..]),
        Some("spellings") => spellings(&args[1..]),
        Some("residual") => residual(&args[1..]),
        Some("style") => style::run(&args[1..]),
        Some("format") => format::run(&args[1..]),
        Some("get") => through_view("get", &args[1..]),
        Some("put") => through_view("put", &args[1..]),
        Some("put-insert") => through_view("put-insert", &args[1..]),
        Some("save-view") => save_view(&args[1..]),
        Some("merge3") => merge::merge3(&args[1..]),
        Some("merge-driver") => merge::driver(&args[1..]),
        Some("delete") => delete(&args[1..]),
        Some("replace") => replace(&args[1..]),
        Some("show") => show(&args[1..]),
        Some("task") => task(&args[1..]),
        Some("insert") => edit("insert", &args[1..]),
        Some("insert-section") => insert_section(&args[1..]),
        Some("move") => edit("move", &args[1..]),
        Some("split") => edit("split", &args[1..]),
        Some("merge") => edit("merge", &args[1..]),
        Some("retype") => edit("retype", &args[1..]),
        Some("shift") => edit("shift", &args[1..]),
        Some("outline") => outline(&args[1..]),
        Some("tables") => tables(&args[1..]),
        Some("inlines") => inlines(&args[1..]),
        Some("--version") => {
            outln!("omega {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => usage_error(None),
    }
}

/// The commands that edit a document, and so accept `--write`.
const EDITING: [&str; 14] = [
    "delete",
    "insert",
    "insert-section",
    "move",
    "split",
    "merge",
    "retype",
    "shift",
    "replace",
    "task",
    "put",
    "put-insert",
    "save-view",
    "merge3",
];

/// Whether `--write` was given, and the bytes of the file as they were read.
static WRITE: AtomicBool = AtomicBool::new(false);
static READ: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// Removes `--write` / `-w` from the flags before the file name (among
/// `--flavor NAME` pairs), and remembers it.
fn take_write_flag(args: &mut Vec<String>) {
    let mut at = 1;
    while at < args.len() {
        match args[at].as_str() {
            "--write" | "-w" => {
                args.remove(at);
                WRITE.store(true, Ordering::SeqCst);
            }
            "--flavor" | "--base" | "--output" => at += 2,
            "--markers" => at += 1,
            _ => break,
        }
    }
}

/// Reads the document, keeping its bytes for the check before a write.
fn read_source(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("omega: {path}: {error}"))?;
    let text = String::from_utf8(bytes.clone())
        .map_err(|_| format!("omega: {path}: stream did not contain valid UTF-8"))?;
    *READ.lock().unwrap() = Some(bytes);
    Ok(text)
}

/// The style the project chose for the file at `path`, as writes consult it
/// (README, "Writes follow a chosen style"). A project file that can't be
/// used ends the command before it changes anything.
fn canon_for(path: &str, format: Format) -> Result<Canon, ExitCode> {
    let format = match format {
        Format::Markdown => StyleFormat::Markdown,
        Format::Rst => StyleFormat::Rst,
        Format::AsciiDoc => return Ok(Canon::default()),
    };
    match project::chosen(std::path::Path::new(path), format, project::user_styles()) {
        Ok(chosen) => {
            Ok(chosen.map_or_else(Canon::default, |c| project::canon(&c.name, &c.config)))
        }
        Err(why) => {
            note!("omega: {path}: nothing done, the project's style can't be read: {why}");
            Err(ExitCode::from(2))
        }
    }
}

/// What the session's writes had to say about the chosen style, and about
/// links that a renamed heading may have left behind.
fn style_notes<E: omega_core::Embed>(session: &mut omega_core::Session<E>) -> Vec<String> {
    let notes = session.take_style_notes();
    notes.into_iter().map(|n| format!("note: {n}")).collect()
}

/// Prints the resulting document, or with `--write` replaces the file with
/// it and says so on standard error. `notes` go to standard error either way.
fn finish(path: &str, text: &str, notes: &[String]) -> ExitCode {
    if !WRITE.load(Ordering::SeqCst) {
        out!("{text}");
        for note in notes {
            note!("omega: {note}");
        }
        return ExitCode::SUCCESS;
    }
    match replace_file(path, text) {
        Ok(wrote) => {
            let line = if wrote {
                "wrote"
            } else {
                "unchanged, not written"
            };
            note!("omega: {path}: {line}");
            for note in notes {
                note!("omega: {note}");
            }
            ExitCode::SUCCESS
        }
        Err(problem) => {
            note!("omega: {path}: not written: {problem}");
            ExitCode::from(2)
        }
    }
}

/// Atomically replaces `path` (through a symbolic link, to its target) with
/// `text`. Returns false if the file already holds it. Refuses if the file
/// is no longer the bytes that were read.
fn replace_file(path: &str, text: &str) -> Result<bool, String> {
    let read = READ
        .lock()
        .unwrap()
        .clone()
        .ok_or("the file was not read")?;
    let target = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    let unchanged = |target: &std::path::Path| std::fs::read(target).is_ok_and(|now| now == read);
    if !unchanged(&target) {
        return Err("the file changed since it was read".to_owned());
    }
    if text.as_bytes() == read {
        return Ok(false);
    }
    let permissions = std::fs::metadata(&target)
        .map_err(|e| e.to_string())?
        .permissions();
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let temp = target.with_file_name(format!(".{name}.omega-{}.tmp", std::process::id()));
    let staged = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(text.as_bytes())?;
        file.set_permissions(permissions)?;
        file.sync_all()
    })();
    if let Err(error) = staged {
        let _ = std::fs::remove_file(&temp);
        return Err(error.to_string());
    }
    if !unchanged(&target) {
        let _ = std::fs::remove_file(&temp);
        return Err("the file changed since it was read".to_owned());
    }
    std::fs::rename(&temp, &target).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        error.to_string()
    })?;
    Ok(true)
}

fn roundtrip(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut sources = ALL;
    let mut verbose = false;
    let mut rest = args.iter();
    let adapter: Box<dyn RoundTrip> = loop {
        match rest.next().map(String::as_str) {
            Some("--root") => match rest.next() {
                Some(dir) => root = PathBuf::from(dir),
                None => return usage_error(Some("--root needs a directory")),
            },
            Some("--only") => match rest.next().map(String::as_str) {
                Some("corpus") => sources = CORPUS,
                Some("dogfood") => sources = DOGFOOD,
                _ => return usage_error(Some("--only takes corpus or dogfood")),
            },
            Some("-v" | "--verbose") => verbose = true,
            Some("identity") => break Box::new(Identity),
            Some("lossy") => break Box::new(Lossy),
            Some("rst") => break Box::new(Rst),
            Some("adoc") => break Box::new(Adoc),
            Some(name) if name == "panache" || name.starts_with("panache:") => {
                let flavor = match name.strip_prefix("panache:") {
                    None => Flavor::default(),
                    Some(flavor) => match Flavor::from_name(flavor) {
                        Some(flavor) => flavor,
                        None => return usage_error(Some(&format!("unknown flavor: {flavor}"))),
                    },
                };
                break Box::new(Panache::new(flavor));
            }
            Some("exec") => {
                if rest.next().map(String::as_str) != Some("--") {
                    return usage_error(Some("exec needs `--` before the program"));
                }
                let Some(program) = rest.next() else {
                    return usage_error(Some("exec needs a program"));
                };
                break Box::new(Exec::new(program.clone(), rest.by_ref().cloned()));
            }
            Some(other) => return usage_error(Some(&format!("unknown argument: {other}"))),
            None => return usage_error(Some("missing ADAPTER")),
        }
    };
    if rest.next().is_some() {
        return usage_error(Some("unexpected arguments after ADAPTER"));
    }

    let report = match discover(&root, sources).and_then(|docs| run(adapter.as_ref(), &root, &docs))
    {
        Ok(report) => report,
        Err(error) => {
            note!("omega: {error}");
            return ExitCode::from(2);
        }
    };
    if report.results.is_empty() {
        note!(
            "omega: no .md, .rst or .adoc documents found under {}",
            root.display()
        );
        return ExitCode::from(2);
    }
    out!("{}", report.render(verbose));
    if report.is_clean() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn tree(args: &[String]) -> ExitCode {
    let (flavor, path) = match args {
        [path] => (Flavor::default(), path),
        [flag, flavor, path] if flag == "--flavor" => match Flavor::from_name(flavor) {
            Some(flavor) => (flavor, path),
            None => return usage_error(Some(&format!("unknown flavor: {flavor}"))),
        },
        _ => {
            return usage_error(Some(
                "tree takes [--flavor FLAVOR] FILE.md|FILE.rst|FILE.adoc",
            ));
        }
    };
    let format = Format::from_path(std::path::Path::new(path));
    if format.is_none() {
        return usage_error(Some("tree needs a .md, .rst or .adoc file"));
    }
    match std::fs::read_to_string(path) {
        Ok(source) => {
            match format {
                Some(Format::Rst) => outln!("{:#?}", omega_rst::parse(&source)),
                Some(Format::AsciiDoc) => outln!("{:#?}", omega_adoc::parse(&source)),
                _ => outln!("{:#?}", omega_md::parse(&source, flavor)),
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            note!("omega: {path}: {error}");
            ExitCode::from(2)
        }
    }
}

fn sem(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut values = false;
    let mut text = false;
    let mut rest = args;
    let path = loop {
        match rest {
            [flag, name, tail @ ..] if flag == "--flavor" => match Flavor::from_name(name) {
                Some(f) => {
                    flavor = f;
                    rest = tail;
                }
                None => return usage_error(Some(&format!("unknown flavor: {name}"))),
            },
            [flag, tail @ ..] if flag == "--values" => {
                values = true;
                rest = tail;
            }
            [flag, tail @ ..] if flag == "--text" => {
                text = true;
                rest = tail;
            }
            [path] => break path,
            _ => {
                return usage_error(Some(
                    "sem takes [--flavor FLAVOR] [--values] [--text] FILE.md|FILE.rst|FILE.adoc",
                ));
            }
        }
    };
    let format = Format::from_path(std::path::Path::new(path));
    if format.is_none() {
        return usage_error(Some("sem needs a .md, .rst or .adoc file"));
    }
    match std::fs::read_to_string(path) {
        Ok(source) => {
            let tree = match format {
                Some(Format::Rst) => omega_core::Embed::embed(&Rst, &source),
                Some(Format::AsciiDoc) => omega_core::Embed::embed(&Adoc, &source),
                _ => omega_core::Embed::embed(&Panache::new(flavor), &source),
            };
            unread_two_line_heading(path, &tree, &source);
            if let Err(problem) = tree.check_reading(source.len()) {
                note!("omega: {path}: malformed semantic tree: {problem}");
                return ExitCode::from(1);
            }
            let attrs: Vec<_> = tree
                .preorder()
                .into_iter()
                .map(|n| tree.node(n).attrs.clone())
                .collect();
            let children: Vec<Vec<omega_core::NodeId>> = tree
                .preorder()
                .into_iter()
                .map(|n| tree.node(n).children.clone())
                .collect();
            let rows = tree.outline().into_iter().zip(attrs).zip(children);
            for (row, (((depth, kind, spans), attrs), kids)) in rows.enumerate() {
                let excerpt = text.then(|| match attrs.get("task").map(String::as_str) {
                    Some("done") => json_string("[x]"),
                    Some(_) => json_string("[ ]"),
                    None => row_excerpt(&tree, &source, &kind, &spans, &kids),
                });
                let kind = match kind {
                    omega_core::Kind::Section { level } => format!("Section:{level}"),
                    omega_core::Kind::Opaque { format, kind } => format!("Opaque:{format}:{kind}"),
                    omega_core::Kind::Locked { format } => format!("Locked:{format}"),
                    omega_core::Kind::Admonition => match attrs.get("kind") {
                        Some(kind) => format!("Admonition:{kind}"),
                        None => "Admonition".to_owned(),
                    },
                    other => format!("{other:?}"),
                };
                let spans: Vec<String> = spans
                    .iter()
                    .map(|s| format!("{}..{}", s.start, s.end))
                    .collect();
                let mut line = format!("{depth} {kind} {}", spans.join(","));
                if let Some(excerpt) = excerpt {
                    line = format!("{row} {line}");
                    if !excerpt.is_empty() {
                        line.push(' ');
                        line.push_str(&excerpt);
                    }
                }
                if values {
                    for (key, value) in attrs {
                        line.push_str(&format!(" {key}={}", json_string(&value)));
                    }
                }
                outln!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            note!("omega: {path}: {error}");
            ExitCode::from(2)
        }
    }
}

/// How many characters of a row's text `sem --text` shows.
const EXCERPT_CHARS: usize = 72;

/// The excerpt `sem --text` prints for a row: a marker for a locked or opaque
/// block, nothing for a node that only holds blocks, else the node's own
/// source (a title's text without its markers) as a one-line JSON string.
fn row_excerpt(
    tree: &omega_core::Tree,
    source: &str,
    kind: &omega_core::Kind,
    spans: &[std::ops::Range<usize>],
    children: &[omega_core::NodeId],
) -> String {
    use omega_core::Kind;
    match kind {
        Kind::Locked { .. } => return "<locked>".into(),
        Kind::Opaque { .. } => return "<opaque>".into(),
        Kind::Document
        | Kind::Section { .. }
        | Kind::BlockQuote
        | Kind::BulletList
        | Kind::OrderedList
        | Kind::ListItem
        | Kind::DefinitionList
        | Kind::DefinitionItem
        | Kind::Definition
        | Kind::Table
        | Kind::TableRow
        | Kind::Admonition => return String::new(),
        _ => {}
    }
    let mut bytes: Vec<u8> = Vec::new();
    let heading = matches!(kind, Kind::Title)
        .then(|| {
            let first = tree.node(*children.first()?).extent().start;
            let last = tree.node(*children.last()?).extent().end;
            Some(first..last)
        })
        .flatten();
    for span in heading.iter().chain(if heading.is_some() {
        [].iter()
    } else {
        spans.iter()
    }) {
        if let Some(part) = source.as_bytes().get(span.clone()) {
            // Only what a table cell of several lines holds has several spans
            // here, and a line break in one is a space.
            if !bytes.is_empty() && !bytes.ends_with(b" ") {
                bytes.push(b' ');
            }
            bytes.extend_from_slice(part);
        }
    }
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_end_matches(['\r', '\n']);
    let mut out = String::from('"');
    let mut chars = text.chars();
    for c in chars.by_ref().take(EXCERPT_CHARS) {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 || u32::from(c) == 0x7f => {
                out.push_str(&format!("\\u{:04x}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    if chars.next().is_some() {
        out.push('…');
    }
    out.push('"');
    out
}

fn delete(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut rest = args;
    let (path, row) = loop {
        match rest {
            [flag, name, tail @ ..] if flag == "--flavor" => match Flavor::from_name(name) {
                Some(f) => {
                    flavor = f;
                    rest = tail;
                }
                None => return usage_error(Some(&format!("unknown flavor: {name}"))),
            },
            [path, row] => break (path, row),
            _ => return usage_error(Some("delete takes [--flavor FLAVOR] FILE N")),
        }
    };
    let Ok(row) = row.parse::<usize>() else {
        return usage_error(Some("delete needs a row number from `omega sem`"));
    };
    let source = match read_source(path) {
        Ok(source) => source,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    let result = match Format::from_path(std::path::Path::new(path)) {
        Some(Format::Rst) => delete_row(Rst, source, row),
        Some(_) => delete_row(Panache::new(flavor), source, row),
        None => return usage_error(Some("delete needs a .md or .rst file")),
    };
    match result {
        Ok((text, notes)) => finish(path, &text, &notes),
        Err(problem) => {
            note!("omega: {path}: {problem}");
            ExitCode::from(1)
        }
    }
}

/// `insert` and `move`: the same shape as `delete`, with more arguments.
fn edit(op: &str, args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut rest = args;
    while let [flag, name, tail @ ..] = rest {
        if flag != "--flavor" {
            break;
        }
        match Flavor::from_name(name) {
            Some(f) => flavor = f,
            None => return usage_error(Some(&format!("unknown flavor: {name}"))),
        }
        rest = tail;
    }
    let padded: Vec<String>;
    if matches!(op, "split" | "merge" | "retype" | "shift") {
        padded = rest.iter().cloned().chain([String::new()]).collect();
        rest = &padded;
    }
    let [path, a, b, c] = rest else {
        return usage_error(Some(&format!("{op} has the wrong number of arguments")));
    };
    let source = match read_source(path) {
        Ok(source) => source,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    // `split` and `merge` spell nothing a style could fix.
    let canon = match (op, Format::from_path(std::path::Path::new(path))) {
        ("insert" | "move" | "retype" | "shift", Some(format)) => canon_for(path, format),
        _ => Ok(Canon::default()),
    };
    let canon = match canon {
        Ok(canon) => canon,
        Err(exit) => return exit,
    };
    let result = match Format::from_path(std::path::Path::new(path)) {
        Some(Format::Rst) => edit_rows(Rst, source, canon, op, a, b, c),
        _ => edit_rows(Panache::new(flavor), source, canon, op, a, b, c),
    };
    match result {
        Ok((text, notes)) => finish(path, &text, &notes),
        Err(problem) => {
            note!("omega: {path}: {problem}");
            ExitCode::from(1)
        }
    }
}

fn edit_rows<E: omega_core::Embed>(
    embedder: E,
    source: String,
    canon: Canon,
    op: &str,
    a: &str,
    b: &str,
    c: &str,
) -> Result<(String, Vec<String>), String> {
    let number = |s: &str| {
        s.parse::<usize>()
            .map_err(|_| format!("{s:?} is not a row number"))
    };
    let mut session = omega_core::Session::open(embedder, source);
    session.set_canon(canon);
    let order = session.tree().preorder();
    let ids: Vec<omega_core::Id> = order.iter().map(|&n| session.id(n)).collect();
    let row = |s: &str| {
        let n = number(s)?;
        ids.get(n).copied().ok_or(format!("no row {n}"))
    };
    let mut notes = Vec::new();
    if op == "insert" {
        // omega insert FILE ROW INDEX|end|sub TEXT
        let parent = row(a)?;
        let done = insert_at(&mut session, parent, b, c, &mut notes);
        done.map_err(|e| format!("not inserted: {}", refusal(&session, &ids, &e)))?;
    } else if op == "split" {
        // omega split FILE ROW AT
        let (id, at) = (row(a)?, number(b)?);
        session
            .split(id, at)
            .map_err(|e| format!("not split: {}", refusal(&session, &ids, &e.into())))?;
    } else if op == "shift" {
        // omega shift FILE ROW BY
        let id = row(a)?;
        let by: isize = b
            .parse()
            .map_err(|_| format!("{b:?} is not a number of blocks"))?;
        session
            .shift_heading(id, by)
            .map_err(|e| format!("not shifted: {}", refusal(&session, &ids, &e.into())))?;
    } else if op == "retype" {
        // omega retype FILE ROW heading:LEVEL|paragraph
        let id = row(a)?;
        let to = match b.strip_prefix("heading:") {
            Some(level) => omega_core::Retype::Heading {
                level: number(level)?,
            },
            None if b == "paragraph" => omega_core::Retype::Paragraph,
            None => return Err(format!("{b:?} is not heading:LEVEL or paragraph")),
        };
        session
            .retype(id, to)
            .map_err(|e| format!("not retyped: {}", refusal(&session, &ids, &e.into())))?;
    } else if op == "merge" {
        // omega merge FILE ROW NEXT_ROW
        let (first, second) = (row(a)?, row(b)?);
        session
            .merge(first, second)
            .map_err(|e| format!("not merged: {}", refusal(&session, &ids, &e.into())))?;
    } else {
        // omega move FILE ROW PARENT_ROW INDEX
        let (id, parent, index) = (row(a)?, row(b)?, number(c)?);
        session
            .move_block(id, parent, index)
            .map_err(|e| format!("not moved: {}", refusal(&session, &ids, &e.into())))?;
    }
    notes.extend(style_notes(&mut session));
    Ok((session.flush().to_owned(), notes))
}

/// The position `index` names among the `count` children of a node: a number,
/// or `end`.
fn position(index: &str, count: usize) -> Result<usize, String> {
    match index {
        "end" => Ok(count),
        _ => index
            .parse()
            .map_err(|_| format!("{index:?} is not a position (a number or end)")),
    }
}

/// `insert`: blocks into a container, an item into a list, or (`sub`) an item
/// under an item. A position that is no number is refused as a bad one.
fn insert_at<E: omega_core::Embed>(
    session: &mut omega_core::Session<E>,
    id: omega_core::Id,
    index: &str,
    text: &str,
    notes: &mut Vec<String>,
) -> Result<(), omega_core::AddError> {
    use omega_core::{AddError, Kind};
    let node = session
        .node(id)
        .ok_or(omega_core::WriteError::UnknownId(id))?;
    let held = session.tree().node(node);
    let list = matches!(held.kind, Kind::BulletList | Kind::OrderedList);
    let count = held.children.len();
    // Every item of the list the new one joins has a box.
    let boxed = |session: &omega_core::Session<E>, list: omega_core::NodeId| {
        let items = &session.tree().node(list).children;
        !items.is_empty()
            && items
                .iter()
                .all(|&k| session.tree().node(k).attrs.contains_key("task"))
    };
    let joins = if list {
        Some(node)
    } else if index == "sub" {
        let last = held.children.last().copied();
        last.filter(|&n| {
            matches!(
                session.tree().node(n).kind,
                Kind::BulletList | Kind::OrderedList
            )
        })
    } else {
        None
    };
    let tasks = joins.is_some_and(|n| boxed(session, n));
    let new = if index == "sub" {
        session.insert_sub_item(id, text)?
    } else {
        let position = position(index, count).map_err(|_| omega_core::WriteError::BadIndex(id))?;
        if !list {
            session.insert_source(id, position, text)?;
            return Ok(());
        }
        session.insert_item(id, position, text)?
    };
    let item = session.node(new).ok_or(AddError::Empty)?;
    let has_box = session.tree().node(item).attrs.contains_key("task");
    if tasks && !has_box {
        notes.push(
            "note: the other items have checkboxes and the new one has none (`[ ] ` before the \
             text gives it one)"
                .to_owned(),
        );
    }
    if !has_box && ["[ ]", "[x]", "[X]"].iter().any(|b| text.starts_with(b)) {
        notes.push(
            "note: the box is plain text here: rST has checkboxes only in a list under \
             `.. omega:tasks`"
                .to_owned(),
        );
    }
    Ok(())
}

/// What to add to a refusal to change or remove the block `id`, where links
/// elsewhere need it.
fn needed<E: omega_core::Embed>(session: &omega_core::Session<E>, id: omega_core::Id) -> String {
    match session.links_by(id) {
        0 => String::new(),
        1 => " (a link in the document goes by a name it defines or leads to a heading in it)"
            .to_owned(),
        n => format!(
            " ({n} links in the document go by a name it defines or lead to a heading in it)"
        ),
    }
}

/// Why a write was refused, in words, naming rows as the caller numbered them
/// (`ids` are the rows of the document as it was read).
fn refusal<E: omega_core::Embed>(
    session: &omega_core::Session<E>,
    ids: &[omega_core::Id],
    error: &omega_core::AddError,
) -> String {
    use omega_core::{AddError, Kind, WriteError};
    let row = |id: &omega_core::Id| ids.iter().position(|i| i == id);
    let named = |id: &omega_core::Id| {
        let kind = session
            .node(*id)
            .map(|n| match session.tree().node(n).kind {
                Kind::Section { .. } => "Section".to_owned(),
                Kind::Opaque { .. } => "Opaque".to_owned(),
                Kind::Locked { .. } => "Locked".to_owned(),
                ref kind => format!("{kind:?}"),
            });
        match (row(id), kind) {
            (Some(row), Some(kind)) => format!("row {row} ({kind})"),
            _ => "that row".to_owned(),
        }
    };
    match error {
        AddError::NotAList(id) => format!("{} is not a list", named(id)),
        AddError::NotAnItem(id) => format!(
            "`sub` goes on the row of a list item, and {} is not one",
            named(id)
        ),
        AddError::BlocksAfter(id) => format!("in {}, {error}", named(id)),
        AddError::Write(write) => match write {
            WriteError::UnknownId(_) => "no such row".to_owned(),
            WriteError::Locked(id) => format!(
                "{} is locked text, or holds it, and Ω doesn't write into what it doesn't read",
                named(id)
            ),
            WriteError::NotContiguous(id) => format!("{} is not one run of text", named(id)),
            WriteError::NotABlock(id) => {
                format!("{} is not a block this command works on", named(id))
            }
            WriteError::Inexpressible(id) => {
                let mut said = format!(
                    "at {}, no way of writing that reads back as the intended document",
                    named(id)
                );
                let holds_sections = session.node(*id).is_some_and(|n| {
                    let tree = session.tree();
                    tree.node(n)
                        .children
                        .iter()
                        .any(|&k| matches!(tree.node(k).kind, Kind::Section { .. }))
                });
                if holds_sections {
                    said.push_str(
                        " (a block written after a subsection belongs to it: name that \
                         section's row)",
                    );
                }
                said.push_str(&needed(session, *id));
                said
            }
            WriteError::NotAContainer(id) => format!(
                "{} can't hold blocks; they go into the document (row 0), a section, a quote or \
                 a list item, and a list takes items",
                named(id)
            ),
            WriteError::BadIndex(id) => {
                let range = session.node(*id).map(|n| {
                    let held = session.tree().node(n);
                    let first = usize::from(matches!(held.kind, Kind::Section { .. }));
                    format!(
                        " (positions there are {first} to {} or end)",
                        held.children.len()
                    )
                });
                format!(
                    "{} has no such position{}",
                    named(id),
                    range.unwrap_or_default()
                )
            }
        },
        _ => error.to_string(),
    }
}

/// `insert-section`: a heading, and optionally the section's first blocks.
fn insert_section(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut rest = args;
    while let [flag, name, tail @ ..] = rest {
        if flag != "--flavor" {
            break;
        }
        match Flavor::from_name(name) {
            Some(f) => flavor = f,
            None => return usage_error(Some(&format!("unknown flavor: {name}"))),
        }
        rest = tail;
    }
    let (path, row, index, title, body) = match rest {
        [path, row, index, title] => (path, row, index, title, None),
        [path, row, index, title, body] => (path, row, index, title, Some(body.as_str())),
        _ => return usage_error(Some("insert-section takes FILE ROW INDEX|end TITLE [TEXT]")),
    };
    let Ok(row) = row.parse::<usize>() else {
        return usage_error(Some("insert-section needs a row number from `omega sem`"));
    };
    let Some(format) = Format::from_path(std::path::Path::new(path)) else {
        return usage_error(Some("insert-section needs a .md or .rst file"));
    };
    let source = match read_source(path) {
        Ok(source) => source,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    let canon = match canon_for(path, format) {
        Ok(canon) => canon,
        Err(exit) => return exit,
    };
    let at = (row, index.as_str(), title.as_str(), body);
    let result = match format {
        Format::Rst => section_at(Rst, source, canon, at),
        Format::AsciiDoc => return asciidoc_not_yet("insert-section"),
        Format::Markdown => section_at(Panache::new(flavor), source, canon, at),
    };
    match result {
        Ok((text, notes)) => finish(path, &text, &notes),
        Err(problem) => {
            note!("omega: {path}: {problem}");
            ExitCode::from(1)
        }
    }
}

fn section_at<E: omega_core::Embed + Clone>(
    embedder: E,
    source: String,
    canon: Canon,
    (row, index, title, body): (usize, &str, &str, Option<&str>),
) -> Result<(String, Vec<String>), String> {
    let mut session = omega_core::Session::open(embedder, source);
    session.set_canon(canon);
    let order = session.tree().preorder();
    let ids: Vec<omega_core::Id> = order.iter().map(|&n| session.id(n)).collect();
    let Some(&node) = order.get(row) else {
        return Err(format!("no row {row}"));
    };
    let index = position(index, session.tree().node(node).children.len())?;
    session
        .add_section(ids[row], index, title, body)
        .map_err(|e| format!("not inserted: {}", refusal(&session, &ids, &e)))?;
    let notes = style_notes(&mut session);
    Ok((session.flush().to_owned(), notes))
}

/// `replace`: a block, or a section's title, written in the file's own format.
fn replace(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut rest = args;
    let (path, row, text) = loop {
        match rest {
            [flag, name, tail @ ..] if flag == "--flavor" => match Flavor::from_name(name) {
                Some(f) => {
                    flavor = f;
                    rest = tail;
                }
                None => return usage_error(Some(&format!("unknown flavor: {name}"))),
            },
            [path, row, text] => break (path, row, text),
            _ => return usage_error(Some("replace takes [--flavor FLAVOR] FILE ROW TEXT|-")),
        }
    };
    let Ok(row) = row.parse::<usize>() else {
        return usage_error(Some("replace needs a row number from `omega sem`"));
    };
    let Some(format) = Format::from_path(std::path::Path::new(path)) else {
        return usage_error(Some("replace needs a .md or .rst file"));
    };
    let texts = read_source(path).and_then(|source| {
        let text = if text == "-" {
            std::io::read_to_string(std::io::stdin())
                .map_err(|error| format!("omega: -: {error}"))?
        } else {
            text.clone()
        };
        Ok((source, text))
    });
    let (source, text) = match texts {
        Ok(texts) => texts,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    let result = match format {
        Format::Rst => replace_row(Rst, source, row, &text),
        Format::AsciiDoc => return asciidoc_not_yet("replace"),
        Format::Markdown => replace_row(Panache::new(flavor), source, row, &text),
    };
    match result {
        Ok((text, notes)) => finish(path, &text, &notes),
        Err(problem) => {
            note!("omega: {path}: {problem}");
            ExitCode::from(1)
        }
    }
}

fn replace_row<E: omega_core::Embed>(
    embedder: E,
    source: String,
    row: usize,
    text: &str,
) -> Result<(String, Vec<String>), String> {
    let mut session = omega_core::Session::open(embedder, source);
    let Some(&node) = session.tree().preorder().get(row) else {
        return Err(format!("no row {row}"));
    };
    let id = session.id(node);
    // A task item's box is not part of its text, so a box in TEXT would be a
    // second one.
    let boxed = session.tree().node(node).kind != omega_core::Kind::Title
        && session.task_item(id).is_some()
        && ["[ ]", "[x]", "[X]"].iter().any(|b| text.starts_with(b));
    session.replace_block(id, text).map_err(|e| {
        let hint = match e {
            omega_core::ReplaceError::Inexpressible(_) => needed(&session, id),
            _ => String::new(),
        };
        format!("row {row} not replaced: {e}{hint}")
    })?;
    let notes = boxed.then(|| {
        "note: the item keeps its own checkbox, so the box in the new text is plain text \
         after it; `omega task` ticks or clears the checkbox"
            .to_owned()
    });
    let mut notes: Vec<String> = notes.into_iter().collect();
    notes.extend(style_notes(&mut session));
    Ok((session.flush().to_owned(), notes))
}

/// `task`: tick or clear a list item's checkbox.
fn task(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut rest = args;
    let (path, row, state) = loop {
        match rest {
            [flag, name, tail @ ..] if flag == "--flavor" => match Flavor::from_name(name) {
                Some(f) => {
                    flavor = f;
                    rest = tail;
                }
                None => return usage_error(Some(&format!("unknown flavor: {name}"))),
            },
            [path, row, state] => break (path, row, state),
            _ => return usage_error(Some("task takes [--flavor FLAVOR] FILE ROW open|done")),
        }
    };
    let Ok(row) = row.parse::<usize>() else {
        return usage_error(Some("task needs a row number from `omega sem`"));
    };
    let done = match state.as_str() {
        "done" => true,
        "open" => false,
        _ => return usage_error(Some("task sets a box to open or done")),
    };
    let Some(format) = Format::from_path(std::path::Path::new(path)) else {
        return usage_error(Some("task needs a .md or .rst file"));
    };
    let source = match read_source(path) {
        Ok(source) => source,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    let result = match format {
        Format::Rst => task_row(Rst, source, row, done),
        Format::AsciiDoc => return asciidoc_not_yet("task"),
        Format::Markdown => task_row(Panache::new(flavor), source, row, done),
    };
    match result {
        Ok(text) => finish(path, &text, &[]),
        Err(problem) => {
            note!("omega: {path}: {problem}");
            ExitCode::from(1)
        }
    }
}

/// `show`: one row's own text.
fn show(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut rest = args;
    let (path, row) = loop {
        match rest {
            [flag, name, tail @ ..] if flag == "--flavor" => match Flavor::from_name(name) {
                Some(f) => {
                    flavor = f;
                    rest = tail;
                }
                None => return usage_error(Some(&format!("unknown flavor: {name}"))),
            },
            [path, row] => break (path, row),
            _ => return usage_error(Some("show takes [--flavor FLAVOR] FILE ROW")),
        }
    };
    let Ok(row) = row.parse::<usize>() else {
        return usage_error(Some("show needs a row number from `omega sem`"));
    };
    let Some(format) = Format::from_path(std::path::Path::new(path)) else {
        return usage_error(Some("show needs a .md or .rst file"));
    };
    let source = match read_source(path) {
        Ok(source) => source,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    let result = match format {
        Format::Rst => show_row(Rst, source, row),
        Format::AsciiDoc => return asciidoc_not_yet("show"),
        Format::Markdown => show_row(Panache::new(flavor), source, row),
    };
    match result {
        Ok(text) => {
            out!("{text}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            note!("omega: {path}: {problem}");
            ExitCode::from(1)
        }
    }
}

fn show_row<E: omega_core::Embed>(
    embedder: E,
    source: String,
    row: usize,
) -> Result<String, String> {
    let session = omega_core::Session::open(embedder, source);
    let Some(&node) = session.tree().preorder().get(row) else {
        return Err(format!("no row {row}"));
    };
    session
        .own_text(session.id(node))
        .map_err(|_| format!("no row {row}"))
}

fn task_row<E: omega_core::Embed>(
    embedder: E,
    source: String,
    row: usize,
    done: bool,
) -> Result<String, String> {
    let mut session = omega_core::Session::open(embedder, source);
    let Some(&node) = session.tree().preorder().get(row) else {
        return Err(format!("no row {row}"));
    };
    let id = session.id(node);
    session
        .set_task(id, done)
        .map_err(|e| format!("row {row} not changed: {e}"))?;
    Ok(session.flush().to_owned())
}

fn delete_row<E: omega_core::Embed>(
    embedder: E,
    source: String,
    row: usize,
) -> Result<(String, Vec<String>), String> {
    let mut session = omega_core::Session::open(embedder, source);
    let Some(&node) = session.tree().preorder().get(row) else {
        return Err(format!("no row {row}"));
    };
    let id = session.id(node);
    session.delete(id).map_err(|e| {
        let ids: Vec<_> = session
            .tree()
            .preorder()
            .iter()
            .map(|&n| session.id(n))
            .collect();
        format!(
            "row {row} not deleted: {}",
            refusal(&session, &ids, &e.into())
        )
    })?;
    let notes = style_notes(&mut session);
    Ok((session.flush().to_owned(), notes))
}

fn view(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut target = None;
    let mut rest = args;
    let path = loop {
        match rest {
            [flag, name, tail @ ..] if flag == "--flavor" => match Flavor::from_name(name) {
                Some(f) => {
                    flavor = f;
                    rest = tail;
                }
                None => return usage_error(Some(&format!("unknown flavor: {name}"))),
            },
            [flag, name, tail @ ..] if flag == "--as" => {
                target = Some(name.as_str());
                rest = tail;
            }
            [path] => break path,
            _ => return usage_error(Some("view takes --as md|rst [--flavor FLAVOR] FILE")),
        }
    };
    let Some(target @ ("md" | "rst")) = target else {
        return usage_error(Some("view needs --as md or --as rst"));
    };
    let format = Format::from_path(std::path::Path::new(path));
    if format.is_none() {
        return usage_error(Some("view needs a .md, .rst or .adoc file"));
    }
    match std::fs::read_to_string(path) {
        Ok(source) => {
            let panache = Panache::new(flavor);
            // Pandoc and GFM read `$…$` as math, so they get math in it.
            let markdown: &dyn omega_core::Project = match flavor {
                Flavor::CommonMark => &omega_md::CommonMark,
                Flavor::Gfm => &omega_md::Gfm,
                Flavor::Pandoc => &omega_md::Pandoc,
            };
            let (text, said) = match (format, target) {
                (Some(Format::Rst), "md") => view_across(path, source, Rst, markdown, panache),
                (Some(Format::AsciiDoc), "md") => {
                    view_across(path, source, Adoc, markdown, panache)
                }
                (Some(Format::AsciiDoc), "rst") => {
                    view_across(path, source, Adoc, &omega_rst::RstProjector, Rst)
                }
                (Some(Format::Markdown), "rst") => {
                    view_across(path, source, panache, &omega_rst::RstProjector, Rst)
                }
                _ => (source, Vec::new()),
            };
            out!("{text}");
            for line in said {
                note!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            note!("omega: {path}: {error}");
            ExitCode::from(2)
        }
    }
}

/// A document's view in the other format, and what to say that its text, read
/// on its own with `reader`, loses (README, "Loss codes").
fn view_across(
    path: &str,
    source: String,
    embedder: impl omega_core::Embed,
    writer: &dyn omega_core::Project,
    reader: impl omega_core::Embed,
) -> (String, Vec<String>) {
    let session = omega_core::Session::open(embedder, source);
    let text = session.view(writer);
    let (tree, source) = (session.tree(), session.flush());
    // A view shows a locked block's text under a marker, which another format
    // reads as an opaque node of the same text: nothing is lost there.
    let shown = |rows: Vec<(usize, omega_core::Kind, _)>| -> Vec<_> {
        rows.into_iter()
            .map(|(depth, kind, attrs)| match kind {
                omega_core::Kind::Locked { format } => {
                    let kind = "LOCKED".to_owned();
                    (depth, omega_core::Kind::Opaque { format, kind }, attrs)
                }
                kind => (depth, kind, attrs),
            })
            .collect()
    };
    let meant = shown(tree.semantic(source));
    let read = omega_core::Session::open(reader, text.clone());
    let means = shown(read.tree().semantic(&text));
    if meant == means {
        return (text, Vec::new());
    }
    let nodes = tree.preorder();
    let line_of = |node| {
        let start = tree.node(node).extent().start;
        1 + source.as_bytes()[..start]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
    };
    let known = if writer.format() == "rst" {
        omega_rst::losses(tree)
    } else {
        Vec::new()
    };
    if known.is_empty() {
        let at = meant
            .iter()
            .zip(&means)
            .position(|(a, b)| a != b)
            .unwrap_or(meant.len().min(means.len()));
        let line = nodes.get(at).or(nodes.last()).map_or(1, |&n| line_of(n));
        let said = format!(
            "omega: {path}:{line}: {}/meaning-changed: the view read on its own \
             means something else here",
            writer.format()
        );
        return (text, vec![said]);
    }
    // One line a code, at its first place, in the order they first occur.
    let mut codes: Vec<(omega_rst::Loss, usize)> = Vec::new();
    for loss in known {
        match codes.iter_mut().find(|(first, _)| first.code == loss.code) {
            Some((_, more)) => *more += 1,
            None => codes.push((loss, 0)),
        }
    }
    let said = codes
        .into_iter()
        .map(|(loss, more)| {
            let more = match more {
                0 => String::new(),
                n => format!(" (and {n} more)"),
            };
            format!(
                "omega: {path}:{}: {}: {}{more}",
                line_of(loss.node),
                loss.code,
                loss.message
            )
        })
        .collect();
    (text, said)
}

/// `get`, `put` and `put-insert`: one block of a document, through a view in
/// the other format.
fn through_view(op: &str, args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut rest = args;
    while let [flag, name, tail @ ..] = rest {
        if flag != "--flavor" {
            break;
        }
        match Flavor::from_name(name) {
            Some(f) => flavor = f,
            None => return usage_error(Some(&format!("unknown flavor: {name}"))),
        }
        rest = tail;
    }
    let (path, row, index, content) = match (op, rest) {
        ("get", [path, row]) => (path, row, None, None),
        ("put", [path, row, content]) => (path, row, None, Some(content)),
        ("put-insert", [path, row, index, content]) => (path, row, Some(index), Some(content)),
        _ => return usage_error(Some(&format!("{op} has the wrong number of arguments"))),
    };
    let Ok(row) = row.parse::<usize>() else {
        return usage_error(Some(&format!("{op} needs a row number from `omega sem`")));
    };
    let Ok(index) = index.map(|i| i.parse::<usize>()).transpose() else {
        return usage_error(Some("put-insert needs a child position"));
    };
    let Some(format) = Format::from_path(std::path::Path::new(path)) else {
        return usage_error(Some(&format!("{op} needs a .md or .rst file")));
    };
    let read = |from: &str| {
        if from == "-" {
            std::io::read_to_string(std::io::stdin())
        } else {
            std::fs::read_to_string(from)
        }
        .map_err(|error| format!("omega: {from}: {error}"))
    };
    let texts =
        read_source(path).and_then(|source| Ok((source, content.map(|c| read(c)).transpose()?)));
    let (source, content) = match texts {
        Ok(texts) => texts,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    let panache = Panache::new(flavor);
    let markdown: &dyn omega_core::Project = match flavor {
        Flavor::CommonMark => &omega_md::CommonMark,
        Flavor::Gfm => &omega_md::Gfm,
        Flavor::Pandoc => &omega_md::Pandoc,
    };
    // `get` writes nothing.
    let canon = match content {
        None => Canon::default(),
        Some(_) => match canon_for(path, format) {
            Ok(canon) => canon,
            Err(exit) => return exit,
        },
    };
    let at = ViewWrite {
        row,
        index,
        content,
        canon,
    };
    let result = match format {
        Format::Markdown => {
            let via = Via {
                reader: &Rst,
                writer: &omega_rst::RstProjector,
            };
            view_write(panache, source, &at, via, markdown)
        }
        Format::Rst => {
            let via = Via {
                reader: &panache,
                writer: markdown,
            };
            view_write(Rst, source, &at, via, &omega_rst::RstProjector)
        }
        Format::AsciiDoc => return asciidoc_not_yet(op),
    };
    match result {
        Ok((text, notes)) => finish(path, &text, &notes),
        Err(problem) => {
            note!("omega: {path}: {problem}");
            ExitCode::from(1)
        }
    }
}

/// `save-view`: a whole edited view of a document, saved into it.
fn save_view(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let mut base = None;
    let mut rest = args;
    while let [flag, value, tail @ ..] = rest {
        match flag.as_str() {
            "--flavor" => match Flavor::from_name(value) {
                Some(f) => flavor = f,
                None => return usage_error(Some(&format!("unknown flavor: {value}"))),
            },
            "--base" => base = Some(value),
            _ => break,
        }
        rest = tail;
    }
    let [path, edited] = rest else {
        return usage_error(Some(
            "save-view takes [--flavor FLAVOR] [--base BASE] FILE EDITED",
        ));
    };
    if let Some(base) = base {
        return merge::save_view_from(flavor, base, path, edited);
    }
    let Some(format) = Format::from_path(std::path::Path::new(path)) else {
        return usage_error(Some("save-view needs a .md, .rst or .adoc file"));
    };
    let read = |from: &str| {
        if from == "-" {
            std::io::read_to_string(std::io::stdin())
        } else {
            std::fs::read_to_string(from)
        }
        .map_err(|error| format!("omega: {from}: {error}"))
    };
    let (source, edited) = match read_source(path).and_then(|source| Ok((source, read(edited)?))) {
        Ok(texts) => texts,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    let panache = Panache::new(flavor);
    let markdown: &dyn omega_core::Project = match flavor {
        Flavor::CommonMark => &omega_md::CommonMark,
        Flavor::Gfm => &omega_md::Gfm,
        Flavor::Pandoc => &omega_md::Pandoc,
    };
    let canon = match canon_for(path, format) {
        Ok(canon) => canon,
        Err(exit) => return exit,
    };
    let result = match format {
        Format::Markdown => {
            let via = Via {
                reader: &Rst,
                writer: &omega_rst::RstProjector,
            };
            save_across(panache, source, canon, &edited, via, markdown)
        }
        Format::Rst => {
            let via = Via {
                reader: &panache,
                writer: markdown,
            };
            save_across(Rst, source, canon, &edited, via, &omega_rst::RstProjector)
        }
        Format::AsciiDoc => return asciidoc_not_yet("save-view"),
    };
    match result {
        Ok((text, notes)) => finish(path, &text, &notes),
        Err(problem) => {
            note!("omega: {path}: not saved: {problem}");
            ExitCode::from(1)
        }
    }
}

fn save_across<E: omega_core::Embed + Clone>(
    embedder: E,
    source: String,
    canon: Canon,
    edited: &str,
    via: Via<'_>,
    native: &dyn omega_core::Project,
) -> Result<(String, Vec<String>), omega_core::SaveError> {
    let mut session = omega_core::Session::open(embedder, source);
    session.set_canon(canon);
    let saved = session.save_view(edited, via, native)?;
    let note = format!(
        "saved: {} blocks left alone, {} replaced, {} inserted, {} deleted",
        saved.unchanged, saved.replaced, saved.inserted, saved.deleted
    );
    let mut notes = vec![note];
    if saved.headings > 0 {
        notes.push(format!(
            "headings changed, added or removed: {}",
            saved.headings
        ));
    }
    notes.extend(shifted_note(&saved));
    notes.extend(style_notes(&mut session));
    Ok((session.flush().to_owned(), notes))
}

/// One line naming the headings that moved to another level in an edited view
/// though nobody edited them.
fn shifted_note(saved: &omega_core::Saved) -> Option<String> {
    const NAMED: usize = 5;
    let all = &saved.shifted;
    if all.is_empty() {
        return None;
    }
    let named: Vec<String> = all
        .iter()
        .take(NAMED)
        .map(|h| format!("{:?} ({} to {})", h.title, h.was, h.now))
        .collect();
    let more = match all.len().saturating_sub(NAMED) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    Some(format!(
        "an edit elsewhere in the view moved headings to another level: {}{more}; rST numbers \
         levels in the order their underlines first appear",
        named.join(", ")
    ))
}

/// Where a command writes through a view: nothing, for `get`.
struct ViewWrite {
    row: usize,
    index: Option<usize>,
    content: Option<String>,
    canon: Canon,
}

/// The text to print, and what to say about it.
fn view_write<E: omega_core::Embed>(
    embedder: E,
    source: String,
    at: &ViewWrite,
    via: Via<'_>,
    native: &dyn omega_core::Project,
) -> Result<(String, Vec<String>), String> {
    let mut session = omega_core::Session::open(embedder, source);
    session.set_canon(at.canon.clone());
    let row = at.row;
    let Some(&node) = session.tree().preorder().get(row) else {
        return Err(format!("no row {row}"));
    };
    let id = session.id(node);
    let Some(content) = &at.content else {
        let shown = session
            .view_blocks(&[id], via)
            .map_err(|e| format!("row {row} can't be shown: {e}"))?;
        return Ok((shown, Vec::new()));
    };
    let before = session.flush().to_owned();
    let written = match at.index {
        None => session.put(id, content, via, native),
        Some(index) => session.put_insert(id, index, content, via, native),
    }
    .map_err(|e| {
        let hint = match (&e, at.index) {
            (omega_core::PutError::Inexpressible(_), None) => needed(&session, id),
            _ => String::new(),
        };
        format!("not written: {e}{hint}")
    })?;
    let text = session.flush().to_owned();
    if text == before {
        let note = "nothing changed: the content says what the block already says";
        return Ok((text, vec![note.to_owned()]));
    }
    let shown = session
        .view_blocks(&written, via)
        .map_err(|e| format!("written, but the blocks can't be shown: {e}"))?;
    let note = if shown.trim_end_matches(['\n', '\r']) == content.trim_end_matches(['\n', '\r']) {
        "written; the view shows the new blocks exactly as given".to_owned()
    } else {
        format!(
            "written with the same meaning; the view spells it its own way:\n{}",
            shown.trim_end_matches(['\n', '\r'])
        )
    };
    let mut notes = vec![note];
    notes.extend(style_notes(&mut session));
    Ok((text, notes))
}

/// `omega residual STYLE FILE.md|FILE.rst...`, STYLE being a config file or a
/// style's name: what each document doesn't share
/// with the style (README, "The residual"). With more than one file, only
/// the totals and the documents without a residual are printed. Proposed: it
/// stores nothing, and its layout may change.
fn residual(args: &[String]) -> ExitCode {
    let [style, files @ ..] = args else {
        return usage_error(Some("residual takes STYLE FILE.md|FILE.rst..."));
    };
    if files.is_empty() {
        return usage_error(Some("residual takes STYLE FILE.md|FILE.rst..."));
    }
    // A path is read; anything else is a style's name, found as for the
    // first file.
    let config = if style.ends_with(".toml") || style.contains(std::path::MAIN_SEPARATOR) {
        std::fs::read_to_string(style)
            .map_err(|e| e.to_string())
            .and_then(|text| Config::parse(&text).map_err(|e| e.to_string()))
    } else {
        style::store_for(&files[0])
            .resolve(style)
            .map(|found| found.config)
            .map_err(|e| e.to_string())
    };
    let style = match config {
        Ok(config) => config,
        Err(error) => {
            note!("omega: {style}: {error}");
            return ExitCode::from(2);
        }
    };
    let mut report = ResidualReport::default();
    for path in files {
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(error) => {
                note!("omega: {path}: {error}");
                return ExitCode::from(2);
            }
        };
        report.add(path, &source, &style, files.len() == 1);
    }
    if files.len() > 1 {
        report.totals();
    }
    if report.uncovered.is_empty() && report.wrong == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[derive(Default)]
struct ResidualReport {
    covered: usize,
    wrong: usize,
    uncovered: Vec<(String, String)>,
    bytes: usize,
    opaque: usize,
    entries: usize,
    value_bytes: usize,
    /// Entries and value bytes per choice.
    by_choice: std::collections::BTreeMap<&'static str, (usize, usize)>,
}

impl ResidualReport {
    fn add(&mut self, path: &str, source: &str, style: &Config, list: bool) {
        let digest = match style::digest(path.ends_with(".rst"), source, style) {
            Ok(digest) => digest,
            Err(why) => {
                if list {
                    outln!("{path}: no residual, {why}");
                }
                self.uncovered.push((path.to_owned(), why));
                return;
            }
        };
        if !digest.exact {
            outln!("{path}: WRONG, the residual doesn't give the text back");
            self.wrong += 1;
            return;
        }
        self.covered += 1;
        self.bytes += source.len();
        self.opaque += digest.opaque;
        for entry in &digest.entries {
            let (line, name, shown, size) =
                (entry.line, entry.choice, &entry.value, entry.value.size());
            if list {
                // Where the style names the choice, say what it has.
                let has = match style.fixed(name) {
                    Some(StyleValue::String(s)) => format!(" (the style: {s:?})"),
                    Some(StyleValue::Integer(n)) => format!(" (the style: {n})"),
                    Some(StyleValue::Bool(b)) => {
                        format!(" (the style: {})", if *b { "yes" } else { "no" })
                    }
                    _ => String::new(),
                };
                outln!("line {line}: {name} {shown}{has}");
            }
            let count = self.by_choice.entry(name).or_default();
            count.0 += 1;
            count.1 += size;
            self.entries += 1;
            self.value_bytes += size;
        }
        if list {
            self.totals();
        }
    }

    fn totals(&self) {
        let documents = self.covered + self.wrong + self.uncovered.len();
        outln!(
            "Gave back from meaning, style and residual: {} of {documents} documents.",
            self.covered
        );
        outln!(
            "In those: {} bytes of text, {} of them in opaque constructs; {} entries, {} bytes of values.",
            self.bytes,
            self.opaque,
            self.entries,
            self.value_bytes
        );
        let mut choices: Vec<_> = self.by_choice.iter().collect();
        choices.sort_by_key(|(name, (count, _))| (std::cmp::Reverse(*count), *name));
        for (name, (count, bytes)) in choices {
            outln!("  {name}: {count} entries, {bytes} bytes");
        }
        if !self.uncovered.is_empty() {
            outln!("Not covered:");
            for (path, why) in &self.uncovered {
                outln!("  {path}: {why}");
            }
        }
    }
}

fn spellings(args: &[String]) -> ExitCode {
    let (flavor, path) = match args {
        [path] => (Flavor::default(), path),
        [flag, flavor, path] if flag == "--flavor" => match Flavor::from_name(flavor) {
            Some(flavor) => (flavor, path),
            None => return usage_error(Some(&format!("unknown flavor: {flavor}"))),
        },
        _ => return usage_error(Some("spellings takes [--flavor FLAVOR] FILE.md|FILE.rst")),
    };
    let Some(format) = Format::from_path(std::path::Path::new(path)) else {
        return usage_error(Some("spellings needs a .md or .rst file"));
    };
    match std::fs::read_to_string(path) {
        Ok(source) => {
            let inventory = match format {
                Format::Markdown => {
                    let tree = omega_core::Embed::embed(&Panache::new(flavor), &source);
                    omega_md::spellings(&tree, &source)
                }
                Format::Rst => {
                    let tree = omega_core::Embed::embed(&Rst, &source);
                    omega_rst::spellings(&tree, &source)
                }
                Format::AsciiDoc => return asciidoc_not_yet("spellings"),
            };
            out!("{inventory}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            note!("omega: {path}: {error}");
            ExitCode::from(2)
        }
    }
}

fn outline(args: &[String]) -> ExitCode {
    let [path] = args else {
        return usage_error(Some("outline takes FILE.rst"));
    };
    match std::fs::read_to_string(path) {
        Ok(source) => {
            for entry in omega_rst::outline(&omega_rst::parse(&source)) {
                outln!("{} {} {}", entry.depth, entry.kind, entry.line);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            note!("omega: {path}: {error}");
            ExitCode::from(2)
        }
    }
}

fn tables(args: &[String]) -> ExitCode {
    let [path] = args else {
        return usage_error(Some("tables takes FILE.rst"));
    };
    match std::fs::read_to_string(path) {
        Ok(source) => {
            let tree = omega_rst::parse(&source);
            for node in tree.descendants() {
                if let Some(table) = omega_rst::table::structure(&node) {
                    outln!("{}", table_json(&table));
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            note!("omega: {path}: {error}");
            ExitCode::from(2)
        }
    }
}

fn inlines(args: &[String]) -> ExitCode {
    let [path] = args else {
        return usage_error(Some("inlines takes FILE.rst"));
    };
    match std::fs::read_to_string(path) {
        Ok(source) => {
            for entry in omega_rst::inline_outline(&omega_rst::parse(&source)) {
                outln!(
                    "{} {} {} {}",
                    entry.block,
                    entry.depth,
                    entry.kind,
                    json_string(&entry.raw)
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            note!("omega: {path}: {error}");
            ExitCode::from(2)
        }
    }
}

fn table_json(table: &omega_rst::table::Table) -> String {
    let cell = |cell: &Option<omega_rst::table::Cell>| match cell {
        None => "null".to_owned(),
        Some(c) => {
            let text: Vec<String> = c.text.iter().map(|t| json_string(t)).collect();
            format!(
                "[{}, {}, {}, [{}]]",
                c.more_rows,
                c.more_cols,
                c.line,
                text.join(", ")
            )
        }
    };
    let rows = |rows: &[Vec<Option<omega_rst::table::Cell>>]| {
        let rows: Vec<String> = rows
            .iter()
            .map(|r| format!("[{}]", r.iter().map(cell).collect::<Vec<_>>().join(", ")))
            .collect();
        format!("[{}]", rows.join(", "))
    };
    let columns: Vec<String> = table.columns.iter().map(usize::to_string).collect();
    format!(
        "{{\"columns\": [{}], \"head\": {}, \"body\": {}}}",
        columns.join(", "),
        rows(&table.head),
        rows(&table.body)
    )
}

/// A JSON string literal.
fn json_string(text: &str) -> String {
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

/// Say where an AsciiDoc document's text stops being read because of a
/// two-line heading, which `omega-adoc` doesn't read until its parser fork
/// lands: from there on `sem` shows one opaque node, not a wrong structure.
fn unread_two_line_heading(path: &str, tree: &omega_core::Tree, source: &str) {
    let unread = tree.preorder().into_iter().find(|&n| {
        matches!(&tree.node(n).kind, omega_core::Kind::Opaque { format: "adoc", kind }
            if kind == omega_adoc::TWO_LINE_HEADING)
    });
    if let Some(node) = unread {
        let at = tree.node(node).extent().start;
        let line = source[..at].matches('\n').count() + 1;
        note!(
            "omega: {path}:{line}: a two-line heading: from here on the text is one opaque node, because the parser did not read it as a heading"
        );
    }
}

/// Every command but `roundtrip`, `tree`, `sem` and `view` refuses an AsciiDoc
/// file until its stage reaches that command (README, "AsciiDoc in a view").
fn asciidoc_not_yet(command: &str) -> ExitCode {
    note!(
        "omega: {command} doesn't read AsciiDoc yet (these do: `omega view --as md|rst FILE.adoc`, `omega sem FILE.adoc`, `omega tree FILE.adoc` and `omega roundtrip adoc`)"
    );
    ExitCode::from(2)
}

fn usage_error(message: Option<&str>) -> ExitCode {
    if let Some(message) = message {
        note!("omega: {message}");
    }
    note!("{USAGE}");
    ExitCode::from(2)
}
