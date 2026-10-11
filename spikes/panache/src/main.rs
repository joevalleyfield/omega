//! Spike: does panache-parser's CST print back byte-for-byte?
//!
//! Runs each Markdown flavor over the corpus and dogfood files through the
//! shared harness. Usage: `cargo run -p spike-panache [-- -v]` from the repo
//! root.

use std::path::Path;
use std::process::ExitCode;

use omega_roundtrip::{ALL, Format, RoundTrip, discover, run};
use panache_parser::{Flavor, ParserOptions, parse};

struct Panache {
    name: String,
    flavor: Flavor,
}

impl RoundTrip for Panache {
    fn name(&self) -> &str {
        &self.name
    }

    fn handles(&self, format: Format) -> bool {
        format == Format::Markdown
    }

    fn round_trip(&self, source: &str, _format: Format) -> Result<String, String> {
        let tree = parse(source, Some(ParserOptions::for_flavor(self.flavor)));
        Ok(tree.to_string())
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    // `--tree FILE [flavor]`: dump the CST, to inspect structure and trivia.
    if let Some(i) = args.iter().position(|a| a == "--tree") {
        let Some(path) = args.get(i + 1) else {
            eprintln!("--tree needs a file");
            return ExitCode::from(2);
        };
        let flavor = match args.get(i + 2).map(String::as_str) {
            Some("gfm") => Flavor::Gfm,
            Some("pandoc") => Flavor::Pandoc,
            _ => Flavor::CommonMark,
        };
        let source = std::fs::read_to_string(path).expect("readable UTF-8 file");
        println!(
            "{:#?}",
            parse(&source, Some(ParserOptions::for_flavor(flavor)))
        );
        return ExitCode::SUCCESS;
    }
    let verbose = args.iter().any(|a| a == "-v");
    let root = Path::new(".");
    let docs = match discover(root, ALL) {
        Ok(docs) => docs,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let mut clean = true;
    for (name, flavor) in [
        ("panache:commonmark", Flavor::CommonMark),
        ("panache:gfm", Flavor::Gfm),
        ("panache:pandoc", Flavor::Pandoc),
    ] {
        let adapter = Panache {
            name: name.to_owned(),
            flavor,
        };
        match run(&adapter, root, &docs) {
            Ok(report) => {
                print!("{}", report.render(verbose));
                clean &= report.is_clean();
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        }
    }
    if clean {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
