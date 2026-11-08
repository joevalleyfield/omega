//! The LaTeX notation: pinned readings and canonical writings, then the laws
//! as properties. Support is wanted whether or not any document uses a
//! construct, so the trees are constructed, not taken from a corpus.

use omega_math::tables::{
    ACCENTS, ALPHABETS, ENVIRONMENTS, FRACTIONS, FUNCTIONS, SIZED, SPACES, STYLES, SYMBOLS,
};
use omega_math::{Class, Expr, decode, encode, parse, read};
use proptest::prelude::*;

fn ident(s: &str) -> Expr {
    Expr::Ident(s.to_owned())
}
fn num(s: &str) -> Expr {
    Expr::Num(s.to_owned())
}
fn op(class: Class, glyph: &str) -> Expr {
    Expr::Op(class, glyph.to_owned())
}
fn boxed(e: Expr) -> Box<Expr> {
    Box::new(e)
}

fn codes(source: &str) -> Vec<&'static str> {
    read(source).diags.into_iter().map(|d| d.code).collect()
}

// ---- readings ----

#[test]
fn letters_numbers_and_symbols() {
    assert_eq!(
        read("\\alpha + 2.5x").expr,
        Expr::Row(vec![
            ident("α"),
            op(Class::Bin, "+"),
            num("2.5"),
            ident("x")
        ])
    );
    // Spaces and comments mean nothing.
    assert_eq!(read("a  % note\n b").expr, read("ab").expr);
    // Two spellings of one symbol read the same.
    assert_eq!(read("a \\le b").expr, read("a \\leq b").expr);
    assert_eq!(read("a \\leq b").expr.clone(), read("a\\leq b").expr);
}

#[test]
fn scripts_attach_to_the_atom_before_them() {
    let x_sq = Expr::Script {
        base: boxed(ident("x")),
        sub: None,
        sup: Some(boxed(num("2"))),
        limits: None,
    };
    assert_eq!(read("x^2").expr, x_sq);
    assert_eq!(read("x^{2}").expr, x_sq);
    // A script takes one token: `x^23` is `x^2` and then 3.
    assert_eq!(read("x^23").expr, Expr::Row(vec![x_sq.clone(), num("3")]));
    // Either order, and a braced base is the whole group.
    assert_eq!(read("x_1^2").expr, read("x^2_1").expr);
    assert_eq!(
        read("{xy}^2").expr,
        Expr::Script {
            base: boxed(Expr::Row(vec![ident("x"), ident("y")])),
            sub: None,
            sup: Some(boxed(num("2"))),
            limits: None,
        }
    );
    // With nothing before it, the base is empty.
    assert_eq!(
        read("^2").expr,
        Expr::Script {
            base: boxed(Expr::Row(vec![])),
            sub: None,
            sup: Some(boxed(num("2"))),
            limits: None,
        }
    );
}

#[test]
fn commands_with_arguments() {
    assert_eq!(
        read("\\frac12").expr,
        Expr::Frac {
            name: "frac".into(),
            num: boxed(num("1")),
            den: boxed(num("2"))
        }
    );
    assert_eq!(
        read("\\sqrt[3]{x}").expr,
        Expr::Sqrt {
            index: Some(boxed(num("3"))),
            body: boxed(ident("x"))
        }
    );
    assert_eq!(
        read("\\text{if } x").expr,
        Expr::Row(vec![Expr::Text("if ".into()), ident("x")])
    );
    assert_eq!(
        read("\\left( x \\right]").expr,
        Expr::Fenced {
            open: "(".into(),
            close: "]".into(),
            body: boxed(ident("x"))
        }
    );
    assert_eq!(
        read("\\sin x").expr,
        Expr::Row(vec![Expr::Func("sin".into()), ident("x")])
    );
    assert_eq!(
        read("a\\,b").expr,
        Expr::Row(vec![ident("a"), Expr::Space(",".into()), ident("b")])
    );
}

