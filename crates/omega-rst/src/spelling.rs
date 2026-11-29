//! How an rST document spells the choices of the spelling inventory
//! (README, "Spelling inventory").

use omega_core::{Choice, Inventory, Kind, Site, Tree, item_marker, ordered_delimiter};

const ORDER: &[&str] = &[
    "section adornment",
    "bullet",
    "ordered delimiter",
    "transition",
];

/// The spelling inventory of `tree`, which [`crate::Rst`] made from `source`.
pub fn spellings(tree: &Tree, source: &str) -> Inventory {
    omega_core::inventory(tree, source, ORDER, read)
}

fn read(site: &Site) -> Vec<(Choice, Option<String>)> {
    let (name, at, value) = match site.kind {
        Kind::Title => (
            "section adornment",
            Some(("level", site.section_level)),
            adornment(site.text),
        ),
        Kind::ListItem if site.parent == Some(&Kind::BulletList) => {
            let marker = item_marker(site.text);
            let known = matches!(marker, "-" | "+" | "*" | "•" | "‣" | "⁃");
            (
                "bullet",
                Some(("depth", site.bullet_depth)),
                known.then(|| marker.to_owned()),
            )
        }
        Kind::ListItem => (
            "ordered delimiter",
            None,
            ordered_delimiter(item_marker(site.text)).map(str::to_owned),
        ),
        Kind::ThematicBreak => (
            "transition",
            None,
            site.text.lines().next().map(|line| line.trim().to_owned()),
        ),
        _ => return Vec::new(),
    };
    vec![(Choice { name, at }, value)]
}

/// The underline character of a title, and whether the same line is over it.
fn adornment(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.trim_end().lines().map(str::trim_end).collect();
    let [.., _, under] = lines.as_slice() else {
        return None;
    };
    let mark = under.chars().next()?;
    if !mark.is_ascii_punctuation() || !under.chars().all(|c| c == mark) {
        return None;
    }
    let over = lines.len() >= 3 && lines[lines.len() - 3] == *under;
    Some(if over {
        format!("{mark} with overline")
    } else {
        mark.to_string()
    })
}
