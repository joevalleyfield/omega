Filed as: 261217-add-list-items-and-sections
FKA:
AKA: append to a document; add item; add section; insert into a list; everyday edit trial gaps 1-3
Legacy index:

keywords: model, markdown, rst, implementation, active, usability, correctness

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

- [ ] An item is added at the start, middle and end of a bullet or ordered list, top level, nested or in a quote, in Markdown and rST, LF and CRLF, with the list's marker, numbering and blank-line spacing.
- [ ] Task lists take a new item with or without a box, in Markdown and under `.. omega:tasks`.
- [ ] An item with no sublist can be given one.
- [ ] A section, optionally with its first text, is added from the CLI.
- [ ] A refused write leaves the file untouched and says why in words.
- [ ] README says all of the above; `scripts/check.sh` passes.

## Next Actions

README, then implementation and tests.