#[test]
fn what_is_not_read_stays_as_written_with_a_code() {
    let d = read("a \\foo b");
    assert_eq!(
        d.expr,
        Expr::Row(vec![ident("a"), Expr::Opaque("\\foo".into()), ident("b")])
    );
    assert_eq!(codes("a \\foo b"), ["math/latex-command-unread"]);
    assert_eq!(codes("{x"), ["math/latex-brace-unbalanced"]);
    assert_eq!(codes("x}"), ["math/latex-brace-unbalanced"]);
    assert_eq!(codes("x^"), ["math/latex-argument-missing"]);
    assert_eq!(codes("\\frac{a}"), ["math/latex-argument-missing"]);
    assert_eq!(codes("\\right)"), ["math/latex-fence-unmatched"]);
    assert_eq!(codes("x^2^3"), ["math/latex-script-repeated"]);
    assert_eq!(codes("a ? b"), ["math/latex-character-unread"]);
    assert_eq!(codes("\\alpha + \\frac{1}{2}"), Vec::<&str>::new());
}

#[test]
fn the_rest_of_what_docutils_defines() {
    let b = |e: Expr| Box::new(e);
    assert_eq!(
        read("\\binom{n}{k} \\dfrac12").expr,
        Expr::Row(vec![
            Expr::Frac {
                name: "binom".into(),
                num: b(ident("n")),
                den: b(ident("k"))
            },
            Expr::Frac {
                name: "dfrac".into(),
                num: b(num("1")),
                den: b(num("2"))
            },
        ])
    );
    assert_eq!(
        read("\\hat x").expr,
        Expr::Accent {
            name: "hat".into(),
            body: b(ident("x"))
        }
    );
    assert_eq!(
        read("\\underbrace{x}_n").expr,
        Expr::Script {
            base: b(Expr::Accent {
                name: "underbrace".into(),
                body: b(ident("x"))
            }),
            sub: Some(b(ident("n"))),
            sup: None,
            limits: None,
        }
    );
    assert_eq!(
        read("\\mathbb R").expr,
        Expr::Alphabet {
            name: "mathbb".into(),
            body: b(ident("R"))
        }
    );
    assert_eq!(
        read("\\displaystyle \\bigl( x \\bigr)").expr,
        Expr::Row(vec![
            Expr::Style("displaystyle".into()),
            Expr::Sized {
                name: "bigl".into(),
                delim: "(".into()
            },
            ident("x"),
            Expr::Sized {
                name: "bigr".into(),
                delim: ")".into()
            },
        ])
    );
    // Named operators: the same function however it is spelled.
    assert_eq!(read("\\operatorname{sin}").expr, read("\\sin").expr);
    assert_eq!(
        read("\\operatorname{rank} A").expr,
        Expr::Row(vec![Expr::Func("rank".into()), ident("A")])
    );
    assert_eq!(
        read("\\pmod n").expr,
        Expr::Row(vec![Expr::Func("pmod".into()), ident("n")])
    );
}

#[test]
fn what_docutils_handles_in_code() {
    let b = |e: Expr| Box::new(e);
    // Text aliases mean the same as \text.
    assert_eq!(read("\\mbox{a b}").expr, Expr::Text("a b".into()));
    assert_eq!(read("\\textrm{a b}").expr, read("\\text{a b}").expr);
    assert_eq!(
        read("\\not\\equiv").expr,
        Expr::Accent {
            name: "not".into(),
            body: b(op(Class::Rel, "\u{2261}"))
        }
    );
    assert_eq!(
        read("\\overset{a}{b}").expr,
        Expr::Frac {
            name: "overset".into(),
            num: b(ident("a")),
            den: b(ident("b"))
        }
    );
    assert_eq!(
        read("\\boxed{x} \\phantom{y}").expr,
        Expr::Row(vec![
            Expr::Accent {
                name: "boxed".into(),
                body: b(ident("x"))
            },
            Expr::Accent {
                name: "phantom".into(),
                body: b(ident("y"))
            },
        ])
    );
    // `\limits` belongs to the scripts after it, on the operator before it.
    assert_eq!(
        read("\\sum\\limits_i^n").expr,
        Expr::Script {
            base: b(op(Class::Big, "\u{2211}")),
            sub: Some(b(ident("i"))),
            sup: Some(b(ident("n"))),
            limits: Some("limits".into()),
        }
    );
    assert_eq!(codes("\\sum\\limits"), ["math/latex-command-unread"]);
    assert_eq!(codes("\\limits_i"), ["math/latex-command-unread"]);
    // A negation takes one token, and canonical writing keeps it bare.
    assert_eq!(written(&read("\\not{\\equiv}").expr), "\\not\\equiv");
    assert!(encode(&read("\\not{ab}").expr).is_err());
}

