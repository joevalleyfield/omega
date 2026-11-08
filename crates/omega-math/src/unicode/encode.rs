//! Writing an expression in the Unicode notation, so that it reads back the
//! same: where the grammar would otherwise take an operand's extent
//! differently, the encoder writes a group, and where a position cannot be
//! spelled it says so (README, M6).

use super::decode::read;
use super::kinds::{self, Kind, SLASH, kind_of};
use crate::encode::Unexpressible;
use crate::expr::{Class, Expr};
use crate::symbols;

type Done = Result<(), Unexpressible>;

fn no(reason: &'static str) -> Done {
    Err(Unexpressible { reason })
}

/// Write `expr` as Unicode math, or say why it cannot be written.
pub fn encode(expr: &Expr) -> Result<String, Unexpressible> {
    let mut writer = Writer {
        out: String::new(),
        after_func: false,
    };
    writer.expr(expr)?;
    Ok(writer.out)
}

struct Writer {
    out: String,
    /// The text so far ends in a function's name, which a letter would extend.
    after_func: bool,
}

/// Whether the parentheses in `text`, outside quoted text, close each other.
fn balanced(text: &str) -> bool {
    let (mut depth, mut quoted) = (0usize, false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => {
                let Some(d) = depth.checked_sub(1) else {
                    return false;
                };
                depth = d;
            }
            _ => {}
        }
    }
    depth == 0
}

fn is_paren(e: &Expr) -> bool {
    matches!(e, Expr::Op(_, g) if g == "(" || g == ")")
}

/// A leaf that stands alone as a script's operand.
fn leaf(e: &Expr) -> bool {
    match e {
        Expr::Num(_)
        | Expr::Ident(_)
        | Expr::Func(_)
        | Expr::Space(_)
        | Expr::Text(_)
        | Expr::Alphabet { .. }
        | Expr::Accent { .. }
        | Expr::Opaque(_) => true,
        Expr::Op(..) => !is_paren(e),
        _ => false,
    }
}

/// Whether `e` can stand without a group as the operand of `√` or the
/// denominator of `⁄`, which take a primary with its scripts.
fn primary(e: &Expr) -> bool {
    match e {
        Expr::Sqrt { .. } => true,
        Expr::Script { base, .. } => leaf(base),
        _ => leaf(e),
    }
}

/// Whether `e` can stand without a group before a `⁄`, which takes the
/// element before it.
fn numerator(e: &Expr) -> bool {
    match e {
        Expr::Frac { .. } => true,
        Expr::Op(_, g) if g == ")" => false,
        Expr::Op(..) => true,
        _ => primary(e),
    }
}

impl Writer {
    fn tail_letters(&self) -> &str {
        let n = self
            .out
            .chars()
            .rev()
            .take_while(char::is_ascii_alphabetic)
            .count();
        &self.out[self.out.len() - n..]
    }

    fn push(&mut self, s: &str) {
        self.out.push_str(s);
        self.after_func = false;
    }

    /// Keep a number from running into the digit before it or reading as a
    /// decimal.
    fn before_digit(&mut self) -> Done {
        let mut back = self.out.chars().rev();
        match (back.next(), back.next()) {
            (Some(a), _) if a.is_ascii_digit() => self.out.push(' '),
            (Some('.'), Some(b)) if b.is_ascii_digit() => {
                return no("a point between digits reads as a decimal point");
            }
            _ => {}
        }
        Ok(())
    }

    fn group(&mut self, e: &Expr) -> Done {
        self.push("(");
        let start = self.out.len();
        self.expr(e)?;
        if !balanced(&self.out[start..]) {
            return no("a group whose parentheses do not close each other");
        }
        self.push(")");
        Ok(())
    }

    /// An operand of `√` or the denominator of `⁄`.
    fn operand(&mut self, e: &Expr) -> Done {
        if primary(e) {
            self.expr(e)
        } else {
            self.group(e)
        }
    }

    /// The argument of `^` or `_`.
    fn explicit_arg(&mut self, e: &Expr) -> Done {
        if leaf(e) { self.expr(e) } else { self.group(e) }
    }

    fn script(&mut self, arg: &Expr, up: bool) -> Done {
        let mut standalone = Writer {
            out: String::new(),
            after_func: false,
        };
        if standalone.expr(arg).is_ok() && read(&standalone.out).expr == *arg {
            let map = if up {
                kinds::superscript as fn(char) -> Option<char>
            } else {
                kinds::subscript
            };
            let run: Option<String> = standalone.out.chars().map(map).collect();
            if let Some(run) = run.filter(|r| !r.is_empty()) {
                self.push(&run);
                return Ok(());
            }
        }
        self.push(if up { "^" } else { "_" });
        self.explicit_arg(arg)
    }

