Filed as: 261018-block-view-skeleton
FKA:
AKA: block view spike; walking skeleton; first block editor
Legacy index:

keywords: view, editor, spike, blockly, active, usability

Parent: `261011-omega-requirements`
Depends on: `261014-structured-operations` (closed)
Blocks:
Blocked by:
Related: `261014-block-view-readme`; `261016-section-moves`; `261011-spatial-world-view`

# Block view skeleton

A thin, throwaway block view that goes end to end: open a file in a session, show its blocks, call every operation from the page, show what the session says back. The point is to find out where the contract in the README ("Block view") is wrong or missing, not to build the editor.

## Current Reality
- observed (2026-10-18): the operations exist and are tested (`261014-structured-operations`, `261016-section-moves`). The README "Block view" section is proposed and nobody has used it from a view.
- decided (user, 2026-10-18): start building a view, "even if it ends up throw-away", in the manner of a walking skeleton.
- observed: the surface (V7) was unchosen.

## Desired Reality
- A spike crate (`spikes/block-view`) that opens a `.md` or `.rst` file and serves a page showing the blocks as a nested tree.
- From the page: select a block, delete it, move it up or down among its siblings, merge it with the next paragraph, split a paragraph, turn it into a heading or a paragraph, shift a heading, add a paragraph after it, edit a leaf's text, and save the file.
- A refused operation says so and leaves the document alone.
- Buttons for operations that would be refused are greyed out, by trying each on a scratch copy (V5).
- Written up: what the contract got right, what it missed.

## Known Facts / Assumptions / Unknowns
- decided (assistant, spike): a web page, because it can be driven and looked at in the built-in browser and thrown away. The server uses the standard library only, so there is no dependency to decide about.
- unknown: whether the refusals read well enough to show, and whether the ID-only contract is enough to keep a selection sensible.
- unknown: how much the dry run (V5) costs on a large document.

## Models / Forecasts / Risks
- risk: the skeleton becomes the editor. Mitigation: it lives under `spikes/`, and this task ends by deleting it or promoting what survived.

## Transformations
- `spikes/block-view`: a server (session, block tree as JSON, one endpoint per operation, a probe endpoint) and one HTML page.
- `Cargo.toml`: the spike added to `members`.

## Evidence
- The page was run in the browser on a real Markdown file and a real rST file, and each operation was used at least once. Done (see Findings). One operation, split, was only seen refused: the test cut fell inside a link.
- `scripts/check.sh` passes with the spike in the workspace. Done.
- The findings, below. Done.

## Findings
Built and used 2026-10-18: a Markdown one-pager (66 lines) and docutils' `standard.rst` (993 lines, 280 blocks), each served on its own port and driven in the built-in browser. Every operation was reachable from the page. Edits were made to scratch copies, and a saved file differed from its original by only the edits made.

What worked:
- **The contract was enough to build on.** The page holds IDs and nothing else, re-reads the whole tree after every write, and was never out of step with the session. After `retype`, `split` and `merge` it selected the ID the operation returned, as the README says.
- **Refusals reach the user and leave the document alone.** A split inside a link text was refused, the page said so, and the file text was unchanged.
- **The "what can I do here?" probe is feasible** (README V5). It tries ten operations on a scratch copy of the document. On the 24 KB rST file it took 0.16 to 0.23 s per selection in a debug build.
- **Opaque blocks look right as locked blocks.** In the rST file, comments, targets, field lists and directives show as monospace blocks that can be selected and deleted and not opened.
- **A round trip through the page is exact:** paragraph to heading and back restored the document.

What the skeleton showed was missing or wrong:
1. **No way to move a block between sections.** The page can only move a block up or down among its siblings (`move_block` to the neighbouring index). The usual gesture, dragging a block to somewhere else, needs the target container and index from a drop. The operation supports it; the page doesn't, and moving a whole section is `261016-section-moves`.
2. **Refusals say too little (README V4, now confirmed).** "Refused: this can't be written in this format without changing something else" is the same message for a cut through a link, a list next to a list, and an empty marker left behind. The user can't tell what to change.
3. **The Markdown flavor matters to what the user sees.** In the default (CommonMark) flavor a pipe table is a paragraph, so the page happily merged table text with prose. Under another flavor it would be a locked block. The session picks a flavor when it opens, so the view has to show it and let the user choose.
4. **The view needs text it can show and edit.** The session gives a block's source text, which for a heading includes its markers (`## `, or an rST overline and underline), so section labels show raw markup. `split` takes a byte offset into that source text, so the page can only ask the user for a number. A view needs a plain-text form of a block and a way to turn a cursor position in it into the offset `split` wants.
5. **Selection after a delete.** The spike drops the selection. The README's parent fallback is easy and wasn't built.
6. **A heading made from a long paragraph is a one-line heading of the whole paragraph.** That is correct, but a user probably wants to split first. A view should offer retype on a selected piece of text.

After the first run the user found the controls surprising: "up/down" meant three different things. The user's decision (2026-10-18), in terms of a boat's controls, where each control moves along one axis and a few mix both:
- **Up and down** stay as the order axis (earlier and later among siblings). **Out and in** are the depth axis.
- Movement moves all children. There is no action on a heading by itself. To move a section's contents without the section, select the contents and act on them as a group.

What that changed, and what it showed:
7. **The two axes map onto existing operations.** Up and down are `move_block` to a neighbouring index. Out and in are the heading moving past blocks (`shift_heading`, seen from the blocks' side) for a section, and `move_block` to just after (out) or the end of the block above (in) for a quote or list item. The depth actions never reorder the text, which the law for `shift_heading` already checks.
8. **Groups work.** Shift-click selects a run of neighbouring blocks, and "Select contents" selects what is inside a block. A group action is run on a scratch copy first, so it happens completely or not at all. This needed no new session operation, only plans of existing ones (V10 asks whether the session should own this).
9. **Section moves needed a small core change.** `move_block` now moves a section whole, where its level still fits (within its parent, or to a parent of the same level). The existing check already refuses the rest. Changing a section's level is still `261016-section-moves`.
10. **Buttons that can't work say why.** The tooltip of a greyed button holds the reason ("Only a section's first blocks can leave it."), and an enabled one says what it will do ("'gamma' and 1 more leaves 'Sub'"). That answers the surprise better than the labels did.
11. **Block labels needed the title text without its markers.** The page now builds it from the title's text runs, so rST overlines and underlines no longer show.

12. **Section out and in, as the user described them (2026-10-18).** *Out* makes a section a peer just above its parent, with every heading in it moving up a level. *In* makes it the first subsection of the section just below it, after that section's blocks. Run on the one-pager, "The idea" went out to a level-1 section above "Ω: a lossless…" and in again, and the file was identical to the original. Built as `Session::section_out` and `section_in` (`261016-section-moves`).
13. **A block can't move down past a section without also going into it.** The user noticed this on the intro paragraph. The page now says so on the disabled "Down" and points to "In". The user's proposal: compound moves like this should be found step by step, with plain moves first and advanced ones revealed as someone needs them. Recorded in the README as proposed; not built.

Spike details, not findings: a one-request-at-a-time server hung on idle browser connections, so each request is read on its own thread; and the launcher's sandboxed process never bound its port, so the servers were started from the shell and the browser pane attached by URL.

## Next Actions
- Decide what to do with the spike: delete it, or keep it under `spikes/` while the contract changes (items 2 to 4 above are README questions: V4, V8 and V9; item 8 is V10).
- Feed the findings into the README "Block view" section (done for the questions below).
- `.claude/launch.json` was created to attach the browser pane to the spike's servers. It is local tooling; decide whether to keep it.
