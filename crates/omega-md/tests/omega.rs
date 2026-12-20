//! Markdown through Ω (stage 0), on the real corpus and the project's own
//! documents: law L2 through a session, the tree's shape, and structured
//! writes.

use std::path::{Path, PathBuf};

use omega_core::{Embed, Id, Kind, Session, Spec};
use omega_md::{Flavor, Panache};
use omega_roundtrip::{ALL, Format, discover};
use proptest::prelude::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every Markdown document the harness knows, with its text.
/// Documents (or, ending in `/`, directories) a law does not yet hold on, with
/// the reason. A law that names a
/// document here is checked on every other one; the gap is recorded in
/// `tasks/open/261108-harvest-conversation-examples.md` (Findings).
const EXEMPT: &[(&str, &str, &str)] = &[(
    "section_moves",
    "corpus/md/harvested/",
    "heading levels: a section moved to the document root takes level 1, and these documents start at ### or ##",
)];

/// [`documents`] without those a law is exempt on.
fn documents_for(law: &str) -> Vec<(PathBuf, String)> {
    documents()
        .into_iter()
        .filter(|(path, _)| {
            let name = path.to_string_lossy().replace('\\', "/");
            !EXEMPT.iter().any(|(l, p, _)| {
                *l == law && (*p == name || (p.ends_with('/') && name.starts_with(p)))
            })
        })
        .collect()
}

fn documents() -> Vec<(PathBuf, String)> {
    let docs = discover(&root(), ALL).unwrap();
    let out: Vec<_> = docs
        .into_iter()
        .filter(|d| d.format == Format::Markdown)
        .map(|d| {
            let text = std::fs::read_to_string(root().join(&d.path)).unwrap();
            (d.path, text)
        })
        .collect();
    assert!(out.len() >= 30, "only {} Markdown documents", out.len());
    out
}

#[test]
fn every_document_flushes_unchanged_and_is_well_formed() {
    for flavor in Flavor::ALL {
        for (path, text) in documents() {
            let session = Session::open(Panache::new(flavor), text.clone());
            // Reading depends on the text alone: a second reading is the same
            // tree. `replace` relies on it when the text is unchanged.
            assert_eq!(
                session.tree(),
                &Panache::new(flavor).embed(&text),
                "{} ({}): two readings differ",
                path.display(),
                flavor.name()
            );
            assert_eq!(
                session.flush(),
                text,
                "{} ({})",
                path.display(),
                flavor.name()
            );
            if let Err(e) = session.tree().check(text.len()) {
                panic!("{} ({}): {e}", path.display(), flavor.name());
            }
        }
    }
}

#[test]
fn self_assignment_of_every_node_is_a_no_op() {
    for (path, text) in documents() {
        let mut session = Session::open(Panache::default(), text);
        omega_core::laws::get_put(&mut session)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
}

/// The first node of `kind` in preorder.
fn first(session: &Session<Panache>, kind: &Kind) -> Id {
    let node = session
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| &session.tree().node(n).kind == kind)
        .expect("a node of that kind");
    session.id(node)
}

#[test]
fn a_write_changes_only_its_node() {
    let text = "# Title\n\nFirst *paragraph*.\n\n- item\n\nLast paragraph.\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let paragraph = first(&session, &Kind::Paragraph);
    let others: Vec<(Id, String)> = session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .filter(|&id| id != paragraph && session.text(id).is_ok())
        .map(|id| (id, session.text(id).unwrap().to_owned()))
        .collect();

    // A block's span includes its line ending, so the new text does too.
    session
        .replace(paragraph, "A **new** first paragraph.\n")
        .unwrap();

    assert_eq!(
        session.flush(),
        "# Title\n\nA **new** first paragraph.\n\n- item\n\nLast paragraph.\n"
    );
    // Nodes outside the change keep their IDs and their text; containers
    // keep their IDs with grown text; only nodes inside the old paragraph
    // (its text runs and emphasis) may be gone.
    for (id, old) in others {
        let Some(_) = session.node(id) else {
            assert!(
                "First *paragraph*.\n".contains(&old),
                "{old:?} disappeared but wasn't inside the replaced paragraph"
            );
            continue;
        };
        let now = session.text(id).unwrap();
        assert!(
            now == old || now.contains("A **new** first paragraph."),
            "{old:?} became {now:?}"
        );
    }
    assert!(session.text(first(&session, &Kind::Strong)).unwrap() == "**new**");
    assert_eq!(
        session.tree().outline(),
        Panache::default().embed(session.flush()).outline()
    );
}

#[test]
fn a_write_can_change_how_its_neighbour_parses() {
    // Turning a paragraph into a setext underline's text makes the next
    // line... a heading: the whole document is re-embedded, so the tree
    // follows.
    let text = "Intro\n\nplain\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let paragraph = session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .find(|&id| session.text(id).is_ok_and(|t| t == "plain\n"))
        .unwrap();
    assert_eq!(session.text(paragraph).unwrap(), "plain\n");
    session.replace(paragraph, "plain\n=====\n").unwrap();
    assert_eq!(session.flush(), "Intro\n\nplain\n=====\n");
    assert!(
        session
            .tree()
            .preorder()
            .into_iter()
            .any(|n| session.tree().node(n).kind == Kind::Section { level: 1 })
    );
    assert_eq!(
        session.node(paragraph),
        None,
        "the paragraph became a title"
    );
}

/// Whether Panache's own CST is lossless for `source` in `flavor`. A
/// debug build of `panache-parser` panics on some byte-reordering inputs (its
/// own `debug_assert!`); a release build returns a tree whose text differs.
fn panache_lossless(source: &str, flavor: Flavor) -> bool {
    std::panic::catch_unwind(|| omega_md::parse(source, flavor).to_string() == source)
        .unwrap_or(false)
}

/// A fence in a block quote in a list item (and in the other nestings the same
/// opener got wrong) prints back, in every flavor, with either line ending.
/// (Panache 0.35.0 repeated the item's indent, or the quote's `>`, in front of
/// the opening fence, which shifted every later range:
/// `tasks/closed/261126-fence-in-quoted-list-item.md`.)
#[test]
fn a_fence_in_a_quote_in_a_list_item_prints_back() {
    let sources = [
        "- a\n  > ```\n",
        "2. item\n   > quote\n   >\n   > ```\n   > x\n   > ```\n\nafter\n",
        // Pandoc reads a quote here only after a blank line.
        "2. item\n\n   > ```\n   > x\n   > ```\n\nafter\n",
        "- item\n  > ~~~ sh\n  > x\n  > ~~~\n\nafter\n",
        "- item\n  > ``` math\n  > x\n  > ```\n\nafter\n",
        "- item\n  > ```\n  > unclosed\n\nafter\n",
        "- item\n  > ```\n  > ```\n\nafter\n",
        "- item\n  > > ```\n  > > x\n  > > ```\n\nafter\n",
        "- item\n  > - b\n  >   ```\n  >   x\n  >   ```\n\nafter\n",
        "> - ```\n>   x\n>   ```\n\nafter\n",
        "> - > ```\n>   > x\n>   > ```\n\nafter\n",
    ];
    for source in sources {
        for source in [source.to_owned(), source.replace('\n', "\r\n")] {
            for flavor in Flavor::ALL {
                let cst = omega_md::parse(&source, flavor).to_string();
                assert_eq!(cst, source, "{} {source:?}", flavor.name());
                Panache::new(flavor)
                    .embed(&source)
                    .check(source.len())
                    .unwrap_or_else(|e| panic!("{} {source:?}: {e}", flavor.name()));
            }
        }
    }
}

/// The reading is the CommonMark reference's (cmark-gfm, markdown-it-py), and
/// a write to the fence, or to the paragraph after it, lands there.
#[test]
fn a_fence_in_a_quote_in_a_list_item_reads_and_writes_in_place() {
    let source = "2. item\n   > quote\n   >\n   > ```\n   > x\n   > ```\n\nafter\n";
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let outline: Vec<(usize, Kind)> = session
            .tree()
            .outline()
            .into_iter()
            .filter(|(_, kind, _)| *kind != Kind::Text)
            .map(|(depth, kind, _)| (depth, kind))
            .collect();
        assert_eq!(
            outline,
            [
                (0, Kind::Document),
                (1, Kind::OrderedList),
                (2, Kind::ListItem),
                (3, Kind::Paragraph),
                (3, Kind::BlockQuote),
                (4, Kind::Paragraph),
                (4, Kind::CodeBlock),
                (1, Kind::Paragraph),
            ]
        );
        let code = first(&session, &Kind::CodeBlock);
        let tree = session.tree();
        let node = session.node(code).unwrap();
        assert_eq!(
            tree.node(node).attrs.get("value").map(String::as_str),
            Some("x\n")
        );
        assert_eq!(
            session.text(code).unwrap(),
            "```\n   > x\n   > ```\n",
            "{}",
            flavor.name()
        );
        session.replace(code, "```\n   > y\n   > ```\n").unwrap();
        let after = *session.tree().preorder().last().unwrap();
        let after = session.tree().parent(after).unwrap();
        let after = session.id(after);
        session.replace(after, "later\n").unwrap();
        assert_eq!(
            session.flush(),
            source.replace('x', "y").replace("after", "later")
        );
    }
}

/// A setext underline under a list item's paragraph of two or more lines makes
/// the whole paragraph a heading, and prints back. (Panache emitted the last
/// line as a heading ahead of the buffered ones: a panic in a debug build,
/// reordered bytes in a release build,
/// `tasks/open/261126-lossy-markdown-parses.md`.)
#[test]
fn a_multi_line_setext_heading_in_a_list_item_prints_back() {
    let sources = [
        "- item\n  h\n  ===\n",
        "- item\n  h\n  -\n",
        "1. a\n   b\n   c\n   ---\n   after\n",
        "> - a\n>   b\n>   ===\n",
        "-\n  b\n  ===\n",
        "-\n  b\n  c\n  ===\n",
    ];
    for source in sources {
        for source in [source.to_owned(), source.replace('\n', "\r\n")] {
            for flavor in [Flavor::CommonMark, Flavor::Gfm] {
                let tree = omega_md::parse(&source, flavor);
                assert_eq!(tree.to_string(), source, "{} {source:?}", flavor.name());
                let dump = format!("{tree:#?}");
                assert_eq!(
                    dump.matches("SETEXT_HEADING_UNDERLINE@").count(),
                    // The token sits in a node of the same name.
                    2,
                    "{} {source:?}:\n{dump}",
                    flavor.name()
                );
                Panache::new(flavor)
                    .embed(&source)
                    .check(source.len())
                    .unwrap_or_else(|e| panic!("{} {source:?}: {e}", flavor.name()));
            }
        }
    }
}

/// A list marker on a line without a quote's `>` ends the quote's paragraph
/// and starts the item. (Panache took the line, and the ones after it, as the
/// paragraph's lazy continuation. It printed back, so no check saw it, and
/// deleting the quote deleted those items too,
/// `tasks/open/261126-lossy-markdown-parses.md`.)
#[test]
fn a_list_item_after_a_quote_is_not_a_lazy_continuation() {
    // Each source, and the text of the quote's paragraph.
    let cases = [
        ("> q\n- b\n", "q"),
        ("> q\n2. b\n", "q"),
        ("- a\n  > q\n- b\n", "q"),
        ("1. a\n   > q\n2. b\n", "q"),
        ("- > q\n- b\n", "q"),
        ("- a\n  - b\n    > q\n  - c\n", "q"),
        ("> q\nr\n   * b\n", "q\nr"),
        ("> > q\n> - b\n", "q"),
        // Four columns past what the line reaches, or no space after the
        // marker, is paragraph text as before.
        ("> q\n    - b\n", "q\n- b"),
        ("- a\n  > q\n      - b\n", "q\n- b"),
        ("> q\n-b\n", "q\n-b"),
    ];
    for (source, quoted) in cases {
        for flavor in [Flavor::CommonMark, Flavor::Gfm] {
            let tree = Panache::new(flavor).embed(source);
            tree.check(source.len())
                .unwrap_or_else(|e| panic!("{} {source:?}: {e}", flavor.name()));
            let nodes = tree.preorder();
            let quote = nodes
                .iter()
                .find(|&&n| tree.node(n).kind == Kind::BlockQuote)
                .unwrap_or_else(|| panic!("{} {source:?}: no quote", flavor.name()));
            // The first paragraph inside it, however deeply it is quoted.
            let from = nodes.iter().position(|n| n == quote).unwrap();
            let paragraph = *nodes[from..]
                .iter()
                .find(|&&n| tree.node(n).kind == Kind::Paragraph)
                .unwrap();
            let text: String = tree
                .node(paragraph)
                .children
                .iter()
                .filter_map(|&n| tree.node(n).attrs.get("value").cloned())
                .collect();
            assert_eq!(text, quoted, "{} {source:?}", flavor.name());
        }
    }
}

