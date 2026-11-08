//! What a LaTeX syntax tree means.

use crate::cst::{Cst, Item, Kind, Token, parse};
use crate::expr::{Class, Diag, Expr};
use crate::symbols;

/// An expression with what was said about reading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    pub expr: Expr,
    pub diags: Vec<Diag>,
}

/// Parse and decode `source`.
pub fn read(source: &str) -> Decoded {
    decode(&parse(source))
}

/// What the syntax tree means. What the grammar does not read stays an
/// [`Expr::Opaque`] leaf, with a diagnostic, so nothing is dropped.
pub fn decode(cst: &Cst) -> Decoded {
    let mut decoder = Decoder { diags: Vec::new() };
    let expr = decoder.row(&cst.items);
    Decoded {
        expr,
        diags: decoder.diags,
    }
}

/// The index of the next item that is not whitespace or a comment.
fn next(items: &[Item], mut i: usize) -> usize {
    while items.get(i).is_some_and(Item::is_trivia) {
        i += 1;
    }
    i
}

fn is_kind(item: Option<&Item>, kind: Kind) -> bool {
    matches!(item, Some(Item::Token(t)) if t.kind == kind)
}

fn print(items: &[Item]) -> String {
    items.iter().map(ToString::to_string).collect()
}

struct Decoder {
    diags: Vec<Diag>,
}

impl Decoder {
    fn flag(&mut self, code: &'static str, item: &Item) {
        self.diags.push(Diag {
            code,
            at: item.start()..item.end(),
        });
    }

    /// A command or character the grammar does not read, kept as written.
    fn unread(&mut self, code: &'static str, item: &Item, raw: &str) -> Expr {
        self.flag(code, item);
        Expr::Opaque(raw.to_owned())
    }

    fn row(&mut self, items: &[Item]) -> Expr {
        let mut out: Vec<Expr> = Vec::new();
        let mut i = 0;
        loop {
            i = next(items, i);
            let Some(item) = items.get(i) else { break };
            if is_kind(Some(item), Kind::Caret) || is_kind(Some(item), Kind::Underscore) {
                let base = out.pop().unwrap_or(Expr::Row(Vec::new()));
                let scripted = self.scripts(base, items, &mut i, None);
                out.push(scripted);
                continue;
            }
            // `\sum\limits_i`: the modifier belongs to the scripts after it.
            if let Item::Token(t) = item
                && t.kind == Kind::Word
                && matches!(t.text.as_str(), "\\limits" | "\\nolimits")
                && !out.is_empty()
            {
                let after = next(items, i + 1);
                if is_kind(items.get(after), Kind::Caret)
                    || is_kind(items.get(after), Kind::Underscore)
                {
                    let mode = t.text[1..].to_owned();
                    i += 1;
                    let base = out.pop().expect("checked non-empty");
                    let scripted = self.scripts(base, items, &mut i, Some(mode));
                    out.push(scripted);
                    continue;
                }
            }
            match self.atom(items, &mut i, false) {
                Some(e) => out.push(e),
                None => break,
            }
        }
        Expr::row(out)
    }

    /// The subscript and superscript that follow `base`, in either order.
    fn scripts(
        &mut self,
        base: Expr,
        items: &[Item],
        i: &mut usize,
        limits: Option<String>,
    ) -> Expr {
        let (mut sub, mut sup) = (None, None);
        loop {
            let j = next(items, *i);
            let Some(Item::Token(t)) = items.get(j) else {
                break;
            };
            let slot = match t.kind {
                Kind::Caret => &mut sup,
                Kind::Underscore => &mut sub,
                _ => break,
            };
            if slot.is_some() {
                // `x^2^3`: leave it for the next round, which scripts this one.
                self.flag("math/latex-script-repeated", &items[j]);
                break;
            }
            *i = j + 1;
            let arg = self.atom(items, i, true).unwrap_or_else(|| {
                self.flag("math/latex-argument-missing", &items[j]);
                Expr::Row(Vec::new())
            });
            *slot = Some(Box::new(arg));
        }
        Expr::Script {
            base: Box::new(base),
            sub,
            sup,
            limits,
        }
    }

