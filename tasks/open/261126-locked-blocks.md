Filed as: 261126-locked-blocks
FKA:
AKA: locked verbatim block; refuse to descend; guard against a bad parse
Legacy index:

keywords: implementation, inception, core, markdown, correctness, block-view, roundtrip

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261126-lossy-markdown-parses`, `261126-fence-in-quoted-list-item`, `261018-block-view-skeleton`

# Locked blocks

Build README "Locked blocks": where a front end can't read text faithfully, keep that text as an opaque block of verbatim source, so that a bad parse can't reach a write.

README "Locked blocks" is the spec and carries the labels (decided, tentatively decided, proposed, questioned). This task says how to tell that it has been built. Where the two differ, the README wins.

## Current Reality
Observed 2026-11-26, jj `ywynwxoq` (Git `931dbca5`):
- Nothing is built. `Session::open` takes whatever tree `Embed::embed` returns, and neither it nor the block view compares that tree with the source or calls `Tree::check`.
- `Embed::embed` returns only the semantic `Tree`. The concrete tree stays inside the front end, so `omega-core` has nothing to make the print-back check with.
- `session.rs` calls `embed` in several places. `replace` commits the result without checking it, `realize` accepts a candidate only if its meaning matches, and some writes also parse a new piece of text on its own.
- On `- - > quoted text` followed by more text, the block view can save an edit in the wrong place (`261126-lossy-markdown-parses`, Current Reality).
- A search of the crates found `catch_unwind` only in a test, and no `panic` setting in the Cargo files.

## Desired Reality
- A file with text the front end can't read faithfully opens. That text is one or more locked blocks, and the rest works as before.
- No write acts on positions taken from inside a lock, or from a parse that failed the checks.
- An unedited session still flushes the exact source (L2).

## Gap Analysis
- A way for a front end to give the core what the checks need.
- Detection and boundary finding in `omega-core`.
- Lock behaviour for every write.
- A projection of a locked block into rST, and its restoration.
- The block view's display, repair and explanation.

## Known Facts / Assumptions / Unknowns
- observed: a spike found boundaries in at most 3 parses and under 10 ms in a release build, over real documents with inserted failures. Its method and results are in `261126-lossy-markdown-parses`, "Spike: finding a safe boundary". The prototype is not in the repo.
- observed: with the blank-line rule, generated cases still had a few lock edges inside a reference parser's block. Those inspected had a code fence or HTML block left open across blank lines.
- proposed, not put to the user on its own: take the spike's method as the starting point. Compare top-level blocks of the concrete tree by kinds and token texts, positions aside; find the open prefix, then the suffix, then the stretches between; parse a stretch apart with the document's link definitions, and with a placeholder paragraph before any stretch not at the start of the file.
- questioned (README): how to find candidate boundaries; how to rule out the errors the blank-line rule leaves; how to compare text that depends on text elsewhere; how often the rules lock too much; the set of cause codes; what the rST marker records; which parser failures can be caught.
- unknown: what happens to sections when a heading is inside a lock. Ω can't treat it as a heading there, so the blocks after it would sit under the previous heading until it unlocks. The README doesn't say whether that is acceptable.
- unknown: whether `omega-rst` has any input that fails the checks. The contract is the core's, so it applies to both front ends.
- observed: the checks can't catch a parse that prints back exactly and misreads the text. That stays with a future Markdown oracle (L10).

### Overlap with unlanded work
Observed 2026-11-26, read-only: the `toas-omega` workspace (head `b49c0468`, work dated 11-08 to 11-11) has commits that are not on the default line.
- A trial merge with `de6b1db1`, in a scratch workspace since removed, had conflicts in `README.md` (one Status row beside another: both kept) and `tasks/WORKBOARD.md` (one header: the default line's text kept). The rest merged without conflicts.
- On the merged tree `scripts/check.sh` passed: 816 tests passed, 0 failed, 3 ignored; identity round trip 115/115; rST oracle self-test; 15 page tests. The default line alone had 802 tests and 4 page tests. The scratch workspace needed links to `../panache-omega` and the ignored `third_party/`.
- The resolved merge is kept as jj `trslrknk`, on no bookmark; neither line was moved. The review of the workspace's changes, and what it found, is in `261126-toas-omega-review`.
- Since the fork point the default line has changed no code in `omega-core` or the block view, so the two lines' code changes there don't meet. That will end with slice 1.
- The `toas-omega` working files matched `553feac8`: nothing unrecorded was left out.
- It adds `Session::insert_section`, a new write that the lock rules must cover.
- It changes the block view heavily (`index.html`, `main.rs`, `wire.rs`, the page test and the wire document), where slice 4 also works.

**An idea of mine:** land that work before slice 1, so the lock is written once against every write and the block view isn't changed in two places at once. Landing it is the user's call; this task doesn't touch that workspace.

## Investigations
- Before slice 1 code: decide the front-end contract and write it in the README, labelled proposed.
- In slice 1: check which parser failures `catch_unwind` catches, in debug and release builds.
- In slice 1: measure the locked share of the repo's Markdown files with the shapes inserted, to compare with the spike.

## Models / Forecasts / Risks
- risk: a write route that doesn't pass through the guard. Put the checks where every embed passes, and test each write operation by name.
- risk: tests that rely on a parser bug stop testing anything once the bug is fixed. Core tests need a toy front end that is unfaithful on request; real failing inputs are a second layer.
- risk: the blank-line rule locks much more where blank lines are scarce (spike).
- risk: one write may parse several candidate texts, so the cost of the checks adds up. The spike timed one boundary search, not a write.
- forecast: after this task, remaining boundary errors and lossless misreadings can still reach a write. The README's advice to use a copy or version control can be narrowed, not assumed away.

## Transformations
Four slices, in order, each landing on its own. Every slice starts with the README (RDD).

1. **Open safely** (`omega-core`, `omega-md`): the front-end contract, the checks, boundary finding, the locked block in the semantic tree, and refusal of every write inside a lock.
2. **Writes** (`omega-core`): text edits that lock, repair that unlocks, structural writes, trial texts, moving and deleting.
3. **Another format** (`omega-md`, `omega-rst`): the rST verbatim block and its marker.
4. **Block view**: display, raw editing, cursor, undo and the explanation.

Slices 1 and 2 stop bad writes through the block view as far as the checks reach. Until slice 4, the view may show a locked block like any other opaque one.

Proposed, for the engineer to settle: the representation (a new `Kind`, or an `Opaque` with its own name) and the contract's signature.

## Evidence
Each slice closes when its checks are tests that pass, `scripts/check.sh` passes, and the output has been read on a real file (AGENTS.md, operator-perspective verification). Record commands and results here.

Failing inputs observed lossy on 2026-11-26 include `- - > q`, `- - > quoted text`, `> - - pre\n>\n>     # h`, and in GFM `> - item\n>   [!NOTE]\n>   x`. Recheck that they still fail before relying on them.

