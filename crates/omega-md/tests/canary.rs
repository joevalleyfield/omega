//! The canary: inputs the real parser is known to misread (its tree doesn't
//! print the input back, or it panics), and a check that it still does.
//!
//! Nothing else in Ω's tests may depend on a parser bug. The tests of locked
//! blocks fail a front end on request instead (`omega-md`'s `test-failures`
//! feature, `tests/locked.rs`), so a parser fix can't change what they mean.
//! This is the one place that records real failures. When the parser is fixed
//! the check here fails, and the fix is welcome news: delete the entry. When
//! a new parser bug turns up, add its smallest input here, with the flavor.
//!
//! CommonMark and GFM list nothing today (the parser at `80c2e399` plus one
//! patch printed back every input of the specs' 1,324 examples, 127,550
//! sequences of up to three lines, 600,000 random runs of up to nine lines
//! and 10,706 real documents). Pandoc lists the inline-punctuation panics
//! found by the same search, and a print-back failure found by a later one
//! over block lines. See `tasks/open/261204-spec-examples-as-oracle.md`.

use std::panic::{AssertUnwindSafe, catch_unwind};

use omega_md::Flavor::{self, CommonMark, Gfm, Pandoc};

/// An input the parser misreads, in one flavor.
struct Known {
    source: &'static str,
    flavor: Flavor,
    /// What goes wrong, as far as it was looked at.
    note: &'static str,
}

/// Where a parser bug goes. Smallest input first, reduced by hand or search.
const KNOWN: &[Known] = &[
    Known {
        source: "__*_*___\n",
        flavor: Pandoc,
        note: "nested emphasis and strong with underscores; the parser panics in inlines/core.rs",
    },
    Known {
        source: "**_*_***\n",
        flavor: Pandoc,
        note: "the same shape in asterisks and underscores mixed; panics",
    },
    Known {
        source: "_**a*_a**_ _\n",
        flavor: Pandoc,
        note: "nested emphasis with text between; panics in inlines/core.rs",
    },
    Known {
        source: ">a.\n:::x\n <div>",
        flavor: Pandoc,
        note: "a div tag in a fenced div in a quoted list item: the tree drops the space before it",
    },
];

/// Whether the parser still misreads `source`: its tree doesn't print back, or
/// it panics.
fn misread(source: &str, flavor: Flavor) -> bool {
    // A panic prints its message; the check only wants to know it happened.
    catch_unwind(AssertUnwindSafe(|| {
        omega_md::parse(source, flavor).to_string() != source
    }))
    .unwrap_or(true)
}

/// The entries of `known` that the parser now reads faithfully: what the
/// canary reports as fixed.
fn fixed(known: &[Known]) -> Vec<&Known> {
    known
        .iter()
        .filter(|k| !misread(k.source, k.flavor))
        .collect()
}

#[test]
fn the_parser_still_misreads_every_listed_input() {
    let fixed = fixed(KNOWN);
    let names: Vec<String> = fixed
        .iter()
        .map(|k| format!("{:?} {:?} ({})", k.flavor, k.source, k.note))
        .collect();
    assert!(
        fixed.is_empty(),
        "the parser now reads what the canary lists as misread; delete these entries: {names:#?}"
    );
}

/// The check fails when it should: an entry the parser reads fine is reported,
/// and one it misreads is not.
#[test]
fn the_canary_fails_on_a_listed_input_the_parser_reads_fine() {
    let reads_fine = Known {
        source: "Plain text.\n",
        flavor: CommonMark,
        note: "a deliberately listed input that reads fine",
    };
    let list = [reads_fine, Known { ..KNOWN[0] }];
    let reported = fixed(&list);
    assert_eq!(reported.len(), 1);
    assert_eq!(reported[0].source, "Plain text.\n");
    // And for every flavor, an input that reads is not a canary.
    for flavor in [CommonMark, Gfm, Pandoc] {
        let list = [Known {
            source: "- a\n- b\n",
            flavor,
            note: "",
        }];
        assert_eq!(fixed(&list).len(), 1, "{flavor:?}");
    }
}
