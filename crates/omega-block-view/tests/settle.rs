//! Settling the places where two edits of one document meet (README, "Merging
//! two edits of one document", "Settling places"), over the real front ends.

use Pick::{Both, Ours, Theirs};
use omega_core::{
    Clash, Embed, Meeting, Merged, Pick, Place, SettleError, compare3, merge3, settle3,
};
use omega_md::{Flavor, Panache};
use omega_rst::Rst;

fn md() -> Panache {
    Panache::new(Flavor::CommonMark)
}

fn places<E: Embed>(reader: &E, base: &str, ours: &str, theirs: &str) -> Vec<Place> {
    let compared = compare3(reader, base, ours, theirs);
    assert_eq!(compared.merge, merge3(reader, base, ours, theirs));
    compared.places
}

fn settled<E: Embed>(reader: &E, texts: [&str; 3], picks: &[Pick]) -> String {
    let [base, ours, theirs] = texts;
    match settle3(reader, base, ours, theirs, picks) {
        Ok(Merged { text, .. }) => text,
        Err(e) => panic!("{picks:?}: {e:?}"),
    }
}

/// Check what each pick gives at the one place of three texts.
fn each<E: Embed>(reader: &E, texts: [&str; 3], meeting: Meeting, want: &[(Pick, &str)]) {
    let found = places(reader, texts[0], texts[1], texts[2]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].meeting, meeting);
    let offered: Vec<Pick> = want.iter().map(|w| w.0).collect();
    assert_eq!(found[0].picks, offered);
    for (pick, text) in want {
        assert_eq!(settled(reader, texts, &[*pick]), *text, "{pick:?}");
    }
}

const BASE: &str = "# T\n\nOne.\n\nTwo.\n\nThree.\n";

#[test]
fn both_changed_gives_either_or_both_in_order() {
    let ours = BASE.replace("One.", "Mine.");
    // THEIRS also changed another block, which needs no decision.
    let theirs = BASE.replace("One.", "Theirs.").replace("Three", "Drei");
    each(
        &md(),
        [BASE, &ours, &theirs],
        Meeting::Clash(Clash::BothChanged),
        &[
            (Ours, "# T\n\nMine.\n\nTwo.\n\nDrei.\n"),
            (Theirs, "# T\n\nTheirs.\n\nTwo.\n\nDrei.\n"),
            (Both, "# T\n\nMine.\n\nTheirs.\n\nTwo.\n\nDrei.\n"),
        ],
    );
    let place = &places(&md(), BASE, &ours, &theirs)[0];
    let texts = [&place.base, &place.ours, &place.theirs];
    assert_eq!(texts, ["One.", "Mine.", "Theirs."]);
    assert_eq!((place.line, place.suggested), (3, None));
}

#[test]
fn changed_and_deleted_keeps_the_change_or_deletes() {
    let changed = BASE.replace("Two.", "Changed.");
    let deleted = BASE.replace("Two.\n\n", "");
    let meeting = Meeting::Clash(Clash::ChangedAndDeleted);
    let want = [(Ours, changed.as_str()), (Theirs, deleted.as_str())];
    each(&md(), [BASE, &changed, &deleted], meeting, &want);
    let want = [(Ours, deleted.as_str()), (Theirs, changed.as_str())];
    each(&md(), [BASE, &deleted, &changed], meeting, &want);
    // The last block, whose blank line belongs to the block before it.
    let changed = BASE.replace("Three.", "Changed.");
    let deleted = BASE.replace("\nThree.\n", "");
    let got = settled(&md(), [BASE, &changed, &deleted], &[Ours]);
    assert_eq!(got, changed);
}

#[test]
fn both_added_gives_either_or_both_in_order() {
    let add = |text: &str| BASE.replace("Two.", &format!("{text}\n\nTwo."));
    let (ours, theirs) = (add("Mine."), add("Theirs."));
    let both = add("Mine.\n\nTheirs.");
    let want = [
        (Ours, ours.as_str()),
        (Theirs, theirs.as_str()),
        (Both, both.as_str()),
    ];
    let meeting = Meeting::Clash(Clash::BothAdded);
    each(&md(), [BASE, &ours, &theirs], meeting, &want);
    // At the end of a text, where no blank line follows either.
    let (ours, theirs) = (format!("{BASE}\nMine.\n"), format!("{BASE}\nTheirs."));
    let got = settled(&md(), [BASE, &ours, &theirs], &[Both]);
    assert_eq!(got, format!("{BASE}\nMine.\n\nTheirs."));
}

