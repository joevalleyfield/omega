//! Links that go by a heading's words (README, "Links to a heading"): how each
//! view writes them, and that renaming the heading takes them along.

use omega_core::{Embed, Id, Kind, Project, SaveError, Session, Via, merge3};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};

const RST: &str = "\
Guide
=====

See Setup_, `first
steps`_ and `how to <Setup_>`__. Not [setup].

First *steps*
-------------

Back to setup_.

Setup
-----

x
";

const VIEW: &str = "\
# Guide

See [Setup], [first
steps] and [how to][Setup]. Not \\[setup\\].

## First *steps*

Back to [setup].

## Setup

x

<!-- omega:headings -->

[First steps]: #first-steps
[Setup]: #setup
";

fn title(session: &Session<impl Embed>, words: &str) -> Id {
    let tree = session.tree();
    let mut titles = tree.preorder().into_iter();
    let found = titles.find(|&n| {
        tree.node(n).kind == Kind::Title && tree.title_words(n).as_deref() == Some(words)
    });
    session.id(found.expect("that heading"))
}

fn retitled(source: &str, from: &str, to: &str) -> Option<String> {
    let mut session = Session::open(Rst, source.to_owned());
    let id = title(&session, from);
    let done = session.replace_block(id, to).is_ok();
    if !done {
        assert_eq!(session.flush(), source);
    }
    done.then(|| session.flush().to_owned())
}

/// Save the Markdown view of `source` after `edit`.
fn save(source: &str, edit: impl Fn(&str) -> String) -> Result<String, SaveError> {
    let mut session = Session::open(Rst, source.to_owned());
    let reader = Panache::new(Flavor::CommonMark);
    let via = Via {
        reader: &reader,
        writer: &CommonMark,
    };
    let edited = edit(&session.view(&CommonMark));
    let saved = session.save_view(&edited, via, &RstProjector);
    if saved.is_err() {
        assert_eq!(session.flush(), source);
    }
    saved.map(|_| session.flush().to_owned())
}

#[test]
fn a_markdown_view_lists_where_the_links_lead() {
    let rst = Session::open(Rst, RST.to_owned());
    let views: [(&dyn Project, Flavor); 3] = [
        (&CommonMark, Flavor::CommonMark),
        (&Gfm, Flavor::Gfm),
        (&Pandoc, Flavor::Pandoc),
    ];
    for (writer, flavor) in views {
        let view = rst.view(writer);
        assert_eq!(view, VIEW);
        // The list is no part of the document.
        let read = Session::open(Panache::new(flavor), view.clone());
        assert_eq!(read.tree().semantic(&view), rst.tree().semantic(RST));
        assert_eq!(read.view(&RstProjector), RST);
    }
}

#[test]
fn an_anchor_is_the_one_the_flavors_readers_make() {
    // Checked against pandoc 3 (`-f markdown`, `-f gfm`), 2026-12-27.
    let titles = [
        ("Foo Bar!", "foo-bar", "foo-bar"),
        ("A ``--b`` c", "a---b-c", "a---b-c"),
        ("1.2 Über_x & y", "12-über_x--y", "über_x-y"),
        ("a.b/c (d)", "abc-d", "a.bc-d"),
        ("12", "12", "section"),
        ("foo, bar", "foo-bar-1", "foo-bar-1"),
        ("So -- on...", "so----on", "so-on"),
    ];
    let mut source = String::new();
    for (words, ..) in titles {
        let link = words.replace('`', "");
        source.push_str(&format!("{words}\n{}\n\n`{link}`_\n\n", "=".repeat(20)));
    }
    let session = Session::open(Rst, source);
    let listed = |writer: &dyn Project| -> Vec<String> {
        let view = session.view(writer);
        let lines = view
            .lines()
            .filter(|l| l.starts_with('[') && l.contains("]: #"));
        lines
            .map(|l| l.rsplit('#').next().unwrap().to_owned())
            .collect()
    };
    let gfm: Vec<&str> = titles.iter().map(|t| t.1).collect();
    let pandoc: Vec<&str> = titles.iter().map(|t| t.2).collect();
    assert_eq!(listed(&Gfm), gfm);
    assert_eq!(listed(&CommonMark), gfm);
    assert_eq!(listed(&Pandoc), pandoc);
}

#[test]
fn definitions_that_lead_elsewhere_are_not_in_the_list() {
    let source = "[a] [b]\n\n<!-- omega:headings -->\n\n[a]: #a\n[b]: /b\n";
    let tree = Panache::new(Flavor::Gfm).embed(source);
    assert_eq!(tree.heading_names(), ["a"]);
    let defined = tree
        .preorder()
        .into_iter()
        .filter(|&n| tree.node(n).kind == Kind::LinkDefinition);
    assert_eq!(defined.count(), 1);
}

