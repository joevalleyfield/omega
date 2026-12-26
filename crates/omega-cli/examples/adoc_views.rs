//! How AsciiDoc documents come through their Markdown and rST views (README,
//! "AsciiDoc in a view"): for every `.adoc` file under the directories given,
//! whether each view, read back by its own front end, means what the document
//! means, and where the first difference is if not.
//!
//! ```text
//! cargo run --release -p omega-cli --example adoc_views -- DIR... [-v]
//! ```
//!
//! `-v` lists each file that differs with the first row on either side.

use std::path::{Path, PathBuf};

use omega_adoc::Adoc;
use omega_core::{Embed, Kind, Project, Session};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};

type Row = (usize, Kind, std::collections::BTreeMap<String, String>);
/// A view: its name, its projector, and what its own front end reads.
type View<'a> = (&'a str, &'a dyn Project, Box<dyn Fn(&str) -> Vec<Row>>);

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "adoc") {
            out.push(path);
        }
    }
}

fn row(row: Option<&Row>) -> String {
    row.map_or("(nothing)".to_owned(), |(depth, kind, attrs)| {
        let mut text = format!("{depth} {kind:?} {attrs:?}");
        if let Some((at, _)) = text.char_indices().nth(400) {
            text.truncate(at);
        }
        text
    })
}

fn main() {
    let (flags, dirs): (Vec<String>, Vec<String>) =
        std::env::args().skip(1).partition(|a| a.starts_with('-'));
    let verbose = flags.iter().any(|f| f == "-v");
    let mut paths = Vec::new();
    for dir in &dirs {
        files(Path::new(dir), &mut paths);
    }
    paths.sort();
    let views: [View; 4] = [
        (
            "md (commonmark)",
            &CommonMark,
            Box::new(|t| Panache::new(Flavor::CommonMark).embed(t).semantic(t)),
        ),
        (
            "md (gfm)",
            &Gfm,
            Box::new(|t| Panache::new(Flavor::Gfm).embed(t).semantic(t)),
        ),
        (
            "md (pandoc)",
            &Pandoc,
            Box::new(|t| Panache::new(Flavor::Pandoc).embed(t).semantic(t)),
        ),
        ("rst", &RstProjector, Box::new(|t| Rst.embed(t).semantic(t))),
    ];
    for (name, writer, read) in &views {
        let (mut same, mut all) = (0, 0);
        for path in &paths {
            let Ok(source) = std::fs::read_to_string(path) else {
                continue;
            };
            all += 1;
            let session = Session::open(Adoc, source);
            let meant = session.tree().semantic(session.flush());
            let means = read(&session.view(*writer));
            if meant == means {
                same += 1;
            } else if verbose {
                let at = meant
                    .iter()
                    .zip(&means)
                    .position(|(a, b)| a != b)
                    .unwrap_or(meant.len().min(means.len()));
                println!("{name}: {}", path.display());
                println!("  document: {}", row(meant.get(at)));
                println!("  view:     {}", row(means.get(at)));
            }
        }
        println!("{name}: {same}/{all} views mean what the document means");
    }
}
