//! Headings changed in a view and saved, or merged (README, "Saving a whole
//! edited view", rule 4).
//!
//! Over the corpus, in both directions, one heading at a time: a retitle, a
//! removal, an addition before it, and a change of level. A save must give a
//! document whose view means what the edited view means, with every line away
//! from the heading as it was; refusals are counted by kind of edit.
//!
//! `cargo test -p omega-cli --test view_headings -- --nocapture` prints them.

use std::collections::BTreeMap;
use std::path::Path;

use omega_core::{Embed, Kind, Project, SaveError, Session, Shifted, Tree, Via, merge3};
use omega_md::{CommonMark, Flavor, Panache};
use omega_roundtrip::{CORPUS, Format, discover};
use omega_rst::{Rst, RstProjector};

fn documents(format: Format) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    discover(&root, CORPUS)
        .unwrap()
        .into_iter()
        .filter(|d| d.format == format)
        .map(|d| {
            let text = std::fs::read_to_string(root.join(&d.path)).unwrap();
            (d.path.to_string_lossy().into_owned(), text)
        })
        .collect()
}

fn md() -> Panache {
    Panache::new(Flavor::CommonMark)
}

const RST_VIEW: (Rst, RstProjector) = (Rst, RstProjector);

/// Save the rST view of the Markdown document `doc`, edited by `edit`.
fn save_md(doc: &str, edit: impl Fn(&str) -> String) -> Result<String, SaveError> {
    let mut session = Session::open(md(), doc.to_owned());
    let (reader, writer) = (&RST_VIEW.0, &RST_VIEW.1);
    let view = session.view(writer);
    let edited = edit(&view);
    assert_ne!(view, edited, "the edit did something");
    let saved = session.save_view(&edited, Via { reader, writer }, &CommonMark);
    if saved.is_err() {
        assert_eq!(session.flush(), doc, "a refused save changes nothing");
    }
    saved.map(|_| session.flush().to_owned())
}

/// Save the Markdown view of the rST document `doc`, edited by `edit`.
fn save_rst(doc: &str, edit: impl Fn(&str) -> String) -> Result<String, SaveError> {
    let mut session = Session::open(Rst, doc.to_owned());
    let reader = md();
    let view = session.view(&CommonMark);
    let edited = edit(&view);
    assert_ne!(view, edited, "the edit did something");
    let via = Via {
        reader: &reader,
        writer: &CommonMark,
    };
    let saved = session.save_view(&edited, via, &RstProjector);
    if saved.is_err() {
        assert_eq!(session.flush(), doc, "a refused save changes nothing");
    }
    saved.map(|_| session.flush().to_owned())
}

const DOC: &str = "Title\n=====\n\nOne.\n\n## Sub ##\n\nTwo.\n\n## End ##\n\n* x\n";

#[test]
fn a_retitled_heading_keeps_its_markers() {
    let got = save_md(DOC, |v| v.replace("Sub\n----", "The *other*\n-----------"));
    assert_eq!(got.unwrap(), DOC.replace("Sub", "The *other*"));
    let got = save_md(DOC, |v| {
        v.replace("Title\n=====", "A long title\n============")
    });
    let want = DOC.replace("Title\n=====", "A long title\n============");
    assert_eq!(got.unwrap(), want);
}

#[test]
fn a_heading_is_added_with_its_blocks() {
    let got = save_md(DOC, |v| {
        v.replace(
            "Two.\n",
            "Two.\n\nNew\n---\n\nFresh.\n\nDeep\n~~~~\n\nMore.\n",
        )
    });
    let new = "Two.\n\n## New ##\n\nFresh.\n\n### Deep ###\n\nMore.\n";
    assert_eq!(got.unwrap(), DOC.replace("Two.\n", new));
    // At the start, and at the end.
    let got = save_md("One.\n", |v| format!("Top\n===\n\n{v}\nEnd\n===\n"));
    assert_eq!(got.unwrap(), "# Top\n\nOne.\n\n# End\n");
}

#[test]
fn a_removed_heading_leaves_what_it_held() {
    let got = save_md(DOC, |v| v.replace("Sub\n----\n\n", ""));
    assert_eq!(got.unwrap(), DOC.replace("## Sub ##\n\n", ""));
    // And a whole section.
    let got = save_md(DOC, |v| v.replace("Sub\n----\n\nTwo.\n\n", ""));
    assert_eq!(got.unwrap(), DOC.replace("## Sub ##\n\nTwo.\n\n", ""));
}

