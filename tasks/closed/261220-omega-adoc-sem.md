Filed as: 261220-omega-adoc-sem
FKA:
AKA: omega sem for AsciiDoc; AsciiDoc semantic tree; adoc embed
Legacy index:

keywords: feature, asciidoc, semantic-tree, embed, front-end

Parent: `261218-asciidoc-third-format`
Depends on: `261220-omega-adoc-stage-0` (closed 2026-12-20)
Blocks:
Blocked by:
Related: `261011-omega-rst-parser`

# `omega sem FILE.adoc`: AsciiDoc's stage 0 semantic tree through `omega_core::Embed`

Embed AsciiDoc into Ω's stage 0 semantic tree, so `omega sem` reads an `.adoc` file into the same node kinds Markdown and rST use, with everything it can't map faithfully held as opaque nodes that keep their source.

## Current Reality
- observed (2026-12-20, at filing): `omega sem FILE.adoc` refused with exit 2; `omega-adoc` had no `Embed` implementation and no dependency on `omega-core`.
- observed (2026-12-20, built): `crates/omega-adoc/src/embed.rs` implements `omega_core::Embed` for `Adoc` (`format() == "adoc"`), read off the stage 0 CST; `omega sem [--values] [--text] FILE.adoc` prints it (`crates/omega-cli/src/main.rs`), and says on standard error where a two-line heading leaves the rest unread. Every other command still refuses `.adoc` (exit 2, the message now naming `sem` among what reads it). No new node kind; the mapping rules are the Decisions below and README "AsciiDoc (proposed)", "The semantic tree, stage 0".
- observed (operator read, 2026-12-20): on git's ATX-style `technical/sparse-checkout.adoc` the tree is what an AsciiDoc reader expects: the table of contents as a bullet list of eleven items with decoded text, `== Terminology ==` as `Section:2` titled "Terminology" (closing markers dropped), the `[horizontal]` description lists as `Opaque:adoc:LIST`, paragraphs with `_emphasis_` or quotes as `Paragraph` over `Opaque:adoc:INLINE`, plain ones as `Text`. On a man page (`git-mv.adoc`, and 800 of 852 files) the whole text after the title line's block is one `Opaque:adoc:TWO_LINE_HEADING`, and stderr says `FILE:1: a two-line heading: from here on the text is one opaque node, because omega-adoc doesn't read two-line headings yet`. Every detection checked on the 24 git files with `==` headings and the 17 detected past line 1 is a real two-line heading (no false positive found).
- observed: inline content is mostly opaque at this stage (831 `INLINE` opaques against 982 `Text` nodes over git's documentation), because the rule admits only text with no possible inline construct; the apostrophe alone sends many paragraphs there.

## Desired Reality
- `omega_adoc::Adoc` implements `omega_core::Embed`, and `omega sem [--values] [--text] FILE.adoc` prints its tree. (Done.)
- Mapped to existing kinds only: sections, titles, paragraphs, bullet and ordered lists with items (checklist `task`), code blocks, block quotes, thematic breaks; everything else `Opaque:adoc:KIND`. (Done.)
- No wrong structure reported silently: two-line headings, directive lines, block attribute lines and inline markup each have a pinned, conservative treatment. (Done.)
- `omega roundtrip adoc` stays exact; other commands refuse `.adoc` cleanly. (Done.)

## Gap Analysis
- Closed by the build above; what this slice leaves out is under Open Fronts.

## Known Facts / Assumptions / Unknowns
- observed: the parser leaves a checklist item's checkbox out of the item's paragraph, in the marker's text (`- [x]`), so `task` is read from the marker token.
- observed: the parser nests a list of another marker style that follows an item after a blank line inside that item, as Asciidoctor does; tests separate lists with a `//` line.
- observed: a lone `\r` at a line's end falls outside the paragraph in the CST; it is whitespace to Asciidoctor and no node.
- unknown (left opaque, not guessed): what Asciidoctor does with leading or trailing blank lines, tabs and trailing whitespace in verbatim blocks; what a `[source]` without a language takes from `:source-language:`; the start of a list numbered from other than 1.

## Investigations
- Done: git's documentation, below.

## Models / Forecasts / Risks
- risk (open): the inline rule is deliberately narrow, so most prose is `INLINE` opaque until the inline slice; views into Markdown and rST will carry those as opaque text.
- risk (open): leading attribute lines on a section become a sibling before it, so a write that moves the section would leave them behind (the same as an rST label target today).

## Transformations
- `crates/omega-adoc/src/embed.rs` (new: embedder, two-line heading detection, unit tests), `src/lib.rs` (module, docs, `TWO_LINE_HEADING`), `Cargo.toml` (`omega-core`), `tests/sem.rs` (new), `examples/repairs.rs` (`--sem`); `crates/omega-cli/src/main.rs` (`sem` reads `.adoc`, the stderr note, usage and refusal text), `crates/omega-cli/tests/cli.rs` (`sem_reads_asciidoc`; `sem` leaves the refusal list); README (status row, AsciiDoc section), AGENTS.md (commands).

## Evidence
- `cargo test -p omega-adoc`: 23 unit tests (11 new for the embedder: section levels with and without a document title, the inline rule, two-line heading region and its exclusions, attribute lines, code blocks and their opaque cases, lists and checklists, directive lines, quotes, comments and breaks, the plain-text character rules), 3 + 4 integration tests (`tests/sem.rs`: corpus files embed with no lock and every non-blank line of the constructs fixture held by a node; 1,000 generated documents and 1,000 arbitrary texts embed well formed, the generated ones without a lock).
- `crates/omega-cli/tests/cli.rs`: `sem_reads_asciidoc` (the BOM + CRLF fixture's tree, and the two-line heading fixture's opaque region with its stderr note); the refusal test still covers `spellings`, `view`, `delete`, `replace`.
- git's documentation (852 `.adoc` files of git 2.53.0, read in place), `cargo run --release -p omega-adoc --example repairs -- DIR --sem`: 852/852 print back; 0 malformed trees, 0 files with locked text; 800 unread from a two-line heading on; nodes: 1,571 `Paragraph`, 982 `Text`, 831 `Opaque:INLINE`, 312 `CodeBlock`, 118 `BulletList`, 10 `OrderedList`, 555 `ListItem`, 242 sections (`Section:1` 7, `:2` 63, `:3` 125, `:4` 45, `:5` 2), 131 `BLOCK_ATTRIBUTES`, 41 opaque lists, 72 opaque listings.
- The constructs fixture read with CRLF endings gives the same `sem --values` rows as with LF, positions aside.
- `omega roundtrip adoc`: unchanged (6/6 exact; 191 skipped).
- `scripts/check.sh` (2026-12-20): build, tests (1,290 in the workspace, 0 failed), clippy, fmt, `roundtrip identity` (197/197), the rST oracle and spec self-tests and the spec print-back gate (1,324 examples, all three flavors) pass. The last step, the block view's page test in headless Chrome, could not start Chrome inside this run's sandbox ("Chrome did not start"), as in earlier sandboxed cycles; `omega-block-view` is not touched by this change.

## Decisions
All **decided (cycle), 2026-12-20**; README "AsciiDoc (proposed)", "The semantic tree, stage 0"; tests in `crates/omega-adoc/src/embed.rs`. Each follows from "Opaque over wrong" and adds no node kind and no loss (an opaque keeps its source exactly).
- **Levels and the document title**: the README's tentatively decided rule applied as written: level = marker count; the header's `= Title` is a level-1 section holding the rest until the next level-1 section; the header's other lines one `HEADER` opaque after the title. Test: `sections_nest_under_the_document_title_by_marker_count`.
- **Two-line headings, until the fork**: Ω's own detection (Asciidoctor's test: underline of one of `= - ~ ^ +`, length within one character, title with a word character and no leading `.`; not inside a verbatim block, not a block attribute line or comment, not a delimited block's closing line), and from the top-level block holding the first one to the end of the document one `TWO_LINE_HEADING` opaque, with a note on stderr. Chosen over refusing the file because the part before the heading is read correctly and the tree stays usable; chosen over finer regions because the parser's misreading can extend to the end of the file. Tests: `a_two_line_heading_leaves_the_rest_of_the_document_opaque`, `lines_inside_a_verbatim_block_or_with_attributes_are_no_two_line_heading`, `sem_reads_asciidoc`.
- **Inline content coarse**: `Text` only for text in which no inline construct, replacement, attribute reference or autolink can start (`plain`), else one `INLINE` opaque per paragraph or title. Test: `text_is_decoded_only_where_no_inline_construct_can_start`, `plain_text_rules`.
- **Block attribute and title lines**: on a leaf block they make it opaque whole (they can change its meaning: `[%hardbreaks]`, `[subs=…]`), except a listing's lone `[source,LANG]` (its `language`); above a section they are a `BLOCK_ATTRIBUTES` opaque before it, as rST's label targets are. Test: `attribute_lines_make_a_leaf_opaque_and_stand_before_a_section`, `code_blocks`.
- **Directive lines in the semantic tree**: between blocks, a `DIRECTIVE` opaque; inside a paragraph, a listing or between list items, the enclosing leaf or list is opaque whole. This does not settle the README's open question (one node, or trivia between lines); it postpones it without a wrong reading. Test: `directive_lines_between_blocks_are_nodes_and_inside_a_leaf_make_it_opaque`.
- **Verbatim blocks**: `CodeBlock` only where the reading is certain (no tab, trailing whitespace, callout, or blank first or last line; ```` ``` ```` fences only with a language; `[source]` without a language opaque, since `:source-language:` could supply one). Test: `code_blocks`.
- **Lists**: bullet lists with one marker, ordered lists by `.` or from `1.` (`start` 1); others opaque. Checklist `task` from the marker token. Test: `lists`.
- **Text no block claims** is a `TEXT` opaque at its place; whitespace-only gap text (a lone `\r` at a line end) is none.

## Open Fronts
Remainders, each a later slice under `261218-asciidoc-third-format`:
- Inline structure (emphasis, strong, monospace, links, replacements, attribute references as opaque inline), with Ω's own lexing for indented paragraphs; then most `INLINE` opaques become nodes.
- Once the setext fork lands: drop the `TWO_LINE_HEADING` region, read two-line headings as sections (depth by underline character), and re-measure.
- Description lists, admonitions, example and sidebar blocks, tables: each needs a mismatch-matrix decision before it can be more than opaque.
- Measure Asciidoctor on the verbatim cases left opaque (blank edge lines, tabs, trailing whitespace, `[source]` without a language), and on lists numbered from other than 1, with the oracle.
- Spellings (`omega spellings FILE.adoc`) and views into Markdown and rST.

## Acceptance (2026-12-20)
Desired Reality holds: `omega sem FILE.adoc` reads AsciiDoc into existing kinds through `omega_core::Embed`, with every unmapped construct opaque and the two-line heading region pinned; no lock and no malformed tree over the corpus, generated documents and git's 852 files; `roundtrip adoc` exact; other commands refuse `.adoc`. Closed; the remainders under Open Fronts belong to the parent, `261218-asciidoc-third-format`.

## Next Actions
- None for this slice.
