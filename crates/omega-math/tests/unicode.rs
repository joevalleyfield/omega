//! The Unicode notation: pinned readings and writings, then the laws as
//! properties, and the agreement with the LaTeX notation on what the two
//! share.

use omega_math::tables::SYMBOLS;
use omega_math::unicode::{encode, read};
use omega_math::{Class, Expr};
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
fn plus() -> Expr {
    op(Class::Bin, "+")
}
fn row(parts: Vec<Expr>) -> Expr {
    Expr::Row(parts)
}
fn script(base: Expr, sub: Option<Expr>, sup: Option<Expr>) -> Expr {
    Expr::Script {
        base: boxed(base),
        sub: sub.map(boxed),
        sup: sup.map(boxed),
        limits: None,
    }
}
fn frac(num: Expr, den: Expr) -> Expr {
    Expr::Frac {
        name: "frac".to_owned(),
        num: boxed(num),
        den: boxed(den),
    }
}
fn sqrt(index: Option<&str>, body: Expr) -> Expr {
    Expr::Sqrt {
        index: index.map(|i| boxed(num(i))),
        body: boxed(body),
    }
}

fn tree(source: &str) -> Expr {
    read(source).expr
}

fn codes(source: &str) -> Vec<&'static str> {
    read(source).diags.into_iter().map(|d| d.code).collect()
}

fn written(e: &Expr) -> String {
    encode(e).expect("expressible")
}

// ---- readings ----

#[test]
fn symbols_letters_and_numbers() {
    assert_eq!(
        tree("a ≤ 3.5"),
        row(vec![ident("a"), op(Class::Rel, "≤"), num("3.5")])
    );
    assert_eq!(tree("α"), ident("α"));
    assert_eq!(tree("ж"), ident("ж"));
    assert_eq!(tree("∑"), op(Class::Big, "∑"));
    // ASCII stands for the character TeX sets.
    assert_eq!(
        tree("a-b"),
        row(vec![ident("a"), op(Class::Bin, "\u{2212}"), ident("b")])
    );
    assert_eq!(
        tree("1.x"),
        row(vec![num("1"), op(Class::Ord, "."), ident("x")])
    );
    assert!(codes("a ≤ 3.5 + √x").is_empty());
}

#[test]
fn a_run_of_letters_is_a_function_only_when_it_is_exactly_one() {
    assert_eq!(
        tree("sin x"),
        row(vec![Expr::Func("sin".into()), ident("x")])
    );
    assert_eq!(
        tree("sinx"),
        row(vec![ident("s"), ident("i"), ident("n"), ident("x")])
    );
    assert_eq!(tree("lim"), Expr::Func("lim".into()));
    assert_eq!(tree("x y"), row(vec![ident("x"), ident("y")]));
}

#[test]
fn scripts_follow_their_base_in_either_spelling() {
    assert_eq!(tree("x²"), script(ident("x"), None, Some(num("2"))));
    assert_eq!(tree("x¹²"), script(ident("x"), None, Some(num("12"))));
    assert_eq!(
        tree("aᵢ₊₁"),
        script(
            ident("a"),
            Some(row(vec![ident("i"), plus(), num("1")])),
            None
        )
    );
    // Either order, one of each.
    let both = script(ident("x"), Some(ident("i")), Some(num("2")));
    assert_eq!(tree("xᵢ²"), both);
    assert_eq!(tree("x²ᵢ"), both);
    // Hand-written carets take an operand: a primary or a group.
    assert_eq!(tree("x^2"), script(ident("x"), None, Some(num("2"))));
    assert_eq!(
        tree("x^(n+1)"),
        script(
            ident("x"),
            None,
            Some(row(vec![ident("n"), plus(), num("1")]))
        )
    );
    assert_eq!(tree("x ^ 2"), tree("x²"));
    // A gap that finishes a pair is layout, as in `∑ᵢ₌₁ ⁿ⁺¹`; a lone script
    // character after a gap has nothing to finish and stays separate.
    assert_eq!(tree("xᵢ ²"), both);
    assert_eq!(tree("x² ᵢ"), both);
    assert_eq!(tree("∑ᵢ₌₁ ⁿ⁺¹"), tree("∑ᵢ₌₁ⁿ⁺¹"));
    assert_ne!(tree("x ²"), tree("x²"));
    assert_ne!(tree("x²  ²"), tree("x²"));
    assert_eq!(tree("x_i^2"), both);
    // A big operator's limits.
    assert_eq!(
        tree("∑ᵢ₌₀ⁿ aᵢ + c"),
        row(vec![
            script(
                op(Class::Big, "∑"),
                Some(row(vec![ident("i"), op(Class::Rel, "="), num("0")])),
                Some(ident("n"))
            ),
            script(ident("a"), Some(ident("i")), None),
            plus(),
            ident("c"),
        ])
    );
}