#[test]
fn environments_hold_rows_and_cells() {
    let cell = |s: &str| ident(s);
    assert_eq!(
        read("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}").expr,
        Expr::Matrix {
            env: "pmatrix".into(),
            rows: vec![vec![cell("a"), cell("b")], vec![cell("c"), cell("d")]],
        }
    );
    // A final `\\` leaves no empty row; an empty cell is kept.
    assert_eq!(
        read("\\begin{cases} x & y \\\\ \\end{cases}").expr,
        Expr::Matrix {
            env: "cases".into(),
            rows: vec![vec![cell("x"), cell("y")]]
        }
    );
    assert_eq!(
        read("\\begin{matrix} a & \\\\ & d \\end{matrix}").expr,
        Expr::Matrix {
            env: "matrix".into(),
            rows: vec![
                vec![cell("a"), Expr::Row(vec![])],
                vec![Expr::Row(vec![]), cell("d")]
            ],
        }
    );
    assert_eq!(
        read("\\begin{matrix}\\end{matrix}").expr,
        Expr::Matrix {
            env: "matrix".into(),
            rows: vec![vec![Expr::Row(vec![])]]
        }
    );
    // The separators of an environment inside a cell belong to it.
    let outer = read("\\begin{matrix} \\begin{matrix} a & b \\end{matrix} & c \\end{matrix}").expr;
    let Expr::Matrix { rows, .. } = outer else {
        panic!("not a matrix")
    };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), 2);
}

#[test]
fn constructs_that_are_not_complete_stay_as_written() {
    assert_eq!(codes("\\hat"), ["math/latex-argument-missing"]);
    assert_eq!(codes("\\bigl"), ["math/latex-argument-missing"]);
    assert_eq!(codes("\\begin{pmatrix} a"), ["math/latex-argument-missing"]);
    assert_eq!(
        codes("\\begin{nothing} a \\end{nothing}"),
        [
            "math/latex-argument-missing",
            "math/latex-environment-unmatched"
        ]
    );
    assert_eq!(
        codes("a \\end{matrix}"),
        ["math/latex-environment-unmatched"]
    );
    assert_eq!(
        codes("\\operatorname{a b}"),
        ["math/latex-argument-missing"]
    );
    assert_eq!(codes("a & b"), ["math/latex-character-unread"]);
}

#[test]
fn symbols_that_share_a_form_keep_their_classes() {
    let delimiters = read("\\lvert x \\rvert");
    assert_eq!(
        delimiters.expr,
        Expr::Row(vec![
            op(Class::Open, "|"),
            ident("x"),
            op(Class::Close, "|")
        ])
    );
    assert!(delimiters.diags.is_empty());
    // Written back by class: an ASCII bar is a fence, so these two are not.
    assert_eq!(written(&delimiters.expr), "\\lvert x\\rvert");
    assert_eq!(written(&op(Class::Fence, "|")), "|");
    assert_eq!(
        read("a~b").expr,
        Expr::Row(vec![ident("a"), Expr::Space("~".into()), ident("b")])
    );
    assert_eq!(read("\\hbar").expr, ident("ℏ"));
    assert_eq!(
        read("a \\nleqq b").expr,
        Expr::Row(vec![ident("a"), op(Class::Rel, "≦\u{338}"), ident("b")])
    );
    // The classic operators are functions, whichever table docutils files them in.
    assert_eq!(
        read("\\lim_{n}").expr,
        Expr::Script {
            base: Box::new(Expr::Func("lim".into())),
            sub: Some(Box::new(ident("n"))),
            sup: None,
            limits: None,
        }
    );
}