### Slice 1: open safely
- [ ] With the unfaithful toy front end and with real failing inputs, the file opens and `flush` equals the source byte for byte.
- [ ] A locked block's text is the source's bytes, not the tree's printing of them.
- [ ] Every block left open passes the checks: its stretch, parsed apart, prints back and has the structure it has in the whole document.
- [ ] Every lock edge obeys "Where a lock may begin and end": beside a blank line or at an end of the file, with the indented-line and list-item conditions tested at both edges.
- [ ] Adjacent affected blocks form one lock. Two failures with unaffected blocks between them make two locks.
- [ ] A later block whose position was only shifted stays open when it can be verified against the source.
- [ ] Where no safe boundary is found, the whole file is one locked block.
- [ ] Only top-level blocks lock, including blocks under headings; a failure inside a list or quote locks all of it (tentatively decided).
- [ ] A parser panic on reading the document locks the whole file; no panic escapes `Session::open` (tentatively decided). Failures that can't be caught are listed.
- [ ] The checks run whether or not the parser panics.
- [ ] A document that uses a link definition from elsewhere locks no more than the same document without that dependency.
- [ ] Nothing inside a lock gets an ID. Every operation that would edit, split or move something inside one is refused and changes nothing.
- [ ] `omega sem` shows locked blocks as such.
- [ ] Files without a failure give the same trees as before: the corpus round trips and the existing laws pass.
- [ ] The time of the checks is recorded for the largest Markdown file in the repo, release build.