/// Deleting a quote leaves the list items that follow it.
#[test]
fn deleting_a_quote_keeps_the_list_items_after_it() {
    let source = "1. one\n   > quote\n2. two\n3. three\n";
    let mut session = Session::open(Panache::default(), source.to_owned());
    let quote = session
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| session.tree().node(n).kind == Kind::BlockQuote)
        .unwrap();
    session.delete(session.id(quote)).unwrap();
    assert!(
        session.flush().ends_with("2. two\n3. three\n"),
        "{:?}",
        session.flush()
    );
}

/// A move whose trial text has that shape (a bare `-` left under a two-line
/// paragraph) is refused and changes nothing.
#[test]
fn a_move_that_would_leave_a_setext_underline_is_refused() {
    let source = "- **Inline carrier:** a link whose text is the raw\n  text escaped as Markdown.\n  - Unlike an inline HTML comment, it's safe at the start of a line (a comment\n";
    let mut session = Session::open(Panache::default(), source.to_owned());
    let nodes = session.tree().preorder();
    let kind = |n: &omega_core::NodeId| session.tree().node(*n).kind.clone();
    let child = *nodes.iter().rfind(|n| kind(n) == Kind::Paragraph).unwrap();
    let outer = *nodes.iter().find(|n| kind(n) == Kind::BulletList).unwrap();
    let (child, outer) = (session.id(child), session.id(outer));
    assert!(session.move_block(child, outer, 0).is_err());
    assert_eq!(session.flush(), source);
}

/// An unclosed fence in a list item ends with the item: the next non-blank
/// line that doesn't reach the item's content column is outside it. (Panache
/// stopped only at a closing fence or a lost quote marker, so the code block
/// took in the text and headings after the list. It printed back, so no check
/// saw it, and deleting the block deleted them,
/// `tasks/open/261126-lossy-markdown-parses.md`.)
#[test]
fn an_unclosed_fence_ends_with_its_list_item() {
    // Each source, and the content of its first code block.
    let cases = [
        ("- a\n  ```\n  x\n\nafter\n\n## H\n", "x\n\n"),
        ("- ```\n  x\nafter\n## H\n", "x\n"),
        ("- ```\n  x\n- b\n", "x\n"),
        ("1. a\n\n   ~~~\n   x\ny\n", "x\n"),
        ("- a\n  - ```\n    x\n  y\n\n## H\n", "x\n"),
        ("> - ```\n>   x\n> y\n", "x\n"),
        ("> - ```\n>   x\n>\n> ## H\n", "x\n\n"),
        ("- > - ```\n  >   x\n  > y\n", "x\n"),
        // The fence's own line can leave a nested item: its end is then
        // measured against the item that is still open.
        ("- a\n  - b\n  ```\n  x\ny\n\n## H\n", "x\n"),
        ("- - a\n  ```\n- x\n", ""),
        // On a marker line, every open item counts, not only the innermost.
        ("- > - ```\n>\tx\n", ""),
        // A quote marker left of the content column doesn't reach the item.
        ("- > ```\n  > x\n> y\n", "x\n"),
        ("- ```\r\n  x\r\ny\r\n", "x\n"),
        // A bare fence left of the content column doesn't close the item's
        // fence; it opens another one outside the list.
        ("- ```\n  x\n```\ny\n", "x\n"),
        // Blank lines and indented lines stay in the block.
        ("- ```\n  x\n\n\n   y\n  ```\n", "x\n\n\n y\n"),
        ("> - ```\n>   x\n>\n>   y\n>   ```\n", "x\n\ny\n"),
    ];
    for (source, code) in cases {
        for flavor in [Flavor::CommonMark, Flavor::Gfm] {
            let tree = Panache::new(flavor).embed(source);
            tree.check(source.len())
                .unwrap_or_else(|e| panic!("{} {source:?}: {e}", flavor.name()));
            assert!(panache_lossless(source, flavor), "{source:?}");
            let block = tree
                .preorder()
                .into_iter()
                .find(|&n| tree.node(n).kind == Kind::CodeBlock)
                .unwrap_or_else(|| panic!("{} {source:?}: no code block", flavor.name()));
            assert_eq!(
                tree.node(block).attrs.get("value").map(String::as_str),
                Some(code),
                "{} {source:?}",
                flavor.name()
            );
        }
    }
    // GFM's math fence is read by a second parser function.
    let source = "- ```math\n  x\n\nafter\n\n## H\n";
    let tree = Panache::new(Flavor::Gfm).embed(source);
    tree.check(source.len()).unwrap();
    assert!(
        tree.preorder()
            .into_iter()
            .any(|n| matches!(tree.node(n).kind, Kind::Section { .. })),
        "the heading after the list is inside the math fence"
    );
}

/// Deleting an item's unclosed code block leaves what follows the list.
#[test]
fn deleting_an_unclosed_fence_in_a_list_item_keeps_what_follows() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        let source = "- a\n  ```\n  x\n\nafter\n\n## H\n\nbody\n";
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let block = session
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| session.tree().node(n).kind == Kind::CodeBlock)
            .unwrap();
        session.delete(session.id(block)).unwrap();
        assert!(
            session.flush().ends_with("after\n\n## H\n\nbody\n"),
            "{} {:?}",
            flavor.name(),
            session.flush()
        );
    }
}

/// A `>` line that doesn't reach the content column of a list item ends the
/// item, and the item's quote with it: it starts a quote outside. (Panache
/// counted the markers alone, so the line stayed in the item's quote. It
/// printed back, so no check saw it, and deleting that quote or its list
/// deleted the later text too,
/// `tasks/open/261126-lossy-markdown-parses.md`.)
#[test]
fn a_quote_line_short_of_a_list_item_leaves_its_quote() {
    // Each source, and whether `y` stays inside the list.
    let cases = [
        ("- > ***\n> y\n", false),
        ("- > x\n> y\n", false),
        ("- > x\n>\n> y\n", false),
        ("- > # h\n> y\n", false),
        ("- > - x\n> y\n", false),
        ("- > x\n > y\n", false),
        ("- > ```\n  > x\n> y\n", false),
        ("- a\n  > q\n> y\n", false),
        ("1. a\n\n   > q\n > y\n", false),
        ("-    > q\n  > y\n", false),
        ("> - > x\n> > y\n", false),
        ("- > x\r\n> y\r\n", false),
        // The inner item ends; the line still reaches the outer one.
        ("- a\n  - > x\n  > y\n", true),
        // The marker reaches the content column, or the line has none.
        ("- > x\n  > y\n", true),
        ("- > x\ny\n", true),
        ("> - > x\n>   > y\n", true),
        // Four columns past what the line reaches is paragraph text.
        ("> - > x\n>     > y\n", true),
        // So is one four or more columns past where an outer quote's marker
        // may stand: the line is lazy, as cmark-gfm reads it (markdown-it
        // starts a quote after the list here).
        ("> - > x\n    > > y\n", true),
    ];
    for (source, inside) in cases {
        for flavor in [Flavor::CommonMark, Flavor::Gfm] {
            let tree = Panache::new(flavor).embed(source);
            tree.check(source.len())
                .unwrap_or_else(|e| panic!("{} {source:?}: {e}", flavor.name()));
            assert!(panache_lossless(source, flavor), "{source:?}");
            let cst = omega_md::parse(source, flavor);
            let y = source.rfind('y').unwrap();
            let listed = cst
                .descendants()
                .filter(|n| format!("{:?}", n.kind()) == "LIST_ITEM")
                .any(|n| n.text_range().contains(u32::try_from(y).unwrap().into()));
            assert_eq!(listed, inside, "{} {source:?}\n{cst:#?}", flavor.name());
        }
    }
}

/// Deleting an item's quote leaves the quote that follows the list.
#[test]
fn deleting_a_quote_in_a_list_item_keeps_the_quote_after_the_list() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        let source = "- item\n  > q\n> r\n";
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let quote = session
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| session.tree().node(n).kind == Kind::BlockQuote)
            .unwrap();
        session.delete(session.id(quote)).unwrap();
        assert_eq!(session.flush(), "- item\n> r\n", "{}", flavor.name());
    }
}

/// The values of a document's code spans, in order.
fn code_span_values(source: &str, flavor: Flavor) -> Vec<String> {
    let tree = Panache::new(flavor).embed(source);
    tree.check(source.len())
        .unwrap_or_else(|e| panic!("{} {source:?}: {e}", flavor.name()));
    tree.preorder()
        .into_iter()
        .filter(|&n| tree.node(n).kind == Kind::InlineCode)
        .map(|n| tree.node(n).attrs["value"].clone())
        .collect()
}

/// A code span wrapped over lines means what CommonMark reads: each line
/// after the first without its container prefix and its leading spaces and
/// tabs (a paragraph's lines are read without them), and each line ending a
/// space. Spaces before a line ending are content. The values agree with
/// `pandoc -f commonmark` on each case
/// (`tasks/closed/261217-code-span-line-break.md`).
#[test]
fn a_wrapped_code_span_reads_its_line_breaks_as_spaces() {
    let cases: &[(&str, &[&str])] = &[
        ("a `p\nq` b\n", &["p q"]),
        ("a `p  \n   q` b\n", &["p   q"]),
        ("a `p\n        q` b\n", &["p q"]),
        ("a `p\n\t q` b\n", &["p q"]),
        ("- a `p\n  q` b\n", &["p q"]),
        ("- a `p\n     q` b\n", &["p q"]),
        ("> a `p\n> q` b\n", &["p q"]),
        ("> a `p\nq` lazy\n", &["p q"]),
        ("> - a `p\n>   q` b\n", &["p q"]),
        // The padding is taken off after the line endings are spaces.
        ("- a ` p\n  q `\n", &["p q"]),
        ("`\nfoo\n`\n", &["foo"]),
        ("``\nfoo\nbar  \nbaz\n``\n", &["foo bar   baz"]),
    ];
    for flavor in [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc] {
        for (source, expected) in cases {
            assert_eq!(
                code_span_values(source, flavor),
                *expected,
                "{} {source:?}",
                flavor.name()
            );
            let crlf = source.replace('\n', "\r\n");
            assert_eq!(
                code_span_values(&crlf, flavor),
                *expected,
                "{} {crlf:?}",
                flavor.name()
            );
        }
    }
}

/// The values of a document's code blocks, in order.
fn code_values(source: &str, flavor: Flavor) -> Vec<String> {
    let tree = Panache::new(flavor).embed(source);
    tree.check(source.len())
        .unwrap_or_else(|e| panic!("{} {source:?}: {e}", flavor.name()));
    tree.preorder()
        .into_iter()
        .filter(|&n| tree.node(n).kind == Kind::CodeBlock)
        .map(|n| tree.node(n).attrs["value"].clone())
        .collect()
}

/// Indented code that starts on a list marker's line is one block with the
/// indented lines after it, as cmark-gfm and markdown-it read it. (Panache
/// ended the first block with the marker's line and opened a second one, so a
/// delete of one half could respell the other,
/// `tasks/open/261126-lossy-markdown-parses.md`.)
#[test]
fn indented_code_on_a_marker_line_is_one_block() {
    let cases: &[(&str, &[&str])] = &[
        ("-     x\n      y\n", &["x\ny\n"]),
        ("-     x\n\n      y\n", &["x\n\ny\n"]),
        ("-     x\n      y\n\n      z\nafter\n", &["x\ny\n\nz\n"]),
        ("-     x\n      \n      y\n", &["x\n\ny\n"]),
        ("-     x\n          \n      y\n", &["x\n    \ny\n"]),
        ("-      x\n       y\n", &[" x\n y\n"]),
        ("-     x\n       y\n", &["x\n y\n"]),
        ("1.     x\n       y\n", &["x\ny\n"]),
        ("10.     x\n        y\n", &["x\ny\n"]),
        ("  -     x\n        y\n", &["x\ny\n"]),
        ("- a\n-     x\n      y\n- b\n", &["x\ny\n"]),
        ("- -     x\n        y\n", &["x\ny\n"]),
        ("- a\n\n  -     x\n        y\n", &["x\ny\n"]),
        ("> -     x\n>       y\n", &["x\ny\n"]),
        ("> -     x\n>\n>       y\n", &["x\n\ny\n"]),
        ("- > -     x\n  >       y\n", &["x\ny\n"]),
        ("-     x\r\n      y\r\n", &["x\ny\n"]),
        ("-     x\n      y", &["x\ny\n"]),
        ("-\t\tx\n\t\ty\n", &["  x\n  y\n"]),
        ("-\t\tx\n      y\n", &["  x\ny\n"]),
        ("-     > x\n      - y\n", &["> x\n- y\n"]),
        ("-     ```\n      y\n", &["```\ny\n"]),
        // What ends the block.
        ("-     x\n- b\n", &["x\n"]),
        ("-     x\n     y\n", &["x\n"]),
        ("-     x\n\n  y\n", &["x\n"]),
        ("-     x\ny\n", &["x\n"]),
        // A blank line without the quote's marker ends the quote.
        ("> -     x\n\n>       y\n", &["x\n", "  y\n"]),
        // A line that reaches the inner item's columns but not the quote
        // inside the outer item.
        ("- > -     x\n>       y\n", &["x\n", "  y\n"]),
    ];
    for (source, values) in cases {
        for flavor in [Flavor::CommonMark, Flavor::Gfm] {
            assert!(panache_lossless(source, flavor), "{source:?}");
            assert_eq!(
                code_values(source, flavor),
                *values,
                "{} {source:?}",
                flavor.name()
            );
        }
    }
}

