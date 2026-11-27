//! Locked blocks over real Markdown that the parser can't read faithfully
//! (README, "Locked blocks"). The core's own tests use a front end that fails
//! on request; these are the second layer, and each first checks that its
//! input still fails, so a parser fix shows up here instead of leaving a test
//! that tests nothing.

use std::panic::{AssertUnwindSafe, catch_unwind};

use omega_core::{Embed, Kind, Session, Tree, WriteError};
use omega_md::{Flavor, Panache};

use Flavor::{CommonMark, Gfm, Pandoc};

/// Whether the parser still fails on `source`: its tree doesn't print back, or
/// it panics.
fn still_fails(source: &str, flavor: Flavor) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        omega_md::parse(source, flavor).to_string() != source
    }))
    .unwrap_or(true)
}

fn lock_nodes(tree: &Tree) -> Vec<omega_core::NodeId> {
    tree.preorder()
        .into_iter()
        .filter(|&n| matches!(tree.node(n).kind, Kind::Locked { .. }))
        .collect()
}

/// Open `source`, check what holds for every file, and give the locks' text.
fn locks(source: &str, flavor: Flavor) -> Vec<String> {
    let session = Session::open(Panache::new(flavor), source.to_owned());
    assert_eq!(session.flush(), source);
    let tree = session.tree();
    assert_eq!(tree.check(source.len()), Ok(()), "{flavor:?} {source:?}");
    open_blocks_pass(tree, source, flavor);
    lock_edges_are_legal(tree, source);
    lock_nodes(tree)
        .into_iter()
        .map(|n| {
            assert!(tree.node(n).children.is_empty());
            let text = session.text(session.id(n)).unwrap();
            assert_eq!(text, &source[tree.node(n).extent()]);
            text.to_owned()
        })
        .collect()
}

/// Each stretch between locks prints back when parsed apart, and means there
/// what its nodes mean in the whole document.
fn open_blocks_pass(tree: &Tree, source: &str, flavor: Flavor) {
    let mut edges = vec![0];
    for n in lock_nodes(tree) {
        let e = tree.node(n).extent();
        edges.extend([e.start, e.end]);
    }
    edges.push(source.len());
    for stretch in edges.chunks(2) {
        let (from, to) = (stretch[0], stretch[1]);
        let apart = &source[from..to];
        // A placeholder keeps the stretch from reading as the file's start;
        // the document's link definitions come after it.
        let lead = if from > 0 { "x\n\n" } else { "" };
        let definitions: String = source
            .lines()
            .filter(|l| l.starts_with('[') && l.contains("]: "))
            .map(|l| format!("{l}\n"))
            .collect();
        let candidates = [
            format!("{lead}{apart}"),
            format!("{lead}{apart}\n\n{definitions}"),
        ];
        // Blocks and inline text, by what they say, whatever section holds
        // them.
        let said = |tree: &Tree, text: &str, within: std::ops::Range<usize>| -> Vec<String> {
            tree.preorder()
                .into_iter()
                .filter(|&n| {
                    let node = tree.node(n);
                    let e = node.extent();
                    !matches!(node.kind, Kind::Document | Kind::Section { .. })
                        && !e.is_empty()
                        && within.start <= e.start
                        && e.end <= within.end
                })
                .map(|n| format!("{:?} {:?}", tree.node(n).kind, &text[tree.node(n).extent()]))
                .collect()
        };
        let whole = said(tree, source, from..to);
        let matches = candidates.iter().any(|c| {
            catch_unwind(AssertUnwindSafe(|| {
                omega_md::parse(c, flavor).to_string() == *c
                    && said(
                        &Panache::new(flavor).read(c).tree,
                        c,
                        lead.len()..lead.len() + apart.len(),
                    ) == whole
            }))
            .unwrap_or(false)
        });
        assert!(matches, "{flavor:?}: open stretch {apart:?} does not pass");
    }
}

/// README, "Where a lock may begin and end".
fn lock_edges_are_legal(tree: &Tree, source: &str) {
    let blank = |l: &str| l.trim().is_empty();
    let item = |l: &str| {
        let rest = l.trim_start_matches(|c: char| c.is_ascii_digit());
        l.starts_with("- ") || l.starts_with("* ") || (rest != l && rest.starts_with(". "))
    };
    for n in lock_nodes(tree) {
        let e = tree.node(n).extent();
        if e == (0..source.len()) {
            continue;
        }
        for edge in [e.start, e.end] {
            let before: Vec<&str> = source[..edge].lines().collect();
            let after: Vec<&str> = source[edge..].lines().collect();
            if before.iter().all(|l| blank(l)) || after.iter().all(|l| blank(l)) {
                continue;
            }
            let beside = blank(before[before.len() - 1]) || blank(after[0]);
            assert!(beside, "no blank line beside {edge} in {source:?}");
            let next = after.iter().find(|l| !blank(l)).unwrap();
            assert!(!next.starts_with([' ', '\t']), "indented after {edge}");
            let last = before
                .iter()
                .rev()
                .find(|l| !blank(l) && !l.starts_with([' ', '\t']));
            assert!(
                !(item(next) && last.is_some_and(|l| item(l))),
                "list items split at {edge} in {source:?}"
            );
        }
    }
}

