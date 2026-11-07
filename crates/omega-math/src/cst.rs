//! The lossless LaTeX math syntax tree: every byte of the input is in exactly
//! one token, so printing the tree gives the input back.

use std::fmt;

/// What a token is, by how LaTeX reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A run of whitespace.
    Space,
    /// `%` to the end of the line (the newline is a [`Kind::Space`]).
    Comment,
    /// A control word: `\alpha`.
    Word,
    /// A control symbol: `\,` or `\{`, or a lone `\` at the end.
    Symbol,
    /// An ASCII letter.
    Letter,
    /// An ASCII digit.
    Digit,
    /// `.`
    Dot,
    /// `{`
    Open,
    /// `}`
    Close,
    /// `^`
    Caret,
    /// `_`
    Underscore,
    /// Any other character.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    /// Byte offset in the input.
    pub at: usize,
}

/// A brace group. `close` is `None` when the input ended first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub open: Token,
    pub items: Vec<Item>,
    pub close: Option<Token>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Token(Token),
    Group(Group),
}

impl Item {
    /// The byte offset where this item starts.
    pub fn start(&self) -> usize {
        match self {
            Item::Token(t) => t.at,
            Item::Group(g) => g.open.at,
        }
    }

    /// The byte offset just past this item.
    pub fn end(&self) -> usize {
        match self {
            Item::Token(t) => t.at + t.text.len(),
            Item::Group(g) => g
                .close
                .as_ref()
                .map(|c| c.at + c.text.len())
                .or_else(|| g.items.last().map(Item::end))
                .unwrap_or(g.open.at + g.open.text.len()),
        }
    }

    /// Whether this is whitespace or a comment, which mean nothing.
    pub fn is_trivia(&self) -> bool {
        matches!(self, Item::Token(t) if matches!(t.kind, Kind::Space | Kind::Comment))
    }
}

/// The syntax tree of a piece of LaTeX math.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cst {
    pub items: Vec<Item>,
}

/// Read `source` into a syntax tree. Never fails: what it cannot make sense
/// of is still tokens, and printing gives `source` back.
pub fn parse(source: &str) -> Cst {
    let mut stack: Vec<(Token, Vec<Item>)> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    for token in lex(source) {
        match token.kind {
            Kind::Open => {
                stack.push((token, std::mem::take(&mut items)));
            }
            Kind::Close if !stack.is_empty() => {
                let (open, outer) = stack.pop().expect("checked non-empty");
                let inner = std::mem::replace(&mut items, outer);
                items.push(Item::Group(Group {
                    open,
                    items: inner,
                    close: Some(token),
                }));
            }
            _ => items.push(Item::Token(token)),
        }
    }
    // Groups the input left open.
    while let Some((open, outer)) = stack.pop() {
        let inner = std::mem::replace(&mut items, outer);
        items.push(Item::Group(Group {
            open,
            items: inner,
            close: None,
        }));
    }
    Cst { items }
}

fn lex(source: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = source.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let mut end = at + c.len_utf8();
        let kind = match c {
            c if c.is_whitespace() => {
                while let Some(&(i, n)) = chars.peek() {
                    if !n.is_whitespace() {
                        break;
                    }
                    end = i + n.len_utf8();
                    chars.next();
                }
                Kind::Space
            }
            '%' => {
                while let Some(&(i, n)) = chars.peek() {
                    if n == '\n' {
                        break;
                    }
                    end = i + n.len_utf8();
                    chars.next();
                }
                Kind::Comment
            }
            '\\' => match chars.peek().copied() {
                Some((_, n)) if n.is_ascii_alphabetic() => {
                    while let Some(&(i, n)) = chars.peek() {
                        if !n.is_ascii_alphabetic() {
                            break;
                        }
                        end = i + 1;
                        chars.next();
                    }
                    Kind::Word
                }
                Some((i, n)) => {
                    end = i + n.len_utf8();
                    chars.next();
                    Kind::Symbol
                }
                None => Kind::Symbol,
            },
            '{' => Kind::Open,
            '}' => Kind::Close,
            '^' => Kind::Caret,
            '_' => Kind::Underscore,
            '.' => Kind::Dot,
            c if c.is_ascii_digit() => Kind::Digit,
            c if c.is_ascii_alphabetic() => Kind::Letter,
            _ => Kind::Other,
        };
        tokens.push(Token {
            kind,
            text: source[at..end].to_owned(),
            at,
        });
    }
    tokens
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl fmt::Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Item::Token(t) => t.fmt(f),
            Item::Group(g) => {
                g.open.fmt(f)?;
                for item in &g.items {
                    item.fmt(f)?;
                }
                if let Some(close) = &g.close {
                    close.fmt(f)?;
                }
                Ok(())
            }
        }
    }
}

impl fmt::Display for Cst {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for item in &self.items {
            item.fmt(f)?;
        }
        Ok(())
    }
}
