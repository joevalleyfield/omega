# Ω Workboard

> **Status:** Stage 0 implementation: front ends, semantic tree, sessions, checked writes and cross-format views are built; styles and loss codes are not
> **Last Sync:** 2026-11-27

## Current Focus (manual triage)

*PM cycle, 2026-11-27 (after slice 4).*

1. **The Text pane's line endings** (`261127-text-pane-crlf`, proposed by the
   engineer and the PM to come first). Typing one character there on a CRLF file
   sent the whole file back with LF endings. It changes bytes the user didn't
   edit, with or without a lock, and the page's description doesn't warn of it.
2. **Locked blocks, slice 3** (`261126-locked-blocks`, the rST form). It is the
   last slice. It starts in the README with what the marker records, and then
   the task's README and Status check can close.
3. **Measure the known failing shapes** in harvested messages
   (`261126-lossy-markdown-parses`). It needs no further decision and should
   guide which parser causes to fix.

Slice 4 landed this cycle: the block view marks a locked block, explains it,
shows how far it reaches before a delete, offers its details and a report to
copy, and edits its raw text in place. The cause codes, the page's wording and
layout, and the report's contents are the engineer's **proposals**. PM review:
`scripts/check.sh` rerun (exit 0; 898 passed, 0 failed, 4 ignored; 34 page
tests) and two of the engineer's headless Chrome screenshots read. The PM didn't
try the page by hand, and no browser other than headless Chrome has run it.

Writes can still go wrong where a lock ends too early (an HTML comment or code
fence left open across a blank line) or where a parse prints back and misreads
the text. Such a lock can now be moved or deleted, apart from the text that
belongs with it. The advice to use a copy or version control stands.

Landed 2026-11-26: the `toas-omega` block-view and core work (Send, Cancel,
following the file, adding blocks, `insert_section`, math), with fixes for four
review findings: other sites' requests, script in the preview, Cancel stopping a
later run, and a conflict with no way out. They weren't tried by hand in the
built-in browser. Two smaller findings stay open (`261126-toas-omega-review`:
Send through a block can point inside the next block's indentation, and a run
outlives the server).

Done earlier on 2026-11-26: a fence quoted in a list item prints back
(`261126-fence-in-quoted-list-item`; PM reran `scripts/check.sh` and the
Markdown round trips).

**Waiting on the user:**

- **Slice 4 proposals** (README "Cause codes" and "Locked blocks in the page")
  are unreviewed: five `lock-` codes, a notice before delete in place of a
  dialog, and a copied report that includes the locked text. The code set stays
  questioned.
- **How far a lock reaches** (`261126-locked-blocks`, Open Fronts). The engineer
  saw typing `- - > ` before one paragraph between two lists lock 14 lines, and
  a short file ending in a failing shape lock whole (cause not analyzed). No
  rule was changed.
- **Slice 2 proposals** (README, "Writes around a lock") are unreviewed.
  Whether `enclose_section` may take in a lock is open.
- **Decided rules with effects that may surprise** (no change made): two locks
  can't become neighbors, so the only open block between them can't be moved or
  deleted; and a large lock is deleted whole.
- **Long loose lists** (`261126-locked-blocks`, Open Fronts). The decided
  list-item edge rule locks a whole long loose list when any part of it fails.
  Nothing waits on this. (Blocks after a locked heading staying in the previous
  section was allowed by the user on 2026-11-26.)
- **Upstream drafts 11 and 12** (`docs/upstream/panache/`) are the user's to
  post or not.
- **README "Block view"** is still proposed (`261014-block-view-readme`).
- **Stage 1 styles** have no task. They block `261015-operation-spelling-style`,
  and the Status table lists styles and loss codes as not implemented.

## 0. Focus Queue

