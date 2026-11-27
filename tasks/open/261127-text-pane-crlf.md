Filed as: 261127-text-pane-crlf
FKA:
AKA: Text pane rewrites line endings; CRLF becomes LF; commitFile
Legacy index:

keywords: implementation, inception, view, correctness, fidelity, block-view

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261018-block-view-skeleton`, `261126-locked-blocks`

# The Text pane keeps a file's line endings

Typing in the block view's Text pane changes the line endings of a whole CRLF file, which breaks the promise that an edit leaves other text's bytes alone.

## Current Reality
- observed (engineer, 2026-11-27, headless Chrome): on `One.\r\n\r\nTwo.\r\n`, typing one character in the Text pane sent `One.X\n\nTwo.\n`.
- read in code (PM, 2026-11-27, jj `wvmwkkyv`): `doc()` in `crates/omega-block-view/src/index.html` returns the textarea's value, less any streamed reply, and `doCommitFile` posts it whole as `op=text`. A textarea's value gives line breaks as LF. The PM did not rerun the reproduction.
- It affects files with and without locked blocks. The in-place editing box of a locked block keeps CRLF, and makes a lock with mixed line endings read-only (`261126-locked-blocks`, slice 4 record).
- unknown: whether editing a leaf block in the Blocks pane, a streamed reply, `/follow` or undo has the same effect on a CRLF file.

## Desired Reality
An edit in the page changes the line endings of no line the user didn't edit, in the page's session and in the saved file.

## Gap Analysis
The page or the server has to restore each unchanged line's ending, and choose one for new lines. The README doesn't say what a new line gets, or what happens in a file with mixed endings.

## Known Facts / Assumptions / Unknowns
- Retraction and L4 are stated in README "Laws"; check which of them this breaks before wording the fix there.
- unknown: how often the user edits CRLF files.

## Investigations
- Try each page action that sends text on a CRLF file and on a mixed one.

## Models / Forecasts / Risks
- risk: caret and span positions are offsets into the textarea's LF text, while the server's are into the file's text. A fix that changes one side can move marks or edits by one byte per line. Check selection and the marked span on a CRLF file too.

## Transformations
To be set after the investigation. Starts in the README (AGENTS.md).

## Evidence
- A page test that types in the Text pane on a CRLF file and a mixed one, saves, and compares bytes. It fails before the fix.
- `scripts/check.sh` passes, and the saved file has been read with `od -c`.

## Decisions

## Open Fronts

## Next Actions
- Run the investigation, then describe the rule in the README.