/// Indented code loses the columns of the containers around it and four more.
/// A tab that crosses that column leaves spaces for the rest of its width.
/// (Four columns were stripped whatever held the block, so indented code in a
/// list item kept the item's indentation in its value.)
#[test]
fn indented_code_loses_its_containers_columns() {
    // What pandoc-markdown and CommonMark agree on.
    let shared = [
        ("- a\n\n      y\n      z\n", "y\nz\n"),
        ("1. a\n\n       y\n", "y\n"),
        ("- - a\n\n        y\n", "y\n"),
        ("- a\n\n  - b\n\n        y\n", "y\n"),
        ("- a\n\n       y\n", " y\n"),
        ("- a\n\n\t\ty\n", "  y\n"),
        ("- a\n\n\t  y\n", "y\n"),
        ("- a\n\n      y\n\n\n      z\n", "y\n\n\nz\n"),
        ("- a\r\n\r\n      y\r\n      z\r\n", "y\nz\n"),
        ("> - a\n>\n>       y\n", "y\n"),
        ("    y\n\tz\n", "y\nz\n"),
    ];
    let commonmark = [
        ("-\n      y\n      z\n", "y\nz\n"),
        (">     y\n>     z\n", "y\nz\n"),
        (">\t\ty\n", "  y\n"),
        ("> \t\ty\n", "  y\n"),
        ("- a\n\n      y\n          \n      z\n", "y\n    \nz\n"),
    ];
    for flavor in [Flavor::CommonMark, Flavor::Gfm, Flavor::Pandoc] {
        for (source, value) in shared {
            assert_eq!(
                code_values(source, flavor),
                [value],
                "{} {source:?}",
                flavor.name()
            );
        }
    }
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        for (source, value) in commonmark {
            assert_eq!(
                code_values(source, flavor),
                [value],
                "{} {source:?}",
                flavor.name()
            );
        }
    }
}

/// Code on a marker's line is measured from that marker. (Panache nests lists
/// that aren't there on some earlier lines, `10)       - n` among them, so
/// adding up the items around a block can take columns off its code.)
#[test]
fn marker_line_code_is_measured_from_its_own_marker() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        for (source, value) in [
            ("> 10)       - n\n> -       :::\n", "  :::\n"),
            ("p\n\n>1. # h\n>       - m\n>-       [ ] t\n", "  [ ] t\n"),
        ] {
            assert_eq!(
                code_values(source, flavor).last().map(String::as_str),
                Some(value),
                "{} {source:?}",
                flavor.name()
            );
        }
    }
}

/// The rST view's literal block holds the code, without the list item's
/// indentation.
#[test]
fn the_rst_view_shows_marker_line_code_as_one_literal_block() {
    let source = "-     x\n      y\n";
    let session = Session::open(Panache::default(), source.to_owned());
    let view = session.view(&omega_rst::RstProjector);
    assert_eq!(view.matches("::").count(), 1, "{view:?}");
    assert_eq!(view, "- ::\n\n      x\n      y\n");
}

/// No write respells a line of the block it didn't select: the block is the
/// only child of its item, so it can't be deleted alone, and deleting what
/// follows it in the item leaves both its lines as written. (Deleting the
/// first half of the split block saved `-       y`, giving `y` two spaces.)
#[test]
fn deleting_around_indented_code_on_a_marker_line_keeps_its_lines() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        let source = "-     x\n      y\n";
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let code = first(&session, &Kind::CodeBlock);
        assert!(session.delete(code).is_err(), "{:?}", session.flush());
        assert_eq!(session.flush(), source, "{}", flavor.name());

        let source = "-     x\n      y\n\n  p\n- b\n";
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let paragraph = first(&session, &Kind::Paragraph);
        session.delete(paragraph).unwrap();
        assert_eq!(session.flush(), "-     x\n      y\n- b\n");
        assert_eq!(code_values(session.flush(), flavor), ["x\ny\n"]);
    }
}

/// Replacing the block's text takes both lines, as they are written in the
/// item.
#[test]
fn replacing_indented_code_on_a_marker_line_takes_the_whole_block() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        let source = "-     x\n      y\n\n  p\n";
        let mut session = Session::open(Panache::new(flavor), source.to_owned());
        let code = first(&session, &Kind::CodeBlock);
        assert_eq!(session.text(code).unwrap(), "    x\n      y\n");
        session.replace(code, "    z\n      w\n      v\n").unwrap();
        assert_eq!(session.flush(), "-     z\n      w\n      v\n\n  p\n");
        assert_eq!(code_values(session.flush(), flavor), ["z\nw\nv\n"]);
    }
}

/// A block moved into an item whose marker line holds indented code is
/// written one column past the marker, the item's content column. (The
/// session took every space after the marker for the item's indent, so it
/// wrote the block six columns in, where CommonMark reads indented code. A
/// move of a list with code of its own was refused while code values kept the
/// containers' indentation, and was accepted once they didn't.)
#[test]
fn a_move_into_an_item_with_marker_line_code_is_indented_to_the_item() {
    let cases = [
        (
            "+ b\n\n      c\n-     x\n\n  a\n",
            "-     x\n\n  a\n\n  + b\n\n        c\n",
        ),
        ("+ b\n-     x\n  a\n", "-     x\n  a\n\n  + b\n"),
    ];
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        for (source, moved) in cases {
            let mut session = Session::open(Panache::new(flavor), source.to_owned());
            let nodes = session.tree().preorder();
            let of = |kind: Kind| {
                nodes
                    .iter()
                    .copied()
                    .filter(|&n| session.tree().node(n).kind == kind)
                    .collect::<Vec<_>>()
            };
            let list = session.id(of(Kind::BulletList)[0]);
            let item = *of(Kind::ListItem).last().unwrap();
            let end = session.tree().node(item).children.len();
            let item = session.id(item);
            session.move_block(list, item, end).unwrap();
            assert_eq!(session.flush(), moved, "{} {source:?}", flavor.name());
        }
    }
}

/// A heading or thematic break four or more columns in, after a block in a
/// quoted list item, keeps its line's quote marker. (The line was buffered
/// as the item's text, and the heading or break was built from the text
/// alone, so the tree didn't print back.)
#[test]
fn a_break_after_a_block_in_a_quoted_item_prints_back() {
    for source in [
        "> - ```\n>   ```\n>     ***\n",
        "> - ```\n>   ```\n>      # g\n",
        "> -     x\n>      ***\n",
        "> > - ```\n> >   ```\n> >     ***\n",
    ] {
        for flavor in [Flavor::CommonMark, Flavor::Gfm] {
            assert!(
                panache_lossless(source, flavor),
                "{} {source:?}",
                flavor.name()
            );
        }
    }
}

// Regression tests for Panache bugs fixed in the local fork
// (`tasks/open/261013-panache-local-fixes.md`). Each was pinned as a known
// deviation while `omega-md` built on upstream Panache.

/// Kinds of the CommonMark CST's nodes, in preorder.
fn kinds(source: &str) -> Vec<String> {
    omega_md::parse(source, Flavor::CommonMark)
        .descendants()
        .map(|n| format!("{:?}", n.kind()))
        .collect()
}

/// An empty list item ends before a line that doesn't reach its content
/// column, so `]` and its underline are a setext heading. (Upstream:
/// `]` joined the item and the CST reordered bytes.)
#[test]
fn setext_after_an_empty_list_item_is_lossless() {
    let source = "*\n]\n -\n";
    for flavor in Flavor::ALL {
        assert!(panache_lossless(source, flavor), "{flavor:?}");
    }
    let kinds = kinds(source);
    assert!(kinds.contains(&"HEADING".to_owned()), "{kinds:?}");
}

/// An email autolink whose domain has a one-character label is an
/// autolink. (Upstream: a panic slicing the label.)
#[test]
fn one_character_email_labels_are_autolinks() {
    for source in ["<a@b.co>\n", "x <a@b> y\n", "<ab@c.de>\n"] {
        for flavor in Flavor::ALL {
            assert!(panache_lossless(source, flavor), "{source:?} {flavor:?}");
        }
        assert!(
            kinds(source).contains(&"AUTO_LINK".to_owned()),
            "{source:?}"
        );
    }
}

/// An HTML block can start on a list marker's line. (Upstream: inline HTML
/// in a paragraph.)
#[test]
fn html_block_on_a_list_marker_line() {
    let kinds = kinds("- <!-- c -->\n");
    assert!(kinds.contains(&"HTML_BLOCK".to_owned()), "{kinds:?}");
    assert!(!kinds.contains(&"INLINE_HTML".to_owned()), "{kinds:?}");
}

/// An HTML block in a list item nested two levels deep is an HTML block.
/// (Upstream: inline HTML in a paragraph.)
#[test]
fn html_block_in_a_nested_list_item() {
    let nested = kinds("- a\n\n  - b\n\n    <!-- c\n    -->\n");
    assert!(nested.contains(&"HTML_BLOCK".to_owned()), "{nested:?}");
    assert!(!nested.contains(&"INLINE_HTML".to_owned()), "{nested:?}");
}

/// Three levels deep, a list at an item's content column after the item's
/// second block nests in the item. (Upstream: it became the item's
/// sibling.)
#[test]
fn third_level_list_after_a_second_block_nests() {
    use omega_core::Embed;
    let source = "1. a\n\n   1. b\n\n      1. c\n\n         x\n\n         1. d\n";
    let tree = Panache::default().embed(source);
    let count = |kind: Kind| {
        tree.preorder()
            .into_iter()
            .filter(|&n| tree.node(n).kind == kind)
            .count()
    };
    // a > b > c > d: four lists, four items.
    assert_eq!(
        (count(Kind::OrderedList), count(Kind::ListItem)),
        (4, 4),
        "{:?}",
        tree.outline()
    );
}

/// A list item that starts with a blank line keeps the blocks after its
/// first HTML block. (Upstream: they fell out of the list.)
#[test]
fn item_starting_blank_keeps_later_blocks() {
    use omega_core::Embed;
    let source = "-\n  <!-- c\n  -->\n\n  second\n- y\n";
    let tree = Panache::default().embed(source);
    let top: Vec<Kind> = tree
        .node(tree.root())
        .children
        .iter()
        .map(|&c| tree.node(c).kind.clone())
        .collect();
    assert_eq!(top, vec![Kind::BulletList], "{:?}", tree.outline());
}

proptest! {
    /// Any text embeds into a well-formed tree and flushes unchanged, in
    /// every flavor.
    #[test]
    /// Inputs Panache itself doesn't keep lossless are skipped: this property
    /// is about Ω's layer, and the upstream deviations are pinned separately.
    fn any_text_is_well_formed(source in "[ \\n#*_`>\\-+=1.a\\[\\]()<>!|:]{0,80}") {
        for flavor in Flavor::ALL {
            if !panache_lossless(&source, flavor) {
                continue;
            }
            let session = Session::open(Panache::new(flavor), source.clone());
            prop_assert_eq!(session.flush(), source.as_str());
            prop_assert_eq!(session.tree().check(source.len()), Ok(()));
        }
    }

    #[test]
    fn arbitrary_strings_are_well_formed(source in any::<String>()) {
        prop_assume!(panache_lossless(&source, Flavor::CommonMark));
        let tree = Panache::default().embed(&source);
        prop_assert_eq!(tree.check(source.len()), Ok(()));
    }
}