<!-- WORKBOARD:NOW:START -->
- **[`261011-omega-requirements`]** `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c...
- **[`261011-spatial-world-view`]** Capture the original idea that led to Ω: a Godot world that projects the user's working collection, where items can be progressed. It's parked until Ω... ⚠️ Stale
- **[`261011-style-scope-policy`]** Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document. ⚠️ Stale
- **[`261013-panache-local-fixes`]** One local branch per bug, based on upstream `main`, each passing Panache's full validation command and containing: a golden parser fixture (and snapsh...
- **[`261014-block-view-readme`]** A README section "Block view" (labelled *Proposed* until the user accepts it) that settles: **which nodes are blocks** and how inline content is shown... ⚠️ Stale
- **[`261015-operation-spelling-style`]** A written node follows the document's style when it has one: its selector decides the bullet character, heading form, emphasis marker and so on; when ...
- **[`261016-section-moves`]** A way to move a whole section so that the caller says its relation to the new neighbours (sibling, child, or the parent of a range) and not a level, w...
- **[`261018-block-view-skeleton`]** A crate (`crates/omega-block-view`, first a spike under `spikes/block-view`) that opens a `.md` or `.rst` file and serves a page showing the blocks as...
- **[`261101-math-expressions`]** An expression node with an AST over a small grammar (sums, products, powers, fractions, roots, sub/superscripts, functions, relations, composition). N...
- **[`261108-harvest-conversation-examples`]** A local tool (`tools/harvest.py`, standard library only) that reads the three formats into one stream of messages (source, session, role, kind, text),...
- **[`261126-locked-blocks`]** A file with text the front end can't read faithfully opens. That text is one or more locked blocks, and the rest works as before. No write acts on pos...
- **[`261126-lossy-markdown-parses`]** No Markdown input loses or reorders bytes, and none that does can reach a write.
- **[`261126-toas-omega-review`]** The block view acts only on requests from its own page, a document's text can't run script there, and the other findings are fixed or accepted by the ...
- **[`261127-crlf-structural-writes`]** Lines a structural write adds or respells in a CRLF file end in CRLF.
- **[`261127-text-pane-crlf`]** An edit in the page changes the line endings of no line the user didn't edit, in the page's session and in the saved file.
<!-- WORKBOARD:NOW:END -->

## 1. Relationship Tree

<!-- WORKBOARD:RELATIONSHIP_ROOTS:START -->
`261011-omega-requirements`
<!-- WORKBOARD:RELATIONSHIP_ROOTS:END -->

<!-- WORKBOARD:RELATIONSHIP_TREE:START -->
- `261011-omega-requirements`: `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c... (related `261012-omega-core-stage-0`, `261011-evaluate-panache-markdown-front-end`, `261011-choose-rst-concrete-syntax-parser`, `261011-spatial-world-view`, `261011-style-scope-policy`)
  - `261011-style-scope-policy`: Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
  - `261013-panache-local-fixes`: One local branch per bug, based on upstream `main`, each passing Panache's full validation command and containing: a golden parser fixture (and snapsh... (related `261012-cross-format-projection`, `261011-evaluate-panache-markdown-front-end`)
  - `261014-block-view-readme`: A README section "Block view" (labelled *Proposed* until the user accepts it) that settles: **which nodes are blocks** and how inline content is shown... (depends on `261014-structured-operations`; related `261014-structured-operations`, `261015-operation-spelling-style`, `261011-spatial-world-view`)
  - `261015-operation-spelling-style`: A written node follows the document's style when it has one: its selector decides the bullet character, heading form, emphasis marker and so on; when ... (depends on `261014-structured-operations`; blocked by `stage 1 styles`; related `261011-style-scope-policy`, `261014-block-view-readme`)
  - `261016-section-moves`: A way to move a whole section so that the caller says its relation to the new neighbours (sibling, child, or the parent of a range) and not a level, w... (depends on `261014-structured-operations`; related `261014-block-view-readme`, `261015-operation-spelling-style`)
  - `261018-block-view-skeleton`: A crate (`crates/omega-block-view`, first a spike under `spikes/block-view`) that opens a `.md` or `.rst` file and serves a page showing the blocks as... (depends on `261014-structured-operations`; related `261014-block-view-readme`, `261016-section-moves`, `261011-spatial-world-view`)
  - `261101-math-expressions`: An expression node with an AST over a small grammar (sums, products, powers, fractions, roots, sub/superscripts, functions, relations, composition). N... (related `261018-block-view-skeleton`, `261015-operation-spelling-style`, `261011-style-scope-policy`)
  - `261108-harvest-conversation-examples`: A local tool (`tools/harvest.py`, standard library only) that reads the three formats into one stream of messages (source, session, role, kind, text),... (related `261101-math-expressions`)
  - `261126-locked-blocks`: A file with text the front end can't read faithfully opens. That text is one or more locked blocks, and the rest works as before. No write acts on pos... (related `261126-lossy-markdown-parses`, `261126-fence-in-quoted-list-item`, `261018-block-view-skeleton`)
  - `261126-lossy-markdown-parses`: No Markdown input loses or reorders bytes, and none that does can reach a write. (related `261126-fence-in-quoted-list-item`, `261013-panache-local-fixes`, `261018-block-view-skeleton`)
  - `261126-toas-omega-review`: The block view acts only on requests from its own page, a document's text can't run script there, and the other findings are fixed or accepted by the ... (related `261018-block-view-skeleton`, `261126-locked-blocks`)
  - `261127-crlf-structural-writes`: Lines a structural write adds or respells in a CRLF file end in CRLF. (related `261127-text-pane-crlf`, `261015-operation-spelling-style`)
  - `261127-text-pane-crlf`: An edit in the page changes the line endings of no line the user didn't edit, in the page's session and in the saved file. (related `261018-block-view-skeleton`, `261126-locked-blocks`, `261127-crlf-structural-writes`)
