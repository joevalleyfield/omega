//! Which documents have no residual under the built-in styles, and why
//! (README, "The residual"). It reads every `.md` and `.rst` file under the
//! directories given and changes nothing:
//!
//! ```text
//! cargo run --release -p omega-cli --example residual_sweep -- [-v] DIR...
//! ```
//!
//! Refusals are counted by reason, with the text quoted in a reason left out.
//! `-v` also prints each refused file with the reason and its source line.
//! That output quotes the files, so treat it as the files are treated.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use omega_style::{Config, Store};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let name = entry.file_name();
            if !matches!(name.to_str(), Some("target" | ".git" | ".jj")) {
                files(&path, out);
            }
        } else if kind.is_file()
            && matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("md" | "rst")
            )
        {
            out.push(path);
        }
    }
}

enum Outcome {
    Exact {
        entries: usize,
    },
    /// The residual did not give the text back: a bug.
    Differs,
    Refused {
        line: usize,
        reason: String,
    },
}

fn read(rst: bool, source: &str, style: &Config) -> Outcome {
    macro_rules! with {
        ($front:ident) => {{
            use $front::residual;
            match residual::residual(source, style) {
                Ok(r) => match residual::write(&r.meaning, style, &r.residual) {
                    Ok(back) if back == source => Outcome::Exact {
                        entries: r.entries.len(),
                    },
                    _ => Outcome::Differs,
                },
                Err(why) => Outcome::Refused {
                    line: why.line,
                    reason: why.reason,
                },
            }
        }};
    }
    if rst {
        with!(omega_rst)
    } else {
        with!(omega_md)
    }
}

/// A reason with the quoted text left out, so that alike refusals count
/// together and the summary quotes no document.
fn kind_of(reason: &str) -> String {
    match reason.find('"') {
        Some(at) => format!("{}\"..\"", &reason[..at]),
        None => reason.to_owned(),
    }
}

fn main() {
    let mut verbose = false;
    let mut found = Vec::new();
    for arg in std::env::args().skip(1) {
        if arg == "-v" {
            verbose = true;
        } else {
            files(Path::new(&arg), &mut found);
        }
    }
    found.sort();
    let store = Store::new(None, None);
    let style = |name: &str| {
        store
            .resolve(name)
            .expect("a built-in style resolves")
            .config
    };
    let (md, rst) = (style("community-commonmark"), style("community-rst"));
    let (mut exact, mut entries, mut not_text, mut differ) = (0, 0, 0, 0);
    let mut refused: BTreeMap<(bool, String), usize> = BTreeMap::new();
    for path in &found {
        let Ok(source) = std::fs::read_to_string(path) else {
            not_text += 1;
            continue;
        };
        let is_rst = path.extension().is_some_and(|e| e == "rst");
        let style = if is_rst { &rst } else { &md };
        match read(is_rst, &source, style) {
            Outcome::Exact { entries: n } => {
                exact += 1;
                entries += n;
            }
            Outcome::Differs => {
                differ += 1;
                println!("DIFFERS {}", path.display());
            }
            Outcome::Refused { line, reason } => {
                if verbose {
                    let text = source.split('\n').nth(line.saturating_sub(1));
                    println!(
                        "{}:{line}: {reason}\n    {:?}",
                        path.display(),
                        text.unwrap_or_default()
                    );
                }
                *refused.entry((is_rst, kind_of(&reason))).or_default() += 1;
            }
        }
    }
    let total: usize = refused.values().sum();
    println!(
        "{} files: {exact} given back ({entries} entries), {total} refused, \
         {differ} not given back, {not_text} not UTF-8",
        found.len()
    );
    let mut by_count: Vec<_> = refused.into_iter().collect();
    by_count.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for ((is_rst, reason), n) in by_count {
        println!("{n:5}  {}  {reason}", if is_rst { "rst" } else { "md " });
    }
}