#[test]
fn parentheses_are_symbols_except_where_an_operand_is_wanted() {
    assert_eq!(
        tree("f(x)"),
        row(vec![
            ident("f"),
            op(Class::Open, "("),
            ident("x"),
            op(Class::Close, ")")
        ])
    );
    // After `^`, `√` and `⁄` they group and are consumed.
    assert_eq!(
        tree("√(x+1)"),
        sqrt(None, row(vec![ident("x"), plus(), num("1")]))
    );
    assert_eq!(
        tree("x^()"),
        script(ident("x"), None, Some(Expr::Row(vec![])))
    );
    // A group holds balanced parentheses of its own.
    assert_eq!(
        tree("x^((a))"),
        script(
            ident("x"),
            None,
            Some(row(vec![
                op(Class::Open, "("),
                ident("a"),
                op(Class::Close, ")")
            ]))
        )
    );
}

#[test]
fn fractions_and_roots_take_operands() {
    assert_eq!(tree("a⁄b"), frac(ident("a"), ident("b")));
    // The group before a slash is its numerator.
    assert_eq!(
        tree("(a+b)⁄2"),
        frac(row(vec![ident("a"), plus(), ident("b")]), num("2"))
    );
    // Otherwise the element before it, and the primary after it.
    assert_eq!(
        tree("1+a⁄bc"),
        row(vec![
            num("1"),
            plus(),
            frac(ident("a"), ident("b")),
            ident("c")
        ])
    );
    assert_eq!(
        tree("a⁄b⁄c"),
        frac(frac(ident("a"), ident("b")), ident("c"))
    );
    assert_eq!(
        tree("a⁄(b⁄c)"),
        frac(ident("a"), frac(ident("b"), ident("c")))
    );
    assert_eq!(
        tree("x²⁄y²"),
        frac(
            script(ident("x"), None, Some(num("2"))),
            script(ident("y"), None, Some(num("2")))
        )
    );
    assert_eq!(
        tree("√x²"),
        sqrt(None, script(ident("x"), None, Some(num("2"))))
    );
    assert_eq!(tree("∛8"), sqrt(Some("3"), num("8")));
    assert_eq!(tree("∜(a)"), sqrt(Some("4"), ident("a")));
    assert_eq!(tree("√√2"), sqrt(None, sqrt(None, num("2"))));
}

#[test]
fn accents_alphabets_text_and_spaces() {
    assert_eq!(
        tree("x\u{302}"),
        Expr::Accent {
            name: "hat".into(),
            body: boxed(ident("x"))
        }
    );
    assert_eq!(
        tree("ℝ"),
        Expr::Alphabet {
            name: "mathbb".into(),
            body: boxed(ident("R"))
        }
    );
    assert_eq!(
        tree("𝟎"),
        Expr::Alphabet {
            name: "mathbf".into(),
            body: boxed(num("0"))
        }
    );
    assert_eq!(tree("\"if x\""), Expr::Text("if x".into()));
    assert_eq!(
        tree("a\u{2009}b"),
        row(vec![ident("a"), Expr::Space(",".into()), ident("b")])
    );
}

#[test]
fn what_no_rule_reads_stays_as_written_with_a_code() {
    assert_eq!(
        tree("a @ b"),
        row(vec![ident("a"), Expr::Opaque("@".into()), ident("b")])
    );
    assert_eq!(codes("a @ b"), ["math/unicode-unread"]);
    assert_eq!(codes("x^"), ["math/unicode-missing-operand"]);
    assert_eq!(codes("√"), ["math/unicode-missing-operand"]);
    assert_eq!(codes("x^(a"), ["math/unicode-group-unclosed"]);
    assert_eq!(codes("\"abc"), ["math/unicode-text-unclosed"]);
    assert_eq!(codes("\u{302}"), ["math/unicode-orphan-mark"]);
    // A script with nothing before it has an empty base.
    assert_eq!(tree("²"), script(Expr::Row(vec![]), None, Some(num("2"))));
}

// ---- the canonical writing ----

