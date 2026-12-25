//! `merge3`, `save-view --base` and `merge-driver`: two edits of one document
//! put together (README, "Merging two edits of one document").

use std::path::Path;
use std::process::{Command, ExitCode};

use omega_core::{Canon, Markers, Merged, Project, Session, Unmerged, Via};
use omega_md::{Flavor, Panache};
use omega_roundtrip::Format;
use omega_rst::{Rst, RstProjector};

use crate::{
    asciidoc_not_yet, canon_for, emit, finish, read_source, shifted_note, style_notes, usage_error,
};

/// A text and the format it is in.
struct Text {
    text: String,
    format: Format,
}

/// Why there is no merged text.
enum Failed {
    Conflicts(Box<Unmerged>),
    /// THEIRS, in the other format, can't be brought into OURS's.
    Across(String),
}

fn projector(flavor: Flavor) -> &'static dyn Project {
    match flavor {
        Flavor::CommonMark => &omega_md::CommonMark,
        Flavor::Gfm => &omega_md::Gfm,
        Flavor::Pandoc => &omega_md::Pandoc,
    }
}

/// Merge in OURS's format, which `front` reads and `native` writes; `via` is
/// the other format's.
fn merge_in<E: omega_core::Embed + Clone>(
    front: &E,
    native: &dyn Project,
    via: Via<'_>,
    [base, ours, theirs]: [&Text; 3],
    canon: Canon,
) -> Result<(Merged, Vec<String>), Failed> {
    let base = if base.format == ours.format {
        base.text.clone()
    } else {
        let tree = via.reader.embed(&base.text);
        native.project(&tree, &base.text)
    };
    let mut notes = Vec::new();
    let theirs = if theirs.format == ours.format {
        theirs.text.clone()
    } else {
        let mut session = Session::open(front.clone(), base.clone());
        session.set_canon(canon);
        let saved = session
            .save_view(&theirs.text, via, native)
            .map_err(|error| Failed::Across(error.to_string()))?;
        notes.extend(shifted_note(&saved));
        notes.extend(style_notes(&mut session));
        session.flush().to_owned()
    };
    omega_core::merge3(front, &base, &ours.text, &theirs)
        .map(|merged| (merged, notes))
        .map_err(|unmerged| Failed::Conflicts(Box::new(unmerged)))
}

fn merge(flavor: Flavor, texts: [&Text; 3], canon: Canon) -> Result<(Merged, Vec<String>), Failed> {
    let panache = Panache::new(flavor);
    let markdown = projector(flavor);
    if texts[1].format == Format::Markdown {
        let via = Via {
            reader: &Rst,
            writer: &RstProjector,
        };
        merge_in(&panache, markdown, via, texts, canon)
    } else {
        let via = Via {
            reader: &panache,
            writer: markdown,
        };
        merge_in(&Rst, &RstProjector, via, texts, canon)
    }
}

/// What a merge did, for standard error.
fn said(merged: &Merged, base: &str, ours: &str, theirs: &str) -> Vec<String> {
    let mut notes = vec![format!(
        "merged: blocks changed by {ours}: {}, by {theirs}: {}, the same way by both: {}",
        merged.ours, merged.theirs, merged.both
    )];
    notes.extend(merged.dropped.iter().map(|line| {
        format!(
            "{base}:{line}: merge/respelling-dropped: one side changed only how this is \
             written, the other what it says; the second is kept"
        )
    }));
    notes.extend(merged.woven.iter().map(|line| {
        format!(
            "{ours}:{line}: merge/same-block: both sides changed this block, on different \
             lines of it; check that it reads well"
        )
    }));
    notes
}

fn read(from: &str) -> Result<String, String> {
    if from == "-" {
        std::io::read_to_string(std::io::stdin())
    } else {
        std::fs::read_to_string(from)
    }
    .map_err(|error| format!("omega: {from}: {error}"))
}

fn name_conflicts(path: &str, unmerged: &Unmerged) {
    for conflict in &unmerged.conflicts {
        note!("omega: {path}:{}: {conflict}", conflict.line);
    }
}

/// `save-view --base`: OURS is the file, THEIRS its edited view.
pub fn save_view_from(flavor: Flavor, base: &str, path: &str, edited: &str) -> ExitCode {
    let format = |path: &str| Format::from_path(Path::new(path));
    let other = match format(path) {
        Some(Format::Markdown) => Format::Rst,
        Some(Format::Rst) => Format::Markdown,
        Some(Format::AsciiDoc) => return asciidoc_not_yet("save-view"),
        None => return usage_error(Some("save-view needs a .md or .rst file")),
    };
    run(flavor, [base, path, edited], Some(other), false, None)
}

pub fn merge3(args: &[String]) -> ExitCode {
    let mut flavor = Flavor::default();
    let (mut markers, mut output) = (false, None);
    let mut rest = args;
    loop {
        match rest {
            [flag, tail @ ..] if flag == "--markers" => {
                markers = true;
                rest = tail;
            }
            [flag, name, tail @ ..] if flag == "--flavor" => {
                match Flavor::from_name(name) {
                    Some(f) => flavor = f,
                    None => return usage_error(Some(&format!("unknown flavor: {name}"))),
                }
                rest = tail;
            }
            [flag, file, tail @ ..] if flag == "--output" => {
                output = Some(file.as_str());
                rest = tail;
            }
            _ => break,
        }
    }
    let [base, ours, theirs] = rest else {
        return usage_error(Some(
            "merge3 takes [--flavor FLAVOR] [--markers] [--output FILE] BASE OURS THEIRS",
        ));
    };
    if crate::WRITE.load(std::sync::atomic::Ordering::SeqCst) && (markers || output.is_some()) {
        return usage_error(Some(
            "merge3 --write goes with neither --markers nor --output",
        ));
    }
    run(flavor, [base, ours, theirs], None, markers, output)
}

