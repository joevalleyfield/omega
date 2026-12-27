//! Links that lead to a heading by its address (README, "Addresses of headings
//! in Markdown"): a write that changes the address changes them.

use std::collections::{HashMap, HashSet};

use omega_core::{Embed, Id, Kind, Project, SaveError, Session, Via, merge3};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};
use proptest::prelude::*;

type Markdown = Session<Panache>;

fn open(flavor: Flavor, source: &str) -> Markdown {
    Session::open(Panache::new(flavor), source.to_owned())
}

/// The title number `n`, from 0.
fn title(session: &Markdown, n: usize) -> Id {
    let tree = session.tree();
    let mut titles = tree.preorder().into_iter();
    let found = titles
        .by_ref()
        .filter(|&t| tree.node(t).kind == Kind::Title)
        .nth(n);
    session.id(found.expect("that heading"))
}

fn section(session: &Markdown, n: usize) -> Id {
    let title = session.node(title(session, n)).unwrap();
    session.id(session.tree().parent(title).unwrap())
}

/// `source` with title number `n` saying `to`, and what the write said; the
/// reason if it was refused.
fn renamed(
    flavor: Flavor,
    source: &str,
    n: usize,
    to: &str,
) -> Result<(String, Vec<String>), String> {
    let mut session = open(flavor, source);
    let id = title(&session, n);
    match session.replace_block(id, to) {
        Ok(_) => Ok((session.flush().to_owned(), session.take_style_notes())),
        Err(error) => {
            assert_eq!(session.flush(), source);
            Err(error.to_string())
        }
    }
}

/// [`renamed`] in GFM, with nothing said.
fn rename(source: &str, n: usize, to: &str) -> String {
    let (text, notes) = renamed(Flavor::Gfm, source, n, to).unwrap();
    assert_eq!(notes, Vec::<String>::new());
    text
}

const DOC: &str = "\
See [setup](#getting-started \"T\"), [*a*][ref] and [far](other.md#getting-started).

[ref]: <#getting-started>

## Getting started

