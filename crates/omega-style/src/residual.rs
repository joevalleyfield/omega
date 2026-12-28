//! What a residual entry holds and why a document has none (README, "The
//! residual"). The walks that find and write residuals are in the front
//! ends (`omega-md`, `omega-rst`), since each knows its own syntax; these are
//! the types they share. Proposed: nothing stores them.

use std::fmt;

/// What the source did at a choice. Each variant is checked when it is read;
/// none holds document text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Flag(bool),
    Count(usize),
    /// One of a choice's fixed set of spellings.
    Name(&'static str),
    /// Spaces and tabs, in a Markdown line prefix also `>`, and after an
    /// empty rST comment form feeds and vertical tabs.
    Layout(String),
    /// A thematic break or a transition: a run of punctuation.
    Rule(String),
    /// A character reference, such as `&amp;`.
    Reference(String),
    /// A list item's number as written: digits (leading zeros included), or
    /// the letters or Roman numeral of an rST enumerator, or `#`.
    Number(String),
    /// One punctuation character, such as an rST section adornment's.
    Mark(char),
    /// What stands between two cells of a table, or beside them, on a line:
    /// spaces and the characters borders are made of, ` `, `|`, `+`, `-` and `=`.
    Border(String),
    /// The name of an rST directive that Ω reads, or of its option, in the
    /// letter case it is written in.
    Word(String),
}

impl Value {
    /// The bytes the value takes in the text: a measure of the residual's
    /// size that leaves out what a stored form would spend naming the place.
    pub fn size(&self) -> usize {
        match self {
            Self::Flag(_) => 1,
            Self::Count(n) => n.to_string().len(),
            Self::Name(s) => s.len(),
            Self::Layout(s)
            | Self::Rule(s)
            | Self::Reference(s)
            | Self::Number(s)
            | Self::Border(s)
            | Self::Word(s) => s.len(),
            Self::Mark(c) => c.len_utf8(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Flag(flag) => f.write_str(if *flag { "yes" } else { "no" }),
            Self::Count(n) => write!(f, "{n}"),
            Self::Name(s) => write!(f, "{s:?}"),
            Self::Layout(s)
            | Self::Rule(s)
            | Self::Reference(s)
            | Self::Number(s)
            | Self::Border(s)
            | Self::Word(s) => {
                write!(f, "{s:?}")
            }
            Self::Mark(c) => write!(f, "{c:?}"),
        }
    }
}

/// Why a document has no residual yet: the walk doesn't write something in
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncovered {
    /// The line it was found on, counted from 1.
    pub line: usize,
    pub reason: String,
}

impl fmt::Display for Uncovered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.reason)
    }
}

/// A fingerprint of some texts, in order: 64-bit FNV-1a over each text and
/// its length, in hex. It is stable across Rust versions, which the standard
/// hashers don't promise, and is what pins a front end's writing rules
/// (README, "The residual", "Pinning the rules"). It is not a security
/// measure.
pub fn fingerprint<'a>(texts: impl IntoIterator<Item = &'a str>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for text in texts {
        feed(text.as_bytes());
        feed(&(text.len() as u64).to_le_bytes());
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::fingerprint;

    #[test]
    fn a_fingerprint_depends_on_the_texts_and_where_they_divide() {
        assert_eq!(fingerprint(["ab"]), fingerprint(["ab"]));
        assert_ne!(fingerprint(["ab"]), fingerprint(["a", "b"]));
        assert_ne!(fingerprint(["ab"]), fingerprint(["ba"]));
        assert_eq!(fingerprint([]), "cbf29ce484222325");
    }
}