#[test]
fn a_paragraph_becomes_a_heading_and_back() {
    let got = save_md(DOC, |v| v.replace("Two.\n", "Two.\n~~~~\n"));
    assert_eq!(got.unwrap(), DOC.replace("Two.\n", "### Two. ###\n"));
    let got = save_md(DOC, |v| v.replace("Sub\n----\n", "Sub\n"));
    assert_eq!(got.unwrap(), DOC.replace("## Sub ##", "Sub"));
}

#[test]
fn headings_and_blocks_change_together() {
    let got = save_md(DOC, |v| {
        v.replace("One.", "One, edited.")
            .replace(
                "Sub\n----\n\nTwo.",
                "Subject\n-------\n\nZero.\n\nTwo, too.",
            )
            .replace("End\n----", "Finish\n------")
    });
    let want = DOC
        .replace("One.", "One, edited.")
        .replace("Sub", "Subject")
        .replace("Two.", "Zero.\n\nTwo, too.")
        .replace("End", "Finish");
    assert_eq!(got.unwrap(), want);
}

const RST: &str = "Top\n###\n\nIntro.\n\nA\n*\n\nIn a.\n\nB\n+\n\nIn b.\n\nC\n*\n\nIn c.\n";

#[test]
fn an_rst_level_is_spelled_as_the_document_spells_it() {
    let got = save_rst(RST, |v| {
        v.replace("## C\n", "## New\n\nText.\n\n### Under\n\n## C\n")
    });
    let want = RST.replace("C\n*\n", "New\n***\n\nText.\n\nUnder\n+++++\n\nC\n*\n");
    assert_eq!(got.unwrap(), want);
    // A level the document hasn't had, under one that is new too.
    let got = save_rst("Just this.\n", |v| format!("# T\n\n{v}\n## S\n\n### R\n"));
    assert_eq!(
        got.unwrap(),
        "T\n===\n\nJust this.\n\nS\n---\n\nR\n:::\n".replace(":::", "```")
    );
}

#[test]
fn levels_change_together_where_one_alone_could_not() {
    // B goes up to A's level, and then nothing is left at the third.
    let got = save_rst(RST, |v| v.replace("### B", "## B"));
    assert_eq!(got.unwrap(), RST.replace("B\n+", "B\n***"));
    // The title goes, and every other heading goes up one.
    let got = save_rst(RST, |v| {
        v.replace("# Top\n\n", "")
            .replace("## A", "# A")
            .replace("### B", "## B")
            .replace("## C", "# C")
    });
    let got = got.unwrap();
    assert!(!got.contains("Top"));
    let session = Session::open(Rst, got.clone());
    assert_eq!(
        outline(session.tree(), &got),
        [(1, "A"), (2, "B"), (1, "C")]
    );
}

fn outline<'t>(tree: &Tree, text: &'t str) -> Vec<(usize, &'t str)> {
    tree.preorder()
        .into_iter()
        .filter_map(|n| {
            let Kind::Section { level } = tree.node(n).kind else {
                return None;
            };
            let title = tree.node(tree.node(n).children[0]).extent();
            let words = |l: &&str| l.contains(char::is_alphanumeric);
            Some((level, text[title].lines().find(words)?))
        })
        .collect()
}