### Slice 2: writes
- [ ] A text edit that makes a failing shape is accepted: `flush` has the new text and the affected blocks are locked.
- [ ] Editing a locked block's whole raw text works; once it passes, it unlocks without another action.
- [ ] A move, split or other write that promises a structure is refused, with the session unchanged, if it can't produce it.
- [ ] A trial text that fails the checks or panics the parser is discarded and locks nothing; later candidates are still tried.
- [ ] A locked block can be moved whole, bytes unchanged, between other blocks, including under another heading; moves into a list or quote are refused.
- [ ] Moving a section carries its locked blocks along.
- [ ] A move or delete is refused if it would change locked text unexpectedly, widen a lock or change how the neighbors are read.
- [ ] Deleting a locked block removes the whole stretch.
- [ ] Every public write on `Session` has a test beside a locked block, `insert_section` too if it has landed.
- [ ] The lens, delete, insert and move laws pass on documents that contain locks.
- [ ] The README's three-line nested list move (`261126-lossy-markdown-parses`) behaves the same in debug and release builds.

### Slice 3: another format
- [ ] Before code: the README says what the marker records (now questioned).
- [ ] The rST view shows a locked block's original Markdown as a verbatim block that docutils renders visibly.
- [ ] `md → rST → md` gives back the exact bytes, including trailing blank lines, CRLF and a missing final newline.
- [ ] Restored text that still fails locks again.
- [ ] An edited verbatim block or damaged marker never silently drops or replaces text; what happens instead is written in the README first.

### Slice 4: block view
- [ ] Before code: the README lists the cause codes (the set is now questioned), and the wire document describes the new fields.
- [ ] A locked block is marked as locked, with a short label and a plain explanation.
- [ ] Details give the cause's category, the first mismatch where known (not presented as the cause) and the original text.
- [ ] Its raw text can be edited as a whole; nothing inside it can be selected, moved or split.
- [ ] The text and cursor stay in place when typing locks a block and when a repair unlocks it.
- [ ] Deleting a locked block can be undone.
- [ ] Copying a report is something the user does; the view sends the text nowhere by itself.
- [ ] On `- - > quoted text\n\nafter\n` plus a dozen blank lines, editing what the view shows can't rewrite line 1.
- [ ] The wire tests and the page test cover these.

### Across the task
- [ ] README "Locked blocks" and its Status row say what is built, and the block view's warning matches what is still unprotected.
- [ ] Remaining known boundary errors (open fence or HTML block) are stated, with a test that records the present behavior. **Untested idea:** run a lock to the end of the file while it holds an unclosed one; adopting it changes the boundary rules, so it goes to the user.

Not in this task: fixing parser causes (`261126-lossy-markdown-parses`), locks inside lists and quotes, narrowing a lock after a panic, a Markdown oracle, and reworking existing opaque carriers.

## Decisions
- The behaviour was decided by the user on 2026-11-26; two parts are tentatively decided for the first version (top-level only; whole-file lock after a panic). The record is in `261126-lossy-markdown-parses`, Decisions.
- The user holds that opaque carriers should be rare and are a smell to route out (README, the model's opaque layer). A locked block's rST form is one the user chose: a visible verbatim block with a hidden marker.
- The slices, their order and the test layering are the assistant's proposal (2026-11-26), not reviewed by the user.

## Open Fronts
- The README's questioned items and the unknowns above. Any that changes decided behaviour goes back to the user.
- Whether `toas-omega` lands first.

## Next Actions
- Get the user's call on landing `toas-omega` before slice 1.
- Slice 1: write the front-end contract in the README, then red tests with the unfaithful toy front end.