#[test]
fn canonical_writing_uses_the_characters() {
    let sum = row(vec![
        script(
            op(Class::Big, "∑"),
            Some(row(vec![ident("i"), op(Class::Rel, "="), num("0")])),
            Some(ident("n")),
        ),
        script(ident("a"), Some(ident("i")), None),
        plus(),
        ident("c"),
    ]);
    assert_eq!(written(&sum), "∑ᵢ₌₀ⁿaᵢ+c");
    assert_eq!(written(&tree("x^2")), "x²");
    // A position with no script form uses the explicit spelling.
    assert_eq!(written(&script(ident("x"), None, Some(ident("q")))), "x^q");
    assert_eq!(
        written(&script(
            ident("x"),
            None,
            Some(row(vec![num("1"), num("2")]))
        )),
        "x^(1 2)"
    );
    assert_eq!(
        written(&script(
            ident("x"),
            Some(sqrt(None, num("2"))),
            Some(ident("n"))
        )),
        "x_(√2)ⁿ"
    );
    // Operands are bare when one primary is enough, and grouped when not.
    assert_eq!(written(&frac(ident("a"), ident("b"))), "a⁄b");
    assert_eq!(
        written(&frac(row(vec![ident("a"), plus(), ident("b")]), num("2"))),
        "(a+b)⁄2"
    );
    assert_eq!(
        written(&frac(ident("a"), row(vec![ident("b"), ident("c")]))),
        "a⁄(bc)"
    );
    assert_eq!(
        written(&frac(ident("a"), frac(ident("b"), ident("c")))),
        "a⁄(b⁄c)"
    );
    assert_eq!(
        written(&frac(frac(ident("a"), ident("b")), ident("c"))),
        "a⁄b⁄c"
    );
    assert_eq!(
        written(&frac(
            row(vec![
                op(Class::Open, "("),
                ident("a"),
                op(Class::Close, ")")
            ]),
            num("2")
        )),
        "((a))⁄2"
    );
    assert_eq!(
        written(&sqrt(None, row(vec![ident("x"), plus(), num("1")]))),
        "√(x+1)"
    );
    assert_eq!(written(&sqrt(Some("3"), num("8"))), "∛8");
    assert_eq!(written(&row(vec![sqrt(None, num("2")), num("3")])), "√2 3");
    assert_eq!(
        written(&Expr::Accent {
            name: "hat".into(),
            body: boxed(ident("x"))
        }),
        "x\u{302}"
    );
    assert_eq!(written(&Expr::Text("if x".into())), "\"if x\"");
}

#[test]
fn separators_go_only_where_a_reader_would_run_things_together() {
    let f = |n: &str| Expr::Func(n.to_owned());
    assert_eq!(written(&row(vec![f("sin"), ident("x")])), "sin x");
    assert_eq!(written(&row(vec![ident("x"), f("sin")])), "x sin");
    assert_eq!(written(&row(vec![f("sin"), f("cos")])), "sin cos");
    assert_eq!(written(&row(vec![ident("x"), ident("y")])), "xy");
    assert_eq!(
        written(&row(vec![ident("s"), ident("i"), ident("n")])),
        "si n"
    );
    assert_eq!(written(&row(vec![num("1"), num("2")])), "1 2");
    assert_eq!(written(&row(vec![f("sin"), num("2")])), "sin2");
    assert_eq!(
        written(&row(vec![
            script(f("sin"), None, Some(num("2"))),
            ident("x")
        ])),
        "sin²x"
    );
}

