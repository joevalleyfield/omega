//! Locked blocks over real Markdown that the parser can't read faithfully
//! (README, "Locked blocks"). The core's own tests use a front end that fails
//! on request; these are the second layer, and each first checks that its
//! input still fails, so a parser fix shows up here instead of leaving a test
//! that tests nothing.

use std::panic::{AssertUnwindSafe, catch_unwind};

use omega_core::{Embed, Enclose, Id, Kind, NodeId, Retype, Session, Spec, Tree, WriteError, laws};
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
    ("- - \n  q\n", &[CommonMark, Gfm, Pandoc]),
    ("- - \n  quoted text\n", &[CommonMark, Gfm, Pandoc]),
    ("- - \n  p\n  > q\n", &[CommonMark, Gfm, Pandoc]),
    (
        "> - - \n>   pre\n>\n>     # h\n",
        &[CommonMark, Gfm, Pandoc],
    ),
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
    let source = "- - \n  quoted text\n\nafter\n\n\n\n\n\n\n\n\n\n\n\n";
    for flavor in Flavor::ALL {
        assert!(still_fails(source, flavor));
        assert_eq!(locks(source, flavor), ["- - \n  quoted text\n"]);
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
        // And nothing writes inside the lock.
        let lock = session.id(lock_nodes(session.tree())[0]);
        assert_eq!(session.split(lock, 4), Err(WriteError::Locked(lock)));
    }
}

/// The input the reported-file test above used to lock (`- - > quoted text`,
/// task 261126-lossy-markdown-parses): the fork's fix keeps the quote's text
/// on a list item's marker line two lists deep. The paragraph then opens, its
/// span is right, and an edit of it leaves line 1 alone.
#[test]
fn a_quote_on_the_marker_line_two_lists_deep_prints_back_and_opens() {
    let source = "- - > quoted text\n\nafter\n\n\n\n\n\n\n\n\n\n\n\n";
    for flavor in Flavor::ALL {
        assert!(!still_fails(source, flavor), "{flavor:?}");
        assert!(locks(source, flavor).is_empty(), "{flavor:?}");
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let order = session.tree().preorder();
        let paragraphs: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| session.tree().node(n).kind == Kind::Paragraph)
            .collect();
        assert_eq!(paragraphs.len(), 2, "{flavor:?}");
        let quoted = session.id(paragraphs[0]);
        let after = session.id(paragraphs[1]);
        assert_eq!(session.text(quoted), Ok("quoted text\n"));
        assert_eq!(session.text(after), Ok("after\n"));
        session.replace(after, "later\n").unwrap();
        assert_eq!(session.flush(), source.replace("after", "later"));
    }
}

/// The input the reported-file test used to lock once the fix above had
/// landed (`- > - > quoted text`, task 261126-lossy-markdown-parses): the
/// fork's next fix keeps the text of a list that opens inside a quote on a
/// list item's marker line. Both quotes' paragraphs open, with right spans, and
/// an edit of the paragraph below leaves line 1 alone.
#[test]
fn a_list_in_a_quote_on_a_marker_line_prints_back_and_opens() {
    for marker in ["- > - > ", "- > 1. > ", "1. > - > "] {
        let source = format!("{marker}quoted text\n\nafter\n\n\n\n\n\n\n\n\n\n\n\n");
        for flavor in Flavor::ALL {
            assert!(!still_fails(&source, flavor), "{flavor:?} {marker:?}");
            assert!(locks(&source, flavor).is_empty(), "{flavor:?} {marker:?}");
            let mut session = Session::open(Panache::new(flavor), source.clone());
            let order = session.tree().preorder();
            let paragraphs: Vec<_> = order
                .iter()
                .copied()
                .filter(|&n| session.tree().node(n).kind == Kind::Paragraph)
                .collect();
            assert_eq!(paragraphs.len(), 2, "{flavor:?} {marker:?}");
            let quoted = session.id(paragraphs[0]);
            let after = session.id(paragraphs[1]);
            assert_eq!(session.text(quoted), Ok("quoted text\n"));
            assert_eq!(session.text(after), Ok("after\n"));
            session.replace(after, "later\n").unwrap();
            assert_eq!(session.flush(), source.replace("after", "later"));
        }
    }
}