#[test]
fn headings_moved_by_an_edit_elsewhere_are_listed() {
    const DOC: &str = "# T\n\n## A\n\n### B\n\n## C\n";
    let shifted = |edit: &dyn Fn(&str) -> String| {
        let mut session = Session::open(md(), DOC.to_owned());
        let (reader, writer) = (&RST_VIEW.0, &RST_VIEW.1);
        let edited = edit(&session.view(writer));
        let saved = session.save_view(&edited, Via { reader, writer }, &CommonMark);
        let named = |h: Shifted| (h.title, h.was, h.now);
        let all = saved.unwrap().shifted.into_iter().map(named);
        (all.collect::<Vec<_>>(), session.flush().to_owned())
    };
    let moved = |title: &str, was, now| (title.to_owned(), was, now);
    // The title goes: all others move up.
    let (all, text) = shifted(&|v| v[v.find("A\n").unwrap()..].to_owned());
    assert_eq!(all, [moved("A", 2, 1), moved("B", 3, 2), moved("C", 2, 1)]);
    assert_eq!(text, "# A\n\n## B\n\n# C\n");
    // A new kind of underline comes first: all move down.
    let (all, _) = shifted(&|v| format!("New\n^^^\n\n{v}"));
    assert_eq!(all.len(), 4);
    // What was edited on purpose isn't named, nor is a plain retitle.
    let under = |v: &str, title: &str| {
        let at = v.find(&format!("\n{title}\n")).unwrap() + title.len() + 2;
        v[at..].lines().next().unwrap().to_owned()
    };
    let (all, text) = shifted(&|v| {
        let (b, c) = (under(v, "B"), under(v, "C"));
        v.replace(&format!("C\n{c}"), &format!("C\n{b}"))
    });
    assert_eq!(
        (all, text.as_str()),
        (vec![], "# T\n\n## A\n\n### B\n\n### C\n")
    );
    let (all, _) = shifted(&|v| v.replace("\nA\n", "\nAa\n"));
    assert_eq!(all, []);
}

#[test]
fn a_level_rst_cannot_hold_is_refused_and_named() {
    let err = save_rst(RST, |v| v.replace("## A\n", "#### A\n")).unwrap_err();
    let title = "A".to_owned();
    assert_eq!(
        err,
        SaveError::Heading {
            title,
            format: "rst"
        }
    );
}

#[test]
fn a_merge_across_formats_takes_heading_changes() {
    let base = Session::open(md(), DOC.to_owned());
    let edited = base
        .view(&RstProjector)
        .replace("Sub\n----", "Subject\n-------")
        .replace("End\n----\n", "Added\n-----\n\nEnd\n----\n");
    let theirs = save_md(DOC, |_| edited.clone()).unwrap();
    let ours = DOC
        .replace("Two.", "Two, by us.")
        .replace("* x", "* x\n* y");
    let got = merge3(&md(), DOC, &ours, &theirs).unwrap().text;
    let want = ours
        .replace("Sub", "Subject")
        .replace("## End", "## Added ##\n\n## End");
    assert_eq!(got, want);
}

/// Each heading of the view: its lines, and its level.
fn headings(tree: &Tree) -> Vec<(std::ops::Range<usize>, usize)> {
    tree.preorder()
        .into_iter()
        .filter_map(|n| match tree.node(n).kind {
            Kind::Section { level } => {
                let title = tree.node(tree.node(n).children[0]).extent();
                Some((title, level))
            }
            _ => None,
        })
        .collect()
}

