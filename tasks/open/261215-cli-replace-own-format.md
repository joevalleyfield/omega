Filed as: 261215-cli-replace-own-format
FKA:
AKA: omega replace; own-format block replace; rename a heading from the CLI
Legacy index:

keywords: cli, view, implementation, active, usability, agents, write, heading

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
To be filled at closure.

## Decisions
See README, "Replacing a block in the file's own format".

## Open Fronts
None yet.

## Next Actions
README section, tests, implementation.