#[test]
fn every_name_in_the_tables_reads_without_a_diagnostic() {
    for sym in SYMBOLS {
        let d = read(&format!("\\{}", sym.name));
        assert!(d.diags.is_empty(), "\\{}: {:?}", sym.name, d.diags);
        assert!(
            matches!(d.expr, Expr::Ident(_) | Expr::Op(..)),
            "\\{}: {:?}",
            sym.name,
            d.expr
        );
    }
    for f in FUNCTIONS {
        assert_eq!(read(&format!("\\{f}")).expr, Expr::Func((*f).to_owned()));
    }
    for sp in SPACES {
        let d = read(&format!("\\{sp}"));
        assert_eq!(d.expr, Expr::Space((*sp).to_owned()));
        assert!(d.diags.is_empty());
    }
    for st in STYLES {
        assert_eq!(read(&format!("\\{st}")).expr, Expr::Style((*st).to_owned()));
    }
}

#[test]
fn no_command_name_belongs_to_two_tables() {
    let mut seen = std::collections::HashMap::new();
    let tables: [(&str, Vec<&str>); 8] = [
        ("symbols", SYMBOLS.iter().map(|s| s.name).collect()),
        ("functions", FUNCTIONS.to_vec()),
        ("spaces", SPACES.to_vec()),
        ("fractions", FRACTIONS.to_vec()),
        ("accents", ACCENTS.to_vec()),
        ("alphabets", ALPHABETS.to_vec()),
        ("styles", STYLES.to_vec()),
        ("sized", SIZED.to_vec()),
    ];
    for (table, names) in &tables {
        for name in names {
            if let Some(other) = seen.insert(*name, *table) {
                assert_eq!(other, *table, "{name:?} is in both {other} and {table}");
            }
        }
    }
    for special in [
        "sqrt",
        "text",
        "left",
        "right",
        "begin",
        "end",
        "operatorname",
    ] {
        assert!(!seen.contains_key(special), "{special} is also in a table");
    }
}

// ---- the canonical writing ----

fn written(e: &Expr) -> String {
    encode(e).expect("expressible")
}

#[test]
fn canonical_writing_is_minimal_and_readable() {
    for (text, canonical) in [
        ("x^{2}", "x^2"),
        ("x ^ { 12 }", "x^{12}"),
        ("\\frac12", "\\frac{1}{2}"),
        ("\\sqrt [ 3 ] x", "\\sqrt[3]{x}"),
        ("\\sum_{i=1}^{n}i", "\\sum_{i=1}^n i"),
        ("\\left ( x \\right )", "\\left(x\\right)"),
        ("\\sin  x", "\\sin x"),
        ("a \\le b", "a\\leq b"),
        ("x^2 3", "x^2 3"),
        ("1 2", "1 2"),
        ("{xy}^2", "{xy}^2"),
        ("\\alpha x", "\\alpha x"),
        ("\\alpha2", "\\alpha2"),
        ("\\text{ if }", "\\text{ if }"),
        ("x_i^2", "x_i^2"),
        ("\\binom12", "\\binom{1}{2}"),
        ("\\hat x", "\\hat{x}"),
        ("\\mathbb R", "\\mathbb{R}"),
        ("\\operatorname{sin} x", "\\sin x"),
        ("\\operatorname{rank}A", "\\operatorname{rank} A"),
        ("\\bigl ( x \\bigr )", "\\bigl(x\\bigr)"),
        (
            "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}",
            "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        ),
    ] {
        let e = read(text).expr;
        assert_eq!(written(&e), canonical, "writing {text:?}");
        assert_eq!(read(canonical).expr, e, "reading {canonical:?} back");
    }
}

#[test]
fn a_tree_that_cannot_be_written_is_refused() {
    // A point between two numbers would read as one decimal number.
    let tree = Expr::Row(vec![num("3"), op(Class::Ord, "."), num("5")]);
    assert!(encode(&tree).is_err());
    // A symbol that reads back in another class.
    assert!(encode(&op(Class::Rel, "+")).is_err());
    assert!(encode(&Expr::Text("a}".into())).is_err());
}

// ---- the laws ----

// ---- beyond docutils, wanted by the harvest of real conversations ----

#[test]
fn dots_are_aliases_of_symbols_the_tables_have() {
    // `\dots` is amsmath's contextual command, which docutils lacks (it has
    // the explicit `\dotsc` and the like); it reads as the plain TeX ellipsis.
    assert_eq!(read("a \\dots b").expr, read("a \\ldots b").expr);
    assert!(codes("a \\to \\dots \\to b").is_empty());
    // The canonical writing is whatever the tables prefer for the ellipsis.
    assert_eq!(
        written(&read("\\dots").expr),
        written(&read("\\ldots").expr)
    );
}

#[test]
fn extensible_arrows_hold_a_label_over_and_under() {
    let over = Expr::Extensible {
        name: "xrightarrow".to_owned(),
        over: boxed(ident("f")),
        under: None,
    };
    assert_eq!(read("\\xrightarrow{f}").expr, over);
    let both = Expr::Extensible {
        name: "xrightarrow".to_owned(),
        over: boxed(Expr::Text("step 1".to_owned())),
        under: Some(boxed(ident("g"))),
    };
    assert_eq!(read("\\xrightarrow[g]{\\text{step 1}}").expr, both);
    assert!(codes("\\xrightarrow[g]{\\text{step 1}}").is_empty());
    assert_eq!(written(&both), "\\xrightarrow[g]{\\text{step 1}}");
    assert_eq!(written(&over), "\\xrightarrow{f}");
    // Inside a longer chain, as written by a model.
    let chain = "\\text{a} \\xrightarrow{\\text{one}} \\text{b} \\xleftarrow{x} c";
    assert!(codes(chain).is_empty());
    assert_eq!(
        read(chain).expr,
        decode(&parse(&written(&read(chain).expr))).expr
    );
    // Without its argument the command stays as written, with a code.
    assert_eq!(codes("\\xrightarrow"), ["math/latex-argument-missing"]);
}

/// 1500 cases by default; `PROPTEST_CASES=N` runs more.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1500)
}

