//! The project file, `.omega/config.toml`: which style the project chooses
//! for which files (README, "Choosing a style for a project's files").

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use omega_core::Canon;

use crate::config::{Config, Format, Value};
use crate::nameable::unnameable;
use crate::store::Store;

/// The user's own style directory: `omega/styles/` of `$XDG_CONFIG_HOME`, or
/// else of `~/.config`.
pub fn user_styles() -> Option<PathBuf> {
    let set = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    set("XDG_CONFIG_HOME")
        .or_else(|| set("HOME").map(|home| home.join(".config")))
        .map(|config| config.join("omega").join("styles"))
}

/// A style the project chose for a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    /// The selector as the project file writes it.
    pub name: String,
    pub config: Config,
    /// The project file, and the pattern in it that matched.
    pub file: PathBuf,
    pub pattern: String,
}

/// The nearest project file: `.omega/config.toml` of the closest directory,
/// from the document's own upwards, that has one.
pub fn project_file(document: &Path) -> Option<PathBuf> {
    real(document)
        .ancestors()
        .skip(1)
        .map(|dir| dir.join(".omega").join("config.toml"))
        .find(|file| !matches!(file.try_exists(), Ok(false)))
}

/// The document as the project sees it: the file a write reaches, so a
/// symbolic link is followed.
fn real(document: &Path) -> PathBuf {
    fs::canonicalize(document)
        .or_else(|_| std::path::absolute(document))
        .unwrap_or_else(|_| document.to_owned())
}

/// The style the project chooses for `document`, a file of `format`, or
/// `None` where there is no project file or it chooses none. `user` is the
/// user's style directory.
///
/// # Errors
///
/// In words, if the project file can't be read or holds anything Ω doesn't
/// understand, if a selector in it doesn't resolve to a style that can be
/// named, or if the chosen style is for another format. Every entry is
/// checked, not only the one that matches.
pub fn chosen(
    document: &Path,
    format: Format,
    user: Option<PathBuf>,
) -> Result<Option<Chosen>, String> {
    let Some(file) = project_file(document) else {
        return Ok(None);
    };
    let at = file.display().to_string();
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{at}: can't be read: {error}")),
    };
    let entries = entries(&text).map_err(|why| format!("{at}: {why}"))?;
    let beside = file.parent().map(Path::to_owned).unwrap_or_default();
    let root = beside.parent().map(Path::to_owned).unwrap_or_default();
    let store = Store::new(Some(beside.join("styles")), user);
    let document = real(document);
    let relative = relative(&document, &root);

    let mut chosen = None;
    for (pattern, selector) in entries {
        let found = match selector.as_str() {
            "auto" => None,
            _ => {
                let resolved = store
                    .resolve(&selector)
                    .map_err(|why| format!("{at}: style for \"{pattern}\": {why}"))?;
                let reasons = unnameable(&resolved.config);
                if !reasons.is_empty() {
                    return Err(format!(
                        "{at}: style for \"{pattern}\": `{selector}` can't be used to write: {}",
                        reasons.join("; ")
                    ));
                }
                Some(resolved.config)
            }
        };
        // The last entry that matches decides.
        if matches(&pattern, &relative) {
            chosen = found.map(|config| Chosen {
                name: selector,
                config,
                file: file.clone(),
                pattern,
            });
        }
    }
    if let Some(chosen) = &chosen
        && chosen.config.format() != format
    {
        let kind = |format| match format {
            Format::Markdown => "Markdown",
            Format::Rst => "rST",
        };
        return Err(format!(
            "{at}: \"{}\" gives {relative} the style `{}`, which is a style for {} and not for {}",
            chosen.pattern,
            chosen.name,
            kind(chosen.config.format()),
            kind(format),
        ));
    }
    Ok(chosen)
}

/// `document` below `root`, with `/` between its parts.
fn relative(document: &Path, root: &Path) -> String {
    document
        .strip_prefix(root)
        .unwrap_or(document)
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The pattern and selector of each entry, in order.
fn entries(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| format!("not TOML: {}", e.to_string().trim()))?;
    let files = table.remove("files");
    if let Some(key) = table.keys().next() {
        return Err(format!(
            "unknown key `{key}`; the only one is `files`, written [[files]]"
        ));
    }
    let files = match files {
        None => return Ok(Vec::new()),
        Some(toml::Value::Array(files)) => files,
        Some(_) => return Err("`files` is a list of entries, written [[files]]".to_owned()),
    };
    files
        .into_iter()
        .enumerate()
        .map(|(at, entry)| {
            let number = at + 1;
            let toml::Value::Table(mut entry) = entry else {
                return Err("`files` is a list of entries, written [[files]]".to_owned());
            };
            // Before the missing keys: a misspelt one is both.
            let unknown: Vec<String> = entry
                .keys()
                .filter(|key| !["match", "style"].contains(&key.as_str()))
                .map(|key| format!("`{key}`"))
                .collect();
            if !unknown.is_empty() {
                return Err(format!(
                    "entry {number}: unknown key {}; an entry has `match` and `style`",
                    unknown.join(", ")
                ));
            }
            let mut take = |key: &str| match entry.remove(key) {
                Some(toml::Value::String(value)) if !value.is_empty() => Ok(value),
                Some(_) => Err(format!("entry {number}: `{key}` is a non-empty string")),
                None => Err(format!("entry {number}: `{key}` is missing")),
            };
            let pattern = take("match")?;
            let selector = take("style")?;
            if let Some(c) = pattern.chars().find(|c| "[]{}\\".contains(*c)) {
                return Err(format!(
                    "entry {number}: `{c}` in the pattern \"{pattern}\": only `*`, `**` and `?` \
                     stand for other characters"
                ));
            }
            Ok((pattern, selector))
        })
        .collect()
}