/// The inputs observed to fail, each as one top-level block, with the flavors
/// it fails in.
const FAILING: &[(&str, &[Flavor])] = &[
    ("- - > q\n", &[CommonMark, Gfm, Pandoc]),
    ("- - > quoted text\n", &[CommonMark, Gfm, Pandoc]),
    ("- - > p\n    > q\n", &[CommonMark, Gfm, Pandoc]),
    ("> - - pre\n>\n>     # h\n", &[CommonMark, Gfm, Pandoc]),
    ("> - item\n>   [!NOTE]\n>   x\n", &[Gfm]),
    ("- > ::: note\n  > x\n  > :::\n", &[Pandoc]),
];

/// Pandoc: the damaged reading puts all that follows this quote into one TeX
/// block, so no later block is there to be found open, and the lock runs to
/// the end of the file. That locks more than it needs to; this records it.
#[test]
fn where_the_damaged_reading_swallows_the_rest_the_rest_locks() {
    let source = "Before.\n\n> \\begin{x}\n> a\n> \\end{x}\n\nAfter.\n\nLast.\n";
    assert!(still_fails(source, Pandoc), "now reads");
    assert_eq!(locks(source, Pandoc), [&source["Before.\n\n".len()..]]);
}

/// A Pandoc line block in a quote in a list item makes the parser panic.
const PANICS: &str = "- > - | a\n  >   | b\n\nafter\n";

#[test]
fn each_failing_block_locks_alone_between_open_blocks() {
    for &(shape, flavors) in FAILING {
        for &flavor in flavors {
            let source = format!("# Head\n\nBefore.\n\n{shape}\nAfter.\n\n## Next\n\nLast.\n");
            assert!(
                still_fails(&source, flavor),
                "{flavor:?} {shape:?} now reads"
            );
            assert_eq!(locks(&source, flavor), [shape], "{flavor:?}");
        }
    }
}

#[test]
fn the_reported_file_locks_its_first_line_and_places_the_paragraph() {
    let source = "- - > quoted text\n\nafter\n\n\n\n\n\n\n\n\n\n\n\n";
    for flavor in Flavor::ALL {
        assert!(still_fails(source, flavor));
        assert_eq!(locks(source, flavor), ["- - > quoted text\n"]);
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let order = session.tree().preorder();
        let paragraph = order
            .iter()
            .copied()
            .find(|&n| session.tree().node(n).kind == Kind::Paragraph)
            .expect("the paragraph is open");
        let id = session.id(paragraph);
        assert_eq!(session.text(id), Ok("after\n"));
        // The edit that used to rewrite line 1.
        session.replace(id, "uotedZ\n").unwrap();
        assert_eq!(session.flush(), source.replace("after", "uotedZ"));
        // And the lock itself takes no write.
        let lock = session.id(lock_nodes(session.tree())[0]);
        assert_eq!(session.delete(lock), Err(WriteError::Locked(lock)));
        assert_eq!(session.replace(lock, "x\n"), Err(WriteError::Locked(lock)));
    }
}

#[test]
fn two_failures_apart_make_two_locks_and_together_one() {
    for flavor in Flavor::ALL {
        let apart = "- - > q\n\nBetween.\n\n- - > r\n\nAfter.\n";
        assert!(still_fails(apart, flavor));
        assert_eq!(locks(apart, flavor), ["- - > q\n", "- - > r\n"]);
        let together = "Before.\n\n> - - pre\n>\n>     # h\n\n> - - pre\n>\n>     # i\n\nAfter.\n";
        assert!(still_fails(together, flavor));
        assert_eq!(
            locks(together, flavor),
            ["> - - pre\n>\n>     # h\n\n> - - pre\n>\n>     # i\n"]
        );
    }
}

#[test]
fn a_failure_inside_a_list_locks_the_whole_list() {
    let source = "Before.\n\n- one\n- - > q\n- three\n\nAfter.\n";
    for flavor in Flavor::ALL {
        assert!(still_fails(source, flavor));
        assert_eq!(
            locks(source, flavor),
            ["- one\n- - > q\n- three\n"],
            "{flavor:?}"
        );
    }
}

