//! The style store: directories of configs, searched project, then user, then
//! built-in. A config's name is its file name without `.toml`.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::{Config, ConfigError, Hash};

/// The configs that come with Ω: the two accepted drafts, which pass the
/// tests for a style with Ω-native rules (`crate::nameable`).
const BUILT_IN: &[(&str, &str)] = &[
    (
        "community-commonmark",
        include_str!("../../../docs/styles/drafts/community-commonmark.toml"),
    ),
    (
        "community-rst",
        include_str!("../../../docs/styles/drafts/community-rst.toml"),
    ),
];

/// Where a config was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Project,
    User,
    BuiltIn,
}

/// The directories to search. The caller says where they are.
#[derive(Debug, Clone)]
pub struct Store {
    project: Option<PathBuf>,
    user: Option<PathBuf>,
    built_in: &'static [(&'static str, &'static str)],
}

/// One name of the store, as [`Store::candidates`] lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub layer: Layer,
    /// The file it was read from, or `built-in` and its name.
    pub source: String,
    /// The config, or why the file can't be used.
    pub config: Result<Config, ConfigError>,
}

/// What a selector resolved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub name: String,
    pub layer: Layer,
    pub config: Config,
}

/// Why a selector didn't resolve.
#[derive(Debug)]
pub enum ResolveError {
    /// `auto` asks for inference and names no config.
    Auto,
    /// Neither a config name nor a `sha256:` hash.
    Malformed(String),
    /// No layer has it. `unusable` lists the configs a hash search couldn't
    /// read.
    Unknown {
        selector: String,
        unusable: Vec<(String, ConfigError)>,
    },
    /// The config the name stands for can't be used. A layer further down
    /// isn't tried, since that would change what the name means.
    Unusable { source: String, error: ConfigError },
    /// A directory or file of the store couldn't be read.
    Unreadable { path: PathBuf, error: io::Error },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Auto => f.write_str("`auto` asks for inference and names no style config"),
            Self::Malformed(s) => write!(f, "`{s}` is not a style name or a sha256 hash"),
            Self::Unknown { selector, unusable } => {
                write!(f, "unknown style `{selector}`")?;
                for (source, error) in unusable {
                    write!(f, "; unusable config {source}: {error}")?;
                }
                Ok(())
            }
            Self::Unusable { source, error } => write!(f, "unusable config {source}: {error}"),
            Self::Unreadable { path, error } => {
                write!(f, "cannot read {}: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for ResolveError {}

/// Lowercase only, so that a name means the same file on every file system.
fn is_name(s: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    s.starts_with(plain) && s.chars().all(|c| plain(c) || "._@+-".contains(c))
}

/// One config of a layer, before it is read.
struct Entry {
    name: String,
    text: Text,
}

enum Text {
    File(PathBuf),
    BuiltIn(&'static str),
}

impl Entry {
    fn source(&self) -> String {
        match &self.text {
            Text::File(path) => path.display().to_string(),
            Text::BuiltIn(_) => format!("built-in `{}`", self.name),
        }
    }

    fn read(&self) -> Result<Result<Config, ConfigError>, ResolveError> {
        match &self.text {
            Text::File(path) => match fs::read_to_string(path) {
                Ok(text) => Ok(Config::parse(&text)),
                Err(error) => Err(ResolveError::Unreadable {
                    path: path.clone(),
                    error,
                }),
            },
            Text::BuiltIn(text) => Ok(Config::parse(text)),
        }
    }
}

/// The `.toml` files of `dir` with a usable name, in name order. A directory
/// that doesn't exist is empty.
fn list(dir: &Path) -> Result<Vec<Entry>, ResolveError> {
    let unreadable = |error| ResolveError::Unreadable {
        path: dir.to_owned(),
        error,
    };
    let files = match fs::read_dir(dir) {
        Ok(files) => files,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(unreadable(e)),
    };
    let mut entries = Vec::new();
    for file in files {
        let path = file.map_err(unreadable)?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".toml"))
            .filter(|n| is_name(n));
        if let Some(name) = name {
            entries.push(Entry {
                name: name.to_owned(),
                text: Text::File(path.clone()),
            });
        }
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

impl Store {
    /// A store over a project directory and a user directory, either of which
    /// may be absent, above the built-in configs.
    pub fn new(project: Option<PathBuf>, user: Option<PathBuf>) -> Self {
        Self {
            project,
            user,
            built_in: BUILT_IN,
        }
    }

    /// Replace the built-in configs, given as name and TOML text.
    pub fn with_built_in(mut self, built_in: &'static [(&'static str, &'static str)]) -> Self {
        self.built_in = built_in;
        self
    }

    /// Every name of the store with the config it stands for: the first
    /// layer that has a name decides it, as [`Store::resolve`] does. In
    /// layer order, then by name.
    pub fn candidates(&self) -> Result<Vec<Candidate>, ResolveError> {
        let mut found: Vec<Candidate> = Vec::new();
        for layer in [Layer::Project, Layer::User, Layer::BuiltIn] {
            for entry in self.entries(layer)? {
                if found.iter().any(|c| c.name == entry.name) {
                    continue;
                }
                found.push(Candidate {
                    source: entry.source(),
                    config: entry.read()?,
                    name: entry.name,
                    layer,
                });
            }
        }
        Ok(found)
    }

    /// Find the config `selector` stands for: a name, or the `sha256:` hash
    /// that is what gets stored.
    pub fn resolve(&self, selector: &str) -> Result<Resolved, ResolveError> {
        let wanted = if selector.starts_with("sha256:") {
            match Hash::parse(selector) {
                Some(hash) => Some(hash),
                None => return Err(ResolveError::Malformed(selector.to_owned())),
            }
        } else if selector == "auto" {
            return Err(ResolveError::Auto);
        } else if !is_name(selector) {
            return Err(ResolveError::Malformed(selector.to_owned()));
        } else {
            None
        };
        let mut unusable = Vec::new();
        for layer in [Layer::Project, Layer::User, Layer::BuiltIn] {
            for entry in self.entries(layer)? {
                let found = |config| Resolved {
                    name: entry.name.clone(),
                    layer,
                    config,
                };
                match wanted {
                    None if entry.name == selector => {
                        return match entry.read()? {
                            Ok(config) => Ok(found(config)),
                            Err(error) => Err(ResolveError::Unusable {
                                source: entry.source(),
                                error,
                            }),
                        };
                    }
                    None => {}
                    Some(hash) => match entry.read()? {
                        Ok(config) if config.hash() == hash => return Ok(found(config)),
                        Ok(_) => {}
                        Err(error) => unusable.push((entry.source(), error)),
                    },
                }
            }
        }
        Err(ResolveError::Unknown {
            selector: selector.to_owned(),
            unusable,
        })
    }

    fn entries(&self, layer: Layer) -> Result<Vec<Entry>, ResolveError> {
        let dir = match layer {
            Layer::Project => &self.project,
            Layer::User => &self.user,
            Layer::BuiltIn => {
                return Ok(self
                    .built_in
                    .iter()
                    .map(|&(name, text)| Entry {
                        name: name.to_owned(),
                        text: Text::BuiltIn(text),
                    })
                    .collect());
            }
        };
        dir.as_deref().map_or_else(|| Ok(Vec::new()), list)
    }
}