#[test]
fn a_tree_with_no_spelling_here_is_refused() {
    let refuses = |e: Expr| assert!(encode(&e).is_err(), "{e:?}");
    refuses(Expr::Fenced {
        open: "(".into(),
        close: ")".into(),
        body: boxed(ident("x")),
    });
    refuses(Expr::Matrix {
        env: "pmatrix".into(),
        rows: vec![vec![ident("a")]],
    });
    refuses(Expr::Style("displaystyle".into()));
    refuses(Expr::Script {
        base: boxed(op(Class::Big, "∑")),
        sub: Some(boxed(ident("i"))),
        sup: None,
        limits: Some("limits".into()),
    });
    refuses(sqrt(Some("5"), num("2")));
    refuses(Expr::Frac {
        name: "binom".into(),
        num: boxed(ident("n")),
        den: boxed(ident("k")),
    });
    // A base that is not one primary would take the script differently.
    refuses(script(
        row(vec![ident("a"), ident("b")]),
        None,
        Some(num("2")),
    ));
    refuses(script(frac(ident("a"), ident("b")), None, Some(num("2"))));
    refuses(script(sqrt(None, ident("x")), None, Some(num("2"))));
    // A symbol whose class the character does not carry.
    refuses(op(Class::Open, "|"));
    refuses(op(Class::Rel, "\u{2044}"));
    // A group whose parentheses do not close each other.
    refuses(frac(ident("a"), op(Class::Close, ")")));
    refuses(frac(num("1"), op(Class::Open, "(")));
    refuses(frac(op(Class::Close, ")"), num("2")));
    refuses(row(vec![num("1"), op(Class::Ord, "."), num("5")]));
    refuses(Expr::Text("say \"hi\"".into()));
    refuses(Expr::Opaque("\\foo".into()));
    refuses(Expr::Func("zork".into()));
    refuses(Expr::Space("qquad".into()));
    refuses(Expr::Alphabet {
        name: "mathrm".into(),
        body: boxed(ident("d")),
    });
}

// ---- agreeing with the LaTeX notation ----

#[test]
fn the_same_mathematics_is_the_same_tree_in_both_notations() {
    for (latex, unicode) in [
        ("x^2", "x²"),
        ("\\sum_{i=0}^n a_i + c", "∑ᵢ₌₀ⁿaᵢ+c"),
        ("\\frac{a+b}{2}", "(a+b)⁄2"),
        ("\\sqrt{x+1}", "√(x+1)"),
        ("\\sqrt[3]{8}", "∛8"),
        ("\\alpha \\leq \\beta", "α≤β"),
        ("\\mathbb{R}", "ℝ"),
        ("\\hat{x}", "x\u{302}"),
        ("\\sin x", "sin x"),
        ("f(x)", "f(x)"),
        ("a\\,b", "a\u{2009}b"),
    ] {
        let l = omega_math::read(latex);
        assert_eq!(l.expr, tree(unicode), "{latex} against {unicode}");
        assert_eq!(encode(&l.expr).as_deref(), Ok(unicode), "{latex}");
    }
}

// ---- the laws, as properties ----

fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1500)
}

/// Pieces of text, so that generated input is mostly near the grammar.
fn tokens() -> impl Strategy<Value = String> {
    let words = [
        "x", "y", "n", "i", "s", "in", "sin", "cos", "lim", "12", "3.5", "7", ".", " ", "  ", "\n",
        "(", ")", "((", "))", "^", "_", "²", "³", "ⁿ", "ⁱ", "₁", "ᵢ", "₊", "⁽", "⁾", "⁄", "√", "∛",
        "∜", "\"", "\"a b\"", "+", "-", "=", "≤", "∑", "∫", "α", "β", "é", "ℝ", "𝟎", "\u{302}",
        "\u{20d7}", "\u{2009}", "\u{a0}", "@", "{", "\\", "q", "‖", "|", "⟨", "⟩", ",", "∶", "*",
    ];
    prop::collection::vec(prop::sample::select(words.to_vec()), 0..14).prop_map(|v| v.concat())
}

fn symbol_ops() -> Vec<Expr> {
    SYMBOLS
        .iter()
        .filter(|s| s.class != Class::Alpha)
        .map(|s| Expr::Op(s.class, s.glyph.to_owned()))
        .chain([
            plus(),
            op(Class::Rel, "="),
            op(Class::Open, "("),
            op(Class::Close, ")"),
            op(Class::Fence, "|"),
            op(Class::Punct, ","),
            op(Class::Ord, "."),
            op(Class::Ord, "!"),
        ])
        .collect()
}

fn leaves() -> impl Strategy<Value = Expr> {
    let greek: Vec<Expr> = SYMBOLS
        .iter()
        .filter(|s| s.preferred && s.class == Class::Alpha)
        .map(|s| ident(s.glyph))
        .collect();
    prop_oneof![
        3 => "[0-9]{1,3}".prop_map(Expr::Num),
        1 => "[0-9]{1,2}\\.[0-9]{1,2}".prop_map(Expr::Num),
        4 => "[a-zA-Z]".prop_map(Expr::Ident),
        1 => prop::sample::select(greek),
        1 => prop::sample::select(vec![ident("é"), ident("ж")]),
        4 => prop::sample::select(symbol_ops()),
        1 => prop::sample::select(omega_math::tables::FUNCTIONS.to_vec())
            .prop_map(|f| Expr::Func(f.to_owned())),
        1 => prop::sample::select(vec![",", ":", ";", "quad", "~"])
            .prop_map(|s| Expr::Space(s.to_owned())),
        1 => "[a-zA-Z0-9 ,()]{0,6}".prop_map(Expr::Text),
        1 => prop::sample::select(vec!["@", "#", "{", "\\", "'"])
            .prop_map(|s| Expr::Opaque(s.to_owned())),
    ]
}