#[test]
fn a_parser_panic_locks_the_whole_file() {
    assert!(
        catch_unwind(|| omega_md::parse(PANICS, Pandoc)).is_err(),
        "no longer panics"
    );
    assert_eq!(locks(PANICS, Pandoc), [PANICS]);
}

#[test]
fn crlf_and_a_missing_final_newline_are_kept() {
    for flavor in Flavor::ALL {
        let source = "Before.\r\n\r\n- - > q\r\n\r\nAfter.\r\n";
        assert!(still_fails(source, flavor));
        assert_eq!(locks(source, flavor), ["- - > q\r\n"]);
        let source = "Before.\n\n- - > q";
        assert!(still_fails(source, flavor));
        assert_eq!(locks(source, flavor), ["- - > q"]);
    }
}

#[test]
fn a_link_definition_elsewhere_locks_no_more_than_none() {
    let with = "[Used][ref] and [ref].\n\nMore.\n\n- - > q\n\nAfter [ref].\n\nEnd.\n\n[ref]: http://example.org/\n";
    let without = "Used ref and ref.\n\nMore.\n\n- - > q\n\nAfter ref.\n\nEnd.\n\nLast.\n";
    for flavor in Flavor::ALL {
        assert!(still_fails(with, flavor));
        assert_eq!(locks(without, flavor), ["- - > q\n"]);
        assert_eq!(locks(with, flavor), ["- - > q\n"], "{flavor:?}");
    }
}

#[test]
fn inline_text_of_a_file_with_a_lock_says_what_the_source_says() {
    let source = "- - > q\n\nA *b* [c](d) `e`.\n";
    let tree = Panache::default().embed(source);
    let shown: Vec<&str> = tree
        .preorder()
        .into_iter()
        .filter(|&n| {
            matches!(
                tree.node(n).kind,
                Kind::Emphasis | Kind::Link | Kind::InlineCode
            )
        })
        .map(|n| &source[tree.node(n).extent()])
        .collect();
    assert_eq!(shown, ["*b*", "[c](d)", "`e`"]);
}

/// Where the rules are known to fall short (README, "Questioned"). The damaged
/// first block ends where the parser says, so an HTML comment it opened and
/// left open across a blank line is not seen: the lock stops at that blank
/// line, and text that markdown-it-py 3.0.0 (and the CommonMark rule for HTML
/// blocks) puts inside the comment is left open, where a write can reach it.
/// This records the present behaviour; it is not what is wanted.
#[test]
fn a_comment_left_open_across_a_blank_line_leaves_its_inside_open() {
    let source = "- - > q\n<!--\n\ninside the comment\n\n-->\n\nAfter.\n";
    assert!(still_fails(source, CommonMark));
    assert_eq!(locks(source, CommonMark), ["- - > q\n<!--\n"]);
    let tree = Panache::default().embed(source);
    let open: Vec<&str> = tree
        .preorder()
        .into_iter()
        .filter(|&n| tree.node(n).kind == Kind::Paragraph)
        .map(|n| &source[tree.node(n).extent()])
        .collect();
    assert!(open.contains(&"inside the comment\n"), "{open:?}");
}

/// Another format's view carries a locked block's text like any opaque of
/// this format. The verbatim block README "In another format" calls for is not
/// built; this checks that no text is lost on the way there.
#[test]
fn a_view_in_either_projector_keeps_a_locked_blocks_text() {
    let source = "Before.\n\n- - > quoted text\n\nAfter.\n";
    let session = Session::open(Panache::default(), source.to_owned());
    let rst = session.view(&omega_rst::RstProjector);
    assert!(rst.contains("- - > quoted text"), "{rst:?}");
    let tree = Panache::default().embed(source);
    let md = omega_core::Project::project(&omega_md::CommonMark, &tree, source);
    assert_eq!(md, source);
    let whole = Session::open(Panache::new(Pandoc), PANICS.to_owned());
    let rst = whole.view(&omega_rst::RstProjector);
    for line in PANICS.lines() {
        assert!(rst.contains(line), "{line:?} lost in {rst:?}");
    }
}

/// The same shortfall with a code fence. The fence in the damaged item ends
/// where the item does, so the later ```` ``` ```` opens a second one, which
/// nothing closes. The lock stops at the blank line after it, and `After.`,
/// which markdown-it-py 3.0.0 reads as code, is left open.
#[test]
fn a_fence_left_open_across_a_blank_line_leaves_its_inside_open() {
    let source = "- - > q\n  ```\n\ninside\n\n```\n\nAfter.\n";
    assert!(still_fails(source, CommonMark));
    assert_eq!(
        locks(source, CommonMark),
        ["- - > q\n  ```\n\ninside\n\n```\n"]
    );
    let tree = Panache::default().embed(source);
    let open = tree.preorder().into_iter().any(|n| {
        tree.node(n).kind == Kind::Paragraph && &source[tree.node(n).extent()] == "After.\n"
    });
    assert!(open);
}

