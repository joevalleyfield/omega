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

14. **Drag and drop with every zone marked works (2026-10-18, user's suggestion).** Dragging a block, a group or a section shows a thin slot in every gap among the children of every container, painted as the server's check of each comes back: green allowed, hatched red refused, blue "where it was". Hovering a zone says what dropping there does ("section 'Views' goes into the document, first, before …") or why it can't. A real mouse drag worked in the browser; a drop onto a zone not yet checked is checked first. On the one-pager (106 zones) a paragraph has 43 allowed zones and a section 8; on the 993-line rST file all 357 zones take about 8 s in a debug build (22 ms each), nearest first.
15. **The refusal reasons can mostly be named exactly.** The generic message covered most refusals at first. Structural rules cover almost all of them now, and the message is specific: a list holds only items; blocks come before a section's subsections so they can't follow one; a section can't go in front of blocks, or inside a quote or item; a list item's first block shares the marker's line; a section keeps its level when dropped (the only case that still needs the "level" explanation). That is the answer to V4: most reasons are structural and cheap to state.
16. **Undo works by putting the old text back.** The server keeps the document text before each change and restores it with a whole-document `replace`. In two trials the restored file was identical to the original. Whether untouched blocks keep their IDs across an undo is not yet measured. This is V3's cheapest answer, and it needs no new session operation.
17. **The page showed two limits of the one-button moves.** Out on a section's first blocks puts them in the previous section, and In was defined by tree siblings, so it couldn't undo that. In now follows reading order and is the exact inverse. Out on a middle subsection, jumping above its parent, loses its position (In returns it as the first subsection). The user chose to do drag and drop before deciding the final semantics of these.

18. **What a drag becomes (2026-10-18).** The page now shows the session calls an action runs: a preview while hovering a drop zone, and a log of what each action ran. On the one-pager: dropping a paragraph into another section is one call, `move_block(#24, into #42, index 1)`; moving it later within its own container is one call too, with the index counted after it has left; dropping a group of two is two calls in order, `move_block(#26, into #10, index 2)` then `move_block(#37, into #10, index 3)`; a section dropped among its siblings is one call. Undo is `replace(document, the text from before the last change)`. So the explicit zones need nothing beyond `move_block`; `shift_heading`, `section_out` and `section_in` are only behind the Out and In buttons.
19. **Undo now reselects what was selected before the change.** The page lost the highlight, so a restoration was hard to follow. The server records where the selected blocks sit in the document (their positions in document order) with each saved text. The same text gives the same tree, so after an undo the same positions name the same blocks. Checked: undoing a section drop highlights the section again.
20. **List items can't be moved.** `delete` takes a list item, but `move_block` requires the block's parent to be the document, a section, a quote or a list item, and a list is none of those, so reordering items, moving an item to another list, and nesting or un-nesting items are all refused. It was never written down as a limit. The drop zones inside a list say "A list holds only items. Drop into one of its items." (Dropping a block into an item works.) Recorded in the README (V11) as work still to do.

21. **Conversion by destination, built in the core (2026-10-18).** The user wanted fluid conversion between paragraphs, items and lists based on the container something is dropped into. `Session::move_block` now does it: a block dropped into a list becomes an item (a new item, with the list's marker); an item dropped into a list stays an item and takes that list's marker; an item dropped anywhere else becomes the blocks it held (its ID is gone); moving a list's only item takes the emptied list with it. This also makes list items movable (finding 20, V11). `laws::move_convert` checks it over both corpora: Markdown 2064 of 2616 attempted conversions accepted, rST 197 of 228, none violating (every node keeps its ID and kind except the item that dissolves and a list it empties; at most one new item; the result is where it was sent). The page's zones inside lists are now allowed, the hover note says "…and becomes an item" or "…and becomes plain blocks", and the log shows one `move_block` per block. Run in the page on the one-pager: a paragraph dropped between two items became an item, an item dropped into a section became a paragraph, and two undos restored the file exactly.
22. **Numbered lists are not renumbered.** Moving an item into a numbered list leaves the numbers out of order (`1. one`, `2. b`, `2. two`), which Markdown accepts and rST refuses. Moving the first item out of a numbered list changes its starting number, which the check refuses. Both are real limits and are named in the README.
24. **Enclose built (2026-10-18).** `Session::enclose(ids, Enclose::{Quote, Item, List})` wraps neighbouring blocks: a quote around all, one list with one item holding all, or one list with an item for each. Sections and list items are refused. `laws::enclose` checks it on both corpora (every node keeps its ID and kind; exactly the wrapper nodes are new; the wrapper sits where the blocks were, with them inside in order): Markdown 656 of 2817 attempts accepted, rST 208 of 606, none violating. rST spells a quote as indentation, so the same call tries a `> ` prefix and a four-space indent and the check picks the one that reads back right. The page has an Enclose row (As quote, As item, As list) that leaves the wrapper selected; on the one-pager, quote, quote again, then list gave `- > > Markup…`, and three undos restored the file byte for byte. The bare "item" the user described is not a state: it is always created with its list.

25. **Keyboard move works (2026-10-18).** With blocks selected, `m` picks them up and marks every place they can go, as a drag does; the cursor starts at the place they already are. Down and Up (or `j`, `k`) step to the next or previous allowed place; Out and In (Left and Right, or `h`, `l`) step to the nearest allowed place that is shallower or deeper; Enter drops (one `move_block` per block, same as a drag, shown in the Commands panel); Escape puts them down with nothing changed; `u` undoes. Run in the page on the one-pager: `m`, Down, Down, Down, Down, Right put the cursor inside the first list item; Right from a list's first gap goes into the item, as expected; Escape left the file identical (undo count 0). So select and move is the one primitive and the keys are only a way of choosing the zone. The Order and Depth buttons are still in the panel: Out and In on a section (`section_out`, `section_in`) change heading levels and have no zone equivalent (V1), so removing them now would lose those two operations. The user decides whether the buttons go.

26. **Enclose as a section built (2026-10-18).** `Session::enclose_section(ids, title)` puts neighbouring blocks under a new heading. A section runs to the next heading of its level or higher, so the blocks must be the last plain blocks of their section or the document, else the section would take the ones after too; that is refused with its reason ("select through the last block of the section"). The level is the following subsections' level, or one deeper than the parent. The heading is spelled by the front end (`heading_spellings`; rST adds a new underline style when the level has none). `laws::enclose_section` checks it on both corpora (every node keeps its ID and kind; exactly a section, title and title text are new; the section is where the blocks were and holds exactly them): Markdown 143 of 983 accepted, rST 48 of 190, none violating. In the page, "As section…" asks for a heading; run on the one-pager, the first paragraph went under "## Intro" and an undo restored the file; a block followed by another block was refused with the reason.

27. **Numbered lists are renumbered (2026-10-18), answering finding 22.** `move_block` and `delete` now rewrite the digits of a numbered list's markers so it keeps counting up by one from its first number (the list's `start`, so moving the first item out no longer changes it). A new item takes its place in the count; the lists an item leaves and one it joins are both fixed; a delete closes the gap. The rewrite is part of the candidate text, so the usual check covers it. The law checks hold it: `laws::move_convert` and `laws::delete` fail if a list that counted by one before no longer does after, from the same number. Both corpora pass; accepted conversions went up a little (Markdown 2077 of 2616, was 2064; rST 200 of 228, was 197). Pinned: items arriving, reordering and leaving, and a delete, in both formats. Still not renumbered: lists marked by letters or roman numerals, and lists a change doesn't touch.

28. **Items nest and un-nest (2026-10-18), answering V11's last item.** `Session::nest_item(id)` makes an item a child of the item before it (the last item of that item's last list, or the first of a new list at its end); `Session::unnest_item(id)` makes a nested item a sibling right after the item it is in, only when it is the last item of a nested list that ends its item (else the items after it would change parent and reading order would change). `laws::nest_item` checks both on the corpora: the tree is what a fresh embed gives, numbered lists still count, every node keeps its ID, kind and reading order (one list may appear or vanish), and the item lands where sent. Markdown 1302 of 3268 attempts accepted (85 nested items couldn't come back out: lazy continuation lines), rST 78 of 218 (none stuck). Two things found on the way: a new item's marker was copied with the neighbour's indentation (list items' spans can start at the line start), fixed in `list_marker`; and a lone item's list leaves with a blank line before it, so nest then un-nest returns the same text on clean lists but may change blank lines between items elsewhere. The page's In and Out on items call them (a group nests in order, comes out last-first), with exact refusal reasons. Run on the one-pager: In nested the second Views item under the first, Out brought it back, two undos restored the file.

23. **Next, as the user and I agreed (2026-10-18); the keyboard cursor is done, see finding 25.** Enclose (done for list, item, quote: finding 24; section still open, README V12), then a keyboard zone cursor (select, press `m`, step between allowed zones, Enter to drop), with Up, Down, Out and In as keys that step to the neighbouring zone at the same, deeper or shallower depth. The control panel keeps only what isn't a move: heading or paragraph, merge, split, add, replace, delete.

Spike details, not findings: a one-request-at-a-time server hung on idle browser connections, so each request is read on its own thread; and the launcher's sandboxed process never bound its port, so the servers were started from the shell and the browser pane attached by URL.

## Next Actions
- Decide what to do with the spike: delete it, or keep it under `spikes/` while the contract changes (items 2 to 4 above are README questions: V4, V8 and V9; item 8 is V10).
- Feed the findings into the README "Block view" section (done for the questions below).
- `.claude/launch.json` was created to attach the browser pane to the spike's servers. It is local tooling; decide whether to keep it.
