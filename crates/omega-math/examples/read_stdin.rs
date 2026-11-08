//! Reads LaTeX math sources from standard input, separated by NUL bytes, and
//! prints for each what the reader made of it: one line per source, the number
//! of diagnostics, and one line per diagnostic with its code and the text it
//! covers. Used by `tools/harvest.py math-check`.

use std::io::Read;

fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).expect("stdin");
    for (i, source) in input.split('\0').enumerate() {
        if source.is_empty() {
            continue;
        }
        // L1: the syntax tree prints back the input.
        let exact = omega_math::parse(source).to_string() == source;
        let decoded = omega_math::read(source);
        println!("S\t{i}\t{}\t{}", u8::from(exact), decoded.diags.len());
        for diag in &decoded.diags {
            let text = source.get(diag.at.clone()).unwrap_or("");
            println!("D\t{i}\t{}\t{}", diag.code, text.replace(['\n', '\t'], " "));
        }
    }
}
