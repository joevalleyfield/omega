Filed as: 261220-omega-adoc-stage-0
FKA:
AKA: omega-adoc; AsciiDoc stage 0; adoc print-back
Legacy index:

keywords: feature, asciidoc, roundtrip, cst, front-end

Parent: `261218-asciidoc-third-format`
Depends on: `261218-choose-asciidoc-parser` (closed 2026-12-20)
Blocks:
Blocked by:
Related: `261011-omega-rst-parser`

# `omega-adoc` stage 0: parse an AsciiDoc file and print it back byte for byte

Start Ω's AsciiDoc front end as a new crate, `omega-adoc`, at stage 0: read an `.adoc` file into a lossless CST and print it back byte for byte, with `omega roundtrip adoc` and `omega tree FILE.adoc` working, so an operator can point Ω at an AsciiDoc file at all.

## Current Reality
- observed (2026-12-20, at filing): no crate read AsciiDoc; `omega_roundtrip::Format` knew `.md` and `.rst` only.
- observed (2026-12-20, built): `crates/omega-adoc` exists. `parse(source)` returns a `rowan` CST whose text is the source, for every input; `parse_with_repairs` also lists where the crate's tree was not taken as it was (`Repair`). Its shape:
  - `src/pass.rs`, the Ω-side pass decided in the parser task: strip the byte order mark, take out every directive line (`include::`, `ifdef::`, `ifndef::`, `ifeval::`, `endif::`, escaped or not, ending in a `[…]` list), write every kept line with `\n`, and keep a line table. Offsets map back by line and column; a block's end at a line start maps to the end of the line before (so a directive after a block's last line stays outside it), and an end at a line's content end takes in its ending.
  - `src/tree.rs`: the crate's blocks become nodes over the original bytes (kinds by the crate's context names: `SECTION`, `PARAGRAPH`, `LIST`, `LIST_ITEM`, `LISTING_BLOCK`, `EXAMPLE_BLOCK`, … and `BLOCK` for any other), children are repaired into order (clamped to the parent, or dropped and left to the gap filler), directive lines are placed as `DIRECTIVE` nodes, and every byte nobody claims is filled with the generic per-line tokens of `omega-rst` (`WHITESPACE`, `TEXT`, `NEWLINE`, `BLANK_LINE`), plus a `BOM` token.
  - a span is checked to be a slice of the pass's text at its own offset before it is used; a block over a copy the crate made would be left out (`Repair::Unanchored`), and a panic in the crate leaves the file with no block structure (`Repair::Panicked`), still byte-exact.
