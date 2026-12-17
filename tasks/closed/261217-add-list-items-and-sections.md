Filed as: 261217-add-list-items-and-sections
FKA:
AKA: append to a document; add item; add section; insert into a list; everyday edit trial gaps 1-3
Legacy index:

keywords: model, markdown, rst, implementation, historical, usability, correctness

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261216-task-item-checkbox-state`, `261016-section-moves`, `261015-operation-spelling-style`

# Add an item to a list, and a section to a document

A document of record grows mostly by appending. An agent working through Ω can't add an item to a list, or a new section, with one command.

## Current Reality

Observed in the everyday edit trial (`261216-task-item-checkbox-state`):

- `omega insert` on a list row is refused with `NotAContainer(Id(29))`. It can be done by replacing the whole list, in three steps.
- No command adds a section. `insert` refuses headings; `Session::insert_section` exists and only the block view calls it.
- Refusals print internal names and internal numbers, which are not the caller's rows.

## Desired Reality

One checked command adds an item at the end, in the middle or under an item, spelled as the list is. One command adds a section, with its first text. A refusal says why in words, naming the caller's rows.

## Gap Analysis

A session operation that adds an item, CLI forms for it and for sections, and words for refusals. No existing accepted command may write anything different.

## Acceptance Criteria

- [x] An item is added at the start, middle and end of a bullet or ordered list, top level, nested or in a quote, in Markdown and rST, LF and CRLF, with the list's marker, numbering and blank-line spacing.
- [x] Task lists take a new item with or without a box, in Markdown and under `.. omega:tasks`.
- [x] An item with no sublist can be given one.
- [x] A section, optionally with its first text, is added from the CLI.
- [x] A refused write leaves the file untouched and says why in words.
- [x] README says all of the above; `scripts/check.sh` passes.

## Decisions

All `decided (cycle)` (engineer, 2026-12-17); README "Adding items and sections" has them in full.

- `insert` takes a list row and adds one item; this was a refusal before, so no accepted command changes. INDEX also takes `end`.
- TEXT is the item without its marker. A TEXT that is only a list is refused, not guessed at.
- `insert ITEM_ROW sub TEXT` adds under an item. `insert ITEM_ROW INDEX '- x'` keeps writing what it wrote (a blank line before the list), so the new tight form has its own spelling.
- `insert-section FILE ROW INDEX|end TITLE [TEXT]` wraps `Session::insert_section`; title and first text are one write.
- Refusals of `insert`, `insert-section`, `move`, `split`, `merge`, `retype`, `shift` and `delete` are words with the caller's rows. The one test that pinned `Locked(` now pins the sentence.

## Evidence

- One command adds a list item or a section; observed on 2026-12-17.
- `crates/omega-cli/tests/add.rs`, 9 tests (each item case also in CRLF).
- A sweep adding an item at the start, middle, end and under the last item of every list in 177 repository documents, in scratch copies: 4,888 of 4,904 inserts accepted (Markdown and rST), and no other line changed except renumbering, a moved-over continuation line, and a last line that gained its ending. The 16 refusals are in the parser-bug demos under `docs/upstream/panache/` and in `261013-panache-local-fixes.md` (ordered lists that start on another item's marker line). The same over CRLF copies left no mixed endings.
- By hand on copies of a task file, `AGENTS.md`, a CRLF document and two corpus rST files: only the added lines and renumbered markers changed. docutils reports the same number of messages before and after (98 on `basics.rst`, 9 on `standard.rst`) and none on a constructed file with nested task lists.
- `scripts/check.sh`: every step passed inside the sandbox (1206 tests) except the page test, where Chrome can't start; `node tools/page_test.mjs` outside it: 48 passed.

## Open Fronts

- The block view adds no list items (`261018-block-view-skeleton`); `Session::insert_item` is there for it.

## Next Actions

None.
