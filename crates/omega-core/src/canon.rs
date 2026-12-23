//! The style a project chose for a file, as writes consult it (README,
//! "Writes follow a chosen style"). It is plain data: this crate reads no
//! config, and nothing here is stored.

/// What the chosen style fixes among the choices a write spells. A `None` (or
/// an empty list) is a choice the style leaves free, and there a write keeps
/// its rule without a style: copy the document, else the default. The default
/// value is "no style chosen".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Canon {
    /// The style's name, for what a write says about it.
    pub name: String,
    /// `atx` or `setext`.
    pub heading_form: Option<String>,
    pub atx_closing_hashes: Option<bool>,
    /// rST section adornment by level, outermost first: whether there is an
    /// overline, and the character. A deeper level is free.
    pub adornments: Vec<(bool, char)>,
    pub bullet: Option<char>,
    /// The bullet of a list beside one spelled with `bullet`.
    pub adjacent_bullet: Option<char>,
    /// `.`, `)` or `()`.
    pub ordered_delimiter: Option<String>,
    pub adjacent_ordered_delimiter: Option<String>,
    pub spaces_after_list_marker: Option<usize>,
    /// Choices the style fixes that no write applies, by their spelling
    /// inventory names, with the value as the inventory would write it. A
    /// write through a foreign view says so where it spells one otherwise.
    pub unapplied: Vec<(&'static str, String)>,
}

impl Canon {
    /// The bullets to try for a new list before any other: the style's, then
    /// the one it gives a list beside such a list.
    pub(crate) fn bullets(&self) -> Vec<char> {
        match self.bullet {
            Some(bullet) => std::iter::once(bullet)
                .chain(self.adjacent_bullet)
                .collect(),
            None => Vec::new(),
        }
    }

    /// The same for the delimiter of a numbered list.
    pub(crate) fn delimiters(&self) -> Vec<&str> {
        match &self.ordered_delimiter {
            Some(first) => std::iter::once(first.as_str())
                .chain(self.adjacent_ordered_delimiter.as_deref())
                .collect(),
            None => Vec::new(),
        }
    }

    /// A list marker, with the spacing the style fixes, or one space.
    pub(crate) fn spaced(&self, mark: &str) -> String {
        let spaces = self.spaces_after_list_marker.unwrap_or(1);
        format!("{mark}{}", " ".repeat(spaces))
    }
}

/// The ways to write a heading that [`crate::Embed::heading_spellings`]
/// gives, best first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeadingSpellings {
    pub ways: Vec<String>,
    /// How many of the first ways follow the chosen style. All of them, where
    /// none is chosen or it says nothing about this heading.
    pub following: usize,
}

impl HeadingSpellings {
    /// Spellings that no style has a say in.
    pub fn plain(ways: Vec<String>) -> Self {
        Self {
            following: ways.len(),
            ways,
        }
    }

    /// `styled` first, then those of `usual` it doesn't hold.
    pub fn styled(styled: Vec<String>, usual: Vec<String>) -> Self {
        if styled.is_empty() {
            return Self::plain(usual);
        }
        let following = styled.len();
        let mut ways = styled;
        for way in usual {
            if !ways.contains(&way) {
                ways.push(way);
            }
        }
        Self { ways, following }
    }
}