#[test]
fn renaming_a_heading_takes_its_links_along() {
    // The text that was the words is the new words; other text stays.
    let got = retitled(RST, "Setup", "Install").unwrap();
    assert_eq!(
        got,
        RST.replace("Setup_", "Install_")
            .replace("setup_", "Install_")
            .replace("Setup\n-----", "Install\n-------")
    );
    let got = retitled(RST, "Setup", "Set ``it`` up <now>").unwrap();
    assert!(
        got.contains("See `Set it up \\<now>`_, `first\nsteps`_"),
        "{got}"
    );
    assert!(got.contains("`how to <Set it up \\<now\\>_>`__"), "{got}");
    assert!(got.contains("Back to `Set it up \\<now>`_."), "{got}");
    // Case alone changes no name.
    let got = retitled(RST, "Setup", "SETUP").unwrap();
    assert_eq!(got, RST.replace("Setup\n--", "SETUP\n--"));
}

#[test]
fn a_rename_reaches_what_is_kept_whole() {
    let kept = "\
Doc
===

:Field: see Setup_ and `how
   to <Setup_>`__

.. note:: Read Setup_ first,

   then `the setup <setup_>`_.

.. _x: Setup_

.. code-block:: python

   Setup_

Setup
-----

z
";
    let want = "\
Doc
===

:Field: see `New words`_ and `how
   to <New words_>`__

.. note:: Read `New words`_ first,

   then `the setup <New words_>`_.

.. _x: `New words`_

.. code-block:: python

   Setup_

New words
---------

z
";
    let rename = |source: &str| {
        let mut session = Session::open(Rst, source.to_owned());
        let id = title(&session, "Setup");
        session.replace_block(id, "New words").unwrap();
        (session.flush().to_owned(), session.take_style_notes())
    };
    assert_eq!(rename(kept), (want.to_owned(), Vec::new()));
    let edit = |v: &str| v.replace("## Setup", "## New words");
    assert_eq!(save(kept, edit).as_deref(), Ok(want));
    // Where Ω can't tell, it says so.
    let (_, notes) = rename(&kept.replace("code-block:: python", "odd::"));
    assert!(notes[0].contains("perhaps in 1 place"), "{notes:?}");
}

#[test]
fn a_rename_that_would_leave_a_link_nowhere_is_refused() {
    // Another heading has the words, or the new ones can't be a name.
    for to in ["Guide", "first Steps", "|x|"] {
        assert_eq!(retitled(RST, "Setup", to), None, "{to}");
    }
    let taken = format!("{RST}\n.. _taken: /x\n");
    assert_eq!(retitled(&taken, "Setup", "Taken"), None);
    // Nor does an address take a heading's links over, or a heading an
    // address's.
    let mut session = Session::open(Rst, RST.to_owned());
    let root = session.id(session.tree().root());
    let own = ".. _setup: /x\n";
    assert!(session.insert_source(root, 0, own).is_err());
    let both = format!("{RST}\n{own}");
    let mut session = Session::open(Rst, both.clone());
    let tree = session.tree();
    let mut nodes = tree.preorder().into_iter();
    let defined = nodes.find(|&n| tree.node(n).kind == Kind::LinkDefinition);
    let defined = session.id(defined.unwrap());
    assert!(session.delete(defined).is_err());
    assert_eq!(session.flush(), both);
    // With no link by its words, a heading can have any.
    assert!(retitled(RST, "Guide", "Setup x").is_some());
    let mut session = Session::open(Rst, RST.to_owned());
    let id = title(&session, "Setup");
    assert_eq!(session.links_by(id), 3);
    let tree = session.tree();
    let section = session.id(tree.parent(session.node(id).unwrap()).unwrap());
    assert!(session.delete(section).is_err());
    assert_eq!(session.flush(), RST);
}

#[test]
fn a_link_that_led_nowhere_is_one_when_a_heading_takes_its_words() {
    let twice = "A\n=\n\nB_\n\nB\n-\n\nx\n\nB\n-\n\ny\n";
    let mut session = Session::open(Rst, twice.to_owned());
    assert!(session.tree().linked_headings().is_empty());
    let id = title(&session, "B");
    session.replace_block(id, "C").unwrap();
    assert_eq!(session.flush(), twice.replacen("B\n-\n\nx", "C\n-\n\nx", 1));
    assert_eq!(session.tree().linked_headings(), ["B"]);
}

#[test]
fn links_in_a_table_keep_its_columns() {
    let table = "\
===== =====
A     B
===== =====
Set_  x
y     Set_
===== =====

Set
===
";
    let got = retitled(table, "Set", "It").unwrap();
    assert_eq!(
        got,
        table
            .replace("Set_  x", "It_   x")
            .replace("Set_\n", "It_\n")
            .replace("Set\n===\n", "It\n===\n")
    );
    let got = retitled(table, "Set", "Sets").unwrap();
    assert!(got.contains("Sets_ x\ny     Sets_\n"), "{got}");
    // No room.
    assert_eq!(retitled(table, "Set", "Settings"), None);
}

