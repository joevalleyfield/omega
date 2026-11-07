//! What each character does in the Unicode notation. The decoder dispatches
//! on this and the encoder checks it, so the two cannot disagree about a
//! character.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::tables::{ACCENT_MARKS, ALPHABET_CHARS, SUBSCRIPTS, SUPERSCRIPTS};
use crate::expr::{Class, Expr};
use crate::symbols;

pub const SLASH: char = '\u{2044}';
pub const SQRT: char = '\u{221a}';
pub const CBRT: char = '\u{221b}';
pub const FOURTH: char = '\u{221c}';

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Only separates.
    Sep,
    Digit,
    /// An ASCII letter, which may start a function name.
    Letter,
    Quote,
    /// A spacing character, by its command name.
    Space(&'static str),
    /// `√`, `∛`, `∜`: the root's index, if the character carries one.
    Root(Option<&'static str>),
    Slash,
    /// A superscript character and the plain character it stands for.
    Sup(char),
    Sub(char),
    Caret,
    Underscore,
    /// A combining mark and the accent it makes.
    Mark(&'static str),
    /// A styled letter: the alphabet and the plain character.
    Styled(&'static str, char),
    /// A symbol or letter that is an expression by itself.
    Atom(Expr),
    /// A character no rule reads.
    Other,
}

/// The spacing characters: the command name each stands for. Only the
/// preferred name of each width has a character; the negative spaces and
/// `\qquad` have none.
const SPACES: &[(char, &str)] = &[
    ('\u{2009}', ","),
    ('\u{205f}', ":"),
    ('\u{2004}', ";"),
    ('\u{2003}', "quad"),
    ('\u{a0}', "~"),
];

pub fn space_char(name: &str) -> Option<char> {
    SPACES.iter().find(|(_, n)| *n == name).map(|(c, _)| *c)
}

pub fn superscript(plain: char) -> Option<char> {
    SUPERSCRIPTS
        .iter()
        .find(|(p, _)| *p == plain)
        .map(|(_, s)| *s)
}

pub fn subscript(plain: char) -> Option<char> {
    SUBSCRIPTS
        .iter()
        .find(|(p, _)| *p == plain)
        .map(|(_, s)| *s)
}

pub fn mark_char(name: &str) -> Option<char> {
    ACCENT_MARKS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, m)| *m)
}

pub fn styled_char(name: &str, plain: char) -> Option<char> {
    ALPHABET_CHARS
        .iter()
        .find(|(n, p, _)| *n == name && *p == plain)
        .map(|(_, _, g)| *g)
}

fn reverse<K: std::hash::Hash + Eq + Copy, V: Copy>(
    cell: &'static OnceLock<HashMap<K, V>>,
    pairs: impl Iterator<Item = (K, V)>,
) -> &'static HashMap<K, V> {
    cell.get_or_init(|| pairs.collect())
}

fn supers() -> &'static HashMap<char, char> {
    static MAP: OnceLock<HashMap<char, char>> = OnceLock::new();
    reverse(&MAP, SUPERSCRIPTS.iter().map(|(p, s)| (*s, *p)))
}

fn subs() -> &'static HashMap<char, char> {
    static MAP: OnceLock<HashMap<char, char>> = OnceLock::new();
    reverse(&MAP, SUBSCRIPTS.iter().map(|(p, s)| (*s, *p)))
}

fn marks() -> &'static HashMap<char, &'static str> {
    static MAP: OnceLock<HashMap<char, &'static str>> = OnceLock::new();
    reverse(&MAP, ACCENT_MARKS.iter().map(|(n, m)| (*m, *n)))
}

fn styled() -> &'static HashMap<char, (&'static str, char)> {
    static MAP: OnceLock<HashMap<char, (&'static str, char)>> = OnceLock::new();
    reverse(&MAP, ALPHABET_CHARS.iter().map(|(n, p, g)| (*g, (*n, *p))))
}

/// What `c` is in this notation.
pub fn kind_of(c: char) -> Kind {
    match c {
        ' ' | '\t' | '\n' | '\r' => return Kind::Sep,
        '0'..='9' => return Kind::Digit,
        'a'..='z' | 'A'..='Z' => return Kind::Letter,
        '"' => return Kind::Quote,
        SLASH => return Kind::Slash,
        SQRT => return Kind::Root(None),
        CBRT => return Kind::Root(Some("3")),
        FOURTH => return Kind::Root(Some("4")),
        '^' => return Kind::Caret,
        '_' => return Kind::Underscore,
        _ => {}
    }
    if let Some((_, name)) = SPACES.iter().find(|(s, _)| *s == c) {
        return Kind::Space(name);
    }
    if let Some(&p) = supers().get(&c) {
        return Kind::Sup(p);
    }
    if let Some(&p) = subs().get(&c) {
        return Kind::Sub(p);
    }
    if let Some(&name) = marks().get(&c) {
        return Kind::Mark(name);
    }
    if let Some(&(name, plain)) = styled().get(&c) {
        return Kind::Styled(name, plain);
    }
    if c == '.' {
        return Kind::Atom(Expr::Op(Class::Ord, ".".to_owned()));
    }
    if let Some((class, glyph)) = symbols::ascii_op(c) {
        return Kind::Atom(Expr::Op(class, glyph.to_owned()));
    }
    let mut buf = [0u8; 4];
    if let Some(sym) = symbols::by_glyph(c.encode_utf8(&mut buf)) {
        return Kind::Atom(if sym.class == Class::Alpha {
            Expr::Ident(sym.glyph.to_owned())
        } else {
            Expr::Op(sym.class, sym.glyph.to_owned())
        });
    }
    if c.is_alphabetic() {
        return Kind::Atom(Expr::Ident(c.to_string()));
    }
    Kind::Other
}

/// The plain character a styled letter or digit is, as an expression.
pub fn plain_expr(plain: char) -> Expr {
    if plain.is_ascii_digit() {
        Expr::Num(plain.to_string())
    } else {
        Expr::Ident(plain.to_string())
    }
}
