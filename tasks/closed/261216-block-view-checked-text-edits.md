Filed as: 261216-block-view-checked-text-edits
FKA:
AKA: block view checked edits
Legacy index:

keywords: block view, replace_block, checked write, title edit, text pane, views don't own truth

Parent: 261018-block-view-skeleton
Depends on:
Blocks:
Blocked by:
Related: 261215-cli-replace-own-format (closed); 261018-block-view-skeleton

# Block view: make its text edits checked

The CLI's `omega replace` keeps an edit only if the document reads back as the old one with just that block changed; the block view's text edits still use the unchecked `Session::replace`, so the page can let an operator produce a document that no longer reads as intended.

## Current Reality (before)
- observed (2026-12-16): the block view called the unchecked `Session::replace` for the title, block, locked-block and whole-text writes.
- observed: a setext Markdown title edited to `- x` made the section vanish and the page said `ok`.
- observed: the page's typing relies on structure changes being accepted (`- >       ` locks a paragraph, a blank line splits one, `# ` makes a heading).

## Desired Reality
A typed edit that keeps a block the same kind is checked; one that changes its kind is accepted and says what it became; refusals change nothing and are in plain words.

## Decision
- decided (user, 2026-12-16, live in chat: "Yes, do that" to "Check a typed block edit only when it reads as the same kind of block?"): same-kind block `op=replace` goes through the checked path, a refusal shows the reason; a change of kind is accepted as before and the page's note says what changed. The Text pane (`op=text`), Undo and `/follow` stay unchecked. Contract: [docs/block-view-wire.md](../../docs/block-view-wire.md).

## Transformations (done 2026-12-16)
- `op=title` goes through `Session::replace_block` on the Title row.
- Block `op=replace` goes through the new `Session::replace_typed` (`crates/omega-core/src/session/replace.rs`).
- decided (cycle): the block write checks the text as typed (container prefixes included, as `Session::text` gives it) instead of calling `replace_block`, which takes unprefixed text and would have prefixed quote and item lines twice and rewritten line endings. The check is the same one: every other row reads as before, and the block stays one block of its kind.
- decided (cycle): "same kind" is the old and new text each read on their own, container prefix removed. An edit the in-context check accepts is silent whatever it reads as alone.
- decided (cycle): a locked block that becomes readable is accepted with a note; emptying a block is accepted with "This paragraph was removed."; the note hangs below the header so it doesn't move the line being typed (two existing lock tests failed on that shift).

## Evidence
- `wire.rs`: `a_title_that_would_not_read_as_a_title_is_refused_and_changes_nothing`, `a_block_edit_that_would_change_its_neighbours_is_refused`, `a_block_edit_that_changes_the_kind_is_accepted_and_says_so`, `a_block_edit_inside_a_container_is_checked_and_written_as_sent`, and the lock test's note; 54 passed (the new refusal and note tests red first).
- `tools/page_test.mjs`: two new tests (the note; refusal, text kept, put back), 43 passed, run outside the sandbox because Chrome does not start inside it. Rest of `scripts/check.sh` green (identity 172/172, 652 + 672 spec examples).
- Character-by-character typing probe over HTTP (md and rST; paragraph, quote, list item): refusals are transient (`1.` before `1. o`) except the two noted below.
- Operator check on copies of AGENTS.md, a CRLF corpus file and rST files: same-kind edits changed only the typed lines (CRLF kept), a heading and a split reported themselves, an unindented line in an rST list item was refused with the file unchanged and accepted once indented.

## Known limits (not blockers)
- In an rST list item, a new line without the item's indent is refused until indented; leaving the box first puts the old text back. Before, it was written and broke the list. Superseded for Enter by `261216-block-view-enter-indent` (user, 2026-12-16): the page now adds the indent; pasted lines still need it.
- An rST paragraph given a closing `::` before an indented block is refused (it would make that block literal); the Text pane can do it.
