//! How a Markdown document spells the choices of the spelling inventory
//! (README, "Spelling inventory").

use omega_core::{Choice, Inventory, Kind, Site, Tree, item_marker, ordered_delimiter};

const ORDER: &[&str] = &[
    "heading form",
    "ATX closing hashes",
    "bullet",
    "ordered delimiter",
    "emphasis marker",
    "strong marker",
    "code block form",
    "thematic break",
    "hard break",
];

/// The spelling inventory of `tree`, which [`crate::Panache`] made from
/// `source`.
pub fn spellings(tree: &Tree, source: &str) -> Inventory {
    omega_core::inventory(tree, source, ORDER, read)
}

fn read(site: &Site) -> Vec<(Choice, Option<String>)> {
    let plain =
        |name, value: Option<&str>| vec![(Choice { name, at: None }, value.map(str::to_owned))];
    let starting = |marks: [&'static str; 2]| marks.into_iter().find(|m| site.text.starts_with(m));
    match site.kind {
        Kind::Title => heading(site),
        Kind::ListItem if site.parent == Some(&Kind::BulletList) => {
            let marker = item_marker(site.text);
            let known = matches!(marker, "-" | "+" | "*");
            vec![(
                Choice {
                    name: "bullet",
                    at: Some(("depth", site.bullet_depth)),
                },
                known.then(|| marker.to_owned()),
            )]
        }
        Kind::ListItem => plain(
            "ordered delimiter",
            ordered_delimiter(item_marker(site.text)),
        ),
        Kind::Emphasis => plain("emphasis marker", starting(["*", "_"])),
        Kind::Strong => plain("strong marker", starting(["**", "__"])),
        Kind::CodeBlock => {
            let text = site.text.trim_start();
            let form = if text.starts_with("```") {
                "backtick fence"
            } else if text.starts_with("~~~") {
                "tilde fence"
            } else {
                // Markdown's only other code block.
                "indented"
            };
            plain("code block form", Some(form))
        }
        Kind::ThematicBreak => plain("thematic break", site.text.lines().next().map(str::trim)),
        Kind::HardBreak => plain(
            "hard break",
            if site.text.starts_with('\\') {
                Some("backslash")
            } else {
                site.text.starts_with(' ').then_some("spaces")
            },
        ),
        _ => Vec::new(),
    }
}

/// A title's heading form and, for ATX, whether it has closing hashes.
fn heading(site: &Site) -> Vec<(Choice, Option<String>)> {
    let form = |value: Option<&str>| {
        (
            Choice {
                name: "heading form",
                at: Some(("level", site.section_level)),
            },
            value.map(str::to_owned),
        )
    };
    let lines: Vec<&str> = site.text.trim_end().lines().map(str::trim).collect();
    let first = lines.first().copied().unwrap_or("");
    let after = first.trim_start_matches('#');
    let hashes = first.len() - after.len();
    if (1..=6).contains(&hashes) && (after.is_empty() || after.starts_with([' ', '\t'])) {
        // Attributes may follow the closing hashes: `## T ## {#id}`.
        let line = match after.rfind('{') {
            Some(open) if after.ends_with('}') => after[..open].trim_end(),
            _ => after,
        };
        // Closing hashes are a run at the end with a space before it.
        let before = line.trim_end_matches('#');
        let closed = before.len() < line.len() && before.ends_with([' ', '\t']);
        return vec![
            form(Some("ATX")),
            (
                Choice {
                    name: "ATX closing hashes",
                    at: None,
                },
                Some(if closed { "yes" } else { "no" }.to_owned()),
            ),
        ];
    }
    let setext = lines.len() >= 2
        && lines.last().is_some_and(|rule| {
            !rule.is_empty() && (rule.chars().all(|c| c == '=') || rule.chars().all(|c| c == '-'))
        });
    vec![form(setext.then_some("setext"))]
}