#[test]
fn added_after_deleted_keeps_or_leaves_out_the_addition() {
    let ours = BASE.replace("Two.", "Two.\n\nMine.");
    let theirs = BASE.replace("Two.\n\n", "");
    each(
        &md(),
        [BASE, &ours, &theirs],
        Meeting::Clash(Clash::AddedAfterDeleted),
        &[
            (Ours, "# T\n\nOne.\n\nMine.\n\nThree.\n"),
            (Theirs, &theirs),
        ],
    );
}

#[test]
fn a_block_with_changes_of_both_is_a_place_with_the_merge_suggested() {
    let base = "a\nb\nc\nd\n\nEnd.\n";
    let (ours, theirs) = ("A\nb\nc\nd\n\nEnd.\n", "a\nb\nc\nD\n\nEnd.\n");
    let together = "A\nb\nc\nD\n\nEnd.\n";
    each(
        &md(),
        [base, ours, theirs],
        Meeting::SameBlock,
        &[(Ours, ours), (Theirs, theirs), (Both, together)],
    );
    let place = &places(&md(), base, ours, theirs)[0];
    assert_eq!(place.together.as_deref(), Some("A\nb\nc\nD"));
    assert_eq!(place.suggested, Some(Both));
    // Once picked, it isn't reported as something nobody has looked at.
    let merged = settle3(&md(), base, ours, theirs, &[Both]).unwrap();
    assert!(merged.woven.is_empty());
}

#[test]
fn a_dropped_respelling_is_a_place_with_the_change_suggested() {
    let (base, ours, theirs) = ("a *b*\n", "a _b_\n", "a *c*\n");
    each(
        &md(),
        [base, ours, theirs],
        Meeting::RespellingDropped,
        &[(Ours, ours), (Theirs, theirs)],
    );
    let compared = compare3(&md(), base, ours, theirs);
    assert_eq!(compared.places[0].suggested, Some(Theirs));
    assert_eq!(compared.merge.unwrap().dropped.len(), 1);
}

#[test]
fn both_versions_of_a_list_item_stay_in_one_tight_list() {
    for (reader, name) in [(&md() as &dyn Embed, "md"), (&Rst, "rst")] {
        let base = "- a\n- b\n- c\n";
        for item in ["a", "b", "c"] {
            let with = |to: &str| base.replace(&format!("- {item}"), &format!("- {to}"));
            let (ours, theirs) = (with("mine"), with("theirs"));
            let got = settle3(reader, base, &ours, &theirs, &[Both]).unwrap().text;
            assert_eq!(got, with("mine\n- theirs"), "{name}, {item}");
        }
    }
}

#[test]
fn places_are_settled_each_on_its_own_and_the_rest_merges() {
    // Sentences with words enough to be told apart when one of them goes.
    let long = |text: &str| {
        ["One", "Two", "Three", "Four", "Five"]
            .iter()
            .fold(text.to_owned(), |text, word| {
                text.replace(word, &format!("The part {word} has some words"))
            })
    };
    let base = long("One.\n\nTwo.\n\nThree.\n\nFour.\n\nFive.\n");
    let ours = long("One m.\n\nTwo m.\n\nFour.\n\nFive m.\n");
    let theirs = long("One t.\n\nTwo.\n\nThree t.\n\nFour t.\n\nFive t.\n");
    let found = places(&md(), &base, &ours, &theirs);
    assert_eq!(found.len(), 3, "{found:?}");
    let one = [
        (Ours, "One m.\n\n"),
        (Theirs, "One t.\n\n"),
        (Both, "One m.\n\nOne t.\n\n"),
    ];
    let three = [(Ours, ""), (Theirs, "Three t.\n\n")];
    let five = [
        (Ours, "Five m.\n"),
        (Theirs, "Five t.\n"),
        (Both, "Five m.\n\nFive t.\n"),
    ];
    for (a, first) in one {
        for (b, second) in three {
            for (c, third) in five {
                let want = format!("{first}Two m.\n\n{second}Four t.\n\n{third}");
                let got = settled(&md(), [&base, &ours, &theirs], &[a, b, c]);
                assert_eq!(got, long(&want), "{a:?} {b:?} {c:?}");
            }
        }
    }
}