/// Merge the files at `paths` (BASE, OURS, THEIRS). `theirs_as` is THEIRS's
/// format where its name doesn't say.
fn run(
    flavor: Flavor,
    paths: [&str; 3],
    theirs_as: Option<Format>,
    markers: bool,
    output: Option<&str>,
) -> ExitCode {
    let [base, ours, theirs] = paths;
    let mut formats = paths.map(|path| Format::from_path(Path::new(path)));
    if theirs_as.is_some() {
        formats[2] = theirs_as;
    }
    let [Some(base_format), Some(our_format), Some(their_format)] = formats else {
        return usage_error(Some("a merge needs .md or .rst files"));
    };
    let texts = read(base).and_then(|b| Ok([b, read_source(ours)?, read(theirs)?]));
    let texts = match texts {
        Ok(texts) => texts,
        Err(problem) => {
            note!("{problem}");
            return ExitCode::from(2);
        }
    };
    let canon = match canon_for(ours, our_format) {
        Ok(canon) => canon,
        Err(exit) => return exit,
    };
    let [b, o, t] = texts;
    let [b, o, t] = [(b, base_format), (o, our_format), (t, their_format)]
        .map(|(text, format)| Text { text, format });
    let print = |text: &str, notes: &[String]| match output {
        None => finish(ours, text, notes),
        Some(file) => match std::fs::write(file, text) {
            Ok(()) => {
                for note in notes {
                    note!("omega: {note}");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                note!("omega: {file}: {error}");
                ExitCode::from(2)
            }
        },
    };
    match merge(flavor, [&b, &o, &t], canon) {
        Ok((merged, more)) => {
            let mut notes = said(&merged, base, ours, theirs);
            notes.extend(more);
            print(&merged.text, &notes)
        }
        Err(Failed::Across(problem)) => {
            note!("omega: {theirs}: not merged: {problem}");
            ExitCode::from(1)
        }
        Err(Failed::Conflicts(unmerged)) => {
            name_conflicts(ours, &unmerged);
            let marked = markers.then(|| {
                unmerged.with_markers(Markers {
                    size: 7,
                    base,
                    ours,
                    theirs,
                })
            });
            if let Some(Some(text)) = marked {
                let printed = print(&text, &[]);
                if printed != ExitCode::SUCCESS {
                    return printed;
                }
            } else {
                note!("omega: {ours}: not merged");
            }
            ExitCode::from(1)
        }
    }
}

/// `merge-driver`: what git runs as `%O %A %B %P %L`.
pub fn driver(args: &[String]) -> ExitCode {
    let ([base, ours, theirs, path], size) = match args {
        [b, o, t, p] => ([b, o, t, p], Some(7)),
        [b, o, t, p, size] => ([b, o, t, p], size.parse::<usize>().ok()),
        _ => {
            return usage_error(Some(
                "merge-driver takes BASE OURS THEIRS PATH [MARKER_SIZE]",
            ));
        }
    };
    let Some(size) = size.filter(|&size| size > 0) else {
        return usage_error(Some("merge-driver needs a marker size above 0"));
    };
    let git = || {
        let status = Command::new("git")
            .args(["merge-file", "--marker-size", &size.to_string()])
            .args(["-L", "ours", "-L", "base", "-L", "theirs", "--"])
            .args([ours, base, theirs])
            .status();
        match status.map(|s| s.code()) {
            Ok(Some(0)) => ExitCode::SUCCESS,
            // The number of conflicts; past 127, git's own failure.
            Ok(Some(1..=127)) => ExitCode::from(1),
            _ => {
                note!("omega: {path}: git merge-file failed");
                ExitCode::from(2)
            }
        }
    };
    let format = match Format::from_path(Path::new(path)) {
        Some(format @ (Format::Markdown | Format::Rst)) => format,
        _ => return git(),
    };
    let texts = read(base).and_then(|b| Ok([b, read(ours)?, read(theirs)?]));
    let Ok(texts) = texts else {
        return git();
    };
    let [b, o, t] = texts.map(|text| Text { text, format });
    let (text, exit) = match merge(Flavor::default(), [&b, &o, &t], Canon::default()) {
        Ok((merged, _)) => {
            for note in &said(&merged, "base", "ours", "theirs")[1..] {
                note!("omega: {path}: {note}");
            }
            (merged.text, ExitCode::SUCCESS)
        }
        Err(Failed::Across(_)) => return git(),
        Err(Failed::Conflicts(unmerged)) => {
            name_conflicts(path, &unmerged);
            let marked = unmerged.with_markers(Markers {
                size,
                base: "base",
                ours: "ours",
                theirs: "theirs",
            });
            let Some(text) = marked else {
                let exit = git();
                return if exit == ExitCode::SUCCESS {
                    note!("omega: {path}: git merged the lines; check how they read");
                    ExitCode::from(1)
                } else {
                    exit
                };
            };
            (text, ExitCode::from(1))
        }
    };
    if let Err(error) = std::fs::write(ours, text) {
        note!("omega: {ours}: {error}");
        return ExitCode::from(2);
    }
    exit
}
