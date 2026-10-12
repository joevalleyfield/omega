//! Print the semantic outline of an rST file in the line format that
//! `tools/rst_meaning.py` prints for docutils, to diff the two:
//! `cargo run -p omega-rst --example lines FILE.rst`.

use omega_core::{Embed, Kind};
use omega_rst::Rst;

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: lines FILE.rst");
    let source = std::fs::read_to_string(&path).expect("readable file");
    let tree = Rst.embed(&source);
    for (depth, kind, attrs) in tree.semantic(&source) {
        let kind = match kind {
            Kind::Section { level } => format!("Section:{level}"),
            Kind::Opaque { format, kind } => format!("Opaque:{format}:{kind}"),
            other => format!("{other:?}"),
        };
        let attrs: Vec<String> = attrs
            .iter()
            .map(|(k, v)| format!("{}:{}", json_string(k), json_string(v)))
            .collect();
        println!("{depth} {kind} {{{}}}", attrs.join(","));
    }
}
