Filed as: 261216-block-view-enter-indent
FKA:
AKA: Enter adds the list item indent
Legacy index:

keywords: block view, rST, list item, indent, Enter, continuation prefix

Parent: 261018-block-view-skeleton
Depends on:
Blocks:
Blocked by:
Related: 261216-block-view-checked-text-edits (closed)

# Block view: Enter adds the indent a new line needs

In an rST list item a new line without the item's indent leaves the item, so the checked block edit refused ordinary typing after Enter.

## Current Reality (before)
- observed: Enter in an rST list item block inserted a bare newline; typing on was refused until the operator added the indent.
- observed: a pause right after Enter redrew the block and dropped the empty new line, in any block.

## Desired Reality
Enter starts the new line with the indent, and a pause before typing on keeps it.

## Decision
- decided (user, 2026-12-16, live in chat: "Yes, add indent" to "Should the page add the list item's indent for you on Enter in rST?").
- decided (cycle): it applies wherever the later lines of a block need whitespace indentation to stay in it: rST list items and rST quotes (the same mechanism), and code blocks in containers in either format. Not Markdown paragraphs, where an unindented line continues the block, and not `>` quote prefixes (lazy lines work for paragraphs; a code block in a Markdown quote still needs the `>` typed).
- decided (cycle): a line holding only the indent is left empty by the next Enter; space after the caret is not added to the indent (in code it is kept); Shift-Enter is the same as Enter; Cmd/Ctrl-Enter still sends; paste is not handled.
- decided (cycle): a block whose only change is a trailing new line is not sent yet, so the redraw doesn't take the line from under the caret.

## Transformations (done 2026-12-16)
- `Session::continuation_prefix` (`omega-core`); a leaf's `indent` field in the state ([docs/block-view-wire.md](../../docs/block-view-wire.md)); `indentedNewline` in `crates/omega-block-view/src/index.html`.

## Evidence
- `wire.rs` `a_leaf_carries_the_indent_a_new_line_needs`; 55 passed.
- `tools/page_test.mjs`: five new tests that press a real Enter; the three first written for rST failed before the change. 48 passed (run outside the sandbox, where Chrome starts), checking the file's bytes.
- Rest of `scripts/check.sh` green (identity 173/173, spec gate).