    /// One atom: a letter, number, symbol, group or command with its
    /// arguments. `single` takes one digit of a number (an argument is one
    /// token). `None` at the end of the items.
    fn atom(&mut self, items: &[Item], i: &mut usize, single: bool) -> Option<Expr> {
        *i = next(items, *i);
        let item = items.get(*i)?;
        let token = match item {
            Item::Group(g) => {
                *i += 1;
                if g.close.is_none() {
                    self.flag("math/latex-brace-unbalanced", item);
                }
                return Some(self.row(&g.items));
            }
            Item::Token(t) => t,
        };
        Some(match token.kind {
            Kind::Letter => {
                *i += 1;
                Expr::Ident(token.text.clone())
            }
            Kind::Digit => self.number(items, i, single),
            Kind::Dot => {
                *i += 1;
                Expr::Op(Class::Ord, ".".to_owned())
            }
            Kind::Word => {
                *i += 1;
                self.command(items, i, token, item)
            }
            Kind::Symbol => {
                *i += 1;
                self.control_symbol(token, item)
            }
            Kind::Other => {
                *i += 1;
                self.other(token, item)
            }
            Kind::Close => {
                *i += 1;
                self.unread("math/latex-brace-unbalanced", item, &token.text)
            }
            Kind::Caret | Kind::Underscore => {
                *i += 1;
                self.unread("math/latex-script-misplaced", item, &token.text)
            }
            Kind::Open | Kind::Space | Kind::Comment => {
                *i += 1;
                Expr::Opaque(token.text.clone())
            }
        })
    }

    /// Digits, with a decimal part when a point sits between digits.
    fn number(&mut self, items: &[Item], i: &mut usize, single: bool) -> Expr {
        let start = *i;
        let mut j = start + 1;
        if !single {
            while is_kind(items.get(j), Kind::Digit) {
                j += 1;
            }
            if is_kind(items.get(j), Kind::Dot) && is_kind(items.get(j + 1), Kind::Digit) {
                j += 1;
                while is_kind(items.get(j), Kind::Digit) {
                    j += 1;
                }
            }
        }
        *i = j;
        Expr::Num(print(&items[start..j]))
    }

    fn other(&mut self, token: &Token, item: &Item) -> Expr {
        let c = token.text.chars().next().unwrap_or(' ');
        if let Some((class, glyph)) = symbols::ascii_op(c) {
            return Expr::Op(class, glyph.to_owned());
        }
        if c == '~' {
            return Expr::Space("~".to_owned());
        }
        if c.is_ascii() {
            return self.unread("math/latex-character-unread", item, &token.text);
        }
        match symbols::by_glyph(&token.text) {
            Some(sym) => symbol(sym),
            None => Expr::Ident(token.text.clone()),
        }
    }

    fn control_symbol(&mut self, token: &Token, item: &Item) -> Expr {
        let name = &token.text[1..];
        if symbols::is_space(name) {
            return Expr::Space(name.to_owned());
        }
        match symbols::by_name(name) {
            Some(sym) if !name.is_empty() => symbol(sym),
            _ => self.unread("math/latex-command-unread", item, &token.text),
        }
    }

