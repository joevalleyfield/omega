Filed as: 261216-task-item-checkbox-state
FKA:
AKA: tick a checkbox; task list items; GFM task lists; everyday edit trial
Legacy index:

keywords: model, markdown, rst, implementation, active, correctness, usability

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261214-save-whole-edited-view`, `261129-foreign-view-writes`, `261015-operation-spelling-style`, `261016-section-moves`

# A task item's checkbox is part of what it says

An agent keeping a task file through Ω cannot tick a box, and is told it succeeded or gets `[ ] [x]`. The semantic tree has no record of a checkbox.

## Current Reality

Observed on 2026-12-16 with the built CLI on copies of real documents.

The Markdown front end drops the parser's `TASK_CHECKBOX` token in all three flavors: the item's paragraph starts after the box, and no node or attribute holds its state.

- `omega replace -w FILE LIST_ROW` with the list and one box ticked: `unchanged, not written`, exit 0. The file is not changed.
- `omega replace FILE PARAGRAPH_ROW '[x] one'` on `- [ ] one`: exit 0 and writes `- [ ] [x] one`.
- `omega view --as rst` of a task list: the boxes are gone, with no loss code.

### Everyday edit trial

Rows were found with `sem --text`, on copies of `tasks/open/261129-stage-1-styles.md`, `261129-foreign-view-writes.md`, `corpus/rst/sphinx/basics.rst`, `corpus/rst/docutils/table_complex.rst` and small hand-made files.

| Edit | Result | Bytes | Steps and awkwardness |
|---|---|---|---|
| Change a list item's text (also nested, also rST) | works | exact | `replace` on the item's paragraph row |
| Tick `[ ]` to `[x]` | fails | no change, or `[ ] [x]` | no way; both report success |
| Add a paragraph at the end of a section | works | exact (a blank line and the paragraph) | `insert SECTION_ROW INDEX`; INDEX counts the title and every child, which `sem` shows only by depth |
| Add an item to a list (end, middle, nested) | refused: `NotAContainer(Id(29))` | none | only by cutting the list's bytes out by its `sem` range, editing them, and `replace` on the list row (then exact) |
| Add a new section | refused: `Inexpressible(Id(17))` | none | at the end of the last section only: `insert` a paragraph, then `retype heading:2`; nowhere else |
| Change a table cell (GFM, rST grid) | works | exact | `replace` on the table row with the whole table |
| Replace a list item | works for its text | exact | as the first row |
| Delete a list item | works | exact | `delete` on the item row |
| Delete a section | works | exact | `delete` on the section row |
| Replace a whole section | refused, with a clear reason | none | its blocks one at a time |
| Edit a heading title (Markdown, rST underline regrown) | works | exact | `replace` on the `Title` row |

## Desired Reality

A checkbox is part of an item's meaning. It can be seen, changed with one command that changes one byte, and survives the rST view.

## Gap Analysis

An attribute in the model, a command, and a spelling for the box in rST that leaves the reading of ordinary rST alone.

## Acceptance Criteria

- [ ] Every item on which the Markdown front end reads a checkbox has `task` = `open` or `done`, in each flavor, so two documents that differ only in a box have different semantic trees.
- [ ] `replace` of a list with only a box changed writes that change.
- [ ] `omega task [-w] FILE ROW open|done`, ROW being the item or its first paragraph, changes only the byte inside the box; a row with no box is refused in words; an unchanged state writes nothing.
- [ ] `sem --text` shows the box on a task item's row.
- [ ] Markdown to the rST view and back keeps every item's state and text, on constructed cases and on the project's task files; the view is editable (a box ticked in it is saved by `save-view`).
- [ ] rST without Ω's comment reads as before.
- [ ] `replace` that leaves a task item's paragraph beginning with a second box says so on standard error.
- [ ] README says all of the above; `scripts/check.sh` passes.

## Decisions

## Open Fronts

Other gaps from the trial, ranked (none is part of this task):

1. **An item can't be added to a list** (end, middle or nested). `insert` takes only the document or a section. The most frequent refused edit in the trial.
2. **A new section can't be added.** `insert` refuses any heading; `insert` plus `retype` works only where the new section takes no following blocks.
3. **Refusals print internal names** (`NotAContainer(Id(29))`, `Inexpressible(Id(17))`): they give no reason and the number is not the caller's row.
4. **No way to read a block's own bytes**: `sem --text` cuts at 72 characters and `get` answers in the other format, so an agent slices the file by byte ranges.
5. `omega sem ... | head` panics on the closed pipe.

## Next Actions

- Implement, README first.
