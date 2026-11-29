# Ω Workboard

> **Status:** Stage 0 implementation: front ends, semantic tree, sessions, checked writes and cross-format views are built; styles and loss codes are not
> **Last Sync:** 2026-11-29

## Current Focus (manual triage)

*PM cycle, 2026-11-29 (after fixing review findings 5 and 6). The first item
below dates from 2026-11-28 and is unchanged.*

1. **Decide on the parked marker-line fix** (`261126-lossy-markdown-parses`,
   Decisions; waiting on the user). Nothing landed, so `omega` in the fork and
   the default line still read marker-line indented code as two blocks. The fix is
   on the local branch `parked/indented-code-on-marker-line` in both
   repositories. Engineer's measurements: on 8,819 real documents, 12 parses
   change in each of CommonMark and GFM, all to match both references, and the
   damaging code-block deletes and moves measured on those 12 stop. On 288,770
   generated inputs, 77 CommonMark and 393 GFM newly fail to print back, 15 GFM
   newly panic and 12 in each flavor lose a right block structure. Some code
   values that were right become wrong (in documents already misread), and some
   moves are newly accepted whose result the references read differently. The
   PM didn't rerun these. On the default line the PM ran `scripts/check.sh` in
   the sandbox: 931 passed, 0 failed, 4 ignored, 128/128 round trips exact; the
   page test didn't run because Chrome can't start there. The task's acceptance
   criteria for this fix were written after the work, and three are not met: new
   failures on generated inputs, `scripts/check.sh` on the parked tree (the page
   test passed only when run separately, outside the sandbox) and seeing every
   added test fail without its fix. The engineer's first report overstated the
   last and claimed task text that hadn't been written; the PM's review caught
   the missing criteria.
2. **The faults in review findings 5 and 6 are fixed** (`261126-toas-omega-review`,
   `1bff9170`; finding 6 on Unix). Send through a block now gives the start of
   the next line that has text, and ordinary termination of the server stops a
   run that is still going (that behaviour is proposed). Inside a list or quote,
   a result inserted at the offset can still change the blocks around it; where
   it should go there is not decided, and the task lists the options. The task
   stays open for that, for the proposed behaviour and for the hand test in a
   browser. The PM reran `scripts/check.sh` in the sandbox, with the local
   pre-flight hook skipped because it puts cargo's target directory where the
   sandbox can't write: 941 passed, 0 failed, 4 ignored, 128/128 round trips
   exact, then Chrome failed to start. The engineer ran the page test by itself
   outside the sandbox (41 passed). The PM also tried both fixes on a real
   server and saw the list case break up as documented.
