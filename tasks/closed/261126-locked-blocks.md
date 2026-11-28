Filed as: 261126-locked-blocks
FKA:
AKA: locked verbatim block; refuse to descend; guard against a bad parse
Legacy index:

keywords: implementation, historical, core, markdown, correctness, block-view, roundtrip

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261126-lossy-markdown-parses`, `261126-fence-in-quoted-list-item`, `261018-block-view-skeleton`

# Locked blocks

Build README "Locked blocks": where a front end can't read text faithfully, keep that text as an opaque block of verbatim source, so that a bad parse can't reach a write.

README "Locked blocks" is the spec and carries the labels (decided, tentatively decided, proposed, questioned). This task says how to tell that it has been built. Where the two differ, the README wins.

## Current Reality
Observed 2026-11-27, after slice 3: all four slices are built. The slice 3 record is under Evidence.

Observed 2026-11-27, after slice 4: slices 1, 2 and 4 are built, and slice 3 is not. The slice 4 record is under Evidence.

Observed 2026-11-27, after slice 2: slices 1 and 2 are built, and slices 3 and 4 are not. README "Locked blocks" says what is protected and what isn't, and "Writes around a lock" lists where a write is refused. The cases that need the user are under Open Fronts.

Observed 2026-11-26, after slice 1: slice 1 is built, and slices 2 to 4 are not. The rest of this section records the state before slice 1.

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
- tentatively decided (user, 2026-11-26): when a heading is inside a lock, Ω doesn't treat it as a heading, and the blocks after it sit under the previous heading until it unlocks (README "Locked blocks").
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

**Landed** (2026-11-26, user's call), with fixes for review findings 2 to 4. The notes above describe the state before it. `insert_section` is on the default line, so slice 2 must cover it.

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
Closed 2026-11-27: all four slices are built and every acceptance box is ticked; the questions left for the user are under Open Fronts.

Each slice closes when its checks are tests that pass, `scripts/check.sh` passes, and the output has been read on a real file (AGENTS.md, operator-perspective verification). Record commands and results here.

Failing inputs observed lossy on 2026-11-26 include `- - > q`, `- - > quoted text`, `> - - pre\n>\n>     # h`, and in GFM `> - item\n>   [!NOTE]\n>   x`. Recheck that they still fail before relying on them.

### Slice 1: open safely
- [x] With the unfaithful toy front end and with real failing inputs, the file opens and `flush` equals the source byte for byte.
- [x] A locked block's text is the source's bytes, not the tree's printing of them.
- [x] Every block left open passes the checks: its stretch, parsed apart, prints back and has the structure it has in the whole document.
- [x] Every lock edge obeys "Where a lock may begin and end": beside a blank line or at an end of the file, with the indented-line and list-item conditions tested at both edges.
- [x] Adjacent affected blocks form one lock. Two failures with unaffected blocks between them make two locks.
- [x] A later block whose position was only shifted stays open when it can be verified against the source.
- [x] Where no safe boundary is found, the whole file is one locked block. (Since 2026-11-27 that block leaves out the blank lines at both ends, except after a panic; see Decisions.)
- [x] Only top-level blocks lock, including blocks under headings; a failure inside a list or quote locks all of it (tentatively decided).
- [x] A parser panic on reading the document locks the whole file; no panic escapes `Session::open` (tentatively decided). Failures that can't be caught are listed.
- [x] The checks run whether or not the parser panics.
- [x] A document that uses a link definition from elsewhere locks no more than the same document without that dependency.
- [x] Nothing inside a lock gets an ID. Every operation that would edit, split or move something inside one is refused and changes nothing.
- [x] `omega sem` shows locked blocks as such.
- [x] Files without a failure give the same trees as before: the corpus round trips and the existing laws pass.
- [x] The time of the checks is recorded for the largest Markdown file in the repo, release build.

### Slice 2: writes
- [x] A text edit that makes a failing shape is accepted: `flush` has the new text and the affected blocks are locked.
- [x] Editing a locked block's whole raw text works; once it passes, it unlocks without another action.
- [x] A move, split or other write that promises a structure is refused, with the session unchanged, if it can't produce it.
- [x] A trial text that fails the checks or panics the parser is discarded and locks nothing; later candidates are still tried.
- [x] A locked block can be moved whole, bytes unchanged, between other blocks, including under another heading; moves into a list or quote are refused.
- [x] Moving a section carries its locked blocks along.
- [x] A move or delete is refused if it would change locked text unexpectedly, widen a lock or change how the neighbors are read.
- [x] Deleting a locked block removes the whole stretch.
- [x] Every public write on `Session` has a test beside a locked block, `insert_section` too if it has landed.
- [x] The lens, delete, insert and move laws pass on documents that contain locks.
- [x] The README's three-line nested list move (`261126-lossy-markdown-parses`) behaves the same in debug and release builds.