#[test]
fn two_failures_apart_make_two_locks_and_together_one() {
    for flavor in Flavor::ALL {
        let apart = "- - \n  q\n\nBetween.\n\n- - \n  r\n\nAfter.\n";
        assert!(still_fails(apart, flavor));
        assert_eq!(locks(apart, flavor), ["- - \n  q\n", "- - \n  r\n"]);
        let together =
            "Before.\n\n> - - \n>   pre\n>\n>     # h\n\n> - - \n>   pre\n>\n>     # i\n\nAfter.\n";
        assert!(still_fails(together, flavor));
        assert_eq!(
            locks(together, flavor),
            ["> - - \n>   pre\n>\n>     # h\n\n> - - \n>   pre\n>\n>     # i\n"]
        );
    }
}

#[test]
fn a_failure_inside_a_list_locks_the_whole_list() {
    let source = "Before.\n\n- one\n- - \n  q\n- three\n\nAfter.\n";
    for flavor in Flavor::ALL {
        assert!(still_fails(source, flavor));
        assert_eq!(
            locks(source, flavor),
            ["- one\n- - \n  q\n- three\n"],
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
        let source = "Before.\r\n\r\n- - \r\n  q\r\n\r\nAfter.\r\n";
        assert!(still_fails(source, flavor));
        assert_eq!(locks(source, flavor), ["- - \r\n  q\r\n"]);
        let source = "Before.\n\n- - \n  q";
        assert!(still_fails(source, flavor));
        assert_eq!(locks(source, flavor), ["- - \n  q"]);
    }
}

#[test]
fn a_link_definition_elsewhere_locks_no_more_than_none() {
    let with = "[Used][ref] and [ref].\n\nMore.\n\n- - \n  q\n\nAfter [ref].\n\nEnd.\n\n[ref]: http://example.org/\n";
    let without = "Used ref and ref.\n\nMore.\n\n- - \n  q\n\nAfter ref.\n\nEnd.\n\nLast.\n";
    for flavor in Flavor::ALL {
        assert!(still_fails(with, flavor));
        assert_eq!(locks(without, flavor), ["- - \n  q\n"]);
        assert_eq!(locks(with, flavor), ["- - \n  q\n"], "{flavor:?}");
    }
}

#[test]
fn inline_text_of_a_file_with_a_lock_says_what_the_source_says() {
    let source = "- - \n  q\n\nA *b* [c](d) `e`.\n";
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
    let source = "- - \n  q\n<!--\n\ninside the comment\n\n-->\n\nAfter.\n";
    assert!(still_fails(source, CommonMark));
    assert_eq!(locks(source, CommonMark), ["- - \n  q\n<!--\n"]);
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
    let source = "Before.\n\n- - \n  quoted text\n\nAfter.\n";
    let session = Session::open(Panache::default(), source.to_owned());
    let rst = session.view(&omega_rst::RstProjector);
    assert!(rst.contains("   - - \n     quoted text"), "{rst:?}");
    let tree = Panache::default().embed(source);
    let md = omega_core::Project::project(&omega_md::CommonMark, &tree, source);
    assert_eq!(md, source);
    let whole = Session::open(Panache::new(Pandoc), PANICS.to_owned());
    let rst = whole.view(&omega_rst::RstProjector);
    for line in PANICS.lines() {
        assert!(rst.contains(line), "{line:?} lost in {rst:?}");
    }
}

/// A fence in the damaged item ends where the item does, so the later
/// ```` ``` ```` opens a second one, which nothing closes and which holds
/// `After.`, as cmark-gfm and markdown-it-py 3.0.0 read it. The lock covers
/// the damaged list alone. (Until the parser ended a fence with its item, the
/// first one ran on to that later fence, which pulled it into the lock and
/// left `After.` open as a paragraph.)
#[test]
fn a_fence_in_a_damaged_item_ends_with_the_item() {
    let source = "- - \n  q\n  ```\n\ninside\n\n```\n\nAfter.\n";
    assert!(still_fails(source, CommonMark));
    assert_eq!(locks(source, CommonMark), ["- - \n  q\n  ```\n"]);
    let tree = Panache::default().embed(source);
    let open: Vec<(Kind, &str)> = tree
        .preorder()
        .into_iter()
        .map(|n| (tree.node(n).kind.clone(), &source[tree.node(n).extent()]))
        .filter(|(kind, _)| matches!(kind, Kind::Paragraph | Kind::CodeBlock))
        .collect();
    assert_eq!(
        open,
        [
            (Kind::Paragraph, "inside\n"),
            (Kind::CodeBlock, "```\n\nAfter.\n")
        ]
    );
}

// Slice 2, writes, over real failing inputs (`tasks/closed/261126-locked-blocks.md`).

type Md = Session<Panache>;

fn open(source: &str, flavor: Flavor) -> Md {
    assert!(
        still_fails(source, flavor),
        "{flavor:?} {source:?} now reads"
    );
    Session::open(Panache::new(flavor), source.to_owned())
}

/// The first node in preorder, the document aside, whose kind `wanted` accepts
/// and whose text starts with `start`.
fn find(session: &Md, wanted: fn(&Kind) -> bool, start: &str) -> Id {
    let tree = session.tree();
    let node = tree
        .preorder()
        .into_iter()
        .skip(1)
        .find(|&n| {
            wanted(&tree.node(n).kind) && session.flush()[tree.node(n).extent()].starts_with(start)
        })
        .unwrap_or_else(|| panic!("no such block {start:?} in {:?}", session.flush()));
    session.id(node)
}

fn paragraph(session: &Md, start: &str) -> Id {
    find(session, |k| *k == Kind::Paragraph, start)
}

fn section(session: &Md, start: &str) -> Id {
    find(session, |k| matches!(k, Kind::Section { .. }), start)
}

fn document(session: &Md) -> Id {
    session.id(session.tree().root())
}

fn the_lock(session: &Md) -> Id {
    let found: Vec<NodeId> = lock_nodes(session.tree());
    assert_eq!(found.len(), 1, "{:?}", session.flush());
    session.id(found[0])
}

/// The session's text holds the locks `locked`, and its tree is what a fresh
/// reading of the text gives.
fn holds(session: &Md, locked: &[&str]) {
    let source = session.flush();
    assert_eq!(locks_in_source(session), locked, "{source:?}");
    assert_eq!(
        session.tree().outline(),
        session.embedder().embed(source).outline(),
        "{source:?}"
    );
}

fn locks_in_source(session: &Md) -> Vec<&str> {
    lock_nodes(session.tree())
        .into_iter()
        .map(|n| &session.flush()[session.tree().node(n).extent()])
        .collect()
}

const SHAPE: &str = "- - \n  quoted text\n";

#[test]
fn a_text_edit_that_makes_a_failing_shape_locks_it() {
    for flavor in Flavor::ALL {
        let source = "Before.\n\nChange me.\n\nAfter.\n";
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let id = paragraph(&session, "Change");
        assert!(still_fails(&source.replace("Change me.\n", SHAPE), flavor));
        session.replace(id, SHAPE).unwrap();
        assert_eq!(session.flush(), source.replace("Change me.\n", SHAPE));
        holds(&session, &[SHAPE]);
        assert_eq!(session.node(id), None);
        let _ = paragraph(&session, "After");
    }
}

#[test]
fn editing_a_locks_raw_text_unlocks_it_once_it_reads() {
    for flavor in Flavor::ALL {
        let source = format!("Before.\n\n{SHAPE}\nAfter.\n");
        let mut session = open(&source, flavor);
        let lock = the_lock(&session);
        session.replace(lock, "- - \n  edited\n").unwrap();
        holds(&session, &["- - \n  edited\n"]);
        assert_eq!(session.text(lock), Ok("- - \n  edited\n"));
        session.replace(lock, "- > quoted text\n").unwrap();
        assert_eq!(session.flush(), source.replace(SHAPE, "- > quoted text\n"));
        holds(&session, &[]);
    }
}

/// Wrapping the quote `>       q` (code with two spaces of its own in a quote)
/// in a list item would spell `- >       q`, which the parser can't read in
/// CommonMark and GFM (indented code in a quote on a marker line). The write
/// is refused and nothing locks.
#[test]
fn a_write_whose_only_spellings_fail_is_refused() {
    for flavor in [CommonMark, Gfm] {
        let source = "Before.\n\n>       q\n\nAfter.\n";
        assert!(!still_fails(source, flavor));
        assert!(still_fails("Before.\n\n- >       q\n\nAfter.\n", flavor));
        for tail in ["", "\n>       other\n\nEnd.\n"] {
            let source = format!("{source}{tail}");
            let mut session = Session::open(Panache::new(flavor), source.clone());
            let quote = find(&session, |k| *k == Kind::BlockQuote, ">       q");
            let before = session.tree().clone();
            let got = session.enclose(&[quote], Enclose::Item);
            assert!(
                matches!(got, Err(WriteError::Inexpressible(_))),
                "{flavor:?}: {got:?}"
            );
            assert_eq!(session.flush(), source);
            assert_eq!(session.tree(), &before);
        }
    }
}

#[test]
fn a_lock_moves_under_another_heading_and_not_into_a_list_or_quote() {
    for flavor in Flavor::ALL {
        let source = format!(
            "# One\n\nalpha\n\n{SHAPE}\nbeta\n\n# Two\n\n> quoted\n\nmid\n\n- item\n\nend\n"
        );
        let mut session = open(&source, flavor);
        let lock = the_lock(&session);
        for kind in [
            (|k: &Kind| *k == Kind::BlockQuote) as fn(&Kind) -> bool,
            |k| *k == Kind::BulletList,
            |k| *k == Kind::ListItem,
        ] {
            let into = find(&session, kind, "");
            for index in [0, 1] {
                assert_eq!(
                    session.move_block(lock, into, index),
                    Err(WriteError::Locked(lock))
                );
            }
        }
        assert_eq!(session.flush(), source);
        let two = section(&session, "# Two");
        // Next to the list, the lock, which begins like a list item, would
        // have to take the list in.
        assert!(matches!(
            session.move_block(lock, two, 3),
            Err(WriteError::Inexpressible(_))
        ));
        assert_eq!(session.flush(), source);
        session.move_block(lock, two, 2).unwrap();
        assert_eq!(
            session.flush(),
            format!(
                "# One\n\nalpha\n\nbeta\n\n# Two\n\n> quoted\n\n{SHAPE}\nmid\n\n- item\n\nend\n"
            )
        );
        holds(&session, &[SHAPE]);
        assert_eq!(session.text(lock), Ok(SHAPE));
    }
}

#[test]
fn a_section_carries_its_lock_wherever_it_goes() {
    for flavor in Flavor::ALL {
        for ending in ["\n", "\r\n"] {
            let source =
                format!("# One\n\nalpha\n\n{SHAPE}\n# Two\n\nbeta\n").replace('\n', ending);
            let bytes = SHAPE.replace('\n', ending);
            let mut session = open(&source, flavor);
            let (one, two) = (section(&session, "# One"), section(&session, "# Two"));
            let root = document(&session);
            session.move_block(one, root, 1).unwrap();
            holds(&session, &[&bytes]);
            assert!(
                session.flush().starts_with("# Two"),
                "{:?}",
                session.flush()
            );
            session.move_block(one, two, 2).unwrap();
            holds(&session, &[&bytes]);
            assert!(session.flush().contains("## One"), "{:?}", session.flush());
            session.section_out(one).unwrap();
            holds(&session, &[&bytes]);
            session.section_in(one).unwrap();
            holds(&session, &[&bytes]);
            session.delete(one).unwrap();
            holds(&session, &[]);
            assert!(!session.flush().contains("quoted"), "{:?}", session.flush());
        }
    }
}

/// Removing the heading of the section that holds a lock, by turning it into
/// a paragraph or by dissolving the section, moves the lock to the section
/// before and leaves its bytes.
#[test]
fn a_lock_changes_section_when_the_heading_above_it_goes() {
    let source = format!("# One\n\nalpha\n\n{SHAPE}\nbeta\n\n# Two\n\nlast\n");
    type Write = fn(&mut Md, Id);
    let writes: [(Write, &str); 2] = [
        (
            |s, one| {
                s.retype(one, Retype::Paragraph).unwrap();
            },
            "One\n\nalpha",
        ),
        (|s, one| s.dissolve(one).unwrap(), "alpha"),
    ];
    for flavor in Flavor::ALL {
        for (write, start) in writes {
            let mut session = open(&source, flavor);
            let (one, lock) = (section(&session, "# One"), the_lock(&session));
            write(&mut session, one);
            holds(&session, &[SHAPE]);
            assert_eq!(session.text(lock), Ok(SHAPE));
            assert!(session.flush().starts_with(start), "{:?}", session.flush());
        }
    }
}

#[test]
fn the_reported_file_gives_up_its_last_open_block() {
    let source = "- - \n  quoted text\n\nafter\n\n\n\n\n\n\n\n\n\n\n\n";
    for flavor in Flavor::ALL {
        let mut session = open(source, flavor);
        let id = paragraph(&session, "after");
        session.delete(id).unwrap();
        // The blank lines after the deleted last block stay, as ever.
        assert_eq!(session.flush(), source.replacen("\nafter\n", "", 1));
        holds(&session, &[SHAPE]);
        // The lock is the only block now, and it can be deleted too.
        session.delete(the_lock(&session)).unwrap();
        assert!(session.flush().trim().is_empty(), "{:?}", session.flush());
    }
}

/// A blank line on the far side of the lock stays outside it, so it is no
/// obstacle to deleting the last open block.
#[test]
fn a_blank_line_beyond_a_lock_does_not_stop_a_delete() {
    for flavor in Flavor::ALL {
        for (before, after) in [
            (format!("after\n\n{SHAPE}\n"), format!("{SHAPE}\n")),
            (format!("\n{SHAPE}\nafter\n"), format!("\n{SHAPE}")),
        ] {
            let mut session = open(&before, flavor);
            let lock = the_lock(&session);
            session.delete(paragraph(&session, "after")).unwrap();
            assert_eq!(session.flush(), after, "{flavor:?}");
            holds(&session, &[SHAPE]);
            assert_eq!(session.text(lock), Ok(SHAPE));
        }
    }
}

/// Every public write on a session, each beside a real lock, with the lock's
/// bytes unchanged afterwards. (Writes on and into a lock are the core's
/// tests and the ones above.)
#[test]
fn every_public_write_works_beside_a_lock() {
    const SOURCE: &str = "# One\n\nalpha beta\n\ngamma\n\n- - \n  quoted text\n\ndelta\n\n\
                          - x\n- y\n\n> held\n\n## Sub\n\nsubtext\n\n# Two\n\nlast\n";
    type Write = fn(&mut Md);
    let writes: [(&str, Write); 17] = [
        ("replace", |s| {
            s.replace(paragraph(s, "delta"), "changed\n").unwrap();
        }),
        ("delete", |s| s.delete(paragraph(s, "gamma")).unwrap()),
        ("insert_source", |s| {
            s.insert_source(section(s, "# One"), 3, "new").unwrap();
        }),
        ("insert_node", |s| {
            let one = section(s, "# One");
            s.insert_node(one, 3, &Spec::paragraph("new"), &omega_md::CommonMark)
                .unwrap();
        }),
        ("insert_section", |s| {
            let root = document(s);
            s.insert_section(root, 2, "Three").unwrap();
        }),
        ("move_block", |s| {
            let (gamma, two) = (paragraph(s, "gamma"), section(s, "# Two"));
            s.move_block(gamma, two, 1).unwrap();
        }),
        ("nest_item", |s| {
            let y = find(s, |k| *k == Kind::ListItem, "- y");
            s.nest_item(y).unwrap();
        }),
        ("unnest_item", |s| {
            let y = find(s, |k| *k == Kind::ListItem, "- y");
            s.nest_item(y).unwrap();
            let nested = s.flush().to_owned();
            s.unnest_item(y).unwrap();
            assert_ne!(s.flush(), nested);
        }),
        ("dissolve", |s| {
            let quote = find(s, |k| *k == Kind::BlockQuote, "> held");
            s.dissolve(quote).unwrap();
        }),
        ("enclose", |s| {
            let delta = paragraph(s, "delta");
            s.enclose(&[delta], Enclose::Quote).unwrap();
        }),
        ("enclose_section", |s| {
            let last = paragraph(s, "last");
            s.enclose_section(&[last], "Tail").unwrap();
        }),
        ("section_out", |s| {
            s.section_out(section(s, "## Sub")).unwrap();
        }),
        ("section_in", |s| {
            let sub = section(s, "## Sub");
            s.section_out(sub).unwrap();
            let out = s.flush().to_owned();
            s.section_in(sub).unwrap();
            assert_ne!(s.flush(), out);
        }),
        ("shift_heading", |s| {
            // Up past the quote and the list, to stand just after the lock.
            s.shift_heading(section(s, "## Sub"), -2).unwrap();
        }),
        ("retype", |s| {
            s.retype(paragraph(s, "gamma"), Retype::Heading { level: 2 })
                .unwrap();
        }),
        ("split", |s| {
            s.split(paragraph(s, "alpha"), 5).unwrap();
        }),
        ("merge", |s| {
            let (a, b) = (paragraph(s, "alpha"), paragraph(s, "gamma"));
            s.merge(a, b).unwrap();
        }),
    ];
    for flavor in Flavor::ALL {
        for (name, write) in writes {
            let mut session = open(SOURCE, flavor);
            let lock = the_lock(&session);
            write(&mut session);
            // Two of these undo their own setup, and say so themselves.
            if !["unnest_item", "section_in"].contains(&name) {
                assert_ne!(session.flush(), SOURCE, "{name} did nothing");
            }
            assert_eq!(locks_in_source(&session), [SHAPE], "{flavor:?} {name}");
            assert_eq!(session.text(lock), Ok(SHAPE), "{flavor:?} {name}");
            holds(&session, &[SHAPE]);
        }
    }
}

#[test]
fn the_lens_delete_insert_and_move_laws_hold_with_real_locks() {
    let documents = [
        format!("# One\n\nalpha\n\n{SHAPE}\n- x\n- y\n\n> held\n\n# Two\n\nlast\n"),
        "A.\n\n- - \n  q\n\nB.\n\n> - - \n>   pre\n>\n>     # h\n\nC.\n".to_owned(),
        "- - \n  quoted text\n\nafter\n\n\n\n".to_owned(),
    ];
    for flavor in Flavor::ALL {
        let (mut deleted, mut moved, mut inserted) = (0, 0, 0);
        for source in &documents {
            let fresh = || open(source, flavor);
            let nodes = fresh().tree().preorder().len();
            let nth = |s: &Md, n: usize| s.id(s.tree().preorder()[n]);
            let kind = |n: usize| {
                let s = fresh();
                s.tree().node(s.tree().preorder()[n]).kind.clone()
            };
            let is_lock = |n: usize| matches!(kind(n), Kind::Locked { .. });
            laws::get_put(&mut fresh()).unwrap_or_else(|e| panic!("{source:?}: {e}"));
            for n in 0..nodes {
                for new in ["new\n", SHAPE, ""] {
                    let mut s = fresh();
                    let id = nth(&s, n);
                    laws::put_get(&mut s, id, new).unwrap_or_else(|e| panic!("{source:?}: {e}"));
                }
                let mut s = fresh();
                let id = nth(&s, n);
                let done = laws::delete(&mut s, id).unwrap_or_else(|e| panic!("{source:?}: {e}"));
                deleted += usize::from(done && is_lock(n));
                // Places to put blocks: the nodes that hold them.
                if !matches!(
                    kind(n),
                    Kind::Document
                        | Kind::Section { .. }
                        | Kind::BlockQuote
                        | Kind::BulletList
                        | Kind::ListItem
                        | Kind::Locked { .. }
                ) {
                    continue;
                }
                for index in 0..6 {
                    let mut s = fresh();
                    let parent = nth(&s, n);
                    let done = laws::insert(&mut s, parent, index, "new")
                        .unwrap_or_else(|e| panic!("{source:?}: {e}"));
                    inserted += usize::from(done);
                    for block in 1..nodes {
                        // Inline nodes aren't blocks.
                        if matches!(kind(block), Kind::Text | Kind::Title) {
                            continue;
                        }
                        let mut s = fresh();
                        let (id, parent) = (nth(&s, block), nth(&s, n));
                        let law = if matches!(kind(block), Kind::Section { .. }) {
                            laws::section_place
                        } else if kind(block) == Kind::ListItem || kind(n) == Kind::BulletList {
                            laws::move_convert
                        } else {
                            laws::move_block
                        };
                        let done = law(&mut s, id, parent, index)
                            .unwrap_or_else(|e| panic!("{flavor:?} {source:?}: {e}"));
                        moved += usize::from(done && is_lock(block));
                    }
                }
            }
        }
        assert!(
            deleted >= 3 && moved >= 3 && inserted >= 5,
            "{flavor:?}: deleted {deleted}, moved {moved}, inserted {inserted}"
        );
    }
}

/// The three-line nested list from `261126-lossy-markdown-parses`. A debug
/// build used to panic on a text this move tries, where a release build
/// refused it. Run with and without `--release`: both give the results below
/// (`cargo test --release -p omega-md --test locked`). CommonMark and GFM
/// refuse the move. Pandoc's reading allows it, and leaves the child's item
/// empty.
#[test]
fn the_nested_list_move_behaves_the_same_in_debug_and_release_builds() {
    let source = concat!(
        "- **Inline carrier:** a link to `omega:FORMAT:KIND` whose text is the raw\n",
        "  text escaped as Markdown, e.g. ``[:ref:`x`](omega:rst:INTERPRETED_TEXT)``.\n",
        "  - Unlike an inline HTML comment, it's safe at the start of a line (a comment\n",
    );
    for flavor in Flavor::ALL {
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        assert!(lock_nodes(session.tree()).is_empty(), "the input reads");
        let nodes = session.tree().preorder();
        let of = |wanted: Kind| {
            let tree = session.tree();
            nodes
                .iter()
                .copied()
                .filter(move |&n| tree.node(n).kind == wanted)
        };
        let child = session.id(of(Kind::Paragraph).next_back().unwrap());
        let outer = session.id(of(Kind::BulletList).next().unwrap());
        let before = session.tree().clone();
        let got = session.move_block(child, outer, 0);
        if flavor == Pandoc {
            assert_eq!(got, Ok(()));
            let (first, third) = source.split_at(source.find("  - Unlike").unwrap());
            let moved = format!("- {}{first}  - ", &third["  - ".len()..]);
            assert_eq!(session.flush(), moved);
        } else {
            assert_eq!(got, Err(WriteError::Inexpressible(child)), "{flavor:?}");
            assert_eq!(session.flush(), source);
            assert_eq!(session.tree(), &before);
        }
    }
}

/// Measurements for `tasks/closed/261126-locked-blocks.md`, not a check of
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
        "- - \n  q\n\n",
        "- - \n  quoted text\n\n",
        "- - \n  p\n    > q\n\n",
        "> - - \n>   pre\n>\n>     # h\n\n",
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

/// README, "Cause codes", over the real failing inputs: what the code and the
/// position are is the parser's present behavior, which these record.
#[test]
fn a_real_failing_shape_has_a_cause_and_a_position_inside_its_lock() {
    for &(shape, flavors) in FAILING {
        for &flavor in flavors {
            let source = format!("# Head\n\nBefore.\n\n{shape}\nAfter.\n\n## Next\n\nLast.\n");
            let session = Session::open(Panache::new(flavor), source.clone());
            let causes = session.lock_causes();
            assert_eq!(causes.len(), 1, "{flavor:?} {shape:?}");
            let (id, found) = causes[0];
            assert_eq!(
                found.cause.code(),
                "lock-print-back",
                "{flavor:?} {shape:?}"
            );
            let from = source.find(shape).unwrap();
            let at = found.mismatch.expect("a position");
            assert!(
                (from..=from + session.text(id).unwrap().len()).contains(&at),
                "{flavor:?} {shape:?}: {at}"
            );
        }
    }
    let session = Session::open(Panache::new(Pandoc), PANICS.to_owned());
    let causes = session.lock_causes();
    assert_eq!(causes.len(), 1);
    assert_eq!(causes[0].1.cause.code(), "lock-parser-panic");
    assert_eq!(causes[0].1.mismatch, None);
}
