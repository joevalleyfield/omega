Filed as: 261215-cli-replace-own-format
FKA:
AKA: omega replace; own-format block replace; rename a heading from the CLI
Legacy index:

keywords: cli, view, implementation, historical, usability, agents, write, heading

Parent: 261011-omega-requirements
Depends on: 261215-cli-write-in-place, 261215-sem-text-listing
Blocks:
Blocked by:
Related: 261129-foreign-view-writes, 261014-structured-operations, 261018-block-view-skeleton

# An agent can replace a block, or retitle a heading, in the file's own format

`sem --text` finds the row and `--write` saves the file; the middle step, changing a paragraph, list item text or heading in place with text in the file's own format, has no checked command.

## Current Reality
- **Observed (2026-12-15):** `omega put FILE ROW -` reads its content in the *other* format (a `.md` file takes rST) and refuses a Section or list item ("sections and list items can't be written through a view"); on a `Title` row it says "not a block".
- **Observed:** `delete` then `insert` cannot rename a heading (`insert` refuses a heading in its source) and loses the neighbours' context.
- **Observed:** `Session::replace(id, source)` is an unchecked text edit (README "How new text is written"); the block view's Text pane and its heading edit (`retitled`, 261018) use it. No CLI command exposes a checked own-format replace.
- **Observed:** `Session::insert_source` (checked, own format) and `Session::put` (checked, foreign format) exist; their checked-splice machinery (`replacements`, `realize`) is the part to reuse.

## Desired Reality
- `omega replace [--flavor F] [-w] FILE ROW TEXT|-` replaces the block at ROW with TEXT spelled in the file's own format, accepted only when a checked re-read shows the intended document, and retitles a section from its `Title` row.

## Gap Analysis
README contract ("Replacing a block"), a `Session::replace_block` in `omega-core`, the CLI command, tests, help text, an operator check.

## Known Facts / Assumptions / Unknowns
- **Observed:** a `Title` node spans the whole heading (marker, text, underline, line ending); its children cover the inline text. The block view's `retitled` already builds a retitled heading by keeping the markers and growing a short underline.
- `decided (cycle)`: rules in README "Replacing a block in the file's own format".

## Transformations
README first, tests, `Session::replace_block`, `omega replace`.

## Evidence
- `crates/omega-cli/tests/replace.rs` (24 tests): a Markdown and an rST paragraph replaced with the rest of the bytes unchanged; one list item's paragraph (continuation indented), a quote paragraph (prefix kept), a paragraph turned into several blocks, a code block; text from standard input; `-w` writes and prints no document, a repeat says "unchanged"; CRLF file stays CRLF, a mixed file takes the ending of the replaced block; headings retitled (ATX with closing marks kept, setext and rST underline and overline grown, a shorter title leaves the underline, CRLF heading, a subsection among neighbours); refusals each with its reason and file untouched under `-w` (section, list item, document, inline row, heading in TEXT, empty TEXT, multi-line or empty title, a list that would merge into its neighbour, `::` that would make the next block literal, a locked block); usage errors exit 2, a missing row exits 1. Over the corpus, a word added to every top-level paragraph: Markdown 164 replaced, 1 refused; rST 167 replaced, 30 refused (every one a paragraph ending in `::`, correctly refused); each accepted result differs from the source only in that block's bytes (modulo line breaks) and the checked tree matches.
- `crates/omega-md/tests/omega.rs::replace_block_keeps_ids_outside_and_the_block_own_when_its_kind_stays`: IDs, the named refusals, and a title keeping its ID and markers.
- Operator run (2026-12-15) on copies, bytes read with `cat -et` and `diff`: `AGENTS.md` Purpose paragraph (row 7) replaced by one line, only lines 5-8 changed; the `Jujutsu (jj) Workflow` Title (row 64) became `## Jujutsu (`jj`) and git workflow`, only that line changed; a list item paragraph (row 68) replaced by two lines, the second indented two spaces under the bullet. `corpus/md/adversarial/mixed-style-crlf.md`: the setext title grew to a 29-character title and its `=` underline grew with it (both lines end `^M$`), the ATX title kept ` ##` and its CRLF, a list item gained a second CRLF line indented under `* `. `corpus/rst/docutils/section_titles.rst`: `Level 1` / `=======` became a 35-character title with a 35-character underline, the rest unchanged. Refused runs read: "row 1 not replaced: that row is a section, a list item or the document: replace its Title row ...", "a heading needs some text", "no way of writing that text there reads back as the intended document" (`x::` before an indented block in rST), each exit 1 with the file byte-identical.
- `scripts/check.sh` passes (including the block-view page tests and the rST oracle).

## Remainder (`decided (cycle)`)
- The block view's heading edit (`retitled` in `crates/omega-block-view/src/main.rs`) still uses the unchecked `Session::replace`; moving it to `replace_block` would make that edit checked too. Not done: the block view's own tests and page pin its behaviour, and no failure was observed. Recorded in `261018-block-view-skeleton` only if someone picks it up; no new task opened.
- A rST title of East Asian wide characters needs an underline by display width; the width counted is the characters (README, "Replacing a block", known limit).
- Replacing a whole list item or a section as one unit is refused (its paragraph row, or the Title row, covers the common cases); a checked replace of a section's whole text is a separate design (headings inside TEXT change the sections around them).

## Decisions
See README, "Replacing a block in the file's own format".

## Open Fronts
None yet.

## Next Actions
None: closed 2026-12-15.