### Slice 3: another format
- [x] Before code: the README says what the marker records (it was questioned).
- [x] The rST view shows a locked block's original Markdown as a verbatim block that docutils renders visibly.
- [x] `md → rST → md` gives back the exact bytes, including trailing blank lines, CRLF and a missing final newline.
- [x] Restored text that still fails locks again.
- [x] An edited verbatim block or damaged marker never silently drops or replaces text; what happens instead is written in the README first.

### Slice 4: block view
- [x] Before code: the README lists the cause codes (the set is now questioned), and the wire document describes the new fields.
- [x] A locked block is marked as locked, with a short label and a plain explanation.
- [x] Details give the cause's category, the first mismatch where known (not presented as the cause) and the original text.
- [x] Its raw text can be edited as a whole; nothing inside it can be selected, moved or split.
- [x] The text and cursor stay in place when typing locks a block and when a repair unlocks it. (Headless Chrome; the limits are in the slice 4 record.)
- [x] Deleting a locked block can be undone.
- [x] Copying a report is something the user does; the view sends the text nowhere by itself.
- [x] On `- - > quoted text\n\nafter\n` plus a dozen blank lines, editing what the view shows can't rewrite line 1.
- [x] The wire tests and the page test cover these.

### Across the task
- [x] README "Locked blocks" and its Status row say what is built, and the block view's warning matches what is still unprotected.
- [x] Remaining known boundary errors (open fence or HTML block) are stated, with a test that records the present behavior. **Untested idea:** run a lock to the end of the file while it holds an unclosed one; adopting it changes the boundary rules, so it goes to the user.

Not in this task: fixing parser causes (`261126-lossy-markdown-parses`), locks inside lists and quotes, narrowing a lock after a panic, a Markdown oracle, and reworking existing opaque carriers.

### Slice 1 record (2026-11-26)
Code: `crates/omega-core/src/lock.rs` (contract types, checks, search; 21 tests with a front end that is unfaithful on request), `crates/omega-md/tests/locked.rs` (real inputs; each test first checks that its input still fails), `crates/omega-rst/tests/locked.rs`, and one new test each in `omega-cli/tests/cli.rs` and `omega-block-view/tests/wire.rs`. README "The front-end contract" was written before the code and is labelled proposed. The tests were run before the search existed: 20 of the 21 core tests and the 9 real-input tests then in the file failed.

**Inputs rechecked** on `906418a4` before use, debug and release, three flavors: `- - > q`, `- - > quoted text`, `- - > p` / `    > q` and `> - - pre` / `>` / `>     # h` don't print back in any flavor; the GFM `[!NOTE]` shape in GFM; the LaTeX environment in a quote and the fenced div in a list item in Pandoc; the line block in a quote in a list item panics in Pandoc in both builds. The setext shape now reads, as recorded above.

**By box.**
- Opens and flushes; the lock's text is the source's bytes: `each_failing_block_locks_alone_between_open_blocks`, `the_reported_file_locks_its_first_line_and_places_the_paragraph`, `crlf_and_a_missing_final_newline_are_kept`, `every_kind_of_failure_...`, `a_locked_block_holds_the_sources_bytes_and_nothing_inside_it`.
- Open blocks pass: the search accepts a stretch only on that comparison, and again against the reading with placeholders. The real-input tests also reparse each stretch between locks apart and compare node kinds and texts (`open_blocks_pass`).
- Lock edges: `a_lock_edge_needs_a_blank_line_beside_it`, `no_lock_edge_has_an_indented_line_next` (both edges), `no_lock_edge_splits_list_items_apart` (both edges together and each alone), plus a check on every real-input lock.
- One lock or two; shifted blocks; whole file; top level only: `adjacent_failures_...`, `two_failures_apart_make_two_locks_and_together_one`, `blocks_that_are_only_shifted_stay_open`, `without_a_safe_boundary_...`, `too_many_failures_...` (the 256-reading limit), `a_block_under_a_heading_locks_by_itself`, `a_failure_inside_a_list_locks_the_whole_list` (the quote case is among the failing shapes).
- Panics: `a_panic_on_the_document_locks_the_whole_file`, `a_panic_on_a_part_read_apart_does_not_escape`, `a_parser_panic_locks_the_whole_file`; `cargo test --release -p omega-core` and `-p omega-md --test locked` passed too. Without a panic: `the_checks_run_when_nothing_panics`.
- Link definitions: `a_definition_elsewhere_locks_no_more_than_having_none`, `a_link_definition_elsewhere_locks_no_more_than_none`. Footnote definitions are passed along the same way and were not tested.
- No IDs inside, writes refused: `every_write_on_or_into_a_lock_is_refused` calls each of the 17 public writes (`insert_section` included) and checks text, tree and IDs are unchanged; `a_section_holding_a_lock_is_not_moved_or_deleted`.
- `omega sem`: `sem_shows_a_locked_block_and_writes_to_it_are_refused`.