/// Whether `pattern` matches `path`, a relative path written with `/`. `?` is
/// one character and `*` any run of them, neither of them a `/`; `**` is any
/// run at all, and `**/` also no directory. A pattern without a `/` is for a
/// file's name in any directory; one with a `/` starts at the project's root.
fn matches(pattern: &str, path: &str) -> bool {
    let anywhere = if pattern.contains('/') { "" } else { "**/" };
    let pattern: Vec<char> = anywhere
        .chars()
        .chain(pattern.strip_prefix('/').unwrap_or(pattern).chars())
        .collect();
    let path: Vec<char> = path.chars().collect();
    // Which prefixes of the path the pattern read so far can have matched.
    let mut reached = vec![false; path.len() + 1];
    reached[0] = true;
    let mut at = 0;
    while at < pattern.len() {
        let mut next = vec![false; path.len() + 1];
        if pattern[at..].starts_with(&['*', '*', '/']) {
            at += 3;
            // Nothing, or anything that ends in `/`.
            let mut any = false;
            for i in 0..=path.len() {
                next[i] = reached[i] || (any && path[i - 1] == '/');
                any |= reached[i];
            }
        } else if pattern[at..].starts_with(&['*', '*']) {
            at += 2;
            let mut any = false;
            for i in 0..=path.len() {
                any |= reached[i];
                next[i] = any;
            }
        } else if pattern[at] == '*' {
            at += 1;
            for i in 0..=path.len() {
                next[i] = reached[i] || (i > 0 && next[i - 1] && path[i - 1] != '/');
            }
        } else {
            let wanted = pattern[at];
            at += 1;
            for i in 1..=path.len() {
                let c = path[i - 1];
                let fits = if wanted == '?' { c != '/' } else { c == wanted };
                next[i] = reached[i - 1] && fits;
            }
        }
        reached = next;
    }
    reached[path.len()]
}

/// What `config` fixes, as writes consult it (README, "Writes follow a chosen
/// style").
pub fn canon(name: &str, config: &Config) -> Canon {
    let string = |key: &str| match config.fixed(key) {
        Some(Value::String(value)) => Some(value.clone()),
        _ => None,
    };
    let bullet = |key: &str| string(key).and_then(|value| value.chars().next());
    let adornments = match config.fixed("section-adornment") {
        Some(Value::Array(levels)) => levels
            .iter()
            .map_while(|level| {
                let Value::Table(level) = level else {
                    return None;
                };
                let (Some(Value::String(mark)), Some(Value::Bool(overline))) =
                    (level.get("char"), level.get("overline"))
                else {
                    return None;
                };
                Some((*overline, mark.chars().next()?))
            })
            .collect(),
        _ => Vec::new(),
    };
    // Choices a write through a view may spell and doesn't yet take from the
    // style, by their spelling inventory names and values.
    let transition = match config.format() {
        Format::Markdown => ("thematic-break", "thematic break"),
        Format::Rst => ("transition", "transition"),
    };
    let unapplied = [
        ("emphasis-marker", "emphasis marker"),
        ("strong-marker", "strong marker"),
        ("code-block-form", "code block form"),
        transition,
        ("hard-break", "hard break"),
    ]
    .into_iter()
    .filter_map(|(key, choice)| {
        let value = string(key)?;
        // The inventory writes a fence's kind as two words.
        let value = match key {
            "code-block-form" => value.replace('-', " "),
            _ => value,
        };
        Some((choice, value))
    })
    .collect();
    Canon {
        name: name.to_owned(),
        heading_form: string("heading-form"),
        atx_closing_hashes: match config.fixed("atx-closing-hashes") {
            Some(Value::Bool(closed)) => Some(*closed),
            _ => None,
        },
        adornments,
        bullet: bullet("bullet"),
        adjacent_bullet: bullet("adjacent-bullet"),
        ordered_delimiter: string("ordered-delimiter"),
        adjacent_ordered_delimiter: string("adjacent-ordered-delimiter"),
        spaces_after_list_marker: match config.fixed("spaces-after-list-marker") {
            Some(Value::Integer(n)) => usize::try_from(*n).ok(),
            _ => None,
        },
        unapplied,
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn patterns_match_as_the_readme_says() {
        for (pattern, path, expected) in [
            ("*.md", "a.md", true),
            ("*.md", "docs/deep/a.md", true),
            ("*.md", "a.rst", false),
            ("a?.md", "ab.md", true),
            ("a?.md", "a/.md", false),
            ("docs/*.md", "docs/a.md", true),
            ("docs/*.md", "docs/deep/a.md", false),
            ("docs/*.md", "other/docs/a.md", false),
            ("/a.md", "a.md", true),
            ("/a.md", "docs/a.md", false),
            ("docs/**/*.md", "docs/a.md", true),
            ("docs/**/*.md", "docs/x/y/a.md", true),
            ("docs/**/*.md", "docsx/a.md", false),
            ("docs/**", "docs/x/y.rst", true),
            ("**/notes/*", "notes/a.md", true),
            ("**/notes/*", "x/notes/a.md", true),
            ("**/notes/*", "xnotes/a.md", false),
            ("é*.md", "été.md", true),
        ] {
            assert_eq!(matches(pattern, path), expected, "{pattern} on {path}");
        }
    }
}