    fn ident(&mut self, s: &str) -> Done {
        let mut chars = s.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return no("an identifier of more than one character");
        };
        if c.is_ascii_alphabetic() {
            let tail = self.tail_letters();
            if self.after_func || (!tail.is_empty() && symbols::is_function(&format!("{tail}{c}")))
            {
                self.out.push(' ');
            }
            self.push(s);
            return Ok(());
        }
        match kind_of(c) {
            Kind::Atom(Expr::Ident(ref g)) if g == s => {
                self.push(s);
                Ok(())
            }
            _ => no("a letter this notation would read as something else"),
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
                self.before_digit()?;
                self.push(s);
                Ok(())
            }
            Expr::Ident(s) => self.ident(s),
            Expr::Op(class, glyph) => self.op(*class, glyph),
            Expr::Func(name) if symbols::is_function(name) => {
                if !self.tail_letters().is_empty() {
                    self.out.push(' ');
                }
                self.push(name);
                self.after_func = true;
                Ok(())
            }
            Expr::Func(_) => no("a function name this notation does not know"),
            Expr::Space(name) => match kinds::space_char(name) {
                Some(c) => {
                    self.push(&c.to_string());
                    Ok(())
                }
                None => no("a spacing command with no Unicode space character"),
            },
            Expr::Text(s) if s.contains('"') => no("text holding a quotation mark"),
            Expr::Text(s) => {
                self.push(&format!("\"{s}\""));
                Ok(())
            }
            Expr::Frac { name, num, den } if name == "frac" => {
                if numerator(num) {
                    self.expr(num)?;
                } else {
                    self.group(num)?;
                }
                self.push(&SLASH.to_string());
                self.operand(den)
            }
            Expr::Frac { .. } => no("a fraction command with no Unicode spelling"),
            Expr::Sqrt { index, body } => {
                let root = match index.as_deref() {
                    None => kinds::SQRT,
                    Some(Expr::Num(n)) if n == "3" => kinds::CBRT,
                    Some(Expr::Num(n)) if n == "4" => kinds::FOURTH,
                    Some(_) => return no("a root whose index has no Unicode character"),
                };
                self.push(&root.to_string());
                self.operand(body)
            }
            Expr::Script {
                base,
                sub,
                sup,
                limits,
            } => {
                if limits.is_some() {
                    return no("a script that says where a big operator's limits go");
                }
                if !leaf(base) {
                    return no("a script on a group, a root, a fraction or another script");
                }
                self.expr(base)?;
                if let Some(sub) = sub {
                    self.script(sub, false)?;
                }
                if let Some(sup) = sup {
                    self.script(sup, true)?;
                }
                Ok(())
            }
            Expr::Accent { name, body } => {
                let Some(mark) = kinds::mark_char(name) else {
                    return no("an accent with no combining mark");
                };
                match **body {
                    Expr::Ident(_) | Expr::Alphabet { .. } | Expr::Accent { .. } => {
                        self.expr(body)?;
                        self.push(&mark.to_string());
                        Ok(())
                    }
                    _ => no("an accent on more than a letter"),
                }
            }
            Expr::Alphabet { name, body } => {
                let plain = match &**body {
                    Expr::Ident(s) | Expr::Num(s) if s.chars().count() == 1 => {
                        s.chars().next().expect("one character")
                    }
                    _ => return no("an alphabet applied to more than a letter or digit"),
                };
                match kinds::styled_char(name, plain) {
                    Some(c) => {
                        self.push(&c.to_string());
                        Ok(())
                    }
                    None => no("a letter with no styled form in that alphabet"),
                }
            }
            Expr::Opaque(raw) => {
                let mut chars = raw.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if kind_of(c) == Kind::Other => {
                        self.push(raw);
                        Ok(())
                    }
                    _ => no("an unread fragment of another notation"),
                }
            }
            Expr::Extensible { .. } => {
                no("an arrow that stretches to its label has no Unicode spelling")
            }
            Expr::Matrix { .. } => no("an environment has no Unicode spelling"),
            Expr::Fenced { .. } => no("delimiters that grow have no Unicode spelling"),
            Expr::Sized { .. } => no("a sized delimiter has no Unicode spelling"),
            Expr::Style(_) => no("a style switch has no Unicode spelling"),
        }
    }

    fn op(&mut self, class: Class, glyph: &str) -> Done {
        let mut chars = glyph.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return no("a symbol of more than one character");
        };
        match kind_of(c) {
            Kind::Atom(Expr::Op(k, ref g)) if k == class && g == glyph => {
                self.push(glyph);
                Ok(())
            }
            _ => no("a symbol this notation would read as something else"),
        }
    }
}