fn tokens() -> impl Strategy<Value = String> {
    let pieces = [
        "x",
        "y",
        "n",
        "2",
        "13",
        ".",
        "^",
        "_",
        "{",
        "}",
        "\\frac",
        "\\sqrt",
        "[",
        "]",
        "\\left",
        "\\right",
        "(",
        ")",
        "|",
        "\\alpha",
        "\\sin",
        "\\sum",
        " ",
        "\n",
        "+",
        "-",
        "=",
        "\\leq",
        "\\text",
        "\\,",
        "\\begin{pmatrix}",
        "\\begin{cases}",
        "\\end{pmatrix}",
        "\\end{cases}",
        "&",
        "\\\\",
        "\\hat",
        "\\mathbb",
        "\\binom",
        "\\bigl",
        "\\bigr",
        "\\displaystyle",
        "\\operatorname",
        "{pmatrix}",
        "\\mod",
        "%c\n",
        "\\foo",
        "\\not",
        "\\limits",
        "\\nolimits",
        "\\overset",
        "\\mbox",
        "\\boxed",
        "\\equiv",
        "&",
        "\\{",
        "\\}",
        "\\",
        "é",
        "\\infty",
        ",",
        "!",
    ];
    prop::collection::vec(prop::sample::select(pieces.to_vec()), 0..18).prop_map(|v| v.concat())
}

fn symbol_ops() -> Vec<Expr> {
    SYMBOLS
        .iter()
        .filter(|s| s.class != Class::Alpha)
        .map(|s| Expr::Op(s.class, s.glyph.to_owned()))
        .chain(
            [
                "+", "\u{2212}", "\u{2217}", "/", "=", "<", ">", "\u{2236}", "(", "[", ")", "]",
                "|", ",", ";", "!", ".",
            ]
            .iter()
            .map(|g| {
                let class = match *g {
                    "(" | "[" => Class::Open,
                    ")" | "]" => Class::Close,
                    "|" => Class::Fence,
                    "," | ";" => Class::Punct,
                    "=" | "<" | ">" | "\u{2236}" => Class::Rel,
                    "!" | "." => Class::Ord,
                    _ => Class::Bin,
                };
                Expr::Op(class, (*g).to_owned())
            }),
        )
        .collect()
}

