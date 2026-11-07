//! The expression tree, and what is said about reading it.

use std::ops::Range;

/// A symbol's TeX math class, which decides how far it reaches and how it is
/// spaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// A letter-like symbol (`\alpha`): read as an identifier.
    Alpha,
    /// An ordinary symbol (`\infty`, `!`).
    Ord,
    /// A binary operator (`+`, `\cup`).
    Bin,
    /// A relation (`=`, `\leq`).
    Rel,
    /// A big operator (`\sum`, `\int`).
    Big,
    /// An opening delimiter.
    Open,
    /// A closing delimiter.
    Close,
    /// A fence (`|`, `\Vert`).
    Fence,
    /// Punctuation (`,`, `;`).
    Punct,
}

/// What a piece of math means. A tree is in normal form when no [`Expr::Row`]
/// directly holds another and none holds exactly one element; [`decode`]
/// always returns normal form.
///
/// [`decode`]: crate::decode
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    /// A sequence read left to right (empty for `{}`).
    Row(Vec<Expr>),
    /// A number: digits, with a decimal part after a point.
    Num(String),
    /// A variable or letter-like symbol, in Unicode.
    Ident(String),
    /// A symbol of a class other than a letter, in Unicode.
    Op(Class, String),
    /// A named function: `sin`.
    Func(String),
    /// Spacing, by its command name: `,`, `quad`.
    Space(String),
    /// Text set upright, as written between the braces.
    Text(String),
    /// A fraction.
    Frac { num: Box<Expr>, den: Box<Expr> },
    /// A root, with an optional index.
    Sqrt {
        index: Option<Box<Expr>>,
        body: Box<Expr>,
    },
    /// A subscript and a superscript on a base.
    Script {
        base: Box<Expr>,
        sub: Option<Box<Expr>>,
        sup: Option<Box<Expr>>,
    },
    /// Delimiters that grow with their contents (`\left( … \right)`); an empty
    /// string is the null delimiter `.`.
    Fenced {
        open: String,
        close: String,
        body: Box<Expr>,
    },
    /// A fragment the notation's grammar did not read, exactly as written.
    Opaque(String),
}

impl Expr {
    /// A row of `parts` in normal form: nested rows flattened, and a row of
    /// one element is that element.
    pub fn row(parts: Vec<Expr>) -> Expr {
        let mut flat = Vec::with_capacity(parts.len());
        for part in parts {
            match part {
                Expr::Row(inner) => flat.extend(inner),
                other => flat.push(other),
            }
        }
        if flat.len() == 1 {
            flat.pop().expect("one element")
        } else {
            Expr::Row(flat)
        }
    }

    /// The same tree in normal form, all the way down.
    pub fn normalized(self) -> Expr {
        let boxed = |e: Box<Expr>| Box::new(e.normalized());
        match self {
            Expr::Row(parts) => Expr::row(parts.into_iter().map(Expr::normalized).collect()),
            Expr::Frac { num, den } => Expr::Frac {
                num: boxed(num),
                den: boxed(den),
            },
            Expr::Sqrt { index, body } => Expr::Sqrt {
                index: index.map(boxed),
                body: boxed(body),
            },
            Expr::Script { base, sub, sup } => Expr::Script {
                base: boxed(base),
                sub: sub.map(boxed),
                sup: sup.map(boxed),
            },
            Expr::Fenced { open, close, body } => Expr::Fenced {
                open,
                close,
                body: boxed(body),
            },
            other => other,
        }
    }
}

/// Something the decoder left unread or read oddly, with a stable code
/// (`math/latex-...`) and where in the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag {
    pub code: &'static str,
    pub at: Range<usize>,
}
