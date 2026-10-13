//! Law L3 for unedited documents: a document read into Ω, viewed in another
//! format and read back means the same thing (README, "Reading L3: views are
//! references"). Run over every corpus and dogfood document, both directions.

use std::path::{Path, PathBuf};

use omega_core::{Embed, Kind, Project};
use omega_md::{CommonMark, Panache};
use omega_roundtrip::{ALL, Format, discover};
use omega_rst::{Rst, RstProjector};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

type Semantic = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

/// One trip: (meaning before, meaning after, the projected text).
fn trip(
    source: &str,
    from: &dyn Embed,
    view: &dyn Project,
    back: &dyn Embed,
) -> (Semantic, Semantic, String) {
    let tree = from.embed(source);
    let projected = view.project(&tree, source);
    let again = back.embed(&projected);
    (tree.semantic(source), again.semantic(&projected), projected)
}

fn documents(format: Format) -> Vec<(PathBuf, String)> {
    discover(&root(), ALL)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == format)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path, text)
        })
        .collect()
}

#[test]
#[ignore = "survey: prints every document's first difference"]
fn survey() {
    for (label, format) in [("md→rst→md", Format::Markdown), ("rst→md→rst", Format::Rst)] {
        let mut same = 0;
        let docs = documents(format);
        for (path, text) in &docs {
            let (a, b, _) = match format {
                Format::Markdown => trip(text, &Panache::default(), &RstProjector, &Rst),
                _ => trip(text, &Rst, &CommonMark, &Panache::default()),
            };
            if a == b {
                same += 1;
                continue;
            }
            let at = a
                .iter()
                .zip(&b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()));
            println!(
                "{label} {}: node {at}\n  before {:?}\n  after  {:?}",
                path.display(),
                a.get(at),
                b.get(at)
            );
        }
        println!(
            "{label}: {same}/{} documents keep their meaning",
            docs.len()
        );
    }
}