fn trees() -> impl Strategy<Value = Expr> {
    leaves()
        .prop_recursive(4, 32, 4, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..4).prop_map(Expr::Row),
                (inner.clone(), inner.clone()).prop_map(|(n, d)| frac(n, d)),
                (
                    prop::option::of(prop::sample::select(vec!["3", "4"])),
                    inner.clone()
                )
                    .prop_map(|(i, b)| sqrt(i, b)),
                (
                    prop::sample::select(vec![
                        "hat", "tilde", "bar", "dot", "ddot", "vec", "acute", "grave", "check",
                        "breve", "mathring", "dddot", "ddddot"
                    ]),
                    "[a-zA-Z]"
                )
                    .prop_map(|(name, c)| {
                        Expr::Accent {
                            name: name.to_owned(),
                            body: boxed(ident(&c)),
                        }
                    }),
                (
                    prop::sample::select(vec!["mathbb", "mathbf", "mathcal", "mathfrak"]),
                    "[a-zA-Z0-9]"
                )
                    .prop_map(|(name, c)| Expr::Alphabet {
                        name: name.to_owned(),
                        body: boxed(if c.chars().all(|c| c.is_ascii_digit()) {
                            num(&c)
                        } else {
                            ident(&c)
                        }),
                    }),
                (leaves(), inner.clone(), inner, 0..3u8).prop_map(|(b, s, p, k)| {
                    script(b, (k != 1).then_some(s), (k != 0).then_some(p))
                }),
            ]
        })
        .prop_map(Expr::normalized)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// L11: a tree the notation can write reads back as itself, with a
    /// diagnostic only for the leaves that were opaque to begin with.
    #[test]
    fn what_is_written_reads_back_the_same(t in trees()) {
        if let Ok(text) = encode(&t) {
            let back = read(&text);
            prop_assert_eq!(&back.expr, &t, "text {:?}", text);
            let opaque = format!("{t:?}").contains("Opaque");
            prop_assert!(opaque || back.diags.is_empty(), "{:?}", back.diags);
        }
    }

    /// Reading what anyone wrote, writing it, and reading that changes
    /// nothing, and the written text is a fixed point.
    #[test]
    fn reading_writing_and_reading_again_changes_nothing(s in tokens()) {
        let meaning = read(&s).expr;
        if let Ok(canonical) = encode(&meaning) {
            let again = read(&canonical).expr;
            prop_assert_eq!(&again, &meaning, "from {:?} via {:?}", s, canonical);
            let rewritten = encode(&again);
            prop_assert_eq!(rewritten.as_deref(), Ok(canonical.as_str()));
        }
    }

    /// Reading never fails, and every diagnostic points inside the input.
    #[test]
    fn reading_any_string_succeeds(s in any::<String>()) {
        let decoded = read(&s);
        for d in decoded.diags {
            prop_assert!(d.at.start <= d.at.end && d.at.end <= s.len());
        }
    }

    /// What the LaTeX notation reads, the Unicode notation writes and reads
    /// back as the same tree, whenever it can write it at all.
    #[test]
    fn a_tree_from_latex_survives_the_other_notation(parts in prop::collection::vec(
        prop::sample::select(vec![
            "x", "y", "n", "i", "1", "23", "4.5", "+", "-", "=", "\\leq", "\\alpha", "\\sum",
            "\\int", "\\sin", "\\lim", "^2", "_i", "^{n+1}", "_{i=0}", "^{ab}", "\\frac{a}{b}",
            "\\frac{x+1}{2}", "\\sqrt{x}", "\\sqrt[3]{y}", "\\sqrt{a+b}", "\\hat{x}",
            "\\mathbb{R}", "\\mathbf{v}", "\\text{if}", "\\,", "(", ")", "\\infty",
        ]),
        0..10,
    )) {
        let latex = parts.join(" ");
        let meaning = omega_math::read(&latex).expr;
        if let Ok(text) = encode(&meaning) {
            prop_assert_eq!(read(&text).expr, meaning, "from {:?} via {:?}", latex, text);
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