/// Projecting a document with the CommonMark projector and reading it back
/// gives the same meaning: decode and projector checked against each other
/// on real documents.
#[test]
fn projection_reads_back_as_the_same_meaning() {
    use omega_core::Project;
    let mut failures = Vec::new();
    let docs = documents();
    for (path, text) in &docs {
        let embedder = Panache::default();
        let tree = embedder.embed(text);
        let projected = omega_md::CommonMark.project(&tree, text);
        let again = embedder.embed(&projected);
        let (a, b) = (tree.semantic(text), again.semantic(&projected));
        if a != b {
            let at = a
                .iter()
                .zip(&b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()));
            failures.push(format!(
                "{}: first difference at node {at}:\n  before {:?}\n  after  {:?}",
                path.display(),
                a.get(at),
                b.get(at)
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} documents changed meaning:\n{}",
        failures.len(),
        docs.len(),
        failures.join("\n")
    );
}

/// What a node's text is replaced with, to probe PutGet: nothing, a copy
/// twice, an extra word, and a different construct altogether.
fn variants(text: &str) -> [String; 4] {
    let body = text.trim_end();
    let tail = &text[body.len()..];
    [
        String::new(),
        text.repeat(2),
        format!("{body} extra{tail}"),
        format!("# {}\n", body.lines().next().unwrap_or("")),
    ]
}

#[test]
fn put_get_holds_on_every_document() {
    use omega_core::laws;
    for (path, text) in documents() {
        // PutGet on a spread of nodes (about eight per document).
        let probe = Session::open(Panache::default(), text.clone());
        let nodes = probe.tree().preorder();
        let stride = (nodes.len() / 8).max(1);
        for &node in nodes.iter().step_by(stride) {
            let id = probe.id(node);
            let Ok(old) = probe.text(id) else { continue };
            for new in variants(old) {
                let mut session = probe.clone();
                laws::put_get(&mut session, id, &new)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            }
        }
    }
}

/// Delete is law-abiding on real documents, and not vacuously refused: most
/// top-level paragraphs can be deleted.
#[test]
fn delete_holds_on_every_document() {
    use omega_core::laws;
    let (mut paragraphs, mut deleted) = (0, 0);
    let mut refusals = Vec::new();
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let nodes = probe.tree().preorder();
        let stride = (nodes.len() / 8).max(1);
        for (i, &node) in nodes.iter().enumerate() {
            let top_paragraph = probe.tree().node(node).kind == Kind::Paragraph
                && probe
                    .tree()
                    .parent(node)
                    .is_some_and(|p| probe.tree().node(p).kind == Kind::Document);
            if i % stride != 0 && !top_paragraph {
                continue;
            }
            let mut session = probe.clone();
            let ok = laws::delete(&mut session, probe.id(node))
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            if top_paragraph {
                paragraphs += 1;
                deleted += usize::from(ok);
                if !ok {
                    refusals.push(format!(
                        "{}: {:?}",
                        path.display(),
                        probe.text(probe.id(node)).unwrap_or("")
                    ));
                }
            }
        }
    }
    assert!(
        deleted * 10 >= paragraphs * 8,
        "only {deleted} of {paragraphs} top-level paragraphs deleted; refused:\n{}",
        refusals.join("\n")
    );
}

/// Insert and move are law-abiding on real documents, and mostly possible.
#[test]
fn insert_and_move_hold_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut inserted) = (0, 0);
    let (mut moves, mut moved) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        // Containers that take blocks: the document and its sections.
        let containers: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Document | Kind::Section { .. }))
            .collect();
        let step = (containers.len() / 6).max(1);
        for &c in containers.iter().step_by(step) {
            let first = usize::from(tree.node(c).kind != Kind::Document);
            let mut session = probe.clone();
            let ok = laws::insert(&mut session, probe.id(c), first, "Inserted paragraph.\n")
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            inserted += usize::from(ok);
        }
        // Move top-level blocks to the front of the first section.
        let Some(&home) = containers.get(1) else {
            continue;
        };
        let blocks: Vec<_> = containers
            .iter()
            .flat_map(|&c| tree.node(c).children.iter().copied())
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .collect();
        let step = (blocks.len() / 6).max(1);
        for &b in blocks.iter().step_by(step) {
            let mut session = probe.clone();
            let ok = laws::move_block(&mut session, probe.id(b), probe.id(home), 1)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            moves += 1;
            moved += usize::from(ok);
        }
    }
    eprintln!("inserts {inserted}/{asked}, moves {moved}/{moves}");
    assert!(
        inserted * 10 >= asked * 8,
        "only {inserted} of {asked} inserts happened"
    );
    assert!(
        moved * 10 >= moves * 5,
        "only {moved} of {moves} moves happened"
    );
}

/// Split and merge are law-abiding on real documents, and mostly possible.
#[test]
fn split_and_merge_hold_on_every_document() {
    use omega_core::laws;
    let (mut cuts, mut cut) = (0, 0);
    let (mut joins, mut joined) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let paragraphs: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .filter(|&n| {
                tree.parent(n).is_some_and(|p| {
                    matches!(
                        tree.node(p).kind,
                        Kind::Document | Kind::Section { .. } | Kind::BlockQuote | Kind::ListItem
                    )
                })
            })
            .collect();
        let step = (paragraphs.len() / 8).max(1);
        for &n in paragraphs.iter().step_by(step) {
            let id = probe.id(n);
            let own = probe.text(id).unwrap();
            let boundary = |mut k: usize| {
                while !own.is_char_boundary(k) {
                    k += 1;
                }
                k
            };
            // A cut at a space past the middle, and one mid-word.
            let middle = boundary(own.len() / 2);
            let word = own[middle..].find(' ').map(|k| middle + k);
            for at in [word, Some(boundary(own.len() / 3))].into_iter().flatten() {
                let mut session = probe.clone();
                let ok = laws::split(&mut session, id, at)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                cuts += 1;
                cut += usize::from(ok);
            }
            // Merge with the paragraph right after it, if there is one.
            let parent = tree.parent(n).unwrap();
            let kids = &tree.node(parent).children;
            let at = kids.iter().position(|&k| k == n).unwrap();
            if let Some(&next) = kids
                .get(at + 1)
                .filter(|&&k| tree.node(k).kind == Kind::Paragraph)
            {
                let mut session = probe.clone();
                let ok = laws::merge(&mut session, id, probe.id(next))
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                joins += 1;
                joined += usize::from(ok);
            }
        }
    }
    eprintln!("splits {cut}/{cuts}, merges {joined}/{joins}");
    // Cuts that land inside a continuation line's `> ` or indent are refused.
    assert!(cut * 10 >= cuts * 7, "only {cut} of {cuts} splits happened");
    assert!(
        joined * 10 >= joins * 2,
        "only {joined} of {joins} merges happened"
    );
}

/// Splits that would change what a paragraph says are refused; ones between
/// words are not.
#[test]
fn split_refuses_to_cut_through_inline_markup() {
    let text = "Some *emphasized words* and [a link](https://x.y) here.\n";
    let at = |needle: &str, delta: usize| {
        let mut session = Session::open(Panache::default(), text.to_owned());
        let id = first(&session, &Kind::Paragraph);
        let cut = text.find(needle).unwrap() + delta;
        session.split(id, cut)
    };
    assert!(at("Some", 4).is_ok(), "between words");
    assert!(at("emphasized", 3).is_err(), "inside emphasis");
    assert!(at("a link", 2).is_err(), "inside a link");
    assert!(at("and", 3).is_ok(), "between words after markup");
}

/// The blocks the tests describe and ask the document to spell.
fn specs() -> Vec<Spec> {
    vec![
        Spec::paragraph(
            "Plain *stars* _under_ [brackets] <tag> # hash 1. one \\ back `tick` & amp",
        ),
        Spec::paragraph("- not a list, 1. not a list, # not a heading"),
        Spec::paragraph_of(vec![
            Spec::text("Some "),
            Spec::emphasis(vec![Spec::text("em")]),
            Spec::text(" and "),
            Spec::strong(vec![Spec::text("bold")]),
            Spec::text(" with "),
            Spec::inline_code("code()"),
            Spec::text("."),
        ]),
        Spec::bullet_list(vec![
            vec![Spec::paragraph("alpha")],
            vec![Spec::paragraph("beta")],
        ]),
        Spec::ordered_list(
            3,
            vec![
                vec![Spec::paragraph("three")],
                vec![Spec::paragraph("four")],
            ],
        ),
        Spec::block_quote(vec![Spec::paragraph("quoted")]),
        Spec::code_block(Some("rust"), "fn main() {}\n"),
        Spec::code_block(None, "plain\ncode\n"),
        Spec::thematic_break(),
    ]
}

/// Described blocks are spelled faithfully, or refused: never misspelled.
#[test]
fn insert_node_holds_on_every_document() {
    use omega_core::laws;
    let specs = specs();
    let (mut asked, mut done) = (0, 0);
    let mut refused: Vec<String> = Vec::new();
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let containers: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Document | Kind::Section { .. }))
            .collect();
        let step = (containers.len() / 3).max(1);
        for &c in containers.iter().step_by(step) {
            let first = usize::from(tree.node(c).kind != Kind::Document);
            for spec in &specs {
                let mut session = probe.clone();
                let ok = laws::insert_node(
                    &mut session,
                    probe.id(c),
                    first,
                    spec,
                    &omega_md::CommonMark,
                )
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                done += usize::from(ok);
                if !ok {
                    refused.push(format!("{:?}", spec.kind));
                }
            }
        }
    }
    refused.sort();
    refused.dedup();
    eprintln!("nodes {done}/{asked}; refused kinds: {refused:?}");
    assert!(
        done * 10 >= asked * 7,
        "only {done} of {asked} nodes were written"
    );
}

/// What the described blocks look like when written into a small document.
#[test]
fn insert_node_spells_described_blocks_readably() {
    let mut session = Session::open(Panache::default(), "# Doc\n\nOld paragraph.\n".to_owned());
    let doc = session.id(session.tree().preorder()[1]);
    for (n, spec) in specs().iter().enumerate() {
        session
            .insert_node(doc, 1 + n, spec, &omega_md::CommonMark)
            .unwrap_or_else(|e| panic!("{:?}: {e:?}", spec.kind));
    }
    assert_eq!(
        session.flush(),
        "# Doc

Plain \\*stars\\* \\_under\\_ \\[brackets\\] \\<tag> # hash 1. one \\\\ back \\`tick\\` & amp

\\- not a list, 1. not a list, # not a heading

Some *em* and **bold** with `code()`.

- alpha
- beta

3. three
4. four

> quoted

```rust
fn main() {}
```

```
plain
code
```

---

Old paragraph.
"
    );
}

/// Blocks go into and out of quotes and list items: the container's line
/// prefix is learned from the text, and every result is checked by meaning.
#[test]
fn nested_containers_hold_on_every_document() {
    use omega_core::laws;
    let specs = specs();
    let (mut asked, mut inserted) = (0, 0);
    let (mut nodes, mut spelled) = (0, 0);
    let (mut moves, mut moved) = (0, 0);
    for (path, text) in documents_for("nested_containers") {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let nested: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::BlockQuote | Kind::ListItem))
            .collect();
        let step = (nested.len() / 6).max(1);
        for &c in nested.iter().step_by(step) {
            let end = tree.node(c).children.len();
            let mut session = probe.clone();
            let ok = laws::insert(&mut session, probe.id(c), end, "Inserted paragraph.\n")
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            inserted += usize::from(ok);
            for spec in specs.iter().step_by(2) {
                let mut session = probe.clone();
                let ok =
                    laws::insert_node(&mut session, probe.id(c), end, spec, &omega_md::CommonMark)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                nodes += 1;
                spelled += usize::from(ok);
            }
            // Bring a top-level paragraph in, and send this container's first
            // paragraph out to the front of the document.
            let top: Vec<_> = tree
                .node(tree.root())
                .children
                .iter()
                .copied()
                .filter(|&n| tree.node(n).kind == Kind::Paragraph)
                .collect();
            if let Some(&p) = top.first() {
                let mut session = probe.clone();
                let ok = laws::move_block(&mut session, probe.id(p), probe.id(c), end)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                moves += 1;
                moved += usize::from(ok);
            }
            if let Some(&inner) = tree
                .node(c)
                .children
                .iter()
                .find(|&&n| tree.node(n).kind == Kind::Paragraph)
            {
                let mut session = probe.clone();
                let ok = laws::move_block(&mut session, probe.id(inner), probe.id(tree.root()), 0)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                moves += 1;
                moved += usize::from(ok);
            }
        }
    }
    eprintln!("nested: inserts {inserted}/{asked}, nodes {spelled}/{nodes}, moves {moved}/{moves}");
    assert!(
        inserted * 10 >= asked * 7,
        "only {inserted} of {asked} inserts happened"
    );
    assert!(
        spelled * 10 >= nodes * 6,
        "only {spelled} of {nodes} nodes were written"
    );
    assert!(
        moved * 10 >= moves * 5,
        "only {moved} of {moves} moves happened"
    );
}

/// Described blocks written into a quote and a list item come out prefixed.
#[test]
fn insert_node_into_nested_containers_is_prefixed() {
    let text = "# T\n\n> quoted\n\n- item\n\nTail.\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let order = session.tree().preorder();
    let quote = session.id(order[4]);
    let item = session.id(order[8]);
    let specs = specs();
    session
        .insert_node(quote, 1, &specs[3], &omega_md::CommonMark)
        .unwrap();
    session
        .insert_node(item, 1, &specs[6], &omega_md::CommonMark)
        .unwrap();
    assert_eq!(
        session.flush(),
        "# T

> quoted
>
> - alpha
> - beta

- item

  ```rust
  fn main() {}
  ```

Tail.
"
    );
}