- observed: `Format::AsciiDoc` (`.adoc`) in `omega-roundtrip`; `omega roundtrip adoc`; `omega tree FILE.adoc`. Every other command refuses an `.adoc` argument with exit 2 and "doesn't read AsciiDoc yet", rather than falling through to the Markdown front end, which several commands did for any non-`.rst` path.
- observed: fixtures in `corpus/adoc/handwritten/` (6 files; `corpus/SOURCES.md`): constructs, BOM + CRLF, mixed endings with a lone CR, no final newline, directives in every position, two-line headings.
- observed: what the operator sees in `omega tree` (read 2026-12-20). On an ATX-style document (`technical/sparse-checkout.adoc` in git's documentation, the fixtures) the nodes are the blocks someone who knows AsciiDoc expects: header, preamble, nested sections, lists and items, listing, example, admonition, quote, verse, table, breaks, attribute entries, and each `DIRECTIVE` where its line is. Delimiter lines, list markers, block attribute lines, `.Title` lines and description-list terms are plain `TEXT` inside their block, readable but unmarked. On a man-page-style file (`git-mv.adoc`) the tree misleads: the title's `=========` underline opens an `EXAMPLE_BLOCK` that runs to the end of the file, and each `----` underline opens a `LISTING_BLOCK`. That is the unmodified crate, which does not read two-line headings; the bytes are all there. Two smaller oddities: a `//` line comment between blocks is a `PARAGRAPH` (the crate reports a paragraph with empty content), and an indented literal paragraph is a `PARAGRAPH` (the crate's context is `paragraph`, where Asciidoctor says `literal`).

## Desired Reality
- `crates/omega-adoc` parses `.adoc` text into a `rowan` CST whose text is the input, byte for byte, for every input (BOM, CRLF, no final newline and directive lines included).
- `omega roundtrip adoc` is exact over the corpus and dogfood; `omega tree FILE.adoc` prints the CST.
- Fixtures under `corpus/adoc/` cover BOM, CRLF, no final newline, directives (between blocks and inside a paragraph and a delimited block), and a two-line heading.

## Gap Analysis
- Closed by the build above; what stage 0 leaves out is under Open Fronts.

## Known Facts / Assumptions / Unknowns
- observed: the crate handles a lone `\r` as text and `\r\n` as an ending in its own line splitting; the pass makes that moot by writing `\n` only, so whatever the crate does with CR is never exercised.
- observed: with the pass, the crate's parsed copy is a prefix of the pass's text in every corpus file and every generated test input (otherwise the file reads with no block structure, `Repair::Unanchored { context: "document" }`, which no measured file hit).
- observed: an unterminated delimited block at the end of a file reports a span one byte past the crate's copy (over the final newline the crate stripped): 13 listing blocks in git's documentation, all opened by a two-line heading's `----` underline. Spans are therefore checked against the pass's text, of which the copy is a prefix; with that, one block in git's documentation is clamped (`RelNotes/1.6.2.5.adoc`, a listing one byte past its parent) and nothing else is repaired.

## Investigations
- Done: what the crate does with CRLF and a BOM (the pass strips both, the variants measurement below shows the nodes unchanged).
- Done: git's documentation corpus, below.

## Models / Forecasts / Risks
- risk (open): a third front end's tree builder is a second copy of `omega-rst`'s gap filler (`src/tree.rs`), adapted to lines that end in `\n` or `\r\n` only. Factor it out when a third copy or the semantic stage needs it, not before.
- risk (open): directive lines inside a block are counted by where the crate's blocks put them, so the misread man pages put 293 of git's 472 directive lines inside a `LISTING_BLOCK`. Re-measure when the fork lands.

## Transformations
- New crate `crates/omega-adoc` (`src/lib.rs`, `src/pass.rs`, `src/tree.rs`, `tests/lossless.rs`, `examples/repairs.rs`); `Format::AsciiDoc` in `crates/omega-roundtrip/src/corpus.rs`; the `adoc` adapter, `.adoc` in `omega tree` and the refusal elsewhere in `crates/omega-cli/src/main.rs`; tests in `crates/omega-cli/tests/cli.rs` (the `lossy` mismatch pin moves from 7 to 11, the Panache skip count from 17 to 23) and `crates/omega-roundtrip/tests/corpus.rs` (the four AsciiDoc `lossy` mismatches by position; skipped means every non-Markdown file); `crates/omega-cli/tests/putget.rs`: two refusal pins move (20 → 18, 46 → 45) because `corpus/SOURCES.md`, the first corpus Markdown file, gained a section and the test pairs content block i with host 7i mod n (observed: with the old `SOURCES.md` the old pins hold, so no front end changed); `corpus/adoc/handwritten/`; README (status table, Architecture, the AsciiDoc section's built note and directive-line CST rule), AGENTS.md (adapters, `tree`, the measurement example), `docs/dependencies.md` and `corpus/SOURCES.md`.

## Evidence
- `omega roundtrip adoc`: 6/6 exact (corpus and dogfood; 189 skipped).
- `cargo test -p omega-adoc`: 12 unit tests (pass mapping, directive rule, BOM, CRLF, lone CR, directive placement, both branches read, block owns its ending, two-line heading pinned as not a section) and 3 integration tests: the corpus with no repair, 2,000 generated documents built from AsciiDoc line forms with mixed endings, BOM, directives and no final newline, and arbitrary text, all printing back.
- git's documentation, 852 `.adoc` files of git 2.53.0 read in place (as in the parser task's spikes; not copied), `cargo run --release -p omega-adoc --example repairs -- DIR --variants`: **852/852 exact**; the same 852 read with CRLF endings, with a byte order mark and without the final newline: 0 failures (each variant prints back and has the same nodes, blank lines aside); 472 directive lines (the parser task's count); 1 repair (a clamp, above); about 0.1 s for the corpus in a release build.
- `scripts/check.sh` (2026-12-20): build, tests, clippy, fmt, `roundtrip identity` (195/195), the rST oracle and spec self-tests and the spec print-back gate (1,324 examples, all three flavors) pass. The last step, the block view's page test in headless Chrome, could not start Chrome inside this run's sandbox ("Chrome did not start"), as in earlier sandboxed cycles; `omega-block-view` is not touched by this change.
- Operator read of `omega tree` (Current Reality): sensible on ATX-style AsciiDoc, misleading on man-page style until the fork, every byte present in both.

## Decisions
- **decided (cycle), 2026-12-20: `asciidoc-parser` =0.32.0 from crates.io, unmodified, for stage 0.** The fork's home (a public fork with a path dependency, or a vendored copy) is the user's call and is not made here; stage 0 does not need the fork, because print-back rests on the pass and on the tree builder's gap filling, not on the blocks being right. Consequence, pinned by `two_line_heading_is_not_a_section_until_the_fork`: two-line headings read as a paragraph plus, under a `----` or `====` underline, a delimited block. The fork drops in by a `[patch.crates-io]` entry in the workspace `Cargo.toml` or a `path` in `crates/omega-adoc/Cargo.toml`, with no other change (the dependency comment says so). Rests on AGENTS.md "Build on, then fork, then write" and the user's 2026-12-19 decision in `tasks/closed/261218-choose-asciidoc-parser.md`.
- **decided (cycle), 2026-12-20: each directive line is one `DIRECTIVE` node in the CST, in the innermost node whose range holds the whole line** (so between two lines of a paragraph it is a child of the paragraph; after a block's last line it is the block's next sibling). Why: a node is the simplest form that loses nothing and keeps the line whole and findable; it settles nothing about the semantic tree, where the parent's open question (one node, or trivia between lines) stays open. README "Directive lines" says the same. Test: `directive_lines_sit_in_the_innermost_block_around_them`.
- **decided (cycle), 2026-12-20: the pass gives the crate `\n` line endings; the original endings stay in the line table**, and a line splits at `\n` only (a `\r` before it is part of the ending, a lone `\r` is text, as in Asciidoctor). Why: the crate's spans then index text whose lines match the original column for column, whatever the endings; measured on the CRLF variant of git's documentation (no node changes). Rests on "Lossless embedding" and "Retraction".
- **decided (cycle), 2026-12-20: a block owns its last line's ending** (the crate's spans stop before it), as in `omega-rst`. Test: `a_block_owns_its_last_line_ending`.
- **decided (cycle), 2026-12-20: never trust a span the tree can't hold.** A span is used only if it is a slice of the pass's text at its offset; a child past its parent's end is clamped, a child that overlaps its previous sibling is dropped; each is reported as a `Repair` and its bytes fall to the gap filler. A crate panic is caught. Why: print-back must not depend on the crate's tree being well-formed (the parser task's 12 overrunning children); this adds no loss, because the gap filler keeps every byte.
- **decided (cycle), 2026-12-20: stage 0 keeps paragraph text as one `TEXT` token per line** and takes no inline nodes from the crate, in line with the parser task's decision that the inline spans of indented paragraphs are not trusted. Inline structure is a later slice.
- **decided (cycle), 2026-12-20: every command but `roundtrip` and `tree` refuses an `.adoc` argument (exit 2)**, because several of them sent any non-`.rst` path to the Markdown front end, which would read an AsciiDoc file as Markdown without a word. This changes no existing contract (`.adoc` was refused before, as an unknown extension, or misread).

## Open Fronts
Remainders of stage 0, each a later slice under `261218-asciidoc-third-format`:
- The setext fork (blocked on where the fork lives, the user's call); then re-measure blocks and directive placement.
- Marks for delimiter lines, list markers, block attribute lines, block titles and description-list terms (the 80 unclassified gaps of the parser task), as tokens in the CST.
- Inline structure, with Ω's own lexing for indented paragraphs.
- `omega sem` for AsciiDoc (Ω stage 0 semantic tree through `omega_core::Embed`), then views into Markdown and rST.
- A structural oracle against Asciidoctor (the parser task found it runs from its repository's `lib/` on the system Ruby).
- The two crate readings noted above (a line comment as a paragraph, an indented literal paragraph as a paragraph): check against Asciidoctor when the oracle exists.

## Acceptance (2026-12-20)
Desired Reality holds: the crate, `omega roundtrip adoc` exact over corpus and dogfood, `omega tree FILE.adoc`, and the fixtures (BOM, CRLF, no final newline, directives between blocks and inside a paragraph, a list and a delimited block, two-line headings). Closed; the remainders under Open Fronts belong to the parent, `261218-asciidoc-third-format`, which lists them as next slices.

## Next Actions
- None for stage 0. The next slice is the user's choice of the fork's home (parent task, Open Fronts), or, independent of it, `omega sem` for AsciiDoc or the CST marks.
