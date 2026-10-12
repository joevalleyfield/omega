//! Print the rST projection of an rST file: `cargo run -p omega-rst --example
//! project FILE.rst`. It embeds the file and writes it back in the
//! projector's default spelling, to read what that spelling looks like.

use omega_core::{Embed, Project};
use omega_rst::{Rst, RstProjector};

fn main() {
    let path = std::env::args().nth(1).expect("usage: project FILE.rst");
    let source = std::fs::read_to_string(&path).expect("readable file");
    let tree = Rst.embed(&source);
    print!("{}", RstProjector.project(&tree, &source));
}