- [x] back to
  [setup](
  #getting-started)

> [quoted](#getting-started), #getting-started, `[x](#getting-started)`
";

#[test]
fn a_rename_takes_the_addresses_along() {
    let want = DOC
        .replace("setup](#getting-started", "setup](#install-it")
        .replace("<#getting-started>", "<#install-it>")
        .replace("  #getting-started)", "  #install-it)")
        .replace("quoted](#getting-started", "quoted](#install-it")
        .replace("## Getting started", "## Install `it`!");
    for flavor in Flavor::ALL {
        let got = renamed(flavor, DOC, 0, "Install `it`!").unwrap();
        assert_eq!(got, (want.clone(), Vec::new()), "{flavor:?}");
        // The lines end as they did, after a byte order mark too. (The parser
        // doesn't read a CRLF before a destination yet.)
        let crlf = |text: &str| {
            let text = text.replace("](\n  ", "](");
            format!("\u{feff}{}", text.replace('\n', "\r\n"))
        };
        let got = renamed(flavor, &crlf(DOC), 0, "Install `it`!").unwrap();
        assert_eq!(got.0, crlf(&want), "{flavor:?}");
        // The same words in another case are at the same address.
        let got = renamed(flavor, DOC, 0, "GETTING *started*").unwrap().0;
        assert_eq!(got, DOC.replace("Getting started", "GETTING *started*"));
    }
}

#[test]
fn each_flavor_has_its_own_addresses() {
    let doc = "[x](#a)\n\n# A\n";
    let to = "2. Über *b* & c.d -- e";
    let at = |flavor| renamed(flavor, doc, 0, to).unwrap().0;
    let of = |place: &str| format!("[x](#{place})\n\n# {to}\n");
    // As `pandoc -f gfm` and `pandoc -f markdown` have them (pandoc 3.15).
    assert_eq!(at(Flavor::Gfm), of("2-über-b--cd----e"));
    assert_eq!(at(Flavor::CommonMark), of("2-über-b--cd----e"));
    assert_eq!(at(Flavor::Pandoc), of("über-b-c.d-e"));
    // An address that was percent-encoded stays so.
    let doc = "[x](#%C3%BCber) [y](#über)\n\n# Über\n";
    let got = rename(doc, 0, "Où");
    assert_eq!(got, "[x](#o%C3%B9) [y](#où)\n\n# Où\n");
    // Marks are part of a word to GitHub, and not to Pandoc.
    let doc = "[x](#a)\n\n# A\n";
    let hindi = "हिन्दी";
    assert_eq!(
        rename(doc, 0, hindi),
        format!("[x](#{hindi})\n\n# {hindi}\n")
    );
    let got = renamed(Flavor::Pandoc, doc, 0, hindi).unwrap().0;
    assert_eq!(got, format!("[x](#हनद)\n\n# {hindi}\n"));
}

const TWICE: &str = "\
- [one](#setup)
- [two](#setup-1)
- [three](#setup-2)

# Setup

> # Setup

# Setup

[b](#guide)

# Guide
";

#[test]
fn links_to_a_heading_whose_number_changes_follow_it() {
    let list = |links: [&str; 3]| {
        TWICE
            .replacen("(#setup)", &format!("(#{})", links[0]), 1)
            .replacen("(#setup-1)", &format!("(#{})", links[1]), 1)
            .replacen("(#setup-2)", &format!("(#{})", links[2]), 1)
    };
    let want = list(["install", "setup", "setup-1"]).replacen("\n# Setup", "\n# Install", 1);
    assert_eq!(rename(TWICE, 0, "Install"), want);
    // A title that another has: the first of them has the plain address.
    let want = list(["guide", "setup", "setup-1"])
        .replacen("\n# Setup", "\n# Guide", 1)
        .replace("(#guide)\n\n#", "(#guide-1)\n\n#");
    assert_eq!(rename(TWICE, 0, "Guide"), want);
    let want = list(["setup", "setup-1", "setup-2"]).replace("Guide", "Setup");
    let want = want.replace("(#guide)", "(#setup-3)");
    assert_eq!(rename(TWICE, 2, "Setup"), want);

    // Other writes that change numbers: a section added, and one moved.
    let mut session = open(Flavor::Gfm, TWICE);
    let first = section(&session, 0);
    session.add_section(first, 2, "Guide", Some("new")).unwrap();
    let got = session.flush();
    assert!(got.contains("[b](#guide-1)"), "{got}");
    assert!(got.contains("[one](#setup)"), "{got}");
    let mut session = open(Flavor::Gfm, TWICE);
    let root = session.id(session.tree().root());
    let first = section(&session, 0);
    session.move_block(first, root, 3).unwrap();
    let got = session.flush();
    let links = "- [one](#setup-1)\n- [two](#setup-2)\n- [three](#setup)\n";
    assert!(got.starts_with(links), "{got}");
}

#[test]
fn deleting_a_heading_that_links_lead_to_is_refused() {
    let mut session = open(Flavor::Gfm, TWICE);
    let second = section(&session, 1);
    assert_eq!(session.links_by(second), 1);
    assert!(session.delete(second).is_err());
    assert_eq!(session.flush(), TWICE);
    // Without the link it goes, and what is after it is numbered anew.
    let doc = TWICE.replace("- [one](#setup)\n- [two](#setup-1)\n", "");
    let mut session = open(Flavor::Gfm, &doc);
    let first = section(&session, 0);
    session.delete(first).unwrap();
    assert!(session.flush().starts_with("- [three](#setup)\n\n# Setup"));
    // A link in the section goes with it.
    let doc = "# A\n\n# B\n\n[b](#b)\n";
    let mut session = open(Flavor::Gfm, doc);
    let b = section(&session, 1);
    session.delete(b).unwrap();
    assert_eq!(session.flush(), "# A\n");
}

#[test]
fn an_address_of_its_own_stays() {
    let doc = "[x](#own) [y](#b)\n\n# A {#own}\n\n# B\n";
    let got = renamed(Flavor::Pandoc, doc, 0, "C").unwrap().0;
    assert_eq!(got, doc.replace("# A", "# C"));
    // It isn't free for another heading. The first of an address has it.
    let got = renamed(Flavor::Pandoc, doc, 1, "Own").unwrap().0;
    assert_eq!(got, doc.replace("#b)", "#own-1)").replace("# B", "# Own"));
    let doc = "[x](#own)\n\n# B\n\n# A {#own}\n";
    let why = renamed(Flavor::Pandoc, doc, 0, "Own").unwrap_err();
    assert!(why.contains("something else"), "{why}");
    // What a tag claims leads to the tag.
    let doc = "[x](#a)\n\n<a id=\"a\"></a>\n\n# A\n\n# B\n\n[y](#b)\n";
    assert_eq!(rename(doc, 0, "C"), doc.replace("# A", "# C"));
    let why = renamed(Flavor::Gfm, doc, 1, "A <b>b</b>").unwrap();
    assert!(why.0.contains("[y](#a-b)"), "{}", why.0);
    let doc = doc.replace("# A\n", "# C\n");
    let why = renamed(Flavor::Gfm, &doc, 1, "A").unwrap_err();
    assert_eq!(
        why,
        "1 link leads to the heading \"A\", whose address would be #a, and something else in the \
         document has that address"
    );
    let why = renamed(Flavor::Gfm, &doc, 1, "!!!").unwrap_err();
    assert!(why.contains("gives it no address"), "{why}");
    // With no link to it, a heading can have any address or none.
    let free = doc.replace("[y](#b)", "y");
    assert!(renamed(Flavor::Gfm, &free, 1, "!!!").is_ok());
}

#[test]
fn a_rename_reaches_tables_and_what_is_kept_whole() {
    let doc = "\
Text[^1].

| a          | b |
|------------|---|
| [s](#s) `` | x |

[^1]: See [s](#s) and
    [t](#s).

# S
";
    let got = rename(doc, 0, "Long name");
    let want = doc.replace("#s)", "#long-name)");
    assert_eq!(got, want.replace("# S", "# Long name"));
}

#[test]
fn a_write_says_where_it_does_not_look() {
    let doc = "\
[a](#setup) [b](#Setup) <a href=\"#setup\">c</a> <a href=\"#setup-2\">d</a>

<p><a href=\"#setup\">e</a> <a href=\"#setup\">f</a></p>

# Setup
";
    let (got, notes) = renamed(Flavor::Gfm, doc, 0, "Install").unwrap();
    let want = doc.replace("[a](#setup)", "[a](#install)");
    assert_eq!(got, want.replace("# Setup", "# Install"));
    assert_eq!(
        notes,
        [
            "the heading \"Setup\" (#setup) is #install now, and 3 places that Ω doesn't follow \
             may still lead to it (HTML, say, or a link by its words): look for the old address \
             and words there"
        ]
    );
    // Pandoc's links by a heading's own words.
    let doc = "[Setup], [Setup][], [x][setup], [Other]\n\n# Setup {#s}\n";
    let (got, notes) = renamed(Flavor::Pandoc, doc, 0, "Install").unwrap();
    assert_eq!(got, doc.replace("# Setup", "# Install"));
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].contains("(#s) has other words now, and 3 places"),
        "{notes:?}"
    );
}

fn via() -> (Rst, RstProjector) {
    (Rst, RstProjector)
}

/// Save the rST view of `doc`, edited.
fn save(doc: &str, edit: impl Fn(&str) -> String) -> Result<(String, Vec<String>), SaveError> {
    let mut session = open(Flavor::Gfm, doc);
    let (reader, writer) = &via();
    let edited = edit(&session.view(writer));
    let saved = session.save_view(&edited, Via { reader, writer }, &Gfm);
    if saved.is_err() {
        assert_eq!(session.flush(), doc);
    }
    saved.map(|_| (session.flush().to_owned(), session.take_style_notes()))
}

const SAVED: &str = "\
Read [setup](#setup) first.

[ref]: #setup

# Setup

And [end][ref].

# End

x
";

#[test]
fn a_saved_view_takes_the_addresses_along() {
    let install = SAVED
        .replace("(#setup)", "(#install)")
        .replace(": #setup", ": #install")
        .replace("# Setup", "# Install");
    let heading = |v: &str| v.replace("Setup\n=====", "Install\n=======");
    let quiet = |text: &str| Ok((text.to_owned(), Vec::new()));
    assert_eq!(save(SAVED, heading), quiet(&install));
    // With the paragraph edited, and with the address changed there too.
    let edited = |v: &str| heading(v).replace("first.", "now.");
    let want = install.replace("first.", "now.");
    assert_eq!(save(SAVED, edited), quiet(&want));
    let both = |v: &str| edited(v).replace("<#setup>", "<#install>");
    assert_eq!(save(SAVED, both), quiet(&want));
    // Another level as well, and a heading moved with what it holds.
    let deeper = |v: &str| heading(v).replace("End\n====", "Top\n===\n\nEnd\n---");
    let (got, _) = save(SAVED, deeper).unwrap();
    assert!(got.starts_with("Read [setup](#install) first."), "{got}");
    let moved = |v: &str| {
        let gone = v.replace("Setup\n=====\n\nAnd `end <ref_>`__.\n\n", "");
        assert_ne!(gone, v);
        gone + "\nSetup\n=====\n\nAnd `end <ref_>`__.\n"
    };
    let (got, _) = save(SAVED, moved).unwrap();
    assert!(got.starts_with("Read [setup](#setup) first."), "{got}");
    assert!(got.ends_with("# Setup\n\nAnd [end][ref].\n"), "{got}");
}

#[test]
fn a_saved_view_without_the_heading_needs_its_links_changed() {
    let gone = |v: &str| v.replace("End\n====\n\nx", "x");
    let doc = SAVED.replace("(#setup)", "(#end)");
    let why = save(&doc, gone).unwrap_err().to_string();
    assert_eq!(
        why,
        "1 link leads to the heading \"End\" (#end), which would be gone; change or remove them \
         first, or in the same edited view"
    );
    let both = |v: &str| gone(v).replace("`setup <#end>`__", "setup");
    let (got, _) = save(&doc, both).unwrap();
    assert!(got.starts_with("Read setup first."), "{got}");
}

#[test]
fn addresses_changed_by_hand_in_a_saved_view_are_kept() {
    let doc = "[a](#s) and [b](#s-1).\n\n# S\n\nx\n\n# S\n\ny\n";
    let want = "[a](#t) and [b](#s).\n\n# T\n\nx\n\n# S\n\ny\n";
    let heading = |v: &str| v.replacen("S\n=", "T\n=", 1);
    assert_eq!(save(doc, heading).unwrap().0, want);
    let words = |v: &str| heading(v).replace(" and ", ", ");
    assert_eq!(save(doc, words).unwrap().0, want.replace(" and ", ", "));
    let by_hand = |v: &str| heading(v).replace("<#s>", "<#t>").replace("<#s-1>", "<#s>");
    let (got, notes) = save(doc, by_hand).unwrap();
    assert_eq!(got, want);
    assert!(
        notes[0].contains("1 link in the edited text was left"),
        "{notes:?}"
    );
}

#[test]
fn a_merge_does_not_lead_a_link_elsewhere() {
    let md = Panache::new(Flavor::Gfm);
    let merge = |base: &str, ours: &str, theirs: &str| {
        let both = [(ours, theirs), (theirs, ours)].map(|(ours, theirs)| {
            merge3(&md, base, ours, theirs)
                .map(|m| m.text)
                .map_err(|e| e.conflicts[0].clash.code())
        });
        assert_eq!(both[0], both[1]);
        both.into_iter().next().unwrap()
    };
    let install = rename(SAVED, 0, "Install");
    let other = |text: &str| text.replace("\nx\n", "\nxx\n");
    assert_eq!(merge(SAVED, &install, &other(SAVED)), Ok(other(&install)));
    let link = |text: &str| text.replace("\nx\n", "\nx, see [it](#setup)\n");
    let elsewhere = Err("merge/reads-differently");
    assert_eq!(merge(SAVED, &install, &link(SAVED)), elsewhere);
    // A second heading of the words before the one linked to.
    let doc = "# T\n\na\n\n# S\n\nb\n\n# U\n\nc\n";
    let before = doc.replace("a\n", "a\n\n# *S*\n\nz\n");
    let linked = doc.replace("c\n", "c [s](#s)\n");
    assert_eq!(merge(doc, &before, &linked), elsewhere);
    // After it, and a link that led nowhere, are no trouble.
    let after = doc.replace("b\n", "b\n\n# S\n\nz\n");
    let both = after.replace("c\n", "c [s](#s)\n");
    assert_eq!(merge(doc, &after, &linked), Ok(both));
    let dead = doc.replace("a\n", "a [n](#n)\n");
    let there = doc.replace("c\n", "c\n\n# N\n");
    assert!(merge(doc, &dead, &there).is_ok());
    // A side that already broke its own link is taken as it is.
    let broke = SAVED.replace("# Setup", "# Install");
    assert_eq!(merge(SAVED, &broke, &other(SAVED)), Ok(other(&broke)));
}

#[test]
fn locked_text_is_left_alone_and_counted() {
    let doc = "[a](#s)\n\nmarked [b](#s)\n\n# S\n";
    let reader = Panache::new(Flavor::Gfm).failing_on("marked");
    let mut session = Session::open(reader, doc.to_owned());
    let id = title(&session, 0);
    session.replace_block(id, "T").unwrap();
    let want = doc.replace("[a](#s)", "[a](#t)").replace("# S", "# T");
    assert_eq!(session.flush(), want);
    let notes = session.take_style_notes();
    assert!(notes[0].contains("1 place that"), "{notes:?}");
}

/// GitHub's and Pandoc's rule for a title of plain lower-case words, with the
/// numbering, apart from Ω's own code.
fn addresses(source: &str) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut taken = HashSet::new();
    let titles = source.lines().filter_map(|l| {
        let l = l.trim_start_matches("> ");
        l.starts_with('#').then(|| l.trim_start_matches(['#', ' ']))
    });
    let titles: Vec<String> = titles.map(|t| t.to_lowercase().replace(' ', "-")).collect();
    titles
        .into_iter()
        .map(|base| {
            let mut own = base.clone();
            while !taken.insert(own.clone()) {
                let n = seen.entry(base.clone()).or_default();
                *n += 1;
                own = format!("{base}-{n}");
            }
            own
        })
        .collect()
}

/// For each link of `source`, by its text, the text under the heading it leads
/// to, which names the heading for good.
fn leads(source: &str) -> HashMap<String, Option<String>> {
    let places = addresses(source);
    let bodies: Vec<&str> = source.lines().filter(|l| l.contains("body")).collect();
    let mut out = HashMap::new();
    for part in source.split('[').skip(1) {
        let (text, rest) = part.split_once("](#").unwrap();
        let place = rest.split(')').next().unwrap();
        let at = places.iter().position(|p| p == place);
        out.insert(text.to_owned(), at.map(|at| bodies[at].to_owned()));
    }
    out
}

proptest! {
    /// Every link leads where it did, whatever heading is renamed to what, and
    /// no other text changes.
    #[test]
    fn a_rename_leaves_every_link_where_it_led(
        titles in prop::collection::vec((0..5usize, 1..4usize, any::<bool>()), 1..7),
        links in prop::collection::vec(0..9usize, 0..9),
        which in 0..7usize,
        to in 0..5usize,
        flavor in 0..3usize,
    ) {
        const WORDS: [&str; 5] = ["Setup", "Setup 1", "Set up", "Guide", "setup"];
        let mut source = String::new();
        for (n, &(title, level, quoted)) in titles.iter().enumerate() {
            let quote = if quoted && n > 0 { "> " } else { "" };
            let hashes = "#".repeat(level);
            source += &format!("{quote}{hashes} {}\n{}\n", WORDS[title], quote.trim_end());
            source += &format!("{quote}body {n}\n\n");
        }
        let places = addresses(&source);
        for (n, &link) in links.iter().enumerate() {
            let place = places.get(link).map_or("nowhere", String::as_str);
            source += &format!("[link {n}](#{place})\n");
        }
        let mut session = open(Flavor::ALL[flavor], &source);
        let count = session
            .tree()
            .preorder()
            .into_iter()
            .filter(|&n| session.tree().node(n).kind == Kind::Title)
            .count();
        let id = title(&session, which % count);
        session.replace_block(id, WORDS[to]).unwrap();
        let got = session.flush();
        prop_assert_eq!(leads(got), leads(&source), "{}\n->\n{}", source, got);
        let bare = |text: &str| -> Vec<String> {
            let lines = text.lines().map(|l| match l.split_once("](#") {
                Some((link, _)) => link.to_owned(),
                None => l.to_owned(),
            });
            lines.collect()
        };
        let (was, now) = (bare(&source), bare(got));
        prop_assert_eq!(was.len(), now.len());
        prop_assert!(was.iter().zip(&now).filter(|(a, b)| a != b).count() <= 1);
    }
}

#[test]
fn a_view_and_a_list_of_headings_agree_with_the_addresses() {
    // The heading that takes the plain address is not the one the list names.
    let rst = "Doc\n===\n\nSee `Foo, bar`_.\n\nFoo, bar\n--------\n\nX\n-\n";
    let views: [(&dyn Project, Flavor); 3] = [
        (&CommonMark, Flavor::CommonMark),
        (&Gfm, Flavor::Gfm),
        (&Pandoc, Flavor::Pandoc),
    ];
    for (writer, flavor) in views {
        let view = Session::open(Rst, rst.to_owned()).view(writer);
        assert!(view.ends_with("[Foo, bar]: #foo-bar\n"), "{view}");
        let doc = view.replace("# Doc", "# X y");
        let got = renamed(flavor, &doc, 0, "Foo bar").unwrap().0;
        assert!(got.ends_with("[Foo, bar]: #foo-bar-1\n"), "{got}");
        assert!(got.contains("See [Foo, bar]."), "{got}");
        let read = Panache::new(flavor).embed(&got);
        assert_eq!(read.linked_headings(), ["Foo, bar"]);
    }
}
