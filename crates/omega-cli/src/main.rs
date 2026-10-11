//! `omega`: thin command-line front end.

use std::path::PathBuf;
use std::process::ExitCode;

use omega_roundtrip::adapters::{Exec, Identity, Lossy};
use omega_roundtrip::{ALL, CORPUS, DOGFOOD, RoundTrip, discover, run};

const USAGE: &str = "\
usage: omega roundtrip [--root DIR] [--only corpus|dogfood] [-v] ADAPTER
       omega --version

ADAPTER:
  identity              returns input unchanged (everything must pass)
  lossy                 normalizes line endings and whitespace (must fail on adversarial files)
  exec -- PROGRAM ARGS  runs PROGRAM as a stdin -> stdout filter

Exit status: 0 if every attempted document round-trips exactly, 1 if not,
2 on usage or I/O errors.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("roundtrip") => roundtrip(&args[1..]),
        Some("--version") => {
            println!("omega {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => usage_error(None),
    }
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
            eprintln!("omega: {error}");
            return ExitCode::from(2);
        }
    };
    if report.results.is_empty() {
        eprintln!(
            "omega: no .md or .rst documents found under {}",
            root.display()
        );
        return ExitCode::from(2);
    }
    print!("{}", report.render(verbose));
    if report.is_clean() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn usage_error(message: Option<&str>) -> ExitCode {
    if let Some(message) = message {
        eprintln!("omega: {message}");
    }
    eprintln!("{USAGE}");
    ExitCode::from(2)
}