/// Measurements for `tasks/open/261126-locked-blocks.md`, not a check of
/// speed: `cargo test --release -p omega-md --test locked -- --ignored
/// --nocapture`. Over the repository's Markdown files, it times opening the
/// largest one and reports how much locks when a failing shape is inserted at
/// a blank line.
#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn measure_the_checks_on_the_repositorys_markdown() {
    use std::time::{Duration, Instant};

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let documents = omega_roundtrip::discover(&root, omega_roundtrip::ALL).unwrap();
    let mut files: Vec<(std::path::PathBuf, String)> = documents
        .iter()
        .map(|d| root.join(&d.path))
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            (p, text)
        })
        .collect();
    files.sort_by_key(|(_, text)| std::cmp::Reverse(text.len()));
    let (largest, text) = &files[0];
    println!(
        "{} Markdown files; largest {} ({} bytes)",
        files.len(),
        largest.display(),
        text.len()
    );

    // The places a shape can go: the line starts after a blank line.
    let places =
        |text: &str| -> Vec<usize> { text.match_indices("\n\n").map(|(i, _)| i + 2).collect() };
    let shapes = [
        "- - > q\n\n",
        "- - > quoted text\n\n",
        "- - > p\n    > q\n\n",
        "> - - pre\n>\n>     # h\n\n",
    ];
    let median = |mut times: Vec<Duration>| {
        times.sort();
        times[times.len() / 2]
    };
    for flavor in Flavor::ALL {
        let md = Panache::new(flavor);
        let time = |source: &str, run: &dyn Fn(&str)| {
            median(
                (0..7)
                    .map(|_| {
                        let start = Instant::now();
                        run(source);
                        start.elapsed()
                    })
                    .collect(),
            )
        };
        let read = time(text, &|s| drop(md.read(s)));
        let open = time(text, &|s| drop(md.embed(s)));
        let at = places(text);
        let mut inserted = text.clone();
        inserted.insert_str(at[at.len() / 2], shapes[0]);
        let one = time(&inserted, &|s| drop(md.embed(s)));
        inserted.insert_str(places(&inserted)[at.len() / 5], shapes[3]);
        let two = time(&inserted, &|s| drop(md.embed(s)));
        println!(
            "{flavor:?}: read {read:?}; open intact {open:?}; with one shape {one:?}; \
             with two {two:?}"
        );

        let (mut shares, mut longer, mut longer_whole) = (Vec::new(), Vec::new(), 0);
        let (mut whole, mut unfaithful_as_is, mut worst) = (0, Vec::new(), Duration::ZERO);
        for (path, text) in &files {
            let tree = md.embed(text);
            if tree
                .preorder()
                .iter()
                .any(|&n| matches!(tree.node(n).kind, Kind::Locked { .. }))
            {
                unfaithful_as_is.push(path.display().to_string());
                continue;
            }
            let at = places(text);
            if at.is_empty() {
                continue;
            }
            for (k, shape) in shapes.iter().enumerate() {
                let mut source = text.clone();
                source.insert_str(at[at.len() * (k + 1) / 5], shape);
                if !still_fails(&source, flavor) {
                    continue;
                }
                let start = Instant::now();
                let tree = md.embed(&source);
                worst = worst.max(start.elapsed());
                let locked: usize = tree
                    .preorder()
                    .into_iter()
                    .filter(|&n| matches!(tree.node(n).kind, Kind::Locked { .. }))
                    .map(|n| source[tree.node(n).extent()].len())
                    .sum();
                whole += usize::from(locked == source.len());
                let share = 100.0 * locked as f64 / source.len() as f64;
                shares.push(share);
                // Without the tiny files, where there is little to leave open.
                if text.len() >= 1000 {
                    longer.push(share);
                    longer_whole += usize::from(locked == source.len());
                }
            }
        }
        shares.sort_by(f64::total_cmp);
        longer.sort_by(f64::total_cmp);
        println!(
            "{flavor:?}, files of 1000 bytes or more: {} cases; median {:.1}%, 90th percentile \
             {:.1}%; whole file locked in {longer_whole}",
            longer.len(),
            longer[longer.len() / 2],
            longer[longer.len() * 9 / 10],
        );
        println!(
            "{flavor:?}: {} failing cases; share of bytes locked: median {:.1}%, 90th \
             percentile {:.1}%; whole file locked in {whole}; slowest open {worst:?}; files \
             with a lock as they are: {unfaithful_as_is:?}",
            shares.len(),
            shares[shares.len() / 2],
            shares[shares.len() * 9 / 10],
        );
    }
}
