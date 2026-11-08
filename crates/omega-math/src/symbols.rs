//! Lookups over the generated tables, and the ASCII characters that stand for
//! symbols without a command.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::expr::Class;
use crate::tables::{
    ACCENTS, ALPHABETS, ENVIRONMENTS, FRACTIONS, FUNCTIONS, SIZED, SPACES, STYLES, SYMBOLS, Symbol,
};

/// Commands beyond what docutils defines, wanted by real documents (the
/// harvest of past conversations, `tools/harvest.py`). Each is another name
/// for a symbol in the generated tables, so it reads as that symbol and the
/// encoder keeps writing the docutils name. docutils has amsmath's explicit
/// `\dotsc`, `\dotsb`, `\dotsm` and `\dotsi` but not `\dots`, which picks its
/// height from its neighbours; it reads as the plain TeX ellipsis `\ldots`.
static ALIASES: &[(&str, &str)] = &[("dots", "ldots")];

/// Arrows that stretch to a label over and under them (amsmath and mathtools),
/// which docutils does not define.
static EXTENSIBLE: &[&str] = &[
    "xhookleftarrow",
    "xhookrightarrow",
    "xLeftarrow",
    "xleftarrow",
    "xLeftrightarrow",
    "xleftrightarrow",
    "xmapsto",
    "xRightarrow",
    "xrightarrow",
];

pub fn is_extensible(name: &str) -> bool {
    EXTENSIBLE.contains(&name)
}

fn by_name_map() -> &'static HashMap<&'static str, &'static Symbol> {
    static MAP: OnceLock<HashMap<&'static str, &'static Symbol>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map: HashMap<&'static str, &'static Symbol> =
            SYMBOLS.iter().map(|s| (s.name, s)).collect();
        for (alias, name) in ALIASES {
            let target = map[name];
            map.insert(alias, target);
        }
        map
    })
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

pub fn is_fraction(name: &str) -> bool {
    FRACTIONS.contains(&name)
}

pub fn is_accent(name: &str) -> bool {
    ACCENTS.contains(&name)
}

pub fn is_alphabet(name: &str) -> bool {
    ALPHABETS.contains(&name)
}

pub fn is_environment(name: &str) -> bool {
    ENVIRONMENTS.contains(&name)
}

pub fn is_style(name: &str) -> bool {
    STYLES.contains(&name)
}

pub fn is_sized(name: &str) -> bool {
    SIZED.contains(&name)
}

/// Whether the decoder gives a command name a meaning of its own.
pub fn is_command_name(name: &str) -> bool {
    matches!(
        name,
        "sqrt"
            | "text"
            | "mbox"
            | "textrm"
            | "left"
            | "right"
            | "begin"
            | "end"
            | "operatorname"
            | "limits"
            | "nolimits"
    ) || by_name(name).is_some()
        || is_function(name)
        || is_space(name)
        || is_fraction(name)
        || is_extensible(name)
        || is_accent(name)
        || is_alphabet(name)
        || is_style(name)
        || is_sized(name)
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
    (':', Class::Rel, "\u{2236}"),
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

/// How to write a symbol of this class and Unicode form so that it reads back
/// as that class and form. The same form can have several classes under
/// different names (`\lvert`, `\rvert` and `\vert` are all `|`), so the class
/// takes part in the choice.
pub enum Spelling {
    /// An ASCII character that stands for it.
    Char(char),
    /// A command, by name.
    Command(&'static str),
}

pub fn spelling(class: Class, glyph: &str) -> Option<Spelling> {
    if glyph == "." && class == Class::Ord {
        return Some(Spelling::Char('.'));
    }
    if let Some(c) = ASCII
        .iter()
        .find(|(_, k, g)| *k == class && *g == glyph)
        .map(|(c, _, _)| *c)
    {
        return Some(Spelling::Char(c));
    }
    SYMBOLS
        .iter()
        .filter(|s| s.glyph == glyph && s.class == class)
        .min_by_key(|s| (!s.preferred, s.name.len(), s.name))
        .map(|s| Spelling::Command(s.name))
}

/// Whether an unread fragment reads back as the same unread fragment when it
/// is written among other things: an unknown control word or symbol, or an
/// ASCII character no rule reads. A fragment such as a bare `\frac` would
/// take the arguments that follow it, a stray `}` or `^` would join the group
/// or script around it, and `&` and `\\` would split the cells and rows of an
/// environment, so those are not stable.
pub fn unread_is_stable(raw: &str) -> bool {
    let mut chars = raw.chars();
    match (chars.next(), chars.next()) {
        (Some('\\'), Some(c)) if c.is_ascii_alphabetic() => {
            let name = &raw[1..];
            name.chars().all(|c| c.is_ascii_alphabetic()) && !is_command_name(name)
        }
        (Some('\\'), Some(c)) => {
            raw.chars().count() == 2
                && c != '\\'
                && by_name(&raw[1..]).is_none()
                && !is_space(&raw[1..])
        }
        (Some(c), None) => {
            c.is_ascii()
                && !c.is_ascii_alphanumeric()
                && !c.is_whitespace()
                && !"{}^_%\\.&~".contains(c)
                && ascii_op(c).is_none()
        }
        _ => false,
    }
}