/// Splitting and joining paragraphs inside a quote and a list item keeps the
/// container's prefix on every line.
#[test]
fn split_and_merge_inside_containers_keep_the_prefix() {
    let text = "# T\n\n> quoted one two\n> continued here\n\n- item a b\n\n  more of a\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let paragraphs: Vec<Id> = session
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| session.tree().node(n).kind == Kind::Paragraph)
        .map(|n| session.id(n))
        .collect();
    let [quote, item, more] = paragraphs[..] else {
        panic!("expected three paragraphs");
    };
    // After "one" in the quote's first line, and "item" in the list item.
    let second = session.split(quote, 6).unwrap();
    let kept = session.split(item, 4).unwrap();
    assert_eq!(
        session.flush(),
        "# T\n\n> quoted\n>\n> one two\n> continued here\n\n- item\n\n  a b\n\n  more of a\n"
    );
    // The halves join again with a soft break, in the same prefix.
    session.merge(quote, second).unwrap();
    session.merge(item, kept).unwrap();
    session.merge(item, more).unwrap();
    assert_eq!(
        session.flush(),
        "# T\n\n> quoted\n> one two\n> continued here\n\n- item\n  a b\n  more of a\n"
    );
}

/// Paragraphs become headings and headings become paragraphs, or the retype
/// is refused: never a different document.
#[test]
fn retype_holds_on_every_document() {
    use omega_core::{Retype, laws};
    let (mut asked, mut headed) = (0, 0);
    let (mut sections, mut flattened) = (0, 0);
    let mut by_offset = [(0, 0); 2];
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let paragraphs: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .filter_map(|n| {
                let p = tree.parent(n)?;
                match tree.node(p).kind {
                    Kind::Document => Some((n, 0)),
                    Kind::Section { level } => Some((n, level)),
                    _ => None,
                }
            })
            .collect();
        let step = (paragraphs.len() / 6).max(1);
        for &(n, above) in paragraphs.iter().step_by(step) {
            for (k, level) in [above + 1, above + 2].into_iter().enumerate() {
                let mut session = probe.clone();
                let ok = laws::retype(&mut session, probe.id(n), Retype::Heading { level })
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                headed += usize::from(ok);
                by_offset[k].0 += 1;
                by_offset[k].1 += usize::from(ok);
            }
        }
        let secs: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Section { .. }))
            .collect();
        let step = (secs.len() / 6).max(1);
        for &n in secs.iter().step_by(step) {
            let mut session = probe.clone();
            let ok = laws::retype(&mut session, probe.id(n), Retype::Paragraph)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            sections += 1;
            flattened += usize::from(ok);
        }
    }
    eprintln!(
        "headings {headed}/{asked} (+1: {:?}, +2: {:?}), paragraphs {flattened}/{sections}",
        by_offset[0], by_offset[1]
    );
    assert!(
        headed * 10 >= asked * 3,
        "only {headed} of {asked} headings were made"
    );
    assert!(
        flattened * 10 >= sections * 5,
        "only {flattened} of {sections} headings became paragraphs"
    );
}

/// The block whose text is `text`, by ID.
fn block_with(session: &Session<Panache>, text: &str) -> Id {
    session
        .tree()
        .preorder()
        .into_iter()
        .map(|n| session.id(n))
        .find(|&id| session.text(id).is_ok_and(|t| t.trim() == text))
        .unwrap_or_else(|| panic!("no block {text:?}"))
}

#[test]
fn retype_makes_headings_that_take_the_blocks_after_them() {
    use omega_core::Retype;
    let text = "# Top\n\nMake me a heading\n\nBody under it.\n\n## Existing sub\n\nSub body.\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let id = block_with(&session, "Make me a heading");
    let body = block_with(&session, "Body under it.");
    let new = session.retype(id, Retype::Heading { level: 2 }).unwrap();
    assert_eq!(
        session.flush(),
        "# Top\n\n## Make me a heading\n\nBody under it.\n\n## Existing sub\n\nSub body.\n"
    );
    // The old ID retired with its kind; the body kept its own, now inside the
    // new section.
    assert_eq!(session.node(id), None);
    assert!(session.node(body).is_some());
    let section = session.node(new).unwrap();
    assert!(session.tree().node(section).children.len() == 2);
    // A multi-line paragraph becomes a one-line title.
    let mut session = Session::open(
        Panache::default(),
        "# Top\n\nA long paragraph that wraps\nacross two lines.\n".to_owned(),
    );
    let id = block_with(&session, "A long paragraph that wraps\nacross two lines.");
    session.retype(id, Retype::Heading { level: 2 }).unwrap();
    assert_eq!(
        session.flush(),
        "# Top\n\n## A long paragraph that wraps across two lines.\n"
    );
}

#[test]
fn retype_turns_a_heading_into_a_paragraph_in_the_section_before_it() {
    use omega_core::Retype;
    let text =
        "# Top\n\n## First\n\nFirst body.\n\n## Second\n\nSecond body.\n\n### Deep\n\nDeep body.\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let level_two: Vec<_> = session
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| session.tree().node(n).kind == Kind::Section { level: 2 })
        .map(|n| session.id(n))
        .collect();
    let second = level_two[1];
    let deep_body = block_with(&session, "Deep body.");
    session.retype(second, Retype::Paragraph).unwrap();
    assert_eq!(
        session.flush(),
        "# Top\n\n## First\n\nFirst body.\n\nSecond\n\nSecond body.\n\n### Deep\n\nDeep body.\n"
    );
    assert!(session.node(deep_body).is_some());
    // Everything that was Second's now belongs to First.
    let first = session
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| session.tree().node(n).kind == Kind::Section { level: 2 })
        .unwrap();
    assert_eq!(session.tree().node(first).children.len(), 5);
}

/// Headings shift past neighbouring blocks, or the shift is refused: nothing
/// else about the document changes.
#[test]
fn shift_heading_holds_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut shifted) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let sections: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Section { .. }))
            .collect();
        let step = (sections.len() / 6).max(1);
        for &n in sections.iter().step_by(step) {
            for by in [-2, -1, 1, 2] {
                let mut session = probe.clone();
                let ok = laws::shift_heading(&mut session, probe.id(n), by)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                shifted += usize::from(ok);
            }
        }
    }
    eprintln!("shifts {shifted}/{asked}");
    // Many headings sit next to other headings, which a shift can't cross.
    assert!(
        shifted * 10 >= asked * 2,
        "only {shifted} of {asked} shifts happened"
    );
}

#[test]
fn shift_heading_changes_what_a_section_holds() {
    let text = "# Top\n\nalpha\n\nbeta\n\n## Sub\n\ngamma\n\ndelta\n\n### Deeper\n\nepsilon\n";
    let sub = |session: &Session<Panache>| {
        session
            .tree()
            .preorder()
            .into_iter()
            .map(|n| session.id(n))
            .find(|&id| session.text(id).is_ok_and(|t| t.starts_with("## Sub")))
            .unwrap()
    };
    // Up one block: `beta` joins the section.
    let mut session = Session::open(Panache::default(), text.to_owned());
    let id = sub(&session);
    session.shift_heading(id, -1).unwrap();
    assert_eq!(
        session.flush(),
        "# Top\n\nalpha\n\n## Sub\n\nbeta\n\ngamma\n\ndelta\n\n### Deeper\n\nepsilon\n"
    );
    // Down two blocks: `gamma` and `delta` leave it, and it keeps its ID and
    // its subsection.
    let mut session = Session::open(Panache::default(), text.to_owned());
    let id = sub(&session);
    session.shift_heading(id, 2).unwrap();
    assert_eq!(
        session.flush(),
        "# Top\n\nalpha\n\nbeta\n\ngamma\n\ndelta\n\n## Sub\n\n### Deeper\n\nepsilon\n"
    );
    assert!(session.node(id).is_some());
    // It never crosses another heading, or the start of the document.
    for by in [-3, 3, 4] {
        let mut session = Session::open(Panache::default(), text.to_owned());
        let id = sub(&session);
        assert_eq!(
            session.shift_heading(id, by),
            Err(omega_core::WriteError::BadIndex(id)),
            "by {by}"
        );
        assert_eq!(session.flush(), text);
    }
}

#[test]
fn a_section_moves_whole_and_a_deeper_place_deepens_it() {
    let text = "# Top\n\n## A\n\na body\n\n### A1\n\na1 body\n\n## B\n\nb body\n\n# Other\n\n## C\n\nc body\n";
    let sections = |session: &Session<Panache>| -> Vec<Id> {
        session
            .tree()
            .preorder()
            .into_iter()
            .filter(|&n| matches!(session.tree().node(n).kind, Kind::Section { .. }))
            .map(|n| session.id(n))
            .collect()
    };
    // Top, A, A1, B, Other, C.
    let mut session = Session::open(Panache::default(), text.to_owned());
    let ids = sections(&session);
    let (top, a, b, other) = (ids[0], ids[1], ids[3], ids[4]);
    // Swapping two siblings carries A's subsection with it.
    session.move_block(b, top, 1).unwrap();
    assert_eq!(
        session.flush(),
        "# Top\n\n## B\n\nb body\n\n## A\n\na body\n\n### A1\n\na1 body\n\n# Other\n\n## C\n\nc body\n"
    );
    // A second-level section can go under another first-level one: its level
    // stays.
    session.move_block(a, other, 2).unwrap();
    assert_eq!(
        session.flush(),
        "# Top\n\n## B\n\nb body\n\n# Other\n\n## C\n\nc body\n\n## A\n\na body\n\n### A1\n\na1 body\n"
    );
    // Under a section of its own level it takes the deeper level that place
    // gives it, and its subsection moves down with it.
    let c = sections(&session)[3];
    session.move_block(a, c, 2).unwrap();
    assert_eq!(
        session.flush(),
        "# Top\n\n## B\n\nb body\n\n# Other\n\n## C\n\nc body\n\n### A\n\na body\n\n#### A1\n\na1 body\n"
    );
    // Among the blocks of a section, a refusal changes nothing: `text` would
    // become the new section's.
    let text = "# T\n\ntext\n\n## S\n\ns body\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let ids = sections(&session);
    assert!(
        session.move_block(ids[1], ids[0], 1).is_err(),
        "before a section's blocks"
    );
    assert_eq!(session.flush(), text);
}

/// Sections swap places with a neighbouring section, whole, or the move is
/// refused: the same IDs exist afterwards and only the order changes.
#[test]
fn section_moves_hold_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut moved) = (0, 0);
    for (path, text) in documents_for("section_moves") {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        for parent in tree.preorder() {
            let kids = &tree.node(parent).children;
            let first = usize::from(matches!(tree.node(parent).kind, Kind::Section { .. }));
            for (i, &kid) in kids.iter().enumerate().skip(first) {
                if !matches!(tree.node(kid).kind, Kind::Section { .. }) {
                    continue;
                }
                // Up one place, and down one (indexes count the section out).
                for to in [i.checked_sub(1), Some(i + 1)].into_iter().flatten() {
                    if to < first || to >= kids.len() {
                        continue;
                    }
                    let mut session = probe.clone();
                    let ok = laws::move_block(&mut session, probe.id(kid), probe.id(parent), to)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    asked += 1;
                    moved += usize::from(ok);
                }
            }
        }
    }
    eprintln!("section moves {moved}/{asked}");
    assert!(
        moved * 10 >= asked * 5,
        "only {moved} of {asked} section moves happened"
    );
}

#[test]
fn a_section_goes_out_above_its_parent_and_in_past_the_blocks() {
    let text = "# Omega\n\nIntro paragraph.\n\n## The idea\n\nIdea body.\n\n### Deeper\n\nDeeper body.\n\n## The property\n\nProperty body.\n";
    let section = |session: &Session<Panache>, title: &str| {
        session
            .tree()
            .preorder()
            .into_iter()
            .map(|n| session.id(n))
            .find(|&id| session.text(id).is_ok_and(|t| t.starts_with(title)))
            .unwrap()
    };
    let mut session = Session::open(Panache::default(), text.to_owned());
    let idea = section(&session, "## The idea");
    let deeper = section(&session, "### Deeper");
    // Out: a peer just above its parent, and its subsection moves up with it.
    session.section_out(idea).unwrap();
    assert_eq!(
        session.flush(),
        "# The idea\n\nIdea body.\n\n## Deeper\n\nDeeper body.\n\n# Omega\n\nIntro paragraph.\n\n## The property\n\nProperty body.\n"
    );
    assert!(session.node(idea).is_some() && session.node(deeper).is_some());
    // In: first subsection of the section below, after its blocks. This
    // undoes the out exactly.
    session.section_in(idea).unwrap();
    assert_eq!(session.flush(), text);
    // Nothing above the top, nothing below to go into: refused, unchanged.
    let omega = section(&session, "# Omega");
    assert!(session.section_out(omega).is_err());
    let property = section(&session, "## The property");
    assert!(session.section_in(property).is_err());
    assert_eq!(session.flush(), text);
}

