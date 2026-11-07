//! Lookups over the generated tables, and the ASCII characters that stand for
//! symbols without a command.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::expr::Class;
use crate::tables::{FUNCTIONS, SPACES, SYMBOLS, Symbol};

fn by_name_map() -> &'static HashMap<&'static str, &'static Symbol> {
    static MAP: OnceLock<HashMap<&'static str, &'static Symbol>> = OnceLock::new();
    MAP.get_or_init(|| SYMBOLS.iter().map(|s| (s.name, s)).collect())
}

fn by_glyph_map() -> &'static HashMap<&'static str, &'static Symbol> {
    static MAP: OnceLock<HashMap<&'static str, &'static Symbol>> = OnceLock::new();
    MAP.get_or_init(|| {
        SYMBOLS
            .iter()
            .filter(|s| s.preferred)
            .map(|s| (s.glyph, s))
            .collect()
    })
}

/// The symbol a command name stands for.
pub fn by_name(name: &str) -> Option<&'static Symbol> {
    by_name_map().get(name).copied()
}

/// The symbol the encoder writes for a Unicode form.
pub fn by_glyph(glyph: &str) -> Option<&'static Symbol> {
    by_glyph_map().get(glyph).copied()
}

pub fn is_function(name: &str) -> bool {
    FUNCTIONS.contains(&name)
}

pub fn is_space(name: &str) -> bool {
    SPACES.contains(&name)
}

/// ASCII characters that are symbols on their own: the character, its class,
/// and its Unicode form (TeX sets `-` as a minus sign, `*` as an asterisk
/// operator).
const ASCII: &[(char, Class, &str)] = &[
    ('+', Class::Bin, "+"),
    ('-', Class::Bin, "\u{2212}"),
    ('*', Class::Bin, "\u{2217}"),
    ('/', Class::Bin, "/"),
    ('=', Class::Rel, "="),
    ('<', Class::Rel, "<"),
    ('>', Class::Rel, ">"),
    (':', Class::Rel, ":"),
    ('(', Class::Open, "("),
    ('[', Class::Open, "["),
    (')', Class::Close, ")"),
    (']', Class::Close, "]"),
    ('|', Class::Fence, "|"),
    (',', Class::Punct, ","),
    (';', Class::Punct, ";"),
    ('!', Class::Ord, "!"),
];

/// The class and Unicode form of an ASCII character that is a symbol alone.
pub fn ascii_op(c: char) -> Option<(Class, &'static str)> {
    ASCII
        .iter()
        .find(|(a, _, _)| *a == c)
        .map(|(_, k, g)| (*k, *g))
}

/// The ASCII character that writes a Unicode form, if there is one.
pub fn ascii_for(glyph: &str) -> Option<char> {
    ASCII
        .iter()
        .find(|(_, _, g)| *g == glyph)
        .map(|(c, _, _)| *c)
}

/// The class a reader gives a Unicode form: what the decoder will make of it.
pub fn glyph_class(glyph: &str) -> Option<Class> {
    if glyph == "." {
        return Some(Class::Ord);
    }
    let mut chars = glyph.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && ascii_op(c).is_some_and(|(_, g)| g == glyph)
    {
        return ascii_op(c).map(|(k, _)| k);
    }
    by_glyph(glyph).map(|s| s.class)
}

/// Whether an unread fragment reads back as the same unread fragment when it
/// is written among other things: an unknown control word or symbol, or an
/// ASCII character no rule reads. A fragment such as a bare `\frac` would
/// take the arguments that follow it, and a stray `}` or `^` would join the
/// group or script around it, so those are not stable.
pub fn unread_is_stable(raw: &str) -> bool {
    let mut chars = raw.chars();
    match (chars.next(), chars.next()) {
        (Some('\\'), Some(c)) if c.is_ascii_alphabetic() => {
            let name = &raw[1..];
            name.chars().all(|c| c.is_ascii_alphabetic())
                && !matches!(name, "frac" | "sqrt" | "text" | "left" | "right")
                && by_name(name).is_none()
                && !is_function(name)
                && !is_space(name)
        }
        (Some('\\'), Some(c)) => {
            raw.chars().count() == 2
                && by_name(&raw[1..]).is_none()
                && !is_space(&raw[1..])
                && c != '\0'
        }
        (Some(c), None) => {
            c.is_ascii()
                && !c.is_ascii_alphanumeric()
                && !c.is_whitespace()
                && !"{}^_%\\.".contains(c)
                && ascii_op(c).is_none()
        }
        _ => false,
    }
}
