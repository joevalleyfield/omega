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

## Current Reality
- observed (2026-12-16): `crates/omega-block-view/src/main.rs` calls `Session::replace` in four places: `write_text` (op `text`, Undo, `/follow`; and the smallest-block write behind it), `op=title`, `op=replace` on a block, `op=replace` on a locked block.
- observed: a setext Markdown title edited to `- x` made the section vanish: the file became a list and the page said `ok`.
- observed: the page's own typing relies on acceptance of edits the checked path refuses: typing `- >       ` into a paragraph locks it and the page tests pin that (`tools/page_test.mjs`, "typing that locks a paragraph keeps the caret"), a blank line splits a paragraph, `# ` makes a heading.

## Desired Reality
Every block-view write that is meant to change one block or one title is checked, and a refusal is shown to the operator in plain words with nothing changed.

## Gap Analysis
- Title edit: no conflict with pinned behaviour; moves to `replace_block` on the Title row.
- Block edit (`op=replace`), the file Text pane (`op=text`), Undo and `/follow`: these are source-text writes. Undo and `/follow` restore or take a whole text, so a check against "old document with one block changed" cannot hold. For the typed block edit and the Text pane, the checked path would refuse intentional structure-changing typing (a heading, a lock, a list marker) that the page lets happen, including intermediate states while typing.

## Known Facts / Assumptions / Unknowns
- Verified: `replace_block` refuses `Heading`, `LockedContent`, `Container` and locked targets, which are all outcomes of ordinary typing in the page today.
- Unknown: whether the operator wants typing to be allowed to restructure the document from a block box, or wants the block box limited to the block's own text with structural changes made through the structure actions.

## Transformations
- Done 2026-12-16: `op=title` goes through `Session::replace_block` on the Title row (`retitle`, `why_replace` in `crates/omega-block-view/src/main.rs`); the page's own copy of the heading rewrite is gone. `docs/block-view-wire.md` says so.
- Open: block `op=replace` and the Text pane (see the blocker below).

## Evidence
- `wire.rs` `a_title_that_would_not_read_as_a_title_is_refused_and_changes_nothing` (red before the change: the section vanished; green after); existing title tests (CRLF underline growth, new title) unchanged and green.

- `scripts/check.sh` green through the spec gate (identity 172/172, 652 + 672 spec examples); the page test needs Chrome, which would not start inside the sandbox, so `node tools/page_test.mjs` was run outside it: 41 page tests passed. wire.rs 51 passed.
- Operator view, over HTTP on copies of real files: AGENTS.md and a CRLF corpus file (ATX title `- x` is a valid title, accepted; rename kept CRLF), an rST file (`- x` refused with "Refused: written as a heading, that text would not read as just this title ... Nothing changed.", file unchanged; a longer title grew its underline to 31 characters).
- decided (cycle): Undo and `/follow` stay unchecked source-text writes (they restore or take a whole text, so no one-block check applies); see the wire doc.

## For you (Tim)
Blocker, product choice (not decided here): should a typed block edit (`op=replace`) be checked? Checking it refuses typing that makes a heading, a lock or a list marker inside a paragraph box, which `tools/page_test.mjs` pins today. Recommendation (an idea of mine, because it keeps the invariant without losing the typing the page was built around): keep the Text pane and typing unchecked, since they are source editing and the result is by definition what the text reads as; check `op=replace` only when the new text reads as the same kind of block, and otherwise accept it but say in the note what changed ("this paragraph is now a heading"). Needs your yes before the page tests change.
