//! `omega`: thin command-line front end. Subcommands (`roundtrip`, `embed`,
//! `project`) arrive with the round-trip harness.

fn main() {
    println!("omega {}", env!("CARGO_PKG_VERSION"));
}
