//! Writing an expression in the canonical LaTeX style: no braces where one
//! token will do, braces always around the arguments of a command, a space
//! only where LaTeX needs one.

use std::fmt;

use crate::expr::{Class, Expr};
use crate::symbols;

/// A tree this notation cannot write so that it reads back the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unexpressible {
    pub reason: &'static str,
}

impl fmt::Display for Unexpressible {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason)
    }
}

type Done = Result<(), Unexpressible>;

fn no(reason: &'static str) -> Done {
    Err(Unexpressible { reason })
}

/// Write `expr` as LaTeX math, or say why it cannot be written.
pub fn encode(expr: &Expr) -> Result<String, Unexpressible> {
    let mut writer = Writer {
        out: String::new(),
        word_open: false,
        script_open: false,
    };
    writer.expr(expr)?;
    Ok(writer.out)
}

struct Writer {
    out: String,
    /// The text so far ends in a control word, which a letter would extend.
    word_open: bool,
    /// The text so far ends in a bare script argument (`x^2`), which a digit
    /// or letter after it would be easy to read as part of.
    script_open: bool,
}

fn ends_in_word(text: &str) -> bool {
    let tail: String = text
        .chars()
        .rev()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    !tail.is_empty() && text[..text.len() - tail.len()].ends_with('\\')
}

fn is_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic())
}

impl Writer {
    /// Append `piece`, keeping it apart from what came before where the two
    /// would otherwise read as one thing.
    fn raw(&mut self, piece: &str) -> Done {
        let Some(first) = piece.chars().next() else {
            return Ok(());
        };
        if (self.word_open && first.is_ascii_alphabetic())
            || (self.script_open && first.is_ascii_alphanumeric())
        {
            self.out.push(' ');
        }
        self.script_open = false;
        if first.is_ascii_digit() {
            let bytes = self.out.as_bytes();
            let digit = |b: Option<&u8>| b.is_some_and(u8::is_ascii_digit);
            if digit(bytes.last()) {
                self.out.push(' ');
            } else if bytes.last() == Some(&b'.') && digit(bytes.iter().rev().nth(1)) {
                return no("a point between digits reads as a decimal point");
            }
        }
        self.out.push_str(piece);
        self.word_open = ends_in_word(piece);
        Ok(())
    }

    fn command(&mut self, name: &str) -> Done {
        if !(is_name(name) || name.chars().count() == 1) {
            return no("a command name LaTeX would not read as one command");
        }
        self.raw(&format!("\\{name}"))
    }

    fn braced(&mut self, e: &Expr) -> Done {
        self.raw("{")?;
        self.expr(e)?;
        self.raw("}")
    }

    /// A script's argument: bare when it is one token.
    fn script_arg(&mut self, e: &Expr) -> Done {
        let one = match e {
            Expr::Num(s) => s.len() == 1,
            Expr::Ident(_) | Expr::Op(..) | Expr::Func(_) | Expr::Space(_) => true,
            _ => false,
        };
        if one {
            self.expr(e)?;
            self.script_open = true;
            Ok(())
        } else {
            self.braced(e)
        }
    }

    fn expr(&mut self, e: &Expr) -> Done {
        match e {
            Expr::Row(parts) => {
                for part in parts {
                    self.expr(part)?;
                }
                Ok(())
            }
            Expr::Num(s) => {
                let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
                let digits = |t: &str| t.chars().all(|c| c.is_ascii_digit());
                if whole.is_empty()
                    || !digits(whole)
                    || !digits(frac)
                    || (s.contains('.') && frac.is_empty())
                {
                    return no("not a number");
                }
                self.raw(s)
            }
            Expr::Ident(s) => self.ident(s),
            Expr::Op(class, glyph) => self.op(*class, glyph),
            Expr::Func(name) if symbols::is_function(name) => self.command(name),
            Expr::Func(_) => no("not a function LaTeX names"),
            Expr::Space(name) if symbols::is_space(name) => self.command(name),
            Expr::Space(_) => no("not a spacing command"),
            Expr::Text(s) => {
                if s.chars().any(|c| matches!(c, '{' | '}' | '\\' | '%')) {
                    return no("text holding braces, backslashes or comments");
                }
                self.command("text")?;
                self.raw("{")?;
                self.raw(s)?;
                self.raw("}")
            }
            Expr::Frac { num, den } => {
                self.command("frac")?;
                self.braced(num)?;
                self.braced(den)
            }
            Expr::Sqrt { index, body } => {
                self.command("sqrt")?;
                if let Some(index) = index {
                    let mut inner = Writer {
                        out: String::new(),
                        word_open: false,
                        script_open: false,
                    };
                    inner.expr(index)?;
                    if inner.out.contains(']') {
                        return no("a root index holding a closing bracket");
                    }
                    self.raw("[")?;
                    self.expr(index)?;
                    self.raw("]")?;
                }
                self.braced(body)
            }
            Expr::Script { base, sub, sup } => {
                match **base {
                    Expr::Row(_) | Expr::Script { .. } => self.braced(base)?,
                    _ => self.expr(base)?,
                }
                if let Some(sub) = sub {
                    self.raw("_")?;
                    self.script_arg(sub)?;
                }
                if let Some(sup) = sup {
                    self.raw("^")?;
                    self.script_arg(sup)?;
                }
                Ok(())
            }
            Expr::Fenced { open, close, body } => {
                self.command("left")?;
                self.delimiter(open)?;
                self.expr(body)?;
                self.command("right")?;
                self.delimiter(close)
            }
            Expr::Opaque(raw) if symbols::unread_is_stable(raw) => self.raw(raw),
            Expr::Opaque(_) => no("an unread fragment that would read back differently"),
        }
    }

    fn ident(&mut self, s: &str) -> Done {
        let mut chars = s.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return no("an identifier of more than one character");
        };
        if c.is_ascii_alphabetic() {
            return self.raw(s);
        }
        if c.is_ascii() {
            return no("an identifier LaTeX would not read as a letter");
        }
        match symbols::by_glyph(s) {
            Some(sym) if sym.class == Class::Alpha => self.command(sym.name),
            Some(_) => no("a symbol that reads back as an operator, not a letter"),
            None => self.raw(s),
        }
    }

    fn op(&mut self, class: Class, glyph: &str) -> Done {
        if symbols::glyph_class(glyph) != Some(class) {
            return no("a symbol that reads back in another class");
        }
        if let Some(c) = symbols::ascii_for(glyph) {
            return self.raw(&c.to_string());
        }
        if glyph == "." {
            return self.raw(".");
        }
        match symbols::by_glyph(glyph) {
            Some(sym) => self.command(sym.name),
            None => no("a symbol with no LaTeX name"),
        }
    }

    fn delimiter(&mut self, glyph: &str) -> Done {
        if glyph.is_empty() {
            return self.raw(".");
        }
        if glyph.chars().count() == 1 && "()[]|/<>".contains(glyph) {
            return self.raw(glyph);
        }
        match symbols::by_glyph(glyph) {
            Some(sym) if matches!(sym.class, Class::Open | Class::Close | Class::Fence) => {
                self.command(sym.name)
            }
            _ => no("not a delimiter LaTeX names"),
        }
    }
}