    fn command(&mut self, items: &[Item], i: &mut usize, token: &Token, item: &Item) -> Expr {
        let name = &token.text[1..];
        let after = *i;
        let expr = match name {
            _ if symbols::is_fraction(name) => {
                let num = self.atom(items, i, true);
                let den = self.atom(items, i, true);
                num.zip(den).map(|(num, den)| Expr::Frac {
                    name: name.to_owned(),
                    num: Box::new(num),
                    den: Box::new(den),
                })
            }
            _ if symbols::is_extensible(name) => self.extensible(items, i, name),
            _ if symbols::is_accent(name) => self.atom(items, i, true).map(|body| Expr::Accent {
                name: name.to_owned(),
                body: Box::new(body),
            }),
            _ if symbols::is_alphabet(name) => {
                self.atom(items, i, true).map(|body| Expr::Alphabet {
                    name: name.to_owned(),
                    body: Box::new(body),
                })
            }
            _ if symbols::is_sized(name) => self.delimiter(items, i).map(|delim| Expr::Sized {
                name: name.to_owned(),
                delim,
            }),
            "operatorname" => match items.get(next(items, *i)) {
                Some(Item::Group(g)) => {
                    let text = print(&g.items);
                    if !text.is_empty() && text.chars().all(|c| c.is_ascii_alphabetic()) {
                        *i = next(items, *i) + 1;
                        Some(Expr::Func(text))
                    } else {
                        None
                    }
                }
                _ => None,
            },
            "begin" => self.environment(items, i),
            "end" => {
                return self.unread("math/latex-environment-unmatched", item, &token.text);
            }
            "sqrt" => self.sqrt(items, i),
            "text" | "mbox" | "textrm" => match items.get(next(items, *i)) {
                Some(Item::Group(g)) => {
                    *i = next(items, *i) + 1;
                    if g.close.is_none() {
                        self.flag("math/latex-brace-unbalanced", item);
                    }
                    Some(Expr::Text(print(&g.items)))
                }
                _ => None,
            },
            "left" => self.fenced(items, i),
            "right" => {
                return self.unread("math/latex-fence-unmatched", item, &token.text);
            }
            _ if symbols::is_space(name) => return Expr::Space(name.to_owned()),
            _ if symbols::is_style(name) => return Expr::Style(name.to_owned()),
            _ if symbols::is_function(name) => return Expr::Func(name.to_owned()),
            _ => {
                return match symbols::by_name(name) {
                    Some(sym) => symbol(sym),
                    None => self.unread("math/latex-command-unread", item, &token.text),
                };
            }
        };
        match expr {
            Some(e) => e,
            None => {
                // Its arguments were not there: the command alone is the leaf,
                // and what followed is read as it comes.
                *i = after;
                self.unread("math/latex-argument-missing", item, &token.text)
            }
        }
    }

    /// `\begin{env} … \end{env}`; `*i` is just past `\begin`.
    fn environment(&mut self, items: &[Item], i: &mut usize) -> Option<Expr> {
        let j = next(items, *i);
        let Item::Group(g) = items.get(j)? else {
            return None;
        };
        let env = print(&g.items);
        if !symbols::is_environment(&env) {
            return None;
        }
        // The `\end` that closes it, past any environments inside.
        let mut depth = 1;
        let mut k = j + 1;
        let end = loop {
            if let Item::Token(t) = items.get(k)?
                && t.kind == Kind::Word
            {
                match t.text.as_str() {
                    "\\begin" => depth += 1,
                    "\\end" => {
                        depth -= 1;
                        if depth == 0 {
                            break k;
                        }
                    }
                    _ => {}
                }
            }
            k += 1;
        };
        let after = next(items, end + 1);
        let Item::Group(named) = items.get(after)? else {
            return None;
        };
        if print(&named.items) != env {
            return None;
        }
        let rows = self.cells(&items[j + 1..end]);
        *i = after + 1;
        Some(Expr::Matrix { env, rows })
    }

    /// The rows and cells of an environment's body: `&` between cells and
    /// `\\` between rows, not counting those of environments inside. A final
    /// `\\` leaves no empty row after it.
    fn cells(&mut self, body: &[Item]) -> Vec<Vec<Expr>> {
        let (mut rows, mut row) = (Vec::new(), Vec::new());
        let (mut start, mut depth) = (0, 0_i32);
        for (k, item) in body.iter().enumerate() {
            let Item::Token(t) = item else { continue };
            match (t.kind, t.text.as_str()) {
                (Kind::Word, "\\begin") => depth += 1,
                (Kind::Word, "\\end") => depth -= 1,
                (Kind::Other, "&") if depth == 0 => {
                    row.push(self.row(&body[start..k]));
                    start = k + 1;
                }
                (Kind::Symbol, "\\\\") if depth == 0 => {
                    row.push(self.row(&body[start..k]));
                    rows.push(std::mem::take(&mut row));
                    start = k + 1;
                }
                _ => {}
            }
        }
        let last_empty = row.is_empty() && body[start..].iter().all(Item::is_trivia);
        if !(last_empty && !rows.is_empty()) {
            row.push(self.row(&body[start..]));
            rows.push(row);
        }
        rows
    }

