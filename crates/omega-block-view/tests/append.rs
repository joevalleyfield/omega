//! Text that another writer adds at the end of a document while it is edited
//! (README, "Merging two edits of one document", "Text that only arrives"),
//! over the real front ends.

use omega_core::{Embed, append3, compare3, merge3};
use omega_md::{Flavor, Panache};
use omega_rst::Rst;

fn reader(format: &str) -> Box<dyn Embed> {
    match format {
        "md" => Box::new(Panache::new(Flavor::CommonMark)),
        _ => Box::new(Rst),
    }
}

/// Each case, in both formats where it is spelled the same: what it is, the
/// base, OURS and the added text.
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const TAKEN: &[Case] = &[
    (
        "md rst",
        "a new block",
        "One.\n\nTwo.\n",
        "Mine.\n\nTwo.\n",
        "\nNew.\n",
    ),
    (
        "md rst",
        "a paragraph goes on",
        "One.\n\nThe ans",
        "Mine.\n\nThe ans",
        "wer is 42.",
    ),
    (
        "md rst",
        "it goes on, and a list",
        "One.\n\nThe ans",
        "Mine.\n\nThe ans",
        "wer.\n\n- a\n- b\n",
    ),
    (
        "md rst",
        "a list goes on",
        "P.\n\n- a\n- b\n",
        "Q.\n\n- a\n- b\n",
        "- c\n",
    ),
    (
        "md rst",
        "a list goes on after a changed item",
        "- a\n- b\n",
        "- a\n- mine\n",
        "- c\n",
    ),
    (
        "md rst",
        "a list goes on after an added item",
        "- a\n- b\n",
        "- a\n- b\n- mine\n",
        "- c\n",
    ),
    (
        "md rst",
        "a bullet changed far from it",
        "- a\n\nP.\n",
        "* a\n\nP.\n",
        "\n- new\n",
    ),
    (
        "md",
        "code goes on",
        "P.\n\n```\nx\n",
        "Q.\n\n```\nx\n",
        "y\n```\n",
    ),
    (
        "md",
        "code changed above goes on",
        "```\nx\ny\n",
        "```\nX\ny\n",
        "z\n",
    ),
    (
        "rst",
        "code goes on",
        "P::\n\n   x\n",
        "Q::\n\n   x\n",
        "   y\n",
    ),
    (
        "md rst",
        "a block added at the end",
        "One.\n",
        "One.\n\nMine.\n",
        "\nNew.\n",
    ),
    (
        "md rst",
        "the same, no final newline",
        "One.",
        "One.\n\nMine.",
        "\n\nNew.\n",
    ),
    (
        "md rst",
        "a list added at the end",
        "One.\n",
        "One.\n\n- mine\n",
        "\nNew.\n",
    ),
    (
        "md",
        "a heading added at the end",
        "One.\n",
        "One.\n\n# Mine\n",
        "\n# New\n\nText.\n",
    ),
    (
        "md rst",
        "the last block changed",
        "One.\n\nTwo.\n",
        "One.\n\nMine.\n",
        "\nNew.\n",
    ),
    (
        "md rst",
        "the last block deleted",
        "One.\n\nTwo.\n",
        "One.\n",
        "\nNew.\n",
    ),
    (
        "md rst",
        "the last block changed goes on",
        "The long ans",
        "A long ans",
        "wer is 42.",
    ),
    (
        "md",
        "emphasis closes in a changed block",
        "My very *big",
        "Our very *big",
        " plan* is",
    ),
    (
        "md rst",
        "nothing but a blank line",
        "One.\n\nTwo.\n",
        "Mine.\n\nTwo.\n",
        "\n",
    ),
    (
        "md",
        "a definition for a changed block",
        "See [x] now.\n",
        "See [x] mine.\n",
        "\n[x]: http://a.example\n",
    ),
    (
        "md",
        "a setext underline",
        "One.\n\nThe title\n",
        "One.\n\nMy title\n",
        "---\n",
    ),
    (
        "rst",
        "a section",
        "T\n=\n\nOne.\n",
        "T\n=\n\nMine.\n",
        "\nU\n=\n\nNew.\n",
    ),
];

