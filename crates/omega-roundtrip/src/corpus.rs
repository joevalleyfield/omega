//! Finding the documents to round-trip.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A markup format the harness knows how to classify.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    Markdown,
    Rst,
    AsciiDoc,
}

impl Format {
    /// Classify a path by extension: `.md`, `.rst` or `.adoc`.
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "md" => Some(Self::Markdown),
            "rst" => Some(Self::Rst),
            "adoc" => Some(Self::AsciiDoc),
            _ => None,
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Markdown => "md",
            Self::Rst => "rst",
            Self::AsciiDoc => "adoc",
        })
    }
}

/// A directory, relative to the repository root, that documents come from.
#[derive(Debug, Clone, Copy)]
pub struct Source {
    pub dir: &'static str,
    pub recursive: bool,
}

/// The assembled corpus (see `corpus/SOURCES.md`). Stable: files here are
/// never edited.
pub const CORPUS: &[Source] = &[Source {
    dir: "corpus",
    recursive: true,
}];

/// This project's own Markdown, read in place. Changes as the project does.
pub const DOGFOOD: &[Source] = &[
    Source {
        dir: ".",
        recursive: false,
    },
    Source {
        dir: "docs",
        recursive: true,
    },
    Source {
        dir: "tasks",
        recursive: true,
    },
];

/// Corpus plus dogfood.
pub const ALL: &[Source] = &[CORPUS[0], DOGFOOD[0], DOGFOOD[1], DOGFOOD[2]];

/// One document to round-trip, with its path relative to the root.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Document {
    pub path: PathBuf,
    pub format: Format,
}

/// Find every `.md`, `.rst` and `.adoc` file under `sources`, relative to `root`,
/// sorted by path. Missing source directories are skipped; hidden entries
/// are ignored.
///
/// # Errors
///
/// Returns an I/O error if an existing directory can't be read.
pub fn discover(root: &Path, sources: &[Source]) -> io::Result<Vec<Document>> {
    let mut documents = Vec::new();
    for source in sources {
        let dir = root.join(source.dir);
        if dir.is_dir() {
            walk(root, &dir, source.recursive, &mut documents)?;
        }
    }
    documents.sort();
    documents.dedup();
    Ok(documents)
}

fn walk(root: &Path, dir: &Path, recursive: bool, out: &mut Vec<Document>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with('.'))
        {
            continue;
        }
        if path.is_dir() {
            if recursive {
                walk(root, &path, recursive, out)?;
            }
        } else if let Some(format) = Format::from_path(&path) {
            let relative = path.strip_prefix(root).unwrap_or(&path);
            let relative = relative.strip_prefix(".").unwrap_or(relative);
            out.push(Document {
                path: relative.to_path_buf(),
                format,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_by_extension() {
        assert_eq!(
            Format::from_path(Path::new("a/b.md")),
            Some(Format::Markdown)
        );
        assert_eq!(Format::from_path(Path::new("b.rst")), Some(Format::Rst));
        assert_eq!(
            Format::from_path(Path::new("c.adoc")),
            Some(Format::AsciiDoc)
        );
        assert_eq!(Format::from_path(Path::new("b.txt")), None);
        assert_eq!(Format::from_path(Path::new("Makefile")), None);
    }
}