**Which failures `catch_unwind` catches** (investigation). Caught in debug and release: the toy panic, and Panache's `line_blocks.rs:93` panic. The message is still printed to standard error. No debug-only panic was left to try (the setext assertion is fixed). Not caught: stack overflow aborts both builds (`'- ' * 20000 + 'x'` in both; `'>' * 100000` in release), and `'>' * 100000` was still running after 60 s in a debug build. Allocation failure and `panic = "abort"` were not tried; no Cargo file sets the latter. The block names added to each reading don't lower the depth Ω survives: the largest depth that opened was the same before and after for nested quotes, list markers and emphasis, in debug and release.

**Same trees as before.** `omega sem --values` on the 100 Markdown files `rg --files` lists, in three flavors, gave byte-identical output before and after (300 of 300, on copies saved before the change), and the same for the 17 `.rst` files. No lock appears in the rST projection of any of those Markdown files. Corpus round trips and the law tests pass.

**One test changed its expectation.** `the_math_fence_works_inside_containers` expected GFM to read a multi-line math fence in a quote. It never printed back there (observed with the old build: the later lines' `> ` tokens come before the text), so by the decided rule the quote now locks in GFM. CommonMark and Pandoc read it. The input is Ω's own CommonMark projection. Recorded in `261126-lossy-markdown-parses`.

**What the checks found in rST.** `omega-rst` gives every node decoded from one `omega-nest` carrier the carrier's span, which `Tree::check` rejects as overlapping siblings; the old build's `omega sem` already reported such a file as malformed, and still does. Applied as it stands, the check locked valid rST that Ω writes (two cross-format tests failed). The guard therefore allows siblings with identical spans (`Tree::check_reading`, in the README contract); `Tree::check` is unchanged. No rST input is known to need a lock.

**Time of the checks**, release, largest Markdown file (`README.md`, 119,053 bytes at the time), median of 7: `cargo test --release -p omega-md --test locked -- --ignored --nocapture`.

| | front end's reading alone | open, intact | open, one shape inserted | open, two |
|---|---|---|---|---|
| CommonMark | 3.4 ms | 3.4 ms | 10.1 ms | 18.4 ms |
| GFM | 6.0 ms | 6.0 ms | 17.4 ms | 25.2 ms |
| Pandoc | 5.3 ms | 5.2 ms | 15.4 ms | 22.7 ms |

The first column includes building the reading's block list. Against the old build, `omega sem README.md` (release, whole process, median of 15) went from 8.8 ms to 9.5 ms, and the debug `omega-md` law suite (`tests/omega.rs`, 54 tests) from 163 s (519 CPU-seconds) to 193 s (603).

**Locked share** (investigation). Four known shapes (`- - > q`, `- - > quoted text`, `- - > p` / `    > q`, `> - - pre`...) inserted one at a time after a blank line at four spread positions, over the Markdown files the round-trip harness discovers (99), keeping the 341 cases per flavor that still fail. The three flavors gave the same shares.

| | cases | median | 90th percentile | whole file |
|---|---|---|---|---|
| all | 341 | 0.5% | 54.3% | 21 |
| files of 1000 bytes or more | 313 | 0.5% | 19.4% | 9 |

The spike's *blank-line* figures for CommonMark were 0.4%, 18.2% and 2 of 234, on a different set of files and positions, so the rows are not a like-for-like comparison. Temporary tracing, not kept, showed that every whole-file case had no passing stretch, that the final reading never failed, that the 256 limit was never reached, and that no search read more than 3 parts. In the two large partial cases and the one large whole-file case inspected (`concept-graph.md`), what locked was a long loose list with no legal edge inside it.

**Against a reference** (throwaway script, markdown-it-py 3.0.0, 200 generated documents per row; a *cut* is a lock edge inside one of its top-level blocks): with blank lines around the failing shapes, one or two of them, no cuts in CommonMark or GFM; with no blank line after the shape, 8 of 197 in each, all involving an HTML comment left open. Pandoc was not compared.

**Read on real files** (release `omega`, and the block view on temporary copies, no send command):
- On a file with the shape between a section's paragraphs, `sem` shows `Locked:md 28..46` with the later paragraph and sections at their true bytes (the old build put them 12 bytes early). `delete`, `split`, `move` (of it, into it, and of its section), `retype`, `insert`, `shift` and `merge` on it print `Locked` and write nothing; deleting the paragraph after it keeps it.
- On `- - > quoted text`, `after` and a dozen blank lines, the old block view showed the paragraph as `uoted`, and replacing it with `uotedZ` rewrote line 1 to `- - > quotedZ text`. The new one shows a `locked` block and the paragraph `after`; replacing the paragraph changed those bytes alone, in the saved file too. Replace, delete, down, enclose, retype, split and merge on the lock were refused with the locked-block message; up and in were refused for having nowhere to go. Adding a paragraph after it was accepted. A file-text edit that kept the failing shape was accepted and stayed locked, repairing it unlocked it, and undo locked it again.
- A locked file viewed as rST holds the text in an `.. omega:md:LOCKED` comment; viewing that back as Markdown gave the same bytes for that one file. That is not evidence for slice 3.

**Final check:** `scripts/check.sh` passed on the committed tree: 858 cargo tests passed, 0 failed, 4 ignored; identity round trip 116/116; rST oracle self-test; 17 page tests. This record was added after that run.

### Slice 2 record (2026-11-27)
Code: `crates/omega-core/src/session.rs` (`replace`, `delete`, `move_block`, `section_in`, `section_out`, and the section respelling), `crates/omega-core/src/lock.rs` (`trial`, for a write's candidates), `crates/omega-core/src/laws.rs` (`Locked` counts as a refusal that must change nothing), and the block view's refusal message. README "Writes around a lock" was written before the code and is labelled proposed.

**Checked before changing code,** with a release `omega` built from `c156c2a0`: on a file with a locked block in a section, `delete` of the lock, `delete` of its section and `move` of the lock each printed `Locked`; deleting the paragraph of `- - > quoted text`, `after` and trailing blank lines printed `Inexpressible`. The nested list move below was refused by both debug and release builds.

**Red first.** The core tests were written against the unchanged session: 12 failed, each because a write was refused (`Locked`, or `Inexpressible` for the lock-only delete). Behaviour that slice 1 already had (discarded trials, refused structures) passed from the start and now has tests that state it. One test was added after the code, from review of it, and failed first: a delete whose trial panicked was accepted where the whole-file lock it got was the expected result.

**By box.** Core tests are in `lock.rs`, with the front end that is unfaithful on request (extended with heading levels, quotes, and a `Trap` that fails on any text a test picks). Real-input tests are in `crates/omega-md/tests/locked.rs`, in all three flavors.
- Text edit that locks: `a_text_edit_that_makes_a_failing_shape_is_accepted_and_locks`; real: `a_text_edit_that_makes_a_failing_shape_locks_it`.
- Raw text edit and unlock: `editing_a_locked_blocks_raw_text_unlocks_it_once_it_passes`; real: `editing_a_locks_raw_text_unlocks_it_once_it_reads`.
- A structure that can't be produced: `a_write_that_cannot_produce_its_structure_is_refused` (move, split, merge, insert, retype, both section wraps); real: `a_write_whose_only_spellings_fail_is_refused` (wrapping `- > q` in a second item).
- Trials: `a_failing_trial_text_is_discarded_and_the_next_candidate_tried` (panic and unfaithful, with and without a lock, and checks the first candidate was read), `a_write_whose_every_trial_text_fails_is_refused_and_locks_nothing`, `a_trial_text_that_panics_is_discarded_even_if_a_whole_file_lock_is_expected`.
- Moving a lock: `a_locked_block_moves_whole_among_the_documents_and_sections_blocks`, `a_locked_block_does_not_move_into_a_quote`; real, with list, item and quote refused: `a_lock_moves_under_another_heading_and_not_into_a_list_or_quote`.
- Sections: `moving_a_section_carries_its_locked_blocks`, `a_section_ending_in_a_lock_keeps_the_locks_last_bytes` (CRLF and trailing spaces; the old trim would have cut them), `a_section_carries_a_locked_heading_and_the_blocks_after_it`; real: `a_section_carries_its_lock_wherever_it_goes` (LF and CRLF).
- Refusals: `a_move_or_delete_that_would_widen_a_lock_is_refused`, `a_write_that_would_change_a_locks_bytes_is_refused`, `a_move_or_delete_that_would_change_how_a_neighbor_reads_is_refused`, `a_delete_that_leaves_a_lock_with_a_blank_line_beyond_it_is_refused`.
- Delete: `deleting_a_locked_block_removes_the_whole_stretch`; the lock-only case: `a_delete_may_leave_a_lock_as_the_only_block` (renamed 2026-11-27, below) and the real `the_reported_file_gives_up_its_last_open_block`.
- Every public write beside a lock: `every_public_write_works_beside_a_lock` runs all 17 beside a real lock; each succeeds and leaves the lock's bytes and ID. Writes on and into a lock: `every_write_on_or_into_a_lock_is_refused` and the tests above. A heading removed above a lock: `a_lock_changes_section_when_the_heading_above_it_goes`.
- Laws: `the_lens_delete_insert_and_move_laws_hold_with_locks` (core, 7 documents) and `the_lens_delete_insert_and_move_laws_hold_with_real_locks` (3 documents, each flavor): GetPut, PutGet, delete, insert and move at the positions 0 to 5, with the section and list-conversion laws where a move changes a level or a kind. Each requires some deletes and moves of a lock to have succeeded.
- Nested list move: `the_nested_list_move_behaves_the_same_in_debug_and_release_builds` passed with and without `--release`. CommonMark and GFM refuse it. **Pandoc accepts it** and leaves the child's item empty (a last line `  - ` with no newline), as the `c156c2a0` build did. With `omega move --flavor F FILE 13 1 0`, debug and release gave identical output, error and exit status in all three flavors.

**The delete that left only a lock.** It was refused because that lock is the whole file, blank lines included, and the candidates for a last block left blank lines behind. The fix changes no lock or boundary rule: `delete`, only when its expected result is a lock and nothing else, also tries taking all blank lines on both sides of the deleted block. A blank line on the far side of the lock is still not taken (L4), so that case stays refused; see Open Fronts.

**A throwaway probe** (not kept): 1500 generated documents with locks, three flavors, LF and CRLF; every top-level block deleted, and moved to positions 0 to 7 of the document and each section. 5285 deletes and 18317 moves succeeded. It compared the non-blank lines before and after (heading markers aside for section moves). Five results differed, none involving a change to a lock: two are the known setext misreading (`# H` above `---`), three move a Pandoc paragraph that follows a link definition and drop its indentation. Both shapes behave the same with the `c156c2a0` build; they are noted in `261126-lossy-markdown-parses`. This is generated input and says nothing about how common anything is.

**Read on real files** (release `omega`, copies in a scratch directory), using `261126-toas-omega-review.md` with `- - > quoted text` and a blank line inserted.
- Inserted before `## Gap Analysis`: the lock is the 18 bytes of the shape. `delete` of its row gave the original file byte for byte. `move` of it to be the last block under `## Gap Analysis` gave exactly the expected bytes (the shape and its blank line cut from one place and put before `## Known Facts`). `move` of it to the head of `## Open Fronts` was refused: that section starts with a list, which the lock, beginning like a list item, would have to take in. `move` of its section to the end of the document kept the lock's bytes once and the same non-blank lines; `delete` of the section gave exactly the file without those bytes. `split` of the lock and a move into a list printed `Locked`.
- Inserted after the first paragraph under `### 1.`, after a list: the lock was **1007 bytes**, from the `### 1.` heading through the shape, because of the list-item edge rule. `delete` removed exactly those bytes and one blank line, the heading and its list included. Moving it under `## Desired Reality` carried all of it, unchanged. Read the diffs of both moves.
- `- - > quoted text`, `after`, blank lines, LF and CRLF: the `c156c2a0` build refused `delete` of the paragraph; the new one leaves exactly the first line with its ending (checked with `od -c`). With `after` first and two blank lines after the lock, it is still refused.

**Block view.** No page change. Its move and delete actions now work on a locked block, and `op=replace` on one is accepted by the server, which the page doesn't offer. The wire document says so; `a_locked_block_moves_is_rewritten_and_is_deleted_whole` covers it. The view was not tried by hand.

**Final check:** `scripts/check.sh` passed (its own exit status 0): 887 cargo tests passed, 0 failed, 4 ignored; clippy and format clean; identity round trip 116/116; rST oracle self-test, 17 files; 17 page tests. An earlier run stopped at clippy on lints in the new tests, which were fixed. `cargo test --release` passed for `omega-core` (60) and `omega-md --test locked` (22, 1 ignored). Coverage was not run. This record's counts were added after the final run.

### Lock extent when nothing stays open (2026-11-27)
Built after the user's decision (Decisions). In `lock.rs`, every fallback that doesn't follow a panic now locks from the first line that isn't blank to the last; a panic still locks every byte, as does an unfaithful reading of a text with only blank lines (no test: the toy front end can't be made unfaithful on such a text). The extra delete candidate from slice 2, which removed all blank lines on both sides of the deleted block, is gone: `delete` beside a lock now uses the same candidates as anywhere else.

- **Red first:** with the new expectations and the old code, four core tests and one real Markdown test failed (`a_delete_may_leave_a_lock_as_the_only_block`, `a_failure_at_either_end_of_the_file_locks_to_that_end`, `without_a_safe_boundary_the_whole_file_is_one_lock`, `too_many_failures_to_search_lock_the_whole_file`, `a_blank_line_beyond_a_lock_does_not_stop_a_delete`).
- **Changed expectations:** deleting a last block now keeps the blank lines after it, as a delete with no lock does (observed on the reported file and on an unlocked one). Repairing a lone lock keeps the blank lines around it. `a_trial_text_that_panics_is_discarded_even_if_a_whole_file_lock_is_expected` now makes every candidate panic, since a second candidate that doesn't panic can now give the expected tree.
- **Checks:** `scripts/check.sh` exit 0: 887 passed, 0 failed, 4 ignored; identity 116/116; rST oracle self-test, 17 files; 17 page tests. `cargo test --release`: `omega-core --lib` 59 passed; `omega-md --test locked` 23 passed, 1 ignored.
- **Real output** (debug `omega delete`, read with `od -c`): `after` / blank / shape / blank (LF), and the CRLF mirror with the blank line first, both refused before, now delete `after` and keep the far blank line.
- The slice 2 record above, "The delete that left only a lock", describes the replaced behaviour.

### Slice 4 record (2026-11-27)
Slice 3 wasn't started; slice 4 doesn't depend on it. Landed in three parts, each with the README written first: cause codes in the core and on the wire (jj `kvpkntlv`); the page's display, details, delete notice and report (jj `ozmlxnkt`); raw editing in place (the commit that adds this record).

Code: `crates/omega-core/src/lock.rs` (`Cause`, `Diagnosis`, `diagnose`; `faithful` now reports which check failed) and `Session::lock_causes`; `crates/omega-block-view/src/main.rs` (the `lock` object, raw lock text, notes that name locked lines) and `index.html`. Tests: `lock.rs`, `omega-md/tests/locked.rs`, `omega-block-view/tests/wire.rs`, `tools/page_test.mjs`. No lock or boundary rule changed.

**By box.**
- Codes before code: README "Cause codes (proposed)" and the wire document. Core: `a_tree_that_does_not_print_back_gives_where_it_first_differs`, `each_failed_check_has_its_own_code`, `each_of_two_locks_gets_its_own_cause`, `a_lock_whose_text_reads_on_its_own_is_unconfirmed` (extents given by hand, since no input tried makes the search produce such a lock), `causes_name_the_locks_there_are_now_and_change_nothing`; real: `a_real_failing_shape_has_a_cause_and_a_position_inside_its_lock` (all print-back, and the Pandoc panic).
- Label, explanation, details, report, delete and undo: page tests "a locked block is marked…", "details give the code…", "a report is copied when the user asks…" (clipboard and `fetch` stubbed; the only requests were the page's own `/follow` polls; also the fallback when the clipboard refuses), "before a delete the page says…".
- Line 1: "on the reported file, editing the paragraph the page shows leaves line 1 alone".
- Raw editing and cursor: the page tests from "typing that locks a paragraph…" onward (lock the caret's block, stay locked, unlock, lock again, keys typed while the locking write is under way, a lock that appears above the caret, a lock taller than the window, a change to the file, the Text pane, real clicks out of a box and onto the details); wire: `a_locked_blocks_text_is_raw_and_keeps_its_line_endings`, `a_lock_with_mixed_line_endings_is_not_rewritten_in_place`.

**Red first.** The core tests didn't compile without `lock_causes`. The wire and page tests for each part failed before its code, apart from the Text pane caret test and the click-into-another-block test, which already held. The tests for keys typed during the write, for a lock appearing above the caret, for scrolling in a tall lock, for the unlock note in the toolbar and for clicks on the details each came from reading the code or running the page after a first version, and failed before their fix (the lock-above test was checked by removing the fix).

**Read on real files** (headless Chrome 1280×900, copies in a scratch directory, no send command), on `261126-toas-omega-review.md`:
- With `- - > quoted text` and a blank line inserted after the first paragraph under `### 1.` that follows a list, the lock was 8 lines, 1488 bytes. (Inserted before that paragraph instead, as in the typing run below, it was 9 lines and 1007 bytes, the slice 2 record's figure.) The page showed the start and end lines, and the toolbar notice named lines 36–43 before any delete. The details put the mismatch at line 43, column 7, in the inserted shape, while the lock starts at line 36. This found the status message cut off before "Undo brings it back"; it now wraps.
- Typing the shape and a blank line before that paragraph left the caret in it, on the same screen line (y 492 before and after), with the lock above. Typing `- - > ` at its start made the paragraph part of a lock, with the caret in the box at the same text and line (y 430). Deleting those six characters unlocked it with the line still at 430, and the page's text then equalled the original file. The first run of this found three defects, fixed since: the screen jumped when a lock appeared above the caret, the unlock threw the caret's line off screen, and the unlock note could be off screen while the toolbar said "Click a block".
- Dark theme on a small file: the lock and an ordinary HTML block are plainly different.

**Limits and not verified.**
- Only headless Chrome. Not tried in Safari, Firefox or a visible browser, and not with a screen reader or an input method. The real system clipboard wasn't written; the tests replace it.
- The caret's screen line can't be kept where the pane would have to scroll above its start.
- If the file changes (`follow`) while the caret is in a box that has just unlocked, the tree is redrawn; where the caret then falls on markup that no block shows (a list marker, say), the focus is lost.
- Keys typed while a write is under way are carried over when the write locks the text. When a write turns a block into some other kind, the older behaviour remains, where the next send names a retired ID and is refused (read in the code, not tried).
- No test reaches `lock-tree-shape` or `lock-split-character` with a real parser; no real input is known for them, and rST has none that locks.
- Copying of the report relies on `navigator.clipboard`, which browsers offer to `127.0.0.1`; not tried by hand.

**Final check:** `scripts/check.sh` passed (its own exit status 0): 898 cargo tests passed, 0 failed, 4 ignored; clippy and format clean; identity round trip 116/116; rST oracle self-test, 17 files; 34 page tests (17 before this slice). `cargo test --release` passed for `omega-core --lib` (64) and `omega-md --test locked` (24, 1 ignored). Coverage was not run. This paragraph was added after those runs.

### Slice 3 record (2026-11-27)
README "Locked blocks in rST (proposed)" was written before the code. Code: `crates/omega-rst/src/carrier.rs` (the marker, `encode_locked`, `Marker::restore`), `embed.rs` (the marker and its literal block read as one opaque Markdown block), `project.rs`, and `omega-md/src/project.rs` (no final line ending after restored text that had none and ends the document). The block view names the pair `verbatim markdown`, since its old name for it was a real lock's.

- **Red first:** five of the six first tests in `crates/omega-cli/tests/locked_rst.rs` failed before the code. The damaged-pair test passed then, when every such pair was ordinary rST. One failure showed that a Markdown file with no final newline gained one on the way back. The block view's naming test failed before its fix. The property test was written after the code.
- **By box.** Marker in the README first. Literal block: `the_view_shows_the_text_as_a_literal_block_under_a_hidden_marker`. Exact bytes and locking again: `a_locked_block_crosses_rst_and_back_byte_for_byte` (15 documents), `a_document_that_is_all_locked_comes_back_whole`, and `any_locked_text_is_restored_exactly` (2000 generated texts, alone and inside a section with a paragraph after). Edits and damage: `an_edit_to_the_literal_block_is_an_edit_to_the_text`, `a_damaged_pair_is_kept_as_written` (10 kinds of damage). In an rST session: `in_rst_the_pair_is_one_block`.
- **Read on real files** (release `omega`, throwaway script): two failing shapes inserted, with LF and with CRLF endings, into the repo's 102 Markdown files without a carriage return. In all 382 cases that locked, the locked bytes were identical after md, rST and md; docutils showed each lock's text in a literal block (compared with tabs expanded, trailing spaces and common indentation aside); and no view drew more docutils warnings than the same file without the shape.
- **Rendered:** a small document's rST view through docutils' HTML writer, screenshot in headless Chrome. The locked lines show as written in a code block between the surrounding sections, and the marker doesn't show. Nothing on the page says the block was locked.
- **Limits.** Only the locked text is promised byte for byte. With mixed endings the block shows escapes. Ω doesn't report a damaged pair. The README lists the rest.
- **Final check:** `scripts/check.sh` exit 0: 925 passed, 0 failed, 4 ignored; clippy and format clean; identity round trip 118/118; 41 page tests. `python3 tools/rst_oracle.py`: 17/17 files match docutils.

## Decisions
- **decided** (user, 2026-11-27): editing the visible rST block changes the restored Markdown. The assistant proposed it and asked; the user answered "Yes, accept it". The question was about this rule alone.
- **proposed** (assistant, slice 3, not reviewed by the user): the rest of README "Locked blocks in rST". The marker records only line endings, escapes and the blank characters at each end; a damaged pair is read as ordinary rST and nothing reports it.
- **proposed** (engineer, slice 4, not reviewed by the user): the five cause codes, their `lock-` names and the rule for which lock gets which (README "Cause codes"); the wording and arrangement of the page, the delete notice in place of a dialog, the report's contents (no file name), and how raw editing keeps the box until the caret leaves (README "Locked blocks in the page"); the wire's raw `text` and `replace` for a lock, read-only where line endings are mixed; calling an ordinary opaque node's block an "opaque block" so that "locked block" means one thing.
- **decided** (user, 2026-11-27): when no block can be left open and the parser didn't panic, the lock leaves the blank lines at both ends outside it. Offered "lock only the non-blank lines" (the engineer's and the PM's recommendation) or "let delete remove the far blank line" (an exception to L4), the user chose "Lock only text lines". README "Locked blocks".
- **tentatively decided** (user, 2026-11-26): blocks after a locked heading stay in the previous section. The PM asked, for slice 2, whether that was allowed, and recommended allowing it for the first version; the user answered: "Yes, allow that." In slice 2, moving that section carries those blocks and the lock along.
- **proposed** (engineer, slice 2, not reviewed by the user): the choices in README "Writes around a lock". In short: `replace` on a lock writes over its span, line ending included, and the ID stays only if a lock covers exactly the new text; a lock-rule refusal is `WriteError::Locked` and a change a candidate can't avoid is `Inexpressible`; `enclose_section` still refuses a locked block; a lock's missing final newline is never added; a panicking trial is discarded even where it would give the expected tree.
- **proposed** (engineer, slice 1, not reviewed by the user): the choices in README "The front-end contract". In short: a front end implements `Embed::read`, and `Embed::embed` is the checked reading; a lock is its own `Kind::Locked { format }`, so that no carrier in a source can pose as one; the final tree comes from one reading of the source with each lock overwritten by a placeholder paragraph of the same length; the search stops at 256 readings; a section holding a lock is not moved or deleted until slice 2; siblings may share identical spans.
- The behaviour was decided by the user on 2026-11-26; two parts are tentatively decided for the first version (top-level only; whole-file lock after a panic). The record is in `261126-lossy-markdown-parses`, Decisions.
- The user holds that opaque carriers should be rare and are a smell to route out (README, the model's opaque layer). A locked block's rST form is one the user chose: a visible verbatim block with a hidden marker.
- The slices, their order and the test layering are the assistant's proposal (2026-11-26), not reviewed by the user.

## Open Fronts
- **Outside this task, observed 2026-11-27: the Text pane rewrites a CRLF file's line endings.** On `One.\r\n\r\nTwo.\r\n`, typing one character in the pane sent `One.X\n\nTwo.\n`. A browser text box gives CRLF back as LF, and `commitFile` sends the box's whole value. It predates slice 4 (the code is unchanged by it) and applies to files without locks too. The lock's own box keeps CRLF. It needs its own task.
- **For the user (observed on a real file): how far typing can reach.** Typing `- - > ` in front of one paragraph under `### 1.` locked 14 lines, 2464 bytes, from that heading through the end of the section, because a list precedes the paragraph and another follows it. This follows the decided edge rules. The page shows the extent and offers Undo.
- **For the user (observed): a short file ending in the failing shape locks whole.** `A.\n\n- - > quoted text\n` is one lock over both blocks, as is a longer file of the same pattern with the shape twice and at its end, although the core's toy-front-end test locks only the last block in the matching case. Cause not analyzed; no rule was changed.
- The README's questioned items and the unknowns above. Any that changes decided behaviour goes back to the user.
- For the user (observed in slice 1; no behaviour was changed):
  - **Long loose lists.** The list-item edge rule gives no edge inside a loose list, so one failure locks all of it, and a document that is one such list locks whole. This follows the decided rule.
- Replacing the whole document or a section that holds a lock is allowed as a text edit (slice 1; unchanged).
- **For the user: two locks can't become neighbors.** Deleting or moving the only open block between two locks is refused, since adjacent affected blocks form one lock. This follows the decided rules; the user may find it surprising. Deleting a lock first works.
- **For the user (observed on a real file):** the long-list effect also decides what "delete the whole lock" removes. One 18-byte shape after a list produced a 1007-byte lock holding a heading and readable blocks, and deleting that lock removes all of them. The view's label and details (slice 4) should make a lock's extent plain.
- Open: whether `enclose_section` may put locked blocks under a new heading. It would not change their bytes, and moving "under another heading" is decided, but the slice didn't ask for it.
- Open: a lock that ends a file without a final newline can be deleted, but not moved earlier or followed by another block.
- Outside this task, observed: `omega sem` reports a file with an `omega-nest` carrier as a malformed tree, before and after slice 1.

## Next Actions
- None for building. For the user's review: the proposals under Decisions, slice 3's and slice 4's (the cause codes) among them, and the questions under Open Fronts.