fn sweep<E: Embed + Clone>(
    format: Format,
    front: &E,
    native: &dyn Project,
    via: Via<'_>,
    spell: impl Fn(&str, usize, &str) -> Option<String>,
) {
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut saves = 0;
    for (path, text) in documents(format) {
        let base = Session::open(front.clone(), text.clone());
        let view = base.view(via.writer);
        let tree = via.reader.embed(&view);
        // The view of an unedited document already says something else in a
        // few; those can't be compared this way.
        let faithful = |text: &str, edited: &str| {
            let again = Session::open(front.clone(), text.to_owned()).view(via.writer);
            via.reader.embed(&again).semantic(&again) == via.reader.embed(edited).semantic(edited)
        };
        let all = headings(&tree);
        let step = all.len().div_ceil(6).max(1);
        for (k, (at, level)) in all.iter().enumerate().step_by(step) {
            let line_end = view[at.clone()].trim_end().len() + at.start;
            let put = |range: std::ops::Range<usize>, new: &str| {
                format!("{}{new}{}", &view[..range.start], &view[range.end..])
            };
            let edits = [
                ("retitle", spell(&view, *level, "Zq title")),
                ("remove", Some(String::new())),
                (
                    "add",
                    spell(&view, *level, "Zq added")
                        .map(|new| format!("{new}\n\nZq text.\n\n{}", &view[at.start..line_end])),
                ),
                ("deeper", spell(&view, level + 1, "Zq deeper")),
            ];
            for (name, new) in edits {
                let Some(new) = new else { continue };
                let edited = put(at.start..line_end, &new);
                let mut session = base.clone();
                let result = session.save_view(&edited, via, native);
                saves += 1;
                match result {
                    Ok(saved) => {
                        assert!(saved.headings > 0, "{path} heading {k} {name}");
                        let got = session.flush();
                        // Links by the old words go by the new ones (README,
                        // "Links to a heading").
                        let read = via.reader.embed(&view);
                        let mut nodes = read.preorder().into_iter();
                        let title = nodes.find(|&n| {
                            read.node(n).kind == Kind::Title && read.node(n).extent() == *at
                        });
                        let was = title.and_then(|n| read.title_words(n));
                        let now = format!("Zq {}", if name == "deeper" { name } else { "title" });
                        let mut edited = edited;
                        let mut linked = false;
                        if let Some(was) = was.filter(|_| matches!(name, "retitle" | "deeper")) {
                            let read = via.reader.embed(&edited);
                            let mut links = via.reader.rename_links(&read, &edited, &was, &now);
                            linked = !links.is_empty();
                            links.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
                            for (at, link) in links {
                                edited.replace_range(at, &link);
                            }
                        }
                        // What Ω keeps whole says the new words too, where the
                        // edited text still has the old.
                        let same = if linked {
                            let again = Session::open(front.clone(), got.to_owned());
                            let again = again.view(via.writer);
                            let means = |text: &str| {
                                let mut rows = via.reader.embed(text).semantic(text);
                                for row in &mut rows {
                                    if matches!(row.1, Kind::Opaque { .. }) {
                                        row.2.remove("raw");
                                    }
                                }
                                rows
                            };
                            means(&again) == means(&edited)
                        } else {
                            faithful(got, &edited)
                        };
                        assert!(same, "{path}, heading {k} {name}: says something else");
                        // Lines away from the heading are as they were.
                        let (a, b): (Vec<&str>, Vec<&str>) =
                            (text.lines().collect(), got.lines().collect());
                        let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
                        let tail = a[head.min(a.len())..]
                            .iter()
                            .rev()
                            .zip(b[head.min(b.len())..].iter().rev())
                            .take_while(|(x, y)| x == y)
                            .count();
                        // Unless it moved others too, as a title taken out
                        // of an rST view moves up those under it, or joined
                        // the lists on its two sides.
                        let alone =
                            saved.headings == 1 && saved.replaced + saved.deleted == 0 && !linked;
                        assert!(
                            !alone || a.len() - head - tail <= 4,
                            "{path}, heading {k} {name}: {} lines changed",
                            a.len() - head - tail
                        );
                        *tally.entry(format!("{name}: saved")).or_default() += 1;
                    }
                    Err(e) => {
                        assert_eq!(session.flush(), text);
                        println!("{path} heading {k} (level {level}) {name}: {e}");
                        *tally.entry(format!("{name}: refused")).or_default() += 1;
                    }
                }
            }
        }
    }
    println!("{format:?}: {saves} saves {tally:#?}");
    assert!(saves > 100);
    for name in ["retitle", "add"] {
        let count = |what: &str| tally.get(&format!("{name}: {what}")).copied().unwrap_or(0);
        assert!(count("refused") * 10 <= count("saved"), "{name}: {tally:?}");
    }
}

#[test]
fn corpus_markdown_through_rst() {
    let via = Via {
        reader: &Rst,
        writer: &RstProjector,
    };
    // The view's own underline for the level, or the next one it would use.
    let spell = |view: &str, level: usize, title: &str| {
        let tree = Rst.embed(view);
        let canon = omega_core::Canon::default();
        let ways = Rst
            .heading_spellings(&tree, view, level, title, &canon)
            .ways;
        ways.first().map(|w| w.trim_end().to_owned())
    };
    sweep(Format::Markdown, &md(), &CommonMark, via, spell);
}

#[test]
fn corpus_rst_through_markdown() {
    let reader = md();
    let via = Via {
        reader: &reader,
        writer: &CommonMark,
    };
    let spell = |_: &str, level: usize, title: &str| {
        (level <= 6).then(|| format!("{} {title}", "#".repeat(level)))
    };
    sweep(Format::Rst, &Rst, &RstProjector, via, spell);
}