fn leaves() -> impl Strategy<Value = Expr> {
    let greek: Vec<Expr> = SYMBOLS
        .iter()
        .filter(|s| s.preferred && s.class == Class::Alpha)
        .map(|s| Expr::Ident(s.glyph.to_owned()))
        .collect();
    let functions: Vec<Expr> = FUNCTIONS
        .iter()
        .map(|f| Expr::Func((*f).to_owned()))
        .collect();
    let spaces: Vec<Expr> = SPACES
        .iter()
        .chain(&["~"])
        .map(|f| Expr::Space((*f).to_owned()))
        .collect();
    let styles: Vec<Expr> = STYLES
        .iter()
        .map(|f| Expr::Style((*f).to_owned()))
        .collect();
    let sized = (
        prop::sample::select(SIZED.to_vec()),
        prop::sample::select(vec![
            "(", ")", "[", "]", "|", "", "{", "\u{27e8}", "\u{2016}",
        ]),
    )
        .prop_map(|(name, delim)| Expr::Sized {
            name: name.to_owned(),
            delim: delim.to_owned(),
        });
    prop_oneof![
        3 => "[0-9]{1,3}".prop_map(Expr::Num),
        1 => prop::sample::select(styles),
        1 => sized,
        1 => "[a-zA-Z]{2,7}".prop_map(Expr::Func),
        1 => "[0-9]{1,2}\\.[0-9]{1,2}".prop_map(Expr::Num),
        4 => "[a-zA-Z]".prop_map(Expr::Ident),
        1 => prop::sample::select(greek).prop_map(|e| e),
        1 => prop::sample::select(vec![ident("é"), ident("ж")]),
        4 => prop::sample::select(symbol_ops()),
        1 => prop::sample::select(functions),
        1 => prop::sample::select(spaces),
        1 => "[a-zA-Z0-9 ,]{0,6}".prop_map(Expr::Text),
        1 => "zz[a-z]{1,4}".prop_map(|n| Expr::Opaque(format!("\\{n}"))),
    ]
}

fn delimiters() -> impl Strategy<Value = (String, String)> {
    prop::sample::select(vec![
        ("(", ")"),
        ("[", "]"),
        ("|", "|"),
        ("", ")"),
        ("{", "}"),
        ("\u{27e8}", "\u{27e9}"),
        ("\u{2016}", "\u{2016}"),
        ("(", ""),
    ])
    .prop_map(|(a, b)| (a.to_owned(), b.to_owned()))
}

fn trees() -> impl Strategy<Value = Expr> {
    leaves()
        .prop_recursive(4, 32, 4, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..4).prop_map(Expr::Row),
                (
                    prop::sample::select(FRACTIONS.to_vec()),
                    inner.clone(),
                    inner.clone()
                )
                    .prop_map(|(name, n, d)| Expr::Frac {
                        name: name.to_owned(),
                        num: Box::new(n),
                        den: Box::new(d)
                    }),
                (
                    prop::sample::select(vec!["xrightarrow", "xleftarrow", "xmapsto"]),
                    inner.clone(),
                    prop::option::of(inner.clone())
                )
                    .prop_map(|(name, o, u)| Expr::Extensible {
                        name: name.to_owned(),
                        over: Box::new(o),
                        under: u.map(Box::new)
                    }),
                (prop::sample::select(ACCENTS.to_vec()), inner.clone()).prop_map(|(name, b)| {
                    Expr::Accent {
                        name: name.to_owned(),
                        body: Box::new(b),
                    }
                }),
                (prop::sample::select(ALPHABETS.to_vec()), inner.clone()).prop_map(|(name, b)| {
                    Expr::Alphabet {
                        name: name.to_owned(),
                        body: Box::new(b),
                    }
                }),
                (
                    prop::sample::select(ENVIRONMENTS.to_vec()),
                    prop::collection::vec(prop::collection::vec(inner.clone(), 1..4), 1..4)
                )
                    .prop_map(|(env, rows)| Expr::Matrix {
                        env: env.to_owned(),
                        rows
                    }),
                (prop::option::of(inner.clone()), inner.clone()).prop_map(|(i, b)| Expr::Sqrt {
                    index: i.map(Box::new),
                    body: Box::new(b)
                }),
                // A script has a subscript, a superscript, or both, and
                // sometimes says where a big operator's go.
                (
                    inner.clone(),
                    inner.clone(),
                    inner.clone(),
                    0..3u8,
                    prop::option::of(prop::sample::select(vec!["limits", "nolimits"])),
                )
                    .prop_map(|(b, s, p, k, limits)| Expr::Script {
                        base: Box::new(b),
                        sub: (k != 1).then(|| Box::new(s)),
                        sup: (k != 0).then(|| Box::new(p)),
                        limits: limits.map(str::to_owned),
                    }),
                (delimiters(), inner).prop_map(|((o, c), b)| Expr::Fenced {
                    open: o,
                    close: c,
                    body: Box::new(b)
                }),
            ]
        })
        .prop_map(Expr::normalized)
}