/// Sections go out above their parent and in to the section after them, or the
/// move is refused: the same IDs exist afterwards, and only heading levels and
/// position change.
#[test]
fn section_out_and_in_hold_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut moved) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let sections: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Section { .. }))
            .collect();
        let step = (sections.len() / 8).max(1);
        for &n in sections.iter().step_by(step) {
            for out in [true, false] {
                let mut session = probe.clone();
                let ok = laws::section_move(&mut session, probe.id(n), out)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                moved += usize::from(ok);
            }
        }
    }
    eprintln!("section out/in {moved}/{asked}");
    assert!(
        moved * 10 >= asked * 3,
        "only {moved} of {asked} section moves happened"
    );
}

/// Where a block lands decides what it becomes: a block dropped into a list is
/// an item there, and an item dropped anywhere else is the blocks it held.
#[test]
fn a_move_converts_between_blocks_and_items_by_destination() {
    let text = "# T\n\nintro\n\n- a\n- b\n- c\n\nafter para\n";
    let first = |s: &Session<Panache>, kind: Kind, start: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                s.tree().node(n).kind == kind && s.text(s.id(n)).is_ok_and(|x| x.starts_with(start))
            })
            .unwrap())
    };
    let bullets = |s: &Session<Panache>| {
        let item = s.node(first(s, Kind::ListItem, "- a")).unwrap();
        s.id(s.tree().parent(item).unwrap())
    };
    // A paragraph into the list becomes an item, between the others.
    let mut s = Session::open(Panache::default(), text.to_owned());
    let (para, list) = (first(&s, Kind::Paragraph, "after para"), bullets(&s));
    s.move_block(para, list, 1).unwrap();
    assert_eq!(s.flush(), "# T\n\nintro\n\n- a\n- after para\n- b\n- c\n");
    // An item dropped into the section is a plain paragraph.
    let mut s = Session::open(Panache::default(), text.to_owned());
    let (b, section) = (
        first(&s, Kind::ListItem, "- b"),
        s.id(s.tree().preorder()[1]),
    );
    s.move_block(b, section, 1).unwrap();
    assert_eq!(s.flush(), "# T\n\nb\n\nintro\n\n- a\n- c\n\nafter para\n");
    // Items reorder within their list.
    let mut s = Session::open(Panache::default(), text.to_owned());
    let (a, list) = (first(&s, Kind::ListItem, "- a"), bullets(&s));
    s.move_block(a, list, 2).unwrap();
    assert_eq!(s.flush(), "# T\n\nintro\n\n- b\n- c\n- a\n\nafter para\n");
    // The last item out of a list takes the list with it; a section can't
    // become an item.
    let mut s = Session::open(Panache::default(), "# T\n\n- only\n\ntail\n".to_owned());
    let (only, section) = (
        first(&s, Kind::ListItem, "- only"),
        s.id(s.tree().preorder()[1]),
    );
    s.move_block(only, section, 2).unwrap();
    assert_eq!(s.flush(), "# T\n\ntail\n\nonly\n");
}

/// Blocks and items change into each other as they move between containers and
/// lists, or the move is refused: nothing is lost but an item that dissolves.
#[test]
fn moves_that_convert_hold_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut moved) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let order = tree.preorder();
        let lists: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| matches!(tree.node(n).kind, Kind::BulletList | Kind::OrderedList))
            .collect();
        let items: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| tree.node(n).kind == Kind::ListItem)
            .collect();
        let paragraphs: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| tree.node(n).kind == Kind::Paragraph)
            .collect();
        let sections: Vec<_> = order
            .iter()
            .copied()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Document | Kind::Section { .. }))
            .collect();
        let sample = |v: &[omega_core::NodeId]| -> Vec<omega_core::NodeId> {
            let step = (v.len() / 4).max(1);
            v.iter().copied().step_by(step).take(4).collect()
        };
        let mut attempts: Vec<(omega_core::NodeId, omega_core::NodeId, usize)> = Vec::new();
        // A block into a list (as an item at the start, in the middle, at the end).
        for &para in &sample(&paragraphs) {
            for &list in sample(&lists).iter().take(2) {
                let n = tree.node(list).children.len();
                for at in [0, n / 2, n] {
                    attempts.push((para, list, at));
                }
            }
        }
        // An item into a list, and an item into a section or the document.
        for &item in &sample(&items) {
            for &list in sample(&lists).iter().take(2) {
                attempts.push((item, list, 0));
            }
            for &sec in sample(&sections).iter().take(2) {
                let first = usize::from(matches!(tree.node(sec).kind, Kind::Section { .. }));
                attempts.push((item, sec, first));
            }
        }
        for (what, into, at) in attempts {
            let mut session = probe.clone();
            let ok = laws::move_convert(&mut session, probe.id(what), probe.id(into), at)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            moved += usize::from(ok);
        }
    }
    eprintln!("converting moves {moved}/{asked}");
    assert!(
        moved * 10 >= asked,
        "only {moved} of {asked} converting moves happened"
    );
}

/// Neighbouring blocks are wrapped in a quote, an item or a list, and keep
/// their IDs.
#[test]
fn enclose_wraps_neighbouring_blocks() {
    use omega_core::Enclose;
    let text = "# T\n\none\n\ntwo\n\nthree\n";
    let paras = |s: &Session<Panache>| -> Vec<_> {
        s.tree()
            .preorder()
            .into_iter()
            .filter(|&n| s.tree().node(n).kind == Kind::Paragraph)
            .map(|n| s.id(n))
            .collect()
    };
    for (with, want) in [
        (Enclose::Quote, "# T\n\none\n\n> two\n>\n> three\n"),
        (Enclose::Item, "# T\n\none\n\n- two\n\n  three\n"),
        (Enclose::List, "# T\n\none\n\n- two\n- three\n"),
    ] {
        let mut s = Session::open(Panache::default(), text.to_owned());
        let ids = paras(&s);
        s.enclose(&ids[1..], with).unwrap();
        assert_eq!(s.flush(), want, "{with:?}");
    }
    // A heading's section can't be wrapped.
    let mut s = Session::open(Panache::default(), text.to_owned());
    let section = s.id(s.tree().preorder()[1]);
    assert!(s.enclose(&[section], Enclose::Quote).is_err());
}

/// Enclosing runs of blocks holds the law on every document, or is refused.
#[test]
fn enclosing_holds_on_every_document() {
    use omega_core::{Enclose, laws};
    let (mut asked, mut done) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let mut runs: Vec<Vec<omega_core::NodeId>> = Vec::new();
        for n in tree.preorder() {
            let kids = &tree.node(n).children;
            let start = usize::from(matches!(tree.node(n).kind, Kind::Section { .. }));
            for len in [1, 2, 3] {
                if kids.len() >= start + len && runs.len() < 400 {
                    runs.push(kids[start..start + len].to_vec());
                    if kids.len() > start + len {
                        runs.push(kids[kids.len() - len..].to_vec());
                    }
                }
            }
        }
        let step = (runs.len() / 12).max(1);
        for run in runs.into_iter().step_by(step) {
            for with in [Enclose::Quote, Enclose::Item, Enclose::List] {
                let mut session = probe.clone();
                let ids: Vec<_> = run.iter().map(|&n| probe.id(n)).collect();
                let ok = laws::enclose(&mut session, &ids, with)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                done += usize::from(ok);
            }
        }
    }
    eprintln!("enclosures {done}/{asked}");
    assert!(
        done * 10 >= asked,
        "only {done} of {asked} enclosures happened"
    );
}

/// Putting the last blocks of a section under a new heading holds the law on
/// every document, or is refused.
#[test]
fn enclosing_as_a_section_holds_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut done) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let mut runs: Vec<Vec<omega_core::NodeId>> = Vec::new();
        for n in tree.preorder() {
            let kids = &tree.node(n).children;
            let start = usize::from(matches!(tree.node(n).kind, Kind::Section { .. }));
            // The trailing run of plain blocks, whole and in part.
            let blocks = kids
                .iter()
                .skip(start)
                .take_while(|&&k| !matches!(tree.node(k).kind, Kind::Section { .. }))
                .count();
            for len in 1..=blocks.min(3) {
                runs.push(kids[start + blocks - len..start + blocks].to_vec());
            }
            if blocks > 0 && runs.len() < 400 {
                runs.push(kids[start..start + blocks].to_vec());
            }
        }
        let step = (runs.len() / 12).max(1);
        for run in runs.into_iter().step_by(step) {
            let mut session = probe.clone();
            let ids: Vec<_> = run.iter().map(|&n| probe.id(n)).collect();
            let ok = laws::enclose_section(&mut session, &ids, "Wrapped")
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            done += usize::from(ok);
        }
    }
    eprintln!("section enclosures {done}/{asked}");
    assert!(
        done * 10 >= asked,
        "only {done} of {asked} section enclosures happened"
    );
}

/// Adding a section at a gap holds the law on every document, or is refused.
#[test]
fn inserting_a_section_holds_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut done) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let mut gaps = Vec::new();
        for n in tree.preorder() {
            if !matches!(tree.node(n).kind, Kind::Document | Kind::Section { .. }) {
                continue;
            }
            let start = usize::from(matches!(tree.node(n).kind, Kind::Section { .. }));
            for index in start..=tree.node(n).children.len() {
                gaps.push((probe.id(n), index));
            }
        }
        let step = (gaps.len() / 16).max(1);
        for (parent, index) in gaps.into_iter().step_by(step) {
            let mut session = probe.clone();
            let ok = laws::insert_section(&mut session, parent, index, "Added")
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            done += usize::from(ok);
        }
    }
    eprintln!("section insertions {done}/{asked}");
    assert!(
        done * 10 >= asked,
        "only {done} of {asked} section insertions happened"
    );
}

/// A new section goes where it takes nothing with it: between sections and at
/// the end of one, at the level of its neighbour, and not among the blocks.
#[test]
fn insert_section_adds_a_sibling_or_a_child_where_it_can() {
    let first = |s: &Session<Panache>, text: &str| {
        s.tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                matches!(s.tree().node(n).kind, Kind::Section { .. }) && section_title(s, n) == text
            })
            .map(|n| s.id(n))
            .unwrap()
    };
    let doc = "# A\n\n## B\n\ntext in B\n\n## C\n\ntext in C\n";
    // After section B, as its sibling, before C.
    let mut s = Session::open(Panache::default(), doc.to_owned());
    let a = first(&s, "A");
    let id = s.insert_section(a, 2, "New").unwrap();
    assert_eq!(
        s.flush(),
        "# A\n\n## B\n\ntext in B\n\n## New\n\n## C\n\ntext in C\n"
    );
    assert!(s.node(id).is_some());
    // At the end of section C, as a subsection of it.
    let mut s = Session::open(Panache::default(), doc.to_owned());
    let c = first(&s, "C");
    s.insert_section(c, 2, "Sub").unwrap();
    assert_eq!(
        s.flush(),
        "# A\n\n## B\n\ntext in B\n\n## C\n\ntext in C\n\n### Sub\n"
    );
    // After the last section of the document, as a sibling of A.
    let mut s = Session::open(Panache::default(), doc.to_owned());
    let root = s.id(s.tree().root());
    s.insert_section(root, 1, "Z").unwrap();
    assert_eq!(
        s.flush(),
        "# A\n\n## B\n\ntext in B\n\n## C\n\ntext in C\n\n# Z\n"
    );
    // Among the blocks of a section it would take the blocks below with it.
    let mut s = Session::open(Panache::default(), "# A\n\none\n\ntwo\n".to_owned());
    let a = first(&s, "A");
    assert!(s.insert_section(a, 1, "Mid").is_err());
    assert_eq!(s.flush(), "# A\n\none\n\ntwo\n");
    // But after the last block it is fine.
    s.insert_section(a, 3, "End").unwrap();
    assert_eq!(s.flush(), "# A\n\none\n\ntwo\n\n## End\n");
    // An empty document takes a level 1 section.
    let mut s = Session::open(Panache::default(), String::new());
    let root = s.id(s.tree().root());
    s.insert_section(root, 0, "First").unwrap();
    assert_eq!(s.flush(), "# First\n");
    // Titles that are not one line of text are refused.
    for bad in ["", "  ", "two\nlines"] {
        let mut s = Session::open(Panache::default(), doc.to_owned());
        let a = first(&s, "A");
        assert!(s.insert_section(a, 2, bad).is_err(), "{bad:?}");
        assert_eq!(s.flush(), doc);
    }
}

fn section_title(s: &Session<Panache>, n: omega_core::NodeId) -> String {
    let tree = s.tree();
    tree.node(n)
        .children
        .first()
        .map(|&t| {
            tree.node(t)
                .children
                .iter()
                .map(|&c| tree.node(c).attrs.get("value").cloned().unwrap_or_default())
                .collect::<String>()
        })
        .unwrap_or_default()
}

