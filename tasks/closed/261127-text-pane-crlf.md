Filed as: 261127-text-pane-crlf
FKA:
AKA: Text pane rewrites line endings; CRLF becomes LF; commitFile
Legacy index:

keywords: implementation, historical, view, correctness, fidelity, block-view

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261018-block-view-skeleton`, `261126-locked-blocks`, `261127-crlf-structural-writes`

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
README "Line endings" and the wire document; `crates/omega-block-view/src/eol.rs`, the `lines=lf` field and the Split caret in `main.rs`; `inPage` in `index.html`.

## Evidence
Closed 2026-11-27: text typed in the Text pane or in a block keeps the file's line endings, in the session and in the saved file; structural writes are left to `261127-crlf-structural-writes`.

- A page test types in the Text pane on a CRLF file and a mixed one, saves one, and compares bytes. Other new page tests cover a block edit with a new line, Split, the marked span and caret selection, a streamed reply with CRLF, and a CRLF lock's box. Wire tests cover `lines=lf`, text sent without it, and the Split caret. `eol.rs` has unit tests.
- Red first: with the server and page as at `kupurkvu`, five of the new page tests failed (both Text pane tests, the block edit at its new line, selection and the streamed reply), and two of the new wire tests. The Split and lock box page tests passed there, since the old page counted in the file's own text; they guard the change. The `eol.rs` tests were written with the code.
- `scripts/check.sh` exit 0: 909 cargo tests passed, 0 failed, 4 ignored; clippy and format clean; identity round trip 118/118; rST oracle self-test, 17 files; 41 page tests (34 before).
- Read on a real file (headless Chrome 1280x800): this task file converted to CRLF (52 lines). After editing one heading and typing one new line in the Text pane and saving, the saved bytes differed in those two lines alone, with 53 CRLFs and no bare LF (compared byte for byte, and read with `od -c`). The screenshot showed the selected section marked in the Text pane.
- Not verified: Safari, Firefox or a visible browser; a real send command's CRLF reply (the test calls `setTail` directly).

## Decisions
- decided (user, 2026-11-27): fix this before locked blocks slice 3.
- **proposed** (assistant, not reviewed): the rule in README "Line endings". The page works on LF alone and says so (`lines=lf`); the server restores endings, since it holds the file's text. A mixed file stays editable, with each line keeping its ending. Changed lines next to each other are paired in order, so in a mixed file an insert beside an edit can swap which of them gets the old ending.

## Findings
- read in code, then covered by tests: besides rewriting endings, the old page compared its LF text box with the CRLF file text, so on a CRLF file the Text pane marked no block and its caret selected none.

## Open Fronts
- Structural writes: `261127-crlf-structural-writes`.
- Past 4,000,000 line comparisons between a mixed file's first and last changed lines, they are paired in order without matching.
