//! Reading the Unicode notation.

use super::kinds::{Kind, SLASH, kind_of, plain_expr};
use crate::decode::Decoded;
use crate::expr::{Diag, Expr};
use crate::symbols;

/// Read `source` as Unicode math. What no rule reads stays an
/// [`Expr::Opaque`] leaf, one character at a time, with a diagnostic.
pub fn read(source: &str) -> Decoded {
    let mut reader = Reader {
        chars: source.char_indices().collect(),
        pos: 0,
        end: source.len(),
        diags: Vec::new(),
    };
    let expr = Expr::row(reader.row(false));
    Decoded {
        expr,
        diags: reader.diags,
    }
}

struct Reader {
    chars: Vec<(usize, char)>,
    pos: usize,
    end: usize,
    diags: Vec<Diag>,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).map(|(_, c)| *c)
    }

    fn offset(&self) -> usize {
        self.chars.get(self.pos).map_or(self.end, |(o, _)| *o)
    }

    fn flag(&mut self, code: &'static str, from: usize) {
        let at = from..self.offset().max(from);
        self.diags.push(Diag { code, at });
    }

    fn skip_sep(&mut self) {
        while self.peek().is_some_and(|c| kind_of(c) == Kind::Sep) {
            self.pos += 1;
        }
    }

    /// Elements up to the end of the input, or in a group up to the `)` that
    /// closes it (left unconsumed). Literal parentheses count against each
    /// other so that a group ends at its own `)`.
    fn row(&mut self, in_group: bool) -> Vec<Expr> {
        let mut out: Vec<Expr> = Vec::new();
        // Where the literal `(` still open were pushed, and the start of the
        // parenthesized run that the last element closed, if it did.
        let mut opens: Vec<usize> = Vec::new();
        let mut closed: Option<usize> = None;
        loop {
            self.skip_sep();
            let Some(c) = self.peek() else { break };
            if c == ')' && opens.is_empty() && in_group {
                break;
            }
            if c == SLASH {
                let from = self.offset();
                self.pos += 1;
                let num = match closed.take() {
                    Some(start) => {
                        let inner = out.drain(start + 1..out.len() - 1).collect();
                        out.truncate(start);
                        Expr::row(inner)
                    }
                    None => out.pop().unwrap_or(Expr::Row(Vec::new())),
                };
                let den = self.operand(from);
                out.push(Expr::Frac {
                    name: "frac".to_owned(),
                    num: Box::new(num),
                    den: Box::new(den),
                });
                continue;
            }
            let index = out.len();
            if c == '(' {
                opens.push(index);
            }
            let element = self.element();
            closed = None;
            if c == ')'
                && let Some(open) = opens.pop()
                && matches!(&out[open], Expr::Op(_, g) if g == "(")
                && matches!(&element, Expr::Op(_, g) if g == ")")
            {
                closed = Some(open);
            }
            out.push(element);
        }
        out
    }

    /// A primary with the scripts that follow it.
    fn element(&mut self) -> Expr {
        let base = self.atom();
        let (mut sub, mut sup) = (None, None);
        while let Some(c) = self.peek() {
            match kind_of(c) {
                Kind::Sup(_) if sup.is_none() => sup = Some(self.run(true)),
                Kind::Sub(_) if sub.is_none() => sub = Some(self.run(false)),
                Kind::Caret | Kind::Underscore => {
                    let caret = matches!(kind_of(c), Kind::Caret);
                    if (caret && sup.is_some()) || (!caret && sub.is_some()) {
                        break;
                    }
                    let from = self.offset();
                    self.pos += 1;
                    let arg = Box::new(self.operand_no_scripts(from));
                    if caret {
                        sup = Some(arg);
                    } else {
                        sub = Some(arg);
                    }
                }
                Kind::Sep => {
                    // A separator may come before `^` or `_`. It may come
                    // before a script character only to finish a pair, as in
                    // `∑ᵢ₌₁ ⁿ⁺¹`, where the gap is a matter of layout.
                    let save = self.pos;
                    self.skip_sep();
                    let continues = match self.peek().map(kind_of) {
                        Some(Kind::Caret | Kind::Underscore) => true,
                        Some(Kind::Sup(_)) => sub.is_some() && sup.is_none(),
                        Some(Kind::Sub(_)) => sup.is_some() && sub.is_none(),
                        _ => false,
                    };
                    if !continues {
                        self.pos = save;
                        break;
                    }
                }
                _ => break,
            }
        }
        if sub.is_none() && sup.is_none() {
            return base;
        }
        Expr::Script {
            base: Box::new(base),
            sub,
            sup,
            limits: None,
        }
        .normalized()
    }

    /// A run of superscript (or subscript) characters, read as the plain
    /// characters they stand for.
    fn run(&mut self, up: bool) -> Box<Expr> {
        let mut plain = String::new();
        while let Some(c) = self.peek() {
            match (kind_of(c), up) {
                (Kind::Sup(p), true) | (Kind::Sub(p), false) => plain.push(p),
                _ => break,
            }
            self.pos += 1;
        }
        // The plain text holds only characters every rule reads, so there is
        // nothing to flag.
        Box::new(read(&plain).expr)
    }

    /// The operand of `^`, `_`, `√` or `⁄`: a group, or one primary (with
    /// its scripts when `scripts`).
    fn operand_with(&mut self, from: usize, scripts: bool) -> Expr {
        self.skip_sep();
        match self.peek() {
            Some('(') => {
                self.pos += 1;
                let start = self.offset();
                let inner = self.row(true);
                if self.peek() == Some(')') {
                    self.pos += 1;
                } else {
                    self.flag("math/unicode-group-unclosed", start.saturating_sub(1));
                }
                Expr::row(inner)
            }
            None | Some(')' | SLASH) => {
                self.flag("math/unicode-missing-operand", from);
                Expr::Row(Vec::new())
            }
            Some(_) if scripts => self.element(),
            Some(_) => self.atom(),
        }
    }

    fn operand(&mut self, from: usize) -> Expr {
        self.operand_with(from, true)
    }

    fn operand_no_scripts(&mut self, from: usize) -> Expr {
        self.operand_with(from, false)
    }

    /// One primary, without scripts. At a script marker with nothing before
    /// it, the base is empty and nothing is consumed.
    fn atom(&mut self) -> Expr {
        let Some(c) = self.peek() else {
            return Expr::Row(Vec::new());
        };
        let from = self.offset();
        match kind_of(c) {
            Kind::Sup(_) | Kind::Sub(_) | Kind::Caret | Kind::Underscore => {
                return Expr::Row(Vec::new());
            }
            Kind::Digit => return self.number(),
            Kind::Letter => return self.letters(),
            Kind::Quote => return self.text(),
            Kind::Space(name) => {
                self.pos += 1;
                return Expr::Space(name.to_owned());
            }
            Kind::Root(index) => {
                self.pos += 1;
                let body = self.operand(from);
                return Expr::Sqrt {
                    index: index.map(|i| Box::new(Expr::Num(i.to_owned()))),
                    body: Box::new(body),
                };
            }
            _ => {}
        }
        // A letter or styled letter may carry accents.
        self.pos += 1;
        let mut base = match kind_of(c) {
            Kind::Styled(name, plain) => Expr::Alphabet {
                name: name.to_owned(),
                body: Box::new(plain_expr(plain)),
            },
            Kind::Atom(e) => e,
            Kind::Mark(_) => {
                self.flag("math/unicode-orphan-mark", from);
                return Expr::Opaque(c.to_string());
            }
            _ => {
                self.flag("math/unicode-unread", from);
                return Expr::Opaque(c.to_string());
            }
        };
        if matches!(base, Expr::Ident(_) | Expr::Alphabet { .. }) {
            while let Some(Kind::Mark(name)) = self.peek().map(kind_of) {
                self.pos += 1;
                base = Expr::Accent {
                    name: name.to_owned(),
                    body: Box::new(base),
                };
            }
        }
        base
    }

    fn number(&mut self) -> Expr {
        let mut text = String::new();
        let digits = |r: &mut Self, text: &mut String| {
            while let Some(c) = r.peek().filter(char::is_ascii_digit) {
                text.push(c);
                r.pos += 1;
            }
        };
        digits(self, &mut text);
        let point = self.chars.get(self.pos).is_some_and(|(_, c)| *c == '.');
        let after = self
            .chars
            .get(self.pos + 1)
            .is_some_and(|(_, c)| c.is_ascii_digit());
        if point && after {
            text.push('.');
            self.pos += 1;
            digits(self, &mut text);
        }
        Expr::Num(text)
    }

    /// A maximal run of ASCII letters is a function when it is exactly a
    /// function's name, and otherwise a letter at a time.
    fn letters(&mut self) -> Expr {
        let mut end = self.pos;
        while self
            .chars
            .get(end)
            .is_some_and(|(_, c)| c.is_ascii_alphabetic())
        {
            end += 1;
        }
        let run: String = self.chars[self.pos..end].iter().map(|(_, c)| *c).collect();
        // Only a run that starts here is a whole run.
        let starts_here = self.pos == 0 || !self.chars[self.pos - 1].1.is_ascii_alphabetic();
        if starts_here && symbols::is_function(&run) {
            self.pos = end;
            return Expr::Func(run);
        }
        let c = self.chars[self.pos].1;
        self.pos += 1;
        let mut base = Expr::Ident(c.to_string());
        while let Some(Kind::Mark(name)) = self.peek().map(kind_of) {
            self.pos += 1;
            base = Expr::Accent {
                name: name.to_owned(),
                body: Box::new(base),
            };
        }
        base
    }

    fn text(&mut self) -> Expr {
        let from = self.offset();
        self.pos += 1;
        let mut text = String::new();
        loop {
            match self.peek() {
                Some('"') => {
                    self.pos += 1;
                    break;
                }
                Some(c) => {
                    text.push(c);
                    self.pos += 1;
                }
                None => {
                    self.flag("math/unicode-text-unclosed", from);
                    break;
                }
            }
        }
        Expr::Text(text)
    }
}