fn has_opaque(e: &Expr) -> bool {
    match e {
        Expr::Opaque(_) => true,
        Expr::Row(v) => v.iter().any(has_opaque),
        Expr::Frac { num, den, .. } => has_opaque(num) || has_opaque(den),
        Expr::Extensible { over, under, .. } => {
            has_opaque(over) || under.as_deref().is_some_and(has_opaque)
        }
        Expr::Accent { body, .. } | Expr::Alphabet { body, .. } => has_opaque(body),
        Expr::Matrix { rows, .. } => rows.iter().flatten().any(has_opaque),
        Expr::Sqrt { index, body } => index.as_deref().is_some_and(has_opaque) || has_opaque(body),
        Expr::Script { base, sub, sup, .. } => {
            has_opaque(base)
                || sub.as_deref().is_some_and(has_opaque)
                || sup.as_deref().is_some_and(has_opaque)
        }
        Expr::Fenced { body, .. } => has_opaque(body),
        _ => false,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// L1 and L2: parsing never fails and printing gives the input back,
    /// whatever the input is.
    #[test]
    fn printing_the_syntax_tree_gives_back_any_string(s in any::<String>()) {
        prop_assert_eq!(parse(&s).to_string(), s);
    }

    #[test]
    fn printing_gives_back_token_soup(s in tokens()) {
        prop_assert_eq!(parse(&s).to_string(), s);
    }

    /// L11: a tree the notation can write reads back as itself, with no
    /// diagnostic except for the leaves that were opaque to begin with.
    #[test]
    fn what_is_written_reads_back_the_same(t in trees()) {
        if let Ok(text) = encode(&t) {
            let back = read(&text);
            prop_assert_eq!(&back.expr, &t, "text {:?}", text);
            let unread = back.diags.iter().all(|d| d.code == "math/latex-command-unread");
            prop_assert!(unread && (has_opaque(&t) || back.diags.is_empty()), "{:?}", back.diags);
        }
    }

    /// Reading what anyone wrote, then writing it canonically, then reading
    /// that, changes nothing, and the canonical text is a fixed point.
    #[test]
    fn reading_writing_and_reading_again_changes_nothing(s in tokens()) {
        let meaning = decode(&parse(&s)).expr;
        if let Ok(canonical) = encode(&meaning) {
            let again = read(&canonical).expr;
            prop_assert_eq!(&again, &meaning, "from {:?} via {:?}", s, canonical);
            let rewritten = encode(&again);
            prop_assert_eq!(rewritten.as_deref(), Ok(canonical.as_str()));
        }
    }
}

/// The properties above only bind trees that can be written, so check that
/// most can: a notation that refused everything would pass them vacuously.
#[test]
fn most_trees_can_be_written() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::default();
    let (mut written, total) = (0, 400);
    for _ in 0..total {
        let tree = trees().new_tree(&mut runner).unwrap().current();
        written += usize::from(encode(&tree).is_ok());
    }
    eprintln!("{written}/{total} generated trees can be written");
    assert!(written * 10 >= total * 8, "only {written} of {total}");
}