<!-- WORKBOARD:RELATIONSHIP_TREE:END -->

## 2. Inbox

<!-- WORKBOARD:INBOX:START -->
- _Inbox is empty._
<!-- WORKBOARD:INBOX:END -->

## 3. Recent Closures

<!-- WORKBOARD:CLOSED:START -->
- **[`261126-fence-in-quoted-list-item`]** Closed 2026-11-26: the fence opener is fixed in the fork (two local commits), the reported input and its variants print 
- **[`261014-structured-operations`]** Closed 2026-10-15. Commits (jj), in order: `8bac0353` laws and delete; `c737693c` insert and move; `633aebc5` split and 
- **[`261012-rst-tabs-inside-lines`]** - `tab_after_bar` un-ignored and passing; `tests/tabs.rs` has a case per marker (bullet, enumerator, field, option, `..`
- **[`261012-rst-tables`]** - Oracle 14/14 (or every remaining divergence documented); tests pass; `scripts/check.sh`; operator check of `omega tree
- **[`261012-rst-line-and-doctest-blocks`]** - Tests pass; oracle before and after; `omega roundtrip rst` 14/14; `scripts/check.sh`; operator check of `omega tree` o
- **[`261012-rst-inline-markup`]** - Tests from docutils for each rule; oracle inline comparison on the corpus; `scripts/check.sh`; operator check of `omeg
- **[`261012-omega-core-stage-0`]** - **L2 through Ω:** `flush(embed(x)) = x` for every corpus and dogfood document, Markdown (all three flavors) and rST; p
- **[`261012-cross-format-projection`]** - Unit tests per projector: each vocabulary construct spelled in default style; escaping; carriers encode and decode exa
- **[`261011-scaffold-rust-workspace`]** Build, test, clippy and fmt all pass on the empty workspace; `cargo llvm-cov` reports 66.67% regions, and `omega` prints
- **[`261011-scaffold-project-disciplines`]** Workboard sync ran cleanly: 4 open, 0 inbox, 1 closed, tree rooted at `261011-omega-requirements`.
<!-- WORKBOARD:CLOSED:END -->