3. **Next** (PM's proposal): triage stage 1 styles into a task with testable
   requirements. The README specifies styles and the Status table lists them as
   not implemented, they have no task, and they block
   `261015-operation-spelling-style`. This work does not depend on the parser
   decision. Further parser fixes would stack on the undecided one, so the PM
   still proposes holding them.

**The parser fork is on upstream `v3.20.0`** (`3a2ae217`, pushed as `omega` to
the public fork; the old tip is `omega-pre-320`), by the user's decision on 2026-11-28. All six local fixes are
still needed. `scripts/check.sh` passes (931 passed, 0 failed, 4 ignored, 41 page
tests), as do the fork's tests (7211 passed, 0 failed, 10 ignored). Documents
differing in structure from both references fell from 17 to 14 in CommonMark and
from 20 to 17 in GFM. Generated inputs weren't compared across the rebase, so
the generated-input figures below describe the `v3.18.0` stack. Fork maintenance
now recurs about every fifth scheduled cycle
(`tasks/recurring/templates/panache-fork-maintenance.md`, which keeps the count).

**The quote-line misreading is fixed for most shapes** (`3a2ae217` since the
rebase, first `c878492f`; the old tip then was `omega-pre-quote-item`). The user decided on
2026-11-28 to land it. In CommonMark and GFM, a `>` line short of a list item's
content column had stayed in a quote inside the item, so deleting that quote
also removed the later text. On the engineer's 366,848 generated inputs, those
with the shape fell from 125,331 to 897 in CommonMark and from 124,491 to 1,031
in GFM. The cost on the same inputs: 219 CommonMark and 2,694 GFM newly fail to
print back (they open locked), and each flavor gains one panic (the whole file
locks) and one newly misread input that nothing flags. After landing, the PM
reran `scripts/check.sh` (exit 0, 931 passed, 0 failed, 4 ignored, 41 page
tests), the fork's tests (7053 passed, 0 failed, 10 ignored), check, Clippy and
format, and `md_parse_check.py run` in release and debug (CommonMark 17, GFM 20,
Pandoc 38 differing, as before the fix). The PM did not rerun the generated
comparison.

**The unclosed fence in a list item is fixed** in the local fork (`418a80d5` since
the rebase, first `6946a5a4`; the old tip then was `omega-pre-list-fence`). On one set of 8,367 real
documents, the engineer measured those differing in structure from both
references falling from 30 to 13 in CommonMark and from 33 to 16 in GFM, with
no document newly differing, failing to print back, locking or panicking, and no
Pandoc result changing. The PM reran `scripts/check.sh` (exit 0, 929 passed, 0
failed, 4 ignored) but not that measurement or the fork's own tests.

The fix has a cost on generated inputs (engineer's run, 323,706 of them): 2,394
in CommonMark and 2,868 in GFM newly fail to print back, and 6 GFM ones newly
panic. The engineer traced each to the old parser failing on a related input.
The PM tried one print-back failure, which opens with a locked block, and the
shortest older form of the panic, which a release build also opens locked. The
other cases weren't tried by the PM. The task records its "no generated input
newly fails" box as not met. The user decided on 2026-11-28 to keep the fix.

Earlier measurement, 2026-11-27 (`tools/md_parse_check.py`): none of the
container shapes the task had listed occurs in real documents. A second
misreading was fixed that day (`2a779910`): a list item after a quote was read
as part of the quote. The comparison covers blocks only, and nothing outside the
transcript stores and this repository has been read.

Done on 2026-11-27, the later items at the user's request:
- **Locked blocks are built** (`261126-locked-blocks`, closed). Slice 4: the
  block view marks, explains and edits a lock. Slice 3: an rST view shows a
  lock's Markdown as a literal block, and the Markdown view of it has the same
  bytes. `scripts/check.sh` after slice 3: exit 0, 925 passed, 0 failed, 4
  ignored; 41 page tests.
- **CRLF line endings** (`261127-text-pane-crlf`,
  `261127-crlf-structural-writes`). Documents with mixed endings still get LF
  on lines a structured write adds.

Only headless Chrome has run the page.

Writes can still go wrong where a lock ends too early (an HTML comment or code
fence left open across a blank line) or where a parse prints back and misreads
the text, such as the remaining shapes of the quote line. Such a lock can now be moved or deleted,
apart from the text that belongs with it. The advice to use a copy or version
control stands.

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

- **Send inside a list or quote** (`261126-toas-omega-review`, Open Fronts):
  where the result should go, with the related question for an rST paragraph
  ending in `::`.
- **The parked marker-line fix:** land all of it, land only the quote-marker
  commit (`a90a7247`), or keep it parked. The quote-marker commit alone added no
  print-back failure or panic in the engineer's release comparisons, but of
  1,911 CommonMark inputs it unlocks, only 900 read as both references do, so
  some that refused writes would accept them while misread.
- **Drafts 16 and 17** (`docs/upstream/panache/`) are the user's to post or
  not. Their commits are only on the parked branch.
- **Draft 15** (`docs/upstream/panache/`) is the user's to post or not. Its
  commit now sits on upstream `v3.20.0` in the local fork.
- **Draft 14** (`docs/upstream/panache/`) is the user's to post or not. Its
  commit now sits on upstream `v3.20.0` in the local fork, and the engineer
  suggests fixing the older defects it exposes first.
- **Slice 3 proposals** (README "Locked blocks in rST"): what the marker
  records, and that a damaged pair is read as ordinary rST with nothing
  reporting it, are unreviewed. (The user accepted on 2026-11-27 that editing
  the visible block edits the Markdown.)
- **Line-ending proposals** (README "Line endings") are unreviewed.
- **Slice 4 proposals** (README "Cause codes" and "Locked blocks in the page")
  are unreviewed: five `lock-` codes, a notice before delete in place of a
  dialog, and a copied report that includes the locked text. The code set stays
  questioned.
- **How far a lock reaches** (closed `261126-locked-blocks`, Open Fronts). The engineer
  saw typing `- - > ` before one paragraph between two lists lock 14 lines, and
  a short file ending in a failing shape lock whole (cause not analyzed). No
  rule was changed.
- **Slice 2 proposals** (README, "Writes around a lock") are unreviewed.
  Whether `enclose_section` may take in a lock is open.
- **Decided rules with effects that may surprise** (no change made): two locks
  can't become neighbors, so the only open block between them can't be moved or
  deleted; and a large lock is deleted whole.
- **Long loose lists** (closed `261126-locked-blocks`, Open Fronts). The decided
  list-item edge rule locks a whole long loose list when any part of it fails.
  Nothing waits on this. (Blocks after a locked heading staying in the previous
  section was allowed by the user on 2026-11-26.)
- **Upstream drafts 11 to 13** (`docs/upstream/panache/`) are the user's to
  post or not. Upstream `v3.20.0` alone still fails `omega-md`'s tests for
  them.
- **A wider measurement** (optional): running the same comparison over other
  Markdown on this machine would show whether the rates hold outside agent
  conversations. It means reading more of the user's files, so it has not been
  done.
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
  - `261126-lossy-markdown-parses`: No Markdown input loses or reorders bytes, and none that does can reach a write. (related `261126-fence-in-quoted-list-item`, `261013-panache-local-fixes`, `261018-block-view-skeleton`, `261108-harvest-conversation-examples`)
  - `261126-toas-omega-review`: The block view acts only on requests from its own page, a document's text can't run script there, and the other findings are fixed or accepted by the ... (related `261018-block-view-skeleton`, `261126-locked-blocks`)
<!-- WORKBOARD:RELATIONSHIP_TREE:END -->

## 2. Inbox

<!-- WORKBOARD:INBOX:START -->
- _Inbox is empty._
<!-- WORKBOARD:INBOX:END -->

## 3. Recent Closures

<!-- WORKBOARD:CLOSED:START -->
- **[`261127-text-pane-crlf`]** Closed 2026-11-27: text typed in the Text pane or in a block keeps the file's line endings, in the session and in the sa
- **[`261127-crlf-structural-writes`]** Closed 2026-11-27: structured writes on an all-CRLF document add no bare LF, and do what they do on the same document wi
- **[`261126-locked-blocks`]** Closed 2026-11-27: all four slices are built and every acceptance box is ticked; the questions left for the user are und
- **[`261126-fence-in-quoted-list-item`]** Closed 2026-11-26: the fence opener is fixed in the fork (two local commits), the reported input and its variants print 
- **[`261014-structured-operations`]** Closed 2026-10-15. Commits (jj), in order: `8bac0353` laws and delete; `c737693c` insert and move; `633aebc5` split and 
- **[`261012-rst-tabs-inside-lines`]** - `tab_after_bar` un-ignored and passing; `tests/tabs.rs` has a case per marker (bullet, enumerator, field, option, `..`
- **[`261012-rst-tables`]** - Oracle 14/14 (or every remaining divergence documented); tests pass; `scripts/check.sh`; operator check of `omega tree
- **[`261012-rst-line-and-doctest-blocks`]** - Tests pass; oracle before and after; `omega roundtrip rst` 14/14; `scripts/check.sh`; operator check of `omega tree` o
- **[`261012-rst-inline-markup`]** - Tests from docutils for each rule; oracle inline comparison on the corpus; `scripts/check.sh`; operator check of `omeg
- **[`261012-omega-core-stage-0`]** - **L2 through Ω:** `flush(embed(x)) = x` for every corpus and dogfood document, Markdown (all three flavors) and rST; p
<!-- WORKBOARD:CLOSED:END -->