/// The last blocks of a section go under a new heading, at the level of the
/// subsections that follow or one deeper; blocks with more blocks after them
/// can't (the section would take those too).
#[test]
fn enclose_section_wraps_the_last_blocks() {
    let paras = |s: &Session<Panache>| -> Vec<_> {
        s.tree()
            .preorder()
            .into_iter()
            .filter(|&n| s.tree().node(n).kind == Kind::Paragraph)
            .map(|n| s.id(n))
            .collect()
    };
    let mut s = Session::open(Panache::default(), "# T\n\none\n\ntwo\n".to_owned());
    let ids = paras(&s);
    s.enclose_section(&ids[1..], "Wrapped").unwrap();
    assert_eq!(s.flush(), "# T\n\none\n\n## Wrapped\n\ntwo\n");
    // Before subsections, at their level.
    let mut s = Session::open(
        Panache::default(),
        "# T\n\none\n\ntwo\n\n## Sub\n\nx\n".to_owned(),
    );
    let ids = paras(&s);
    s.enclose_section(&ids[..2], "Wrapped").unwrap();
    assert_eq!(
        s.flush(),
        "# T\n\n## Wrapped\n\none\n\ntwo\n\n## Sub\n\nx\n"
    );
    // Not the first of two plain blocks.
    let mut s = Session::open(Panache::default(), "# T\n\none\n\ntwo\n".to_owned());
    let ids = paras(&s);
    assert!(s.enclose_section(&ids[..1], "Wrapped").is_err());
    assert_eq!(s.flush(), "# T\n\none\n\ntwo\n");
}

/// Numbered lists stay numbered in order from their first number when items
/// arrive, leave or reorder.
#[test]
fn moves_renumber_numbered_lists() {
    let text = "# T\n\nintro\n\n3. a\n4. b\n5. c\n\nafter\n";
    let first = |s: &Session<Panache>, kind: Kind, start: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                s.tree().node(n).kind == kind && s.text(s.id(n)).is_ok_and(|x| x.starts_with(start))
            })
            .unwrap())
    };
    let list_of = |s: &Session<Panache>| {
        let item = s.node(first(s, Kind::ListItem, "3. a")).unwrap();
        s.id(s.tree().parent(item).unwrap())
    };
    // A paragraph arrives in the middle.
    let mut s = Session::open(Panache::default(), text.to_owned());
    let (para, list) = (first(&s, Kind::Paragraph, "after"), list_of(&s));
    s.move_block(para, list, 1).unwrap();
    assert_eq!(s.flush(), "# T\n\nintro\n\n3. a\n4. after\n5. b\n6. c\n");
    // The first item goes to the end of its own list.
    let mut s = Session::open(Panache::default(), text.to_owned());
    let (a, list) = (first(&s, Kind::ListItem, "3. a"), list_of(&s));
    s.move_block(a, list, 2).unwrap();
    assert_eq!(s.flush(), "# T\n\nintro\n\n3. b\n4. c\n5. a\n\nafter\n");
    // The first item leaves the list: the rest keep the starting number.
    let mut s = Session::open(Panache::default(), text.to_owned());
    let a = first(&s, Kind::ListItem, "3. a");
    let section = s.id(s.tree().preorder()[1]);
    s.move_block(a, section, 1).unwrap();
    assert_eq!(s.flush(), "# T\n\na\n\nintro\n\n3. b\n4. c\n\nafter\n");
}

/// Deleting an item closes the gap in a numbered list.
#[test]
fn deleting_an_item_renumbers_the_rest() {
    let mut s = Session::open(Panache::default(), "# T\n\n3. a\n4. b\n5. c\n".to_owned());
    let b = s
        .tree()
        .preorder()
        .into_iter()
        .find(|&n| {
            s.tree().node(n).kind == Kind::ListItem
                && s.text(s.id(n)).is_ok_and(|t| t.starts_with("4. b"))
        })
        .map(|n| s.id(n))
        .unwrap();
    s.delete(b).unwrap();
    assert_eq!(s.flush(), "# T\n\n3. a\n4. c\n");
}

/// Items nest into the item before them and come back out, or the change is
/// refused: nothing is lost and reading order stays.
#[test]
fn nesting_items_holds_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut done, mut stuck) = (0, 0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let items: Vec<_> = probe
            .tree()
            .preorder()
            .into_iter()
            .filter(|&n| probe.tree().node(n).kind == Kind::ListItem)
            .collect();
        let step = (items.len() / 40).max(1);
        for &item in items.iter().step_by(step) {
            for out in [false, true] {
                let mut session = probe.clone();
                let ok = laws::nest_item(&mut session, probe.id(item), out)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                asked += 1;
                done += usize::from(ok);
                // A change that happened can be taken back (not always to the same
                // blank lines between items, so only the structure is compared).
                if ok && !out {
                    let again = laws::nest_item(&mut session, probe.id(item), true)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    stuck += usize::from(!again);
                }
            }
        }
    }
    eprintln!("nesting {done}/{asked}, {stuck} nested items could not come back out");
    // Lazy continuation lines are the known reason an item can't be taken out again.
    assert!(
        stuck * 10 <= done,
        "{stuck} of {done} nested items could not come back out"
    );
    assert!(
        done * 20 >= asked,
        "only {done} of {asked} nesting changes happened"
    );
}

/// Nesting an item and un-nesting it again, on clean lists, gives back the
/// same text.
#[test]
fn nesting_and_unnesting_items_are_inverses() {
    let item = |s: &Session<Panache>, start: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                s.tree().node(n).kind == Kind::ListItem
                    && s.text(s.id(n))
                        .is_ok_and(|x| x.trim_start().starts_with(start))
            })
            .unwrap())
    };
    for (text, nested, then) in [
        ("- a\n- b\n- c\n", "- b", "- a\n  - b\n- c\n"),
        ("- a\n  - x\n- b\n", "- b", "- a\n  - x\n  - b\n"),
        // A new list starts at 1, whatever the item's number was.
        ("1. a\n2. b\n3. c\n", "2. b", "1. a\n   1. b\n2. c\n"),
    ] {
        let mut s = Session::open(Panache::default(), text.to_owned());
        let id = item(&s, nested);
        s.nest_item(id).unwrap();
        assert_eq!(s.flush(), then);
        s.unnest_item(id).unwrap();
        assert_eq!(s.flush(), text);
    }
    // The first item has nothing to go into.
    let mut s = Session::open(Panache::default(), "- a\n  - x\n  - y\n- b\n".to_owned());
    let first = item(&s, "- a");
    assert!(s.nest_item(first).is_err());
    assert_eq!(s.flush(), "- a\n  - x\n  - y\n- b\n");
}

/// An item with items after it in its list comes out and takes them along as
/// its children, so the reading order stays.
#[test]
fn unnesting_a_middle_item_takes_the_items_after_it() {
    let item = |s: &Session<Panache>, start: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                s.tree().node(n).kind == Kind::ListItem
                    && s.text(s.id(n))
                        .is_ok_and(|x| x.trim_start().starts_with(start))
            })
            .unwrap())
    };
    for (text, out, then) in [
        (
            "- a\n  - x\n  - y\n  - z\n- b\n",
            "- y",
            "- a\n  - x\n- y\n  - z\n- b\n",
        ),
        (
            "- a\n  - x\n  - y\n  - z\n  - w\n- b\n",
            "- y",
            "- a\n  - x\n- y\n  - z\n  - w\n- b\n",
        ),
        // The first of the nested items, with two after it.
        (
            "- a\n  - x\n  - y\n  - z\n- b\n",
            "- x",
            "- a\n- x\n  - y\n  - z\n- b\n",
        ),
        // Numbers: the items after it start a new list at 1, and the outer
        // list counts on.
        (
            "1. a\n   1. x\n   2. y\n   3. z\n2. b\n",
            "2. y",
            "1. a\n   1. x\n2. y\n   1. z\n3. b\n",
        ),
        // The item has a list of its own: the items after it join that list.
        (
            "- a\n  - x\n  - y\n    - w\n  - z\n- b\n",
            "- y",
            "- a\n  - x\n- y\n  - w\n  - z\n- b\n",
        ),
    ] {
        let mut s = Session::open(Panache::default(), text.to_owned());
        let id = item(&s, out);
        s.unnest_item(id).unwrap();
        assert_eq!(s.flush(), then, "out on {out} in {text:?}");
        assert_eq!(
            s.tree().outline(),
            Session::open(Panache::default(), then.to_owned())
                .tree()
                .outline()
        );
    }
    // Pressing Out on `z`, then In on `y` and on `z`, restores the original.
    let text = "- a\n  - x\n  - y\n  - z\n- b\n";
    let mut s = Session::open(Panache::default(), text.to_owned());
    let (y, z) = (item(&s, "- y"), item(&s, "- z"));
    s.unnest_item(y).unwrap();
    s.unnest_item(z).unwrap();
    s.nest_item(y).unwrap();
    s.nest_item(z).unwrap();
    assert_eq!(s.flush(), text);
    // Content after the nested list, inside the outer item, would be reordered.
    let text = "- a\n  - x\n  - y\n\n  tail\n- b\n";
    let mut s = Session::open(Panache::default(), text.to_owned());
    let x = item(&s, "- x");
    assert!(s.unnest_item(x).is_err());
    assert_eq!(s.flush(), text);
}

/// Lazy continuation lines and task checkboxes travel with their item when it
/// nests and comes out; a lazy line comes out fully indented (spelling, not
/// meaning).
#[test]
fn items_with_lazy_lines_and_checkboxes_nest_and_unnest() {
    let item = |s: &Session<Panache>, start: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                s.tree().node(n).kind == Kind::ListItem
                    && s.text(s.id(n))
                        .is_ok_and(|x| x.trim_start().starts_with(start))
            })
            .unwrap())
    };
    // A task list keeps each item's own checkbox.
    let text = "- [ ] a\n- [x] b\n- [ ] c\n";
    let mut s = Session::open(Panache::default(), text.to_owned());
    let b = item(&s, "- [x] b");
    s.nest_item(b).unwrap();
    assert_eq!(s.flush(), "- [ ] a\n  - [x] b\n- [ ] c\n");
    s.unnest_item(b).unwrap();
    assert_eq!(s.flush(), text);
    // A lazy line stays lazy under its item (it is not re-indented).
    let text = "- a\n- b\ncontinued\n- c\n";
    let mut s = Session::open(Panache::default(), text.to_owned());
    let b = item(&s, "- b");
    s.nest_item(b).unwrap();
    assert_eq!(s.flush(), "- a\n  - b\n  continued\n- c\n");
    s.unnest_item(b).unwrap();
    assert_eq!(s.flush(), "- a\n- b\n  continued\n- c\n");
}

/// Unwrapping a quote, list or section holds the law on every document, or is
/// refused.
#[test]
fn dissolving_holds_on_every_document() {
    use omega_core::laws;
    let (mut asked, mut done) = (0, 0);
    for (path, text) in documents() {
        let probe = Session::open(Panache::default(), text.clone());
        let tree = probe.tree();
        let containers: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| {
                matches!(
                    tree.node(n).kind,
                    Kind::BlockQuote | Kind::BulletList | Kind::OrderedList | Kind::Section { .. }
                )
            })
            .collect();
        let step = (containers.len() / 40).max(1);
        for &n in containers.iter().step_by(step) {
            let mut session = probe.clone();
            let ok = laws::dissolve(&mut session, probe.id(n))
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            asked += 1;
            done += usize::from(ok);
        }
    }
    eprintln!("dissolves {done}/{asked}");
    assert!(
        done * 10 >= asked,
        "only {done} of {asked} dissolves happened"
    );
}