const REFUSED: &[Case] = &[
    (
        "md rst",
        "the bullets changed",
        "P.\n\n- a\n- b\n",
        "P.\n\n* a\n* b\n",
        "- c\n",
    ),
    (
        "md rst",
        "a list would go on with ours",
        "One.\n",
        "One.\n\n- mine\n",
        "\n- new\n",
    ),
    (
        "md rst",
        "the same in an empty file",
        "",
        "- mine\n",
        "- new\n",
    ),
    (
        "md rst",
        "an item after a paragraph of ours",
        "- a\n- b\n",
        "- a\n- b\n\nMine.\n",
        "- c\n",
    ),
    (
        "md rst",
        "the word that goes on changed",
        "The ans",
        "The Mine",
        "wer is 42.",
    ),
    (
        "md rst",
        "the block that goes on deleted",
        "One.\n\nThe ans",
        "One.\n\n",
        "wer is 42.",
    ),
    (
        "md rst",
        "a block after the one that goes on",
        "The ans",
        "The ans\n\nMine.",
        "wer is 42.",
    ),
    (
        "md rst",
        "the final newline gone",
        "One.\n\nTwo.\n",
        "Mine.\n\nTwo.",
        "\nNew.\n",
    ),
    (
        "md rst",
        "a newline inside a word",
        "One.\n\nThe ans",
        "Mine.\n\nThe ans\n",
        "wer.",
    ),
    (
        "md",
        "an open fence",
        "One.\n",
        "One.\n\n```\nmine\n",
        "\nNew.\n",
    ),
    (
        "md",
        "a fence opened before the last block",
        "One.\n\nTwo.\n",
        "One.\n\n```\nTwo.\n",
        "\nNew.\n",
    ),
    (
        "md",
        "an open comment",
        "One.\n",
        "One.\n\n<!-- mine\n",
        "\nNew.\n",
    ),
    (
        "rst",
        "text after `::`",
        "One.\n\nTwo.\n",
        "One.\n\nMine::\n",
        "\n   Quoted.\n",
    ),
    (
        "md",
        "a rule would underline our text",
        "- a\n",
        "- a\n\nMine\n",
        "---\n",
    ),
    (
        "md",
        "a lazy line of a quote",
        "> q\n",
        "> q\n\nMine.\n",
        "more\n",
    ),
    (
        "md",
        "our emphasis would close",
        "The long word",
        "A *long word",
        " and* more",
    ),
    (
        "md rst",
        "glued to an empty file's text",
        "",
        "Mine.\n",
        "New.\n",
    ),
    (
        "md",
        "a definition glued to ours",
        "[a]: /b",
        "[a]: /mine",
        "c\n",
    ),
];

#[test]
fn an_append_that_reads_as_both_have_it_is_put_at_the_end() {
    for &(formats, what, base, ours, added) in TAKEN {
        for format in formats.split(' ') {
            for eol in ["\n", "\r\n"] {
                let [b, o, a] = [base, ours, added].map(|t| t.replace('\n', eol));
                let got = append3(&*reader(format), &b, &o, &a);
                assert_eq!(got, Some(format!("{o}{a}")), "{format}, {what}, {eol:?}");
            }
        }
    }
}

#[test]
fn an_append_that_reads_otherwise_is_left_to_the_merge() {
    for &(formats, what, base, ours, added) in REFUSED {
        for format in formats.split(' ') {
            for eol in ["\n", "\r\n"] {
                let [b, o, a] = [base, ours, added].map(|t| t.replace('\n', eol));
                let got = append3(&*reader(format), &b, &o, &a);
                assert_eq!(got, None, "{format}, {what}, {eol:?}");
            }
        }
    }
}

/// The merge takes these, which the append refuses.
#[test]
fn the_merge_puts_a_continuation_where_its_block_is() {
    for format in ["md", "rst"] {
        let merged = |b: &str, o: &str, a: &str| {
            let theirs = format!("{b}{a}");
            merge3(&*reader(format), b, o, &theirs).map(|m| m.text).ok()
        };
        let got = merged("The ans", "The ans\n\nMine.\n", "wer is 42.");
        assert_eq!(got.as_deref(), Some("The answer is 42.\n\nMine.\n"));
        // Both changed the end of the text: the larger gap stays.
        for ours in ["Mine.\n\nTwo.", "Mine.\n\nTwo.\n\n\n"] {
            let got = merged("One.\n\nTwo.\n", ours, "\nNew.\n").unwrap();
            assert_eq!(got.replace("\n\n\n", "\n\n"), "Mine.\n\nTwo.\n\nNew.\n");
        }
    }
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

/// Wherever a corpus document is cut in two, in the middle of a line or a
/// table too, `append3(b, b, a) = b + a`. With a paragraph added before all of
/// it, the append or else the merge gives the two texts put together, so a
/// document that arrives in pieces raises no question.
#[test]
fn a_corpus_document_arrives_in_pieces() {
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut paths = Vec::new();
    files(&corpus, &mut paths);
    paths.sort();
    let (mut tried, mut merged) = (0, 0);
    for path in paths {
        let format = match path.extension().and_then(|e| e.to_str()) {
            Some("md") => "md",
            Some("rst") => "rst",
            _ => continue,
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let step = (text.len() / 12).max(1);
        for at in (step..text.len()).step_by(step) {
            if !text.is_char_boundary(at) {
                continue;
            }
            let (base, added) = text.split_at(at);
            let got = append3(&*reader(format), base, base, added);
            assert!(got.as_deref() == Some(&*text), "{}:{at}", path.display());
            if text.starts_with('\u{feff}') {
                continue;
            }
            let ours = format!("Mine.\n\n{base}");
            tried += 1;
            let got = append3(&*reader(format), base, &ours, added).unwrap_or_else(|| {
                merged += 1;
                let got = compare3(&*reader(format), base, &ours, &text);
                assert!(got.places.is_empty(), "{}:{at}", path.display());
                got.merge.unwrap().text
            });
            assert!(got == format!("{ours}{added}"), "{}:{at}", path.display());
        }
    }
    println!("{tried} tried, {merged} by the merge");
    assert!(tried > 200 && merged * 10 < tried);
}
