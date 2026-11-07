//! The LaTeX notation: pinned readings and canonical writings, then the laws
//! as properties. Support is wanted whether or not any document uses a
//! construct, so the trees are constructed, not taken from a corpus.

use omega_math::tables::{FUNCTIONS, SPACES, SYMBOLS};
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
        }
    );
    // With nothing before it, the base is empty.
    assert_eq!(
        read("^2").expr,
        Expr::Script {
            base: boxed(Expr::Row(vec![])),
            sub: None,
            sup: Some(boxed(num("2"))),
        }
    );
}

#[test]
fn commands_with_arguments() {
    assert_eq!(
        read("\\frac12").expr,
        Expr::Frac {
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

/// 1500 cases by default; `PROPTEST_CASES=N` runs more.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1500)
}

fn tokens() -> impl Strategy<Value = String> {
    let pieces = [
        "x", "y", "n", "2", "13", ".", "^", "_", "{", "}", "\\frac", "\\sqrt", "[", "]", "\\left",
        "\\right", "(", ")", "|", "\\alpha", "\\sin", "\\sum", " ", "\n", "+", "-", "=", "\\leq",
        "\\text", "\\,", "%c\n", "\\foo", "&", "\\{", "\\}", "\\", "é", "\\infty", ",", "!",
    ];
    prop::collection::vec(prop::sample::select(pieces.to_vec()), 0..14).prop_map(|v| v.concat())
}

fn symbol_ops() -> Vec<Expr> {
    SYMBOLS
        .iter()
        .filter(|s| s.preferred && s.class != Class::Alpha)
        .map(|s| Expr::Op(s.class, s.glyph.to_owned()))
        .chain(
            [
                "+", "\u{2212}", "\u{2217}", "/", "=", "<", ">", ":", "(", "[", ")", "]", "|", ",",
                ";", "!", ".",
            ]
            .iter()
            .map(|g| {
                let class = match *g {
                    "(" | "[" => Class::Open,
                    ")" | "]" => Class::Close,
                    "|" => Class::Fence,
                    "," | ";" => Class::Punct,
                    "=" | "<" | ">" | ":" => Class::Rel,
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
        .map(|f| Expr::Space((*f).to_owned()))
        .collect();
    prop_oneof![
        3 => "[0-9]{1,3}".prop_map(Expr::Num),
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
                (inner.clone(), inner.clone()).prop_map(|(n, d)| Expr::Frac {
                    num: Box::new(n),
                    den: Box::new(d)
                }),
                (prop::option::of(inner.clone()), inner.clone()).prop_map(|(i, b)| Expr::Sqrt {
                    index: i.map(Box::new),
                    body: Box::new(b)
                }),
                // A script has a subscript, a superscript, or both.
                (inner.clone(), inner.clone(), inner.clone(), 0..3u8).prop_map(|(b, s, p, k)| {
                    Expr::Script {
                        base: Box::new(b),
                        sub: (k != 1).then(|| Box::new(s)),
                        sup: (k != 0).then(|| Box::new(p)),
                    }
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
        Expr::Frac { num, den } => has_opaque(num) || has_opaque(den),
        Expr::Sqrt { index, body } => index.as_deref().is_some_and(has_opaque) || has_opaque(body),
        Expr::Script { base, sub, sup } => {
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