/// Dissolving unwraps a quote, a list or a section and keeps what it held;
/// enclosing then dissolving gives the text back.
#[test]
fn dissolve_unwraps_and_undoes_enclose() {
    use omega_core::Enclose;
    let of_kind = |s: &Session<Panache>, f: &dyn Fn(&Kind) -> bool| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| f(&s.tree().node(n).kind))
            .unwrap())
    };
    let quote = |k: &Kind| *k == Kind::BlockQuote;
    let list = |k: &Kind| matches!(k, Kind::BulletList | Kind::OrderedList);
    // A quote.
    let mut s = Session::open(
        Panache::default(),
        "# T\n\none\n\n> two\n>\n> three\n\nfour\n".to_owned(),
    );
    let q = of_kind(&s, &quote);
    s.dissolve(q).unwrap();
    assert_eq!(s.flush(), "# T\n\none\n\ntwo\n\nthree\n\nfour\n");
    // A list: each item's blocks stay, separated.
    let mut s = Session::open(
        Panache::default(),
        "# T\n\n- a\n- b\n\n  more\n- c\n\nafter\n".to_owned(),
    );
    let l = of_kind(&s, &list);
    s.dissolve(l).unwrap();
    assert_eq!(s.flush(), "# T\n\na\n\nb\n\nmore\n\nc\n\nafter\n");
    // A quote inside a list item keeps the item's indent.
    let mut s = Session::open(
        Panache::default(),
        "- a\n\n  > b\n  > c\n\n- d\n".to_owned(),
    );
    let q = of_kind(&s, &quote);
    s.dissolve(q).unwrap();
    assert_eq!(s.flush(), "- a\n\n  b\n  c\n\n- d\n");
    // A section: its first subsection can; a later one can't (its blocks would
    // join the section before it).
    let mut s = Session::open(
        Panache::default(),
        "# T\n\nlead\n\n## A\n\nin a\n\n## B\n\nin b\n".to_owned(),
    );
    let secs: Vec<_> = s
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| matches!(s.tree().node(n).kind, Kind::Section { level: 2 }))
        .map(|n| s.id(n))
        .collect();
    assert!(s.dissolve(secs[1]).is_err());
    assert_eq!(s.flush(), "# T\n\nlead\n\n## A\n\nin a\n\n## B\n\nin b\n");
    s.dissolve(secs[0]).unwrap();
    assert_eq!(s.flush(), "# T\n\nlead\n\nin a\n\n## B\n\nin b\n");
    // Enclose then dissolve is the identity, on clean text.
    for with in [Enclose::Quote, Enclose::List, Enclose::Item] {
        let text = "# T\n\none\n\ntwo\n\nthree\n";
        let mut s = Session::open(Panache::default(), text.to_owned());
        let ids: Vec<_> = s
            .tree()
            .preorder()
            .into_iter()
            .filter(|&n| s.tree().node(n).kind == Kind::Paragraph)
            .map(|n| s.id(n))
            .collect();
        let wrapper = s.enclose(&ids[1..], with).unwrap();
        s.dissolve(wrapper).unwrap();
        assert_eq!(s.flush(), text, "{with:?}");
    }
    let text = "# T\n\none\n\ntwo\n";
    let mut s = Session::open(Panache::default(), text.to_owned());
    let two = s
        .tree()
        .preorder()
        .into_iter()
        .filter(|&n| s.tree().node(n).kind == Kind::Paragraph)
        .map(|n| s.id(n))
        .nth(1)
        .unwrap();
    let section = s.enclose_section(&[two], "Wrapped").unwrap();
    s.dissolve(section).unwrap();
    assert_eq!(s.flush(), text);
}

/// A section moves to any parent and takes the level its position gives it,
/// with every heading inside it shifted by the same amount.
#[test]
fn a_section_takes_the_level_of_its_new_position() {
    let section = |s: &Session<Panache>, title: &str| {
        s.id(s
            .tree()
            .preorder()
            .into_iter()
            .find(|&n| {
                matches!(s.tree().node(n).kind, Kind::Section { .. })
                    && s.text(s.id(n))
                        .is_ok_and(|t| t.trim_start_matches('#').trim_start().starts_with(title))
            })
            .unwrap())
    };
    let doc = "# A\n\n## A1\n\n### A1a\n\n# B\n\n## B1\n";
    // (the section, its new parent (None is the document), the gap, the result)
    for (moving, parent, gap, then) in [
        // Up to the document, last: level 2 becomes 1, its subsection 3 becomes 2.
        ("A1", None, 2, "# A\n\n# B\n\n## B1\n\n# A1\n\n## A1a\n"),
        // Down into a deeper section: level 2 becomes 4.
        (
            "B1",
            Some("A1a"),
            1,
            "# A\n\n## A1\n\n### A1a\n\n#### B1\n\n# B\n",
        ),
        // A section with subsections, under another section, last.
        (
            "A",
            Some("B"),
            2,
            "# B\n\n## B1\n\n## A\n\n### A1\n\n#### A1a\n",
        ),
        // Between two subsections of the new parent.
        (
            "B",
            Some("A"),
            2,
            "# A\n\n## A1\n\n### A1a\n\n## B\n\n### B1\n",
        ),
    ] {
        let mut s = Session::open(Panache::default(), doc.to_owned());
        let id = section(&s, moving);
        let to = match parent {
            Some(title) => section(&s, title),
            None => s.id(s.tree().root()),
        };
        s.move_block(id, to, gap)
            .unwrap_or_else(|e| panic!("moving {moving}: {e:?}"));
        assert_eq!(s.flush(), then, "moving {moving} to {parent:?} at {gap}");
        let fresh = Session::open(Panache::default(), s.flush().to_owned());
        assert_eq!(s.tree().outline(), fresh.tree().outline());
    }
    // Not into itself, and not among the blocks of the new parent.
    let text = "# A\n\nintro\n\n## A1\n\n# B\n";
    let mut s = Session::open(Panache::default(), text.to_owned());
    let (a, a1, b) = (section(&s, "A"), section(&s, "A1"), section(&s, "B"));
    assert!(s.move_block(a, a1, 1).is_err());
    assert!(s.move_block(b, a, 1).is_err(), "before the intro block");
    assert_eq!(s.flush(), text);
}

/// A section moves to any parent at any gap, or the move is refused: nothing
/// is lost, and the headings follow the place.
#[test]
fn placing_sections_holds_on_every_document() {
    use omega_core::laws;
    let open = |t| Session::open(Panache::default(), t);
    let (mut asked, mut done) = (0, 0);
    for (path, text) in documents() {
        let probe = open(text.clone());
        let tree = probe.tree();
        let sections: Vec<_> = tree
            .preorder()
            .into_iter()
            .filter(|&n| matches!(tree.node(n).kind, Kind::Section { .. }))
            .collect();
        let mut parents = vec![tree.root()];
        parents.extend(&sections);
        let (sstep, pstep) = ((sections.len() / 6).max(1), (parents.len() / 5).max(1));
        for &section in sections.iter().step_by(sstep) {
            for &parent in parents.iter().step_by(pstep) {
                let count = tree.node(parent).children.len();
                // The gap just after the heading's blocks is unknown in
                // general, so try the end and the first gap that could fit.
                for index in [count.saturating_sub(1).max(1), count] {
                    let mut session = probe.clone();
                    let ok = laws::section_place(
                        &mut session,
                        probe.id(section),
                        probe.id(parent),
                        index,
                    )
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    asked += 1;
                    done += usize::from(ok);
                }
            }
        }
    }
    eprintln!("placing sections {done}/{asked}");
    assert!(
        done * 50 >= asked,
        "only {done} of {asked} placements happened"
    );
}

/// What a GFM table takes in: "the table is broken at the first empty line,
/// or beginning of another block-level structure", so a line without a pipe is
/// a body row, as cmark-gfm and markdown-it read it. (Panache ended the table
/// before it and read the line as a paragraph, a setext heading or a
/// reference definition, `tasks/open/261126-lossy-markdown-parses.md`.)
/// Each source, and the byte ranges of its top-level blocks that are tables.
#[test]
fn a_gfm_table_takes_in_lines_without_a_pipe() {
    let cases: &[(&str, &[(usize, usize)])] = &[
        ("| a |\n|---|\n| b |\nc\n", &[(0, 20)]),
        ("| a |\n|---|\n| b |\nc\nd\n\ne\n", &[(0, 22)]),
        ("| a |\n|---|\n| b |\n[x]: /u\n", &[(0, 26)]),
        ("| a |\n|---|\n| b |\nSetext\n---\n", &[(0, 25)]),
        // Another block ends it, and so does a quote's missing marker.
        ("| a |\n|---|\n| b |\n# h\n", &[(0, 18)]),
        ("| a |\n|---|\n| b |\n- x\n", &[(0, 18)]),
        ("| a |\n|---|\n| b |\n    code\n", &[(0, 18)]),
        ("> | a |\n> |---|\n> | b |\nc\n", &[]),
    ];
    for (source, tables) in cases {
        let tree = Panache::new(Flavor::Gfm).embed(source);
        tree.check(source.len())
            .unwrap_or_else(|e| panic!("{source:?}: {e}"));
        let found: Vec<(usize, usize)> = tree
            .node(tree.root())
            .children
            .iter()
            .map(|&n| tree.node(n))
            .filter(|n| matches!(&n.kind, Kind::Opaque { kind, .. } if kind == "PIPE_TABLE"))
            .map(|n| (n.extent().start, n.extent().end))
            .collect();
        assert_eq!(&found, tables, "{source:?}");
    }
}

/// How many headings the tree holds, as sections or as opaque headings inside
/// a container.
fn headings(tree: &omega_core::Tree, id: omega_core::NodeId) -> usize {
    let node = tree.node(id);
    let own = match &node.kind {
        Kind::Section { .. } => 1,
        Kind::Opaque { kind, .. } if kind == "HEADING" => 1,
        _ => 0,
    };
    own + node
        .children
        .iter()
        .map(|&child| headings(tree, child))
        .sum::<usize>()
}

/// Pandoc Markdown starts an ATX heading at its container's content column. A
/// `#` line indented past that column is paragraph text (pandoc 3.14), where
/// CommonMark and GFM allow up to three columns. (Panache read it as a heading
/// in every flavor, `tasks/open/261126-lossy-markdown-parses.md`.)
/// Each source, and the headings pandoc and CommonMark find in it.
#[test]
fn an_indented_hash_line_is_not_a_pandoc_heading() {
    let cases: &[(&str, usize, usize)] = &[
        (" ## x\n", 0, 1),
        ("   ## x\n", 0, 1),
        (" ##\n", 0, 1),
        (" ## x {#id}\n", 0, 1),
        ("a\n\n  ## x\n", 0, 1),
        ("a\r\n\r\n  ## x\r\n", 0, 1),
        (">  ## x\n", 0, 1),
        ("> a\n>\n>   ## x\n", 0, 1),
        ("- a\n\n   ## x\n", 0, 1),
        ("  1. a\n\n ## x\n", 0, 1),
        // At the column, or after a list marker's own spaces, it is a heading.
        ("## x\n", 1, 1),
        ("> ## x\n", 1, 1),
        (">## x\n", 1, 1),
        ("- a\n\n  ## x\n", 1, 1),
        (" - a\n\n   ## x\n", 1, 1),
        ("1. a\n\n   ## x\n", 1, 1),
        ("- ## x\n", 1, 1),
        ("-    ## x\n", 1, 1),
        // A setext heading may be indented in both.
        (" x\n---\n", 1, 1),
    ];
    for &(source, pandoc, commonmark) in cases {
        for (flavor, expected) in [
            (Flavor::Pandoc, pandoc),
            (Flavor::CommonMark, commonmark),
            (Flavor::Gfm, commonmark),
        ] {
            let tree = Panache::new(flavor).embed(source);
            tree.check(source.len())
                .unwrap_or_else(|e| panic!("{source:?}: {e}"));
            let session = Session::open(Panache::new(flavor), source.to_string());
            assert_eq!(
                headings(session.tree(), session.tree().root()),
                expected,
                "{flavor:?} {source:?}"
            );
        }
    }
}

/// An indented `#` line ends no section in Pandoc, so deleting the section
/// around it takes it along.
#[test]
fn deleting_a_pandoc_section_takes_its_indented_hash_line() {
    let source = "# A\n\n  # not a heading\n\nbody\n\n# B\n";
    let mut session = Session::open(Panache::new(Flavor::Pandoc), source.to_string());
    let first = session.tree().node(session.tree().root()).children[0];
    session.delete(session.id(first)).unwrap();
    assert_eq!(session.flush(), "# B\n");
}

#[test]
fn replace_block_keeps_ids_outside_and_the_block_own_when_its_kind_stays() {
    let text = "# Top\n\nalpha\n\nbeta\n\n- a\n- b\n";
    let mut session = Session::open(Panache::default(), text.to_owned());
    let nodes = session.tree().preorder();
    let ids: Vec<Id> = nodes.iter().map(|&n| session.id(n)).collect();
    // preorder: document, section, title, text, alpha, text, beta, ...
    let (title, alpha, beta, list) = (ids[2], ids[4], ids[6], ids[8]);
    let kept = session.replace_block(alpha, "ALPHA\nmore").unwrap();
    assert_eq!(kept, vec![alpha]);
    assert_eq!(
        session.flush(),
        "# Top\n\nALPHA\nmore\n\nbeta\n\n- a\n- b\n"
    );
    assert!(session.node(beta).is_some() && session.node(list).is_some());
    // Becoming a different kind of block gives it a new ID; the old is gone.
    let made = session.replace_block(alpha, "- one\n- two\n").unwrap();
    assert!(!made.contains(&alpha) && session.node(alpha).is_none());
    assert_eq!(made.len(), 1);
    assert!(session.node(beta).is_some());
    // A refusal changes nothing, and names the reason.
    let before = session.flush().to_owned();
    assert_eq!(
        session.replace_block(beta, "# no\n"),
        Err(omega_core::ReplaceError::Heading)
    );
    assert_eq!(
        session.replace_block(beta, ""),
        Err(omega_core::ReplaceError::Empty)
    );
    assert_eq!(session.flush(), before);
    // A title keeps its ID and its markers.
    session.replace_block(title, "Renamed").unwrap();
    assert!(session.flush().starts_with("# Renamed\n\n"));
    assert_eq!(session.node(title).map(|_| ()), Some(()));
}