#[test]
fn a_saved_view_renames_too() {
    let install = RST
        .replace("Setup_", "Install_")
        .replace("setup_", "Install_")
        .replace("Setup\n-----", "Install\n-------");
    // The heading alone, with the list, and with a paragraph edited too.
    let heading = |v: &str| v.replace("## Setup", "## Install");
    assert_eq!(save(RST, heading).as_deref(), Ok(install.as_str()));
    let listed = |v: &str| heading(v).replace("[Setup]: #setup", "[Install]: #install");
    assert_eq!(save(RST, listed).as_deref(), Ok(install.as_str()));
    let edited = |v: &str| heading(v).replace("Back to", "Now back to");
    let want = install.replace("Back to", "Now back to");
    assert_eq!(save(RST, edited), Ok(want));
    // Another level as well.
    let deeper = |v: &str| v.replace("## Setup", "### Install");
    let got = save(RST, deeper).unwrap();
    assert!(got.contains("See Install_"), "{got}");
    assert!(
        got.contains("Install\n~~~~~~~") || got.contains("Install\n```````"),
        "{got}"
    );
}

#[test]
fn a_saved_view_can_add_a_heading_and_its_links() {
    let add = |v: &str| {
        v.replace("Back to", "See [New part]. Back to")
            .replace("<!-- omega", "## New part\n\ny\n\n<!-- omega")
            + "[New part]: #new-part\n"
    };
    let got = save(RST, add).unwrap();
    assert_eq!(
        got,
        RST.replace("Back to", "See `New part`_. Back to") + "\nNew part\n--------\n\ny\n"
    );
    // Brackets are text where the list doesn't name them.
    let text = |v: &str| v.replace("Back to", "Not [Guide]. Back to");
    assert_eq!(
        save(RST, text),
        Ok(RST.replace("Back to", "Not [Guide]. Back to"))
    );
    let nowhere = |v: &str| v.replace("Back to", "[Nope] Back to") + "[Nope]: #nope\n";
    let name = "nope".to_owned();
    assert_eq!(save(RST, nowhere), Err(SaveError::NoHeading { name }));
    let gone = |v: &str| v.replace("## Setup\n\n", "");
    assert!(save(RST, gone).is_err());
}

#[test]
fn a_markdown_file_with_a_list_is_renamed_in_as_well() {
    let mut session = Session::open(Panache::new(Flavor::Gfm), VIEW.to_owned());
    let id = title(&session, "Setup");
    session.replace_block(id, "The `x` [y]").unwrap();
    let words = "The x &#91;y&#93;";
    let want = VIEW
        .replace("[Setup]: #setup", &format!("[{words}]: #the-x-y"))
        .replace("[Setup]", &format!("[{words}]"))
        .replace("[setup]", &format!("[{words}]"))
        .replace("## Setup", "## The `x` [y]");
    assert_eq!(session.flush(), want);
}

#[test]
fn a_merge_does_not_leave_a_link_to_the_old_words() {
    let renamed = retitled(RST, "Setup", "Install").unwrap();
    let merge = |ours: &str, theirs: &str| merge3(&Rst, RST, ours, theirs).map(|m| m.text);
    let other = RST.replace("\nx\n", "\nxx\n");
    assert_eq!(
        merge(&renamed, &other).ok(),
        Some(renamed.replace("\nx\n", "\nxx\n"))
    );
    let link = RST.replace("\nx\n", "\nx, see Setup_\n");
    assert!(merge(&renamed, &link).is_err());
    assert!(merge(&link, &renamed).is_err());
}

#[test]
fn a_saved_view_refuses_a_rename_to_words_that_are_taken() {
    // The heading alone, and with its links and the list.
    for (to, anchor) in [("Guide", "#guide-1"), ("First steps", "#first-steps-1")] {
        let heading = |v: &str| v.replace("## Setup", &format!("## {to}"));
        assert!(save(RST, heading).is_err(), "{to}");
        let all = |v: &str| {
            heading(v)
                .replace("[Setup]", &format!("[{to}]"))
                .replace("[setup]", &format!("[{to}]"))
                .replace("#setup", anchor)
        };
        assert!(save(RST, all).is_err(), "{to}");
    }
    let taken = format!("{RST}\n.. _taken: /x\n");
    let heading = |v: &str| v.replace("## Setup", "## Taken");
    assert!(save(&taken, heading).is_err());
}

#[test]
fn a_saved_view_can_rename_a_heading_and_write_its_links() {
    // Headings are written after the blocks, so the links here say the new
    // words before the heading does.
    let all = |v: &str| {
        v.replace("## Setup", "## Install")
            .replace("[Setup]", "[Install]")
            .replace("[setup]", "[Install]")
            .replace("#setup", "#install")
            .replace("Back to", "Now back to")
    };
    let want = RST
        .replace("Setup_", "Install_")
        .replace("setup_", "Install_")
        .replace("Setup\n-----", "Install\n-------")
        .replace("Back to", "Now back to");
    assert_eq!(save(RST, all), Ok(want));
}

#[test]
fn a_saved_view_renames_one_of_two_alike() {
    let twice = "A\n=\n\nB_\n\nB\n-\n\nx\n\nB\n-\n\ny\n";
    // No link leads to either, so there is nothing to take along.
    let got = save(twice, |v| v.replacen("## B", "## C", 1));
    assert_eq!(got, Ok(twice.replacen("B\n-\n\nx", "C\n-\n\nx", 1)));
}