    /// `\xrightarrow[under]{over}`; `*i` is just past the command.
    fn extensible(&mut self, items: &[Item], i: &mut usize, name: &str) -> Option<Expr> {
        let j = next(items, *i);
        let mut under = None;
        if matches!(items.get(j), Some(Item::Token(t)) if t.kind == Kind::Other && t.text == "[") {
            let close = (j + 1..items.len()).find(
                |&k| matches!(&items[k], Item::Token(t) if t.kind == Kind::Other && t.text == "]"),
            )?;
            under = Some(Box::new(self.row(&items[j + 1..close])));
            *i = close + 1;
        }
        let over = self.atom(items, i, true)?;
        Some(Expr::Extensible {
            name: name.to_owned(),
            over: Box::new(over),
            under,
        })
    }

    fn sqrt(&mut self, items: &[Item], i: &mut usize) -> Option<Expr> {
        let j = next(items, *i);
        let mut index = None;
        if matches!(items.get(j), Some(Item::Token(t)) if t.kind == Kind::Other && t.text == "[") {
            let close = (j + 1..items.len()).find(
                |&k| matches!(&items[k], Item::Token(t) if t.kind == Kind::Other && t.text == "]"),
            )?;
            index = Some(Box::new(self.row(&items[j + 1..close])));
            *i = close + 1;
        }
        let body = self.atom(items, i, true)?;
        Some(Expr::Sqrt {
            index,
            body: Box::new(body),
        })
    }

    /// `\left⟨delimiter⟩ … \right⟨delimiter⟩`; `*i` is just past `\left`.
    fn fenced(&mut self, items: &[Item], i: &mut usize) -> Option<Expr> {
        let open = self.delimiter(items, i)?;
        let from = *i;
        let mut depth = 1;
        let mut j = from;
        while let Some(it) = items.get(j) {
            if let Item::Token(t) = it
                && t.kind == Kind::Word
            {
                match t.text.as_str() {
                    "\\left" => depth += 1,
                    "\\right" => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            j += 1;
        }
        items.get(j)?;
        let body = self.row(&items[from..j]);
        *i = j + 1;
        let close = self.delimiter(items, i)?;
        Some(Expr::Fenced {
            open,
            close,
            body: Box::new(body),
        })
    }

    /// A delimiter after `\left` or `\right`, as its Unicode form (empty for
    /// the null delimiter `.`). Consumes it when it reads one.
    fn delimiter(&mut self, items: &[Item], i: &mut usize) -> Option<String> {
        let j = next(items, *i);
        let Item::Token(t) = items.get(j)? else {
            return None;
        };
        let glyph = match t.kind {
            Kind::Dot => String::new(),
            Kind::Other => {
                let c = t.text.chars().next()?;
                if "()[]|/<>".contains(c) {
                    t.text.clone()
                } else {
                    delimiter_symbol(symbols::by_glyph(&t.text))?
                }
            }
            Kind::Word | Kind::Symbol => delimiter_symbol(symbols::by_name(&t.text[1..]))?,
            _ => return None,
        };
        *i = j + 1;
        Some(glyph)
    }
}

fn delimiter_symbol(sym: Option<&crate::tables::Symbol>) -> Option<String> {
    let sym = sym?;
    matches!(sym.class, Class::Open | Class::Close | Class::Fence).then(|| sym.glyph.to_owned())
}

fn symbol(sym: &crate::tables::Symbol) -> Expr {
    match sym.class {
        Class::Alpha => Expr::Ident(sym.glyph.to_owned()),
        class => Expr::Op(class, sym.glyph.to_owned()),
    }
}