#[test]
fn text_before_the_first_block_is_picked_too() {
    let texts = [
        "[a]: /b\n\nEnd.\n",
        "[a]: /mine\n\nEnd.\n",
        "[a]: /theirs\n\nEnd.\n",
    ];
    let found = places(&md(), texts[0], texts[1], texts[2]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(settled(&md(), texts, &[Ours]), texts[1]);
    assert_eq!(settled(&md(), texts, &[Theirs]), texts[2]);
}

#[test]
fn picks_that_do_not_fit_the_places_settle_nothing() {
    let changed = BASE.replace("Two.", "Changed.");
    let deleted = BASE.replace("Two.\n\n", "");
    for picks in [&[][..], &[Both], &[Ours, Ours]] {
        let got = settle3(&md(), BASE, &changed, &deleted, picks);
        assert_eq!(got, Err(SettleError::Picks), "{picks:?}");
    }
}

/// The list's bullet changed on one side and the other added an item with the
/// old one: any pick at the paragraph leaves a list split in two.
#[test]
fn a_settled_text_that_reads_differently_is_refused() {
    let base = "P.\n\n- one\n- two\n";
    let ours = "P mine.\n\n* one\n* two\n";
    let theirs = "P theirs.\n\n- one\n- two\n- three\n";
    let found = places(&md(), base, ours, theirs);
    assert_eq!(found.len(), 1, "{found:?}");
    for pick in [Ours, Theirs, Both] {
        let Err(SettleError::Refused(why)) = settle3(&md(), base, ours, theirs, &[pick]) else {
            panic!("{pick:?} is settled");
        };
        assert_eq!(why.conflicts[0].clash, Clash::ReadsDifferently);
    }
    // Without the paragraph there is nothing to pick at.
    let (base, ours) = ("- one\n- two\n", "* one\n* two\n");
    assert!(places(&md(), base, ours, "- one\n- two\n- three\n").is_empty());
}

#[test]
fn crlf_texts_keep_their_endings() {
    let crlf = |text: &str| text.replace('\n', "\r\n");
    let ours = BASE.replace("One.", "Mine.");
    let theirs = BASE.replace("One.", "Theirs.").replace("Three", "Drei");
    let texts = [crlf(BASE), crlf(&ours), crlf(&theirs)];
    let texts = [texts[0].as_str(), texts[1].as_str(), texts[2].as_str()];
    let got = settled(&md(), texts, &[Both]);
    assert_eq!(got, crlf("# T\n\nMine.\n\nTheirs.\n\nTwo.\n\nDrei.\n"));
}

fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Both sides change the same word of a corpus document, at every seventh
/// line: one side picked throughout gives that side's bytes.
#[test]
fn one_side_picked_everywhere_gives_its_bytes_over_the_corpus() {
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut paths = Vec::new();
    files(&corpus, &mut paths);
    paths.sort();
    let (mut tried, mut refused) = (0, Vec::new());
    for path in paths {
        let reader: Box<dyn Embed> = match path.extension().and_then(|e| e.to_str()) {
            Some("md") => Box::new(md()),
            Some("rst") => Box::new(Rst),
            _ => continue,
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        for at in (0..lines.len()).step_by(7) {
            let with = |word: &str| -> String {
                let mut lines: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
                lines[at] = lines[at].replacen(|c: char| c.is_ascii_lowercase(), word, 1);
                lines.concat()
            };
            let (ours, theirs) = (with("zqm"), with("zqt"));
            let found = compare3(&*reader, &text, &ours, &theirs).places;
            if found.is_empty() {
                continue;
            }
            for (pick, want) in [(Ours, &ours), (Theirs, &theirs)] {
                let picks = vec![pick; found.len()];
                let got = settle3(&*reader, &text, &ours, &theirs, &picks);
                match got {
                    Ok(got) => assert!(got.text == *want, "{}:{}", path.display(), at + 1),
                    Err(e) => refused.push(format!("{}:{} {e:?}", path.display(), at + 1)),
                }
                tried += 1;
            }
        }
    }
    println!("{tried} settled, {} refused", refused.len());
    assert!(tried > 200);
    assert!(refused.is_empty(), "{refused:#?}");
}
