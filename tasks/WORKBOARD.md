# Ω Workboard

> **Status:** Stage 0 implementation: front ends, semantic tree, sessions, checked writes and cross-format views are built; styles and loss codes are not
> **Last Sync:** 2026-11-26

## Current Focus (manual triage)

*PM cycle, 2026-11-26 (evening).*

1. **Locked blocks, slice 2: writes** (`261126-locked-blocks`, under
   `261126-lossy-markdown-parses`). Slice 1 landed this cycle: a file with text
   that fails the checks opens with that text locked, and no ID names anything
   inside a lock. The reported `- - > quoted text` file now places the later
   paragraph correctly. Slice 2 finishes what the user decided for editing
   around locks; it starts in the README. Today a lock, or a section holding
   one, can't be moved or deleted. Deleting the last open block beside a lock
   can also be refused. Slices 3 (rST form) and 4 (block view) follow.
   Writes can still go wrong where a lock ends too early (an HTML comment or
   code fence left open across a blank line) or where a parse prints back and
   misreads the text, so the advice to use a copy or version control stands.
   Measuring how often the known shapes occur in harvested messages needs no
   further decision and should guide which parser causes to fix. The PM
   suggests including the GFM math fence in a quote found this cycle, since
   Ω's CommonMark projector can write that shape.

PM review of slice 1: `scripts/check.sh` rerun (858 passed, 0 failed, 4
ignored; 17 page tests). `omega sem` on the reported input shows the lock over
line 1. In 72 generated inputs that repeat the failing text's last word in later
paragraphs, no open block began inside the failing shape; this is a narrow probe
of a risk the engineer inferred and did not test.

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

- **Two consequences of locked blocks** (`261126-locked-blocks`, Open Fronts).
  Blocks after a heading caught in a lock stay in the previous section, which
  starts to matter when slice 2 lets sections carry locks. The decided
  list-item edge rule also locks a whole long loose list when any part of it
  fails.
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
