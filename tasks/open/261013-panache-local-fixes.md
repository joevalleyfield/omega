Filed as: 261013-panache-local-fixes
FKA:
AKA: panache fork; upstream-ready fixes; PR drafts for panache-parser
Legacy index:

keywords: implementation, dependency, upstream, markdown, conformance

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261012-cross-format-projection`, `261011-evaluate-panache-markdown-front-end`

# Fix Panache locally, one upstream-ready PR per bug

Stop building on Panache's known parser bugs. Fix each one in a local fork, as a branch shaped like an upstream PR: one behavior, a failing fixture first, the fix, and a tiny demo for the PR description. Then have `omega-md` build on the fixed parser and retire the matching workarounds.

## Current Reality
- observed: `omega-md` depends on `panache-parser =0.32.0` (Panache v3.15.0). Upstream main is v3.16.0 (`87212acd`, `panache-parser` 0.33.0).
- observed (2026-10-13, probe against upstream main): all seven known deviations still reproduce:
  1. a backslash hard break before CRLF parses as text (`a\\\r\nb`);
  2. CommonMark and GFM: a setext underline in a list item that starts with a lazy line reorders bytes (`*\n]\n -\n`); a debug build panics on its own `debug_assert!`;
  3. CommonMark and GFM: an email autolink with a one-character local part panics (`<a@b.co>`);
  4. an HTML block on a list marker's line is read as inline HTML (`- <!-- c -->`);
  5. an HTML block in a list item nested two levels deep is read as inline HTML;
  6. a list item that starts blank, then an HTML block, loses the blocks after it;
  7. three levels deep, a list at an item's content column after the item's second block becomes the item's sibling.
- observed: Panache passes 652/652 CommonMark spec examples, so none of these is a spec example. Each one is a case the spec's examples don't reach.
- observed: no upstream issue covers any of them (searched 2026-10-13).
- observed: Panache's conventions (its `AGENTS.md`, `CONTRIBUTING.md`): one behavior per PR, test first; parser behavior changes need focused golden parser fixtures (`crates/panache-parser/tests/fixtures/cases/`, insta CST snapshots); conformance allowlists are regression guards, not specs; Conventional Commits; linear history on `main`.
- decided (user, standing): the user triages and posts upstream. Nothing here is posted, pushed or filed upstream by the assistant.

## Desired Reality
- One local branch per bug, based on upstream `main`, each passing Panache's full validation command and containing:
  - a golden parser fixture (and snapshot) for the uncovered case, failing before the fix;
  - the fix, minimal and in the style of the surrounding code;
  - format/losslessness assertions where the bug was a panic or byte reordering.
- A PR draft per branch, kept in this repo: summary, a tiny demo (input; Panache's CST before and after; a CommonMark reference renderer's reading), tests added, and the validation run.
- `omega-md` builds on the fixed parser; each deviation test flips to a regression test and its workaround in `omega-md` is removed or noted as kept for a reason.

## Known Facts / Assumptions / Unknowns
- decided (AGENTS.md "depend, then fork, then write"): moving from depend to fork. Reason: the bugs are in Panache's block and inline parsers and the projector and decoder in `omega-md` carry workarounds for each one; fixing them at the source is cheaper than carrying the workarounds, and upstream benefits. `docs/dependencies.md` already expected a fork.
- inferred: the reference for "correct" is CommonMark 0.31.2 as read by markdown-it-py (already used to confirm each deviation) and, where available, commonmark.js.
- unknown: whether some fixes interact (4, 5 and 6 are all HTML blocks in list items; 7 is list nesting). They may share a cause.

## Models / Forecasts / Risks
- **an idea of mine: the fork lives in a sibling clone, `~/Documents/Projects/panache`, with one `fix/*` branch per bug and an `omega` branch stacking them.** Reason: `third_party/` is a re-fetchable, git-ignored reading copy, and its fetch script could clobber local commits.
- **an idea of mine: export each branch with `git format-patch` into `docs/upstream/panache/` beside its PR draft.** Reason: the fork's commits are local-only, so this repo is where they're durable and reviewable.
- risk: rebasing onto a moving upstream `main`. Mitigation: small branches, one behavior each.
- risk: a local path dependency (`[patch.crates-io]`) makes `omega` build only where the fork is checked out. Accepted for now and recorded in `docs/dependencies.md` when it lands.

## Plan
1. Sibling clone at upstream `main`; confirm its validation command passes as-is.
2. For each bug, simplest first (3, 1, 4, 5, 6, 7, 2): fixture → red → fix → green → full validation → demo and PR draft → patch export.
3. Stack the branches into `omega`; point `omega-md` at it; flip the deviation tests; retire workarounds; `scripts/check.sh`.

## Progress
- 2026-10-13: task opened; sibling clone made; all seven reproduce on upstream main.
- 2026-10-13: baseline on upstream `main` (`87212acd`): `cargo test --workspace` 6589 passed, 0 failed, 10 ignored; an unpatched build lives in a `git worktree` at `../panache-main` for before/after demos.
- 2026-10-13: branches in `~/Documents/Projects/panache`, each passing the full validation command:
  - bug 3 → `fix/email-autolink-single-char-label`. observed: the panic is a one-character *domain label* (`b` in `<a@b.co>`), not a one-character local part as `omega-md` documents it.
  - bug 8 (new, found while fixing 4) → `fix/html-block-ends-with-list-item`: an HTML block in a list item ran past the item, even swallowing the next item's marker line.
  - bug 4 → `fix/html-block-on-list-marker-line`, **stacked on bug 8** (CommonMark example 175 needs both). observed: every HTML block type on a marker line was inline, and multi-line blocks were cut at line one. The CommonMark harness's test-only HTML renderer skipped HTML blocks in list items; the branch teaches it. 14 existing CommonMark snapshots had recorded the bug and change.
  - bug 5 → `fix/html-block-in-nested-list-item`: detection measured indent on the emission strip, which keeps the innermost item's indent (four columns two levels deep). It also fixes tab-indented HTML in a one-level item.
  - bug 6 → `fix/marker-only-item-keeps-blocks`: general, not HTML-specific. An item starting blank whose first block is any non-paragraph block (HTML, heading, fence, rule, quote, list) ended at the next blank line.
  - bug 7 → `fix/commonmark-deep-ordered-list-nesting`: ordered markers only; a Pandoc sibling preference (upstream #137) applied to CommonMark.
- 2026-10-13: further upstream deviations found (pre-existing on `main`, not yet fixed; CommonMark reference: markdown-it-py):
  - 9. after a non-paragraph block in a list item (fence, heading, rule, HTML), an unindented line stays in the item as a paragraph instead of closing the list (`- a\n\n  # h\nlazy`);
  - 10. a column-0 blockquote holding a list, after a list and a blank line, becomes a child of the preceding `LIST` (`- x\n\n> - q`);
  - 11. inside a list item, an ordered list not starting at 1 interrupts a paragraph (`1. a\n   9. b`); CommonMark §5.2 (exception 1) says it can't.
- 2026-10-13: bugs 2 and 9 share a cause → `fix/commonmark-lazy-line-needs-paragraph` (two commits). observed: CommonMark allows lazy continuation only for a paragraph, but Panache buffered any under-indented line into the item. The setext reordering (2) was downstream of that. The first commit gives a blank-start item its §5.2 rule 3 content column (marker + 1), which spec example 279 needs once laziness is right.
- 2026-10-13: integration branch `omega` = upstream `main` + all eight branches (nine commits, cherry-picked). Conflicts were only fixture registrations and two snapshots, regenerated and reviewed: fixes 4 and 5 agree on `list_item_html_div_tab_indent_commonmark`, and the blank-start content column corrects fix 6's fenced-code content (` code` → `code`, matching markdown-it). Full validation: 6601 passed, 0 failed, 10 ignored (baseline 6589 + 12 new tests).
- 2026-10-13: `omega-md` now path-depends on a worktree of `omega` at `../panache-omega` (`panache-parser` 0.33.0; the API change from 0.32.0 needed no code changes).
  - The seven deviation pins flipped and are now regression tests.
  - Retired workarounds: the embed's tolerance for block carriers and annotations misread as paragraphs; the projector's "fragile" base64 for carriers with blank lines nested two deep or on a marker line (and the item-depth tracking that served it).
  - Kept: carriers stay on the marker line (now CommonMark-correct, not a dodge), and the blank line after an enumtype annotation (readability; the old reason is gone).
  - One real fix was needed: `decode_carrier` measured container indentation from the block's first line, which on a marker line starts after the marker. It now takes the block's start column. Found by the corpus test: `COPYING.rst`'s line-block carriers stopped decoding once Panache read them correctly.
- 2026-10-13: a second marker-line fix in `omega-md`, found by dogfood (the PR drafts' `demo.md` files are Markdown under `docs/`). observed: a Markdown-native HTML block on a marker line kept its continuation lines' item indentation in `raw`, and the projector indented them again. `raw_text` now counts the first line from the block's start column, like `decode_carrier`. Unit case added in `project.rs` (`containers`).
- 2026-10-13: PR drafts in `docs/upstream/panache/` (README index, one folder per branch with `pr.md`, `demo.md` and the `git format-patch` series). Demo sections are generated by `tools/panache_demo.py` from an unpatched build of `main` and a build of each branch. observed: `git am --keep-cr` reproduces each branch's tree exactly; without `--keep-cr`, 02's CRLF fixtures lose their CRs. `.gitattributes` marks `docs/upstream/**` `-text`.
- 2026-10-13: decided (user): commit authorship follows upstream's accepted convention, not this repo's. observed: upstream `main` has four commits authored `Claude <noreply@anthropic.com>` (2026-07-28, committed by the maintainer), with `Co-Authored-By: Claude <model> <noreply@anthropic.com>` trailers. All fork commits (`fix/*` and `omega`) were rewritten to that author plus a `Co-Authored-By: Claude Opus 5.5` trailer. Every tree is unchanged (checked), and the patches were regenerated.
- 2026-10-13: decided (user): publish. Issues first for the larger changes (03/04, 06, 08), PRs for 01, 02, 05, 07, and issues for the two unfixed bugs. "We want fixes but we don't want to foist them on the maintainer."
- 2026-10-13: decided (user): `joevalleyfield/panache` is a clean fork carrying only what we explicitly push; `panache-omega` is Ω's fork of that fork and its customization point. Done:
  - the fork was created; the eight `fix/*` branches were pushed;
  - `omega` was pushed, then removed (my mistake: it's Ω's integration branch, not an offer upstream);
  - the nine mirrored upstream branches were deleted, after checking each was an exact mirror;
  - `../panache` now clones the fork (`origin`) with `upstream` = jolars;
  - `../panache-omega` is now its own local repository (no longer a worktree), with pushes disabled;
  - the planned git dependency was dropped, since Ω is local-only.

  `scripts/check.sh` passes.
- 2026-10-13: posted upstream (as joevalleyfield):
  - issues #559 (03+04, HTML blocks in list items), #560 (06), #561 (08), #562 (blockquote after a list, unfixed) and #563 (ordered list interrupting a paragraph, unfixed), each in the bug form's layout with the fork branches linked;
  - PRs #564 (01), #565 (02), #566 (05) and #567 (07), from the fork's branches.

  Bodies come from `docs/upstream/panache/` (draft header and local numbering removed; 05's note cites #559), each ending with the Claude Code line. observed: CI on all four PRs is `action_required`, awaiting the maintainer's approval for a first-time contributor. The spec citation for #563 was corrected to §5.2 exception 1 (was "§5.3").
- 2026-10-13: observed: a file-sync tool left stray `name 2.ext` copies in the panache clones (old or identical files; `git fsck` clean). Moved aside. Build checks now source an optional machine-local pre-flight hook (`scripts/check.sh`).
- 2026-10-13: fixed #562 → `fix/blockquote-after-list`. observed:
  - two paths, one rule ("at the list's level the line's content is the `>`"): the blank-line check (`compute_levels_to_keep` stripped every `>` and judged the quote's content) and, without a blank line, the quote opening inside the item;
  - the blank-line half applies to every dialect; no Pandoc snapshot moved.
- 2026-10-13: fixed #563 → `fix/ordered-list-interrupt-start-in-list-item`. observed:
  - CommonMark §5.2 exception 1 (empty item, or ordered start ≠ 1) was enforced only for a top-level paragraph, and the empty-item half was also broken inside items;
  - a marker at column 0 after an item (`- a\n9. b`) correctly starts a new list (markdown-it agrees) and is untouched;
  - it reuses 08's `has_open_paragraph`, duplicated so the branch stays independent.
- 2026-10-13: both are validated on their own branches (6590 passed, 0 failed) and stacked on `panache-omega`'s `omega` (one hand merge in `list_items.rs`). `scripts/check.sh` passes. Drafts 09 and 10 are in `docs/upstream/panache/`. Not pushed or posted yet.
- 2026-10-13: observed: re-cloning `panache-omega` set off a big round of sync conflict copies: 7846 files, plus 1500 symlink copies in the YAML suite, plus 4 differing `.rs` files equal to versions in git history. None was committed (checked every new commit and the stack); `fsck` clean. All were removed.
- 2026-10-13: observed: Panache's `build.rs` writes completions and man pages to a hard-coded `target/` (116 KB), ignoring `CARGO_TARGET_DIR`. Left alone.
- 2026-10-13: decided (user): push 09 and 10 to the public fork without linking or commenting, then lay low until upstream moves. Both branches pushed. A daily read-only watch (09:00) reports movement on #559–#567 and upstream `main`; it never posts or pushes.
- 2026-10-14: observed: upstream moved.
  - merged: #564, #565 and #567 (#565/#567 rebased in with `Claude` authorship; #564 squashed under joevalleyfield);
  - the maintainer fixed #562 (`0b852ef7`) and #563 (`2592b04f`) himself and closed them, so our 09 and 10 are superseded upstream;
  - PRs invited on #559, #560 and #561;
  - changes requested on #566: formatter re-indentation of nested HTML blocks, the block's extent (that's 03), and the Pandoc body lift needing list prefixes stripped and reinjected. He offered to push to our branch (maintainer edits are on).
- 2026-10-14: observed: gaps in the maintainer's fixes, checked with markdown-it:
  - #562 without a blank line (`- x\n> - q`) still nests the quote;
  - #563 leaves empty items (`- a\n  *`) interrupting;
  - #563 regresses `- # h\n  9. b`, because his rule treats any buffered text as an open paragraph.

  decided (user): no action on the gaps upstream for now; watch what else he does.
- 2026-10-14: done (user-approved 1, 2, 4):
  - 03, 04, 06 and 08 were rebased onto `0b852ef7` and validated (6606/6607 passed, 0 failed), then force-pushed with lease;
  - opened #573 (03, part of #559), #574 (06, fixes #560) and #575 (08, fixes #561); 04 waits on #573;
  - replied on #566: he's welcome to push; extent via #573 (rebase #566 on it); formatter and Pandoc points to follow;
  - `panache-omega`: `omega` was rebuilt on `0b852ef7` + 03, 04, 05, 06, 08 + a local gap commit (blockquote start without a blank line; his #563 rule using `has_open_paragraph`, plus empty items), with fixture `omega_local_list_interrupt_gaps_commonmark`. The old stack is kept as `omega-2026-10-13`.

  omega `scripts/check.sh` passes; survey rst→md→rst 17/17, md→rst→md 33/73; `roundtrip panache:*` 73/73 exact.
- 2026-10-14: decided (user): respond promptly to the maintainer; auto-fix is fine if it doesn't create churn for others. Auto-fix is on for #566 and #573–#575; it only wakes this session, and fixes are pushed deliberately and batched.
- 2026-10-14: addressed all three #566 review points:
  - rebased #566 onto 03/#573 (his `  - c` case);
  - `fix(parser): strip container prefixes before lifting HTML block bodies`: Pandoc's lift inside containers now strips each body line's prefix via `split_pieces` and reinjects it, as the blockquote lifts do. Two call sites (the plain body path, and the close-split path his example took). No existing snapshot moved. New golden case `html_block_div_nested_list_item_pandoc`;
  - `fix(formatter): move a list item's HTML block to its formatted indent`: swaps the source content column (`container_content_offset`) for the formatted one; falls back to raw output when a line doesn't reach the column, and in ignore regions. New formatter golden case `list_item_html_block_reindent_commonmark` (failed idempotency before; output renders the same as input under markdown-it).

  Validation: 6609 passed, 0 failed. Force-pushed with lease; follow-up comment posted. Both commits were cherry-picked onto `panache-omega`'s `omega`, and omega `scripts/check.sh` passes.
- 2026-10-13: results: `scripts/check.sh` passes; omega 650 passed, 0 failed, 3 ignored; survey rst→md→rst 17/17 (was 16/17, `standard.rst` dropped off `KNOWN`), md→rst→md 23/49 (rST's declared limits); `roundtrip panache:{commonmark,gfm,pandoc}` 49/49 exact each.
- 2026-11-07: observed: upstream main moved to v3.17.2 (`5ce0483a`, panache-parser 0.34.2); none of its commits touch the list or blockquote parser files, and all three gaps are still wrong upstream (checked with `panache parse --flavor commonmark`). done: `omega` in `panache-omega` rebased onto it (the old tip is branch `omega-pre-1107`), and the `omega-md` pin bumped from `=0.33.0` to `=0.34.2`. `scripts/check.sh` passes; panache-omega's workspace tests pass.
- 2026-11-07: done (user-approved): reported the three remaining list-interrupt gaps upstream as jolars/panache#611 (blockquote after a list item), #612 (empty marker in a paragraph) and #613 (non-1 ordered list after a heading), worded as small further refinements with the fix offered as a PR if wanted. Split the local gap commit into three branches off `upstream/main` and pushed them to the public fork: `fix/commonmark-blockquote-ends-list-item`, `fix/commonmark-empty-item-cannot-interrupt-paragraph`, `fix/commonmark-list-after-heading-in-item`, each with its own golden case. `omega` was restacked as those three on `upstream/main` (parser source identical to before; the combined `omega_local_...` fixture is replaced by the three; the old tip is `omega-pre-split`). No PRs opened. `scripts/check.sh` passes.
- 2026-11-08: observed: a fenced code block inside a block quote inside a list item gains three spaces before its opening fence in Panache's tree, so the CST does not print back the input (L1 fails, lengths 56 → 59). Found by a harvested conversation message (`corpus/md/harvested/antigravity-03.md`); minimal input, which `omega roundtrip` reports as `MISMATCH … expected ⟨```\n   > x … actual ⟨   ```\n   > x`:

  ```text
  2. item
     > quote
     >
     > ```
     > x
     > ```

  after
  ```

  Not yet reduced further, checked against upstream `main`, or fixed; the user triages and posts upstream. Until then `nested_containers_hold_on_every_document` (`crates/omega-md/tests/omega.rs`) exempts that one document, with this task named as the reason.
- 2026-11-12: observed: upstream v3.18.0 (`0fefcb26`, panache-parser 0.35.0) fixes all three remaining list-interrupt gaps (#611, #612, #613, closed 2026-11-11; commits `6764249d`, `4ee1d829`, `d0ab49ec`). Checked with `panache parse --to pandoc-ast` at flavor commonmark on the original inputs and on our three fixtures: the blockquote ends the list, `*`/`1.` stay paragraph text, `9. b` after `- # h` is a nested ordered list starting at 9. done: our three local commits dropped; `omega` in `panache-omega` is now exactly `v3.18.0` (old tip: branch `omega-pre-318`), and the `omega-md` pin bumped from `=0.34.2` to `=0.35.0`. `scripts/check.sh` passes. Nothing is stacked locally any more; the `fix/*` branches on the public fork are superseded.
- 2026-11-26: the fence bug of 11-08 got its own task, `261126-fence-in-quoted-list-item`, and is fixed: the fence opener repeated prefix bytes the core had already emitted. done: two local commits on `panache-omega`'s `omega` over `v3.18.0` (the old tip is `omega-pre-1126`), draft and patches in `docs/upstream/panache/11-fenced-code-in-quote-prefix-repeated/`, and the `nested_containers` exemption removed. Nothing pushed or posted. Other lossy parses found while probing are in `261126-lossy-markdown-parses`.
- 2026-11-26: done: a third local commit, `906418a4`, fixes the multi-line setext heading in a list item (`261126-lossy-markdown-parses`; the tip before it is `omega-pre-setext-fold`; draft and patch in `docs/upstream/panache/12-multiline-setext-in-list-item/`). Nothing pushed or posted.

- 2026-11-28: observed: upstream `main` is `v3.20.0` (`70aa767c`, `panache-parser` 0.37.0), 50 commits past `v3.18.0`. The PRs for 01 to 03 and 05 to 08 are merged (`docs/upstream/panache/README.md`). **decided (user, 2026-11-28):** after a trial, asked whether to land the rebase, the user answered "Land the rebase". done: the six local commits sit on `v3.20.0` (`omega` tip `015831dd`; old tip `omega-pre-320`), and the `omega-md` pin went from `=0.35.0` to `=0.37.0`. Conflicts arose at four commits, in `code_blocks.rs`, `core.rs` and `core/list_items.rs`, from upstream's shorter fence-opener signature and from lines added at the same places. Evidence: fork `cargo test --workspace` 7211 passed, 0 failed, 10 ignored; `check`, `clippy` and `fmt --check` clean; no snapshot changed. `scripts/check.sh` exit 0, 931 passed, 0 failed, 4 ignored, 41 page tests (in the trial, one page test about following a streamed reply failed once, then passed in three repeats and two full runs; cause not found). `md_parse_check.py` self-tests pass in release and debug, and `run` gives the same results in both: print-back and locks as before (CommonMark 0, GFM 1, Pandoc 4); documents differing in structure 17 to 14 (CommonMark), 20 to 17 (GFM), Pandoc 38 as before. In the trial, old and new probes on one set of 8,615 documents differed in the outlines of 3 (CommonMark and GFM), each going from differing from the references to agreeing; release syntax trees also differed in 4 more GFM documents and 4 Pandoc ones, mostly text no longer read as math, whose correctness wasn't judged. **Not done:** a before and after comparison over generated inputs.

- 2026-11-28: **decided (user):** `omega` is pushed to the public fork, and fork maintenance recurs about every fifth scheduled cycle (`tasks/recurring/templates/panache-fork-maintenance.md`, with the user's words). done: the tip commit's message, which still called it parked, was reworded (`015831dd` to `3a2ae217`, same tree); the `fork` push URL in `../panache-omega` was enabled, `upstream`'s left disabled; `omega` was pushed as a new branch, and `git ls-remote` showed `3a2ae217`. Before the push, the six messages, the added lines and the golden inputs were checked for upstream references and private text. No other branch or tag was pushed, and no pull request or issue was touched.

- 2026-11-28: **decided (user):** "No reason not to let my main track upstream's." done: the fork's `main` fast-forwarded from `87212acd` (`v3.16.0`) to `70aa767c` (`v3.20.0`), and `../panache`'s local `main` with it. No tag was pushed. The push registered the repository's workflows on the fork and started `Build and Test` and `Lint` there. Maintenance now keeps `main` current.

- 2026-11-30: maintenance cycle (`tasks/recurring/runs/261130-panache-fork-maintenance.md` has the figures). observed: upstream `main` is `248a132d`, one commit past `v3.20.0`, a Pandoc fix for code spans in quoted lists. All eight patches are still needed (with upstream's parser alone, 16 `omega-md` tests fail). done: they rebase onto it on the local branch `omega-rebase-248a132d` (`729abd7b`) with one conflict, and the fork's tests (7214 passed) and Ω's `scripts/check.sh` steps pass on it. observed: none of 9,889 real documents changes in any probe result or syntax tree; of 788,387 generated inputs, CommonMark and GFM trees don't change, while in Pandoc 27 stop printing back (upstream alone does the same to all 27), 54 are newly read differently from `pandoc` and 730 newly match it. **Parked:** `omega` stays at `8e291dcc` and the pin is unchanged; landing is waiting on the user (Decision waiting). The saved patches of drafts 11 to 17 were regenerated against `248a132d`. The local clone's `main` was fast-forwarded, and after review the PM fast-forwarded the fork's `main` to `248a132d`; the two workflows that started both passed.

- 2026-12-01: maintenance cycle (`tasks/recurring/runs/261201-panache-fork-maintenance.md`). observed: upstream `main` is unchanged at `248a132d`. done: traced the trial's print-back failures to a tab that precedes a quote marker at a list item's content column being written back as four spaces (older than upstream's commit, which reaches it from one more shape), and fixed it in a new trial commit, `64f9c376` (draft 18, `docs/upstream/panache/18-tab-before-quote-marker-in-list-item/`; tip of `omega-rebase-248a132d` was `729abd7b`). Fork `cargo test --workspace` 7219 passed, 0 failed, 10 ignored; `check`, `clippy`, `fmt --check` clean. observed: over generated inputs no input that printed back on the `v3.20.0` stack stops printing back on the trial (132 Pandoc inputs did on its parent), none newly panics, and about 5,000 to 90,000 per flavor print back that did not; in 10,576 real documents no probe result differs. **Still parked:** `omega` stays at `8e291dcc`, since upstream's commit alone moves some Pandoc readings away from `pandoc` (54 of 11,131 compared in the 2026-11-30 measurement, not remeasured), and the fix itself changes whether a fenced div opens in 13 of the generated Pandoc inputs. Nothing pushed.
- 2026-12-02: **decided (user):** the path is forward: when a rebase brings regressions we fix them and move on, not hold `omega` on an old upstream; we keep a patch set that makes Panache what Ω needs, push contributions upstream cautiously where that makes most sense, and would ideally not maintain a fork forever, but stay in charge of our own destiny and good stewards to the community. done: the trial landed. `omega` moved from `8e291dcc` to `64f9c376` (old tip `omega-pre-248a132d`); fork tests 7219 passed, clippy and fmt clean; Ω's `scripts/check.sh` passed (1017+ tests, 41 page tests); pushed to the fork with `--force-with-lease=omega:8e291dcc…`, and `git ls-remote fork omega` shows `64f9c376`. The 54 newly differing and 13 div readings were accepted as the trade (not remeasured).
- 2026-12-02: done: draft 19, commit `c3c0ec32` on `omega` (`64f9c376` before, marked `omega-pre-html-in-indented-quote`): an HTML block in a quote ended after its first line when the list indent before the quote marker was four columns or more (`10.` items, two lists deep); the continuation check counted markers on the raw line, which reads three columns of indent. Fork tests 7224 passed, clippy and fmt clean; `md_parse_check.py` identical before and after in all three flavors; over 2,982 generated documents 588 read differently and 576 now match cmark-gfm's counts, none newly differ. observed: a quote on a marker line two lists deep (`- - > x`) still drops bytes in the tree (`261126-lossy-markdown-parses`). Not pushed.
- 2026-12-02: done: draft 20, commit `4d46884b` on `omega` (`c3c0ec32` before, marked `omega-pre-quote-on-nested-marker`): a quote on the marker line of a list inside a list item (`- - > q`) dropped the rest of its line, because the inner item's `BqDispatch` finish was discarded. Fork tests 7228 passed, clippy and fmt clean; results on 9,587 real documents identical before and after in all three flavors (release and debug); over 156,360 generated inputs only lossy to printing back changed. The same discard in the in-quote path (`- > - > q`, `- > 1. > q`) is left, since passing the signal there mislabels text or panics. Not pushed. Task: `261126-lossy-markdown-parses`.
- 2026-12-03: done: draft 21, commit `54ae68c9` on `omega` (`4d46884b` before, marked `omega-pre-list-in-quote-marker-line`): a list inside a quote on the marker line of a list item (`- > - > q`, `- > 1. > q`) dropped the rest of its line. Two causes: the in-quote path discarded the inner item's `BqDispatch` finish, and the dispatch's strip of the marker line treated only the innermost list marker as emitted (the earlier trial returned the signal alone and failed there). New flag `ContainerPrefix::outer_list_markers_on_line_0`, set only by `dispatch_bq_after_list_item`. Fork tests 7232 passed, clippy and fmt clean; results on 9,595 real documents identical before and after; over 53,760 generated inputs per flavor only lossy to printing back changed (2,240 per flavor; 292 of the CommonMark ones differ from cmark-gfm in structure, by the two older causes). Not pushed. Task: `261126-lossy-markdown-parses`.
- 2026-12-03: maintenance cycle (`tasks/recurring/runs/261203-panache-fork-maintenance.md`). observed: upstream `main` moved from `248a132d` to `ce64d4e0` (nine commits: a raw TeX line-ending fix in the parser, three formatter fixes, dependency bumps); nothing upstream fixes what we carry (with its parser alone 18 `omega-md` tests fail). done: the fork's `main` and `../panache`'s `main` fast-forwarded to `ce64d4e0`; the twelve commits rebased without a conflict onto a trial and landed: `omega` moved from `54ae68c9` to `b39f244f` (old tip `omega-pre-ce64d4e0`). Fork `cargo test --workspace` 7243 passed, 0 failed, 10 ignored; `check`, `clippy -D warnings`, `fmt --check` clean. Ω `scripts/check.sh` from a scratch workspace on the trial: 1027 passed, 0 failed, 4 ignored; identity 147/147; 41 page tests. `md_parse_check.py run`, release and debug, 9,867 documents: summaries and failing-document files identical to the old stack. Over 2,025,227 generated inputs per flavor, no print-back, panic or syntax-tree difference in any flavor. Saved patches of drafts 11 to 21 regenerated against `ce64d4e0`. **Not pushed:** `omega` waits for the PM's push (`--force-with-lease=omega:54ae68c9411736447ac92588a18a6a0c40b95231`).
- 2026-12-04: done: draft 22, commit `410947ca` on `omega` (`b39f244f` before, marked `omega-pre-gfm-table-rows`): a GFM pipe table ended at the first body line without a pipe, where cmark-gfm and markdown-it-py read that line as a one-cell row (`tasks/open/261126-lossy-markdown-parses.md`, "GFM tables that end early"). Fork tests 7249 passed, 0 failed; clippy and fmt clean. **Not pushed:** `omega` waits for the PM's push (`--force-with-lease=omega:54ae68c9411736447ac92588a18a6a0c40b95231`, since the last-pushed tip is still `54ae68c9`).
- 2026-12-05: maintenance cycle, parked (`tasks/recurring/runs/261205-panache-fork-maintenance.md` has the figures). observed: upstream `main` moved from `ce64d4e0` to `80c2e399` (28 commits), including `b484c5b9`, a refactor to a two-phase block parser. With upstream's parser alone, every input of drafts 11 to 21 prints back and is read as before, and a throwaway fuzz of 727,550 generated block inputs finds no failure in any flavor, and one of 1.5 million inline inputs finds none in CommonMark or GFM and five Pandoc panics (inline emphasis). Draft 22 is still needed; ported by hand onto upstream as trial branch `omega-rebase-80c2e399`, `72809355`. The fork passes its checks on the trial (7987 tests). inferred: drafts 11 to 21 can be dropped.

**Decided (user, 2026-12-06), replacing the decision waiting of 2026-12-05:** land the trial, give the tests a test-only way to fail on a marked input (option B), and keep a canary of real parser failures. **Done 2026-12-06** (details in `tasks/recurring/runs/261205-panache-fork-maintenance.md`, "Landed"): `omega` in `../panache-omega` moved from `410947ca` to `72809355`, upstream `80c2e399` plus draft 22 (old tip `omega-pre-80c2e399`; `omega-rebase-80c2e399` is the same commit). Not pushed: the fork's `omega` is still `410947ca`, and the push needs `--force-with-lease=omega:410947ca8066431c5a43b4b8e23ba53ba593e489` after the PM's review (the commit message was read when the trial was made: no `@` mentions, issue or PR references or links). The 43 tests now fail a front end by a mark, the canary is `crates/omega-md/tests/canary.rs`, `scripts/check.sh` passes. Drafts 11 to 21 are no longer carried; their folders stay in `docs/upstream/panache/` as a record. The earlier decision, kept as its record: how to keep a test layer for locked blocks now that the parser has almost nothing left to lock. Landing the trial leaves 43 tests in Ω failing, all by their own check that a known failing input still fails (`crates/omega-md/tests/locked.rs`, `crlf.rs`, and tests in `omega-cli`, `omega-block-view` and `omega-rst`); the real parse failures they were built on are gone from CommonMark and GFM. Left: Pandoc panics in inline emphasis (`_**a*_a**_ _` panics; reduced from a real document). An idea of mine: give `omega-md` a test-only way to make the parser fail on a marked input, so the locked-block tests need no real parser bug (the core's own tests already use a front end that fails on request); the reason is that every fix upstream makes would otherwise strand more of them. The alternatives are to rewrite the tests on the Pandoc panic shape (fragile, one flavor) or to delete the second layer. Until then `omega` stays at `410947ca` (unchanged, last pushed), and the trial branch is kept. Epistemic status: proposed.

**Decision waiting** (2026-12-01, replacing the one of 2026-11-30): whether to land `omega-rebase-248a132d` at `64f9c376`. The blocker named on 2026-11-30, inputs that stop printing back, is gone on everything measured; what remains is a reading trade-off: upstream's fix makes 730 generated Pandoc readings newly match `pandoc` and 54 newly differ, and no real document changes. **proposed** (an idea of the engineer's): land it, since the cost that locks a document is removed and the readings that move are rare dense inputs; the push needs `--force-with-lease=omega:8e291dcc053c61e097c2b59c4ff6e58f0ebb7d04` after marking `omega-pre-248a132d` at `8e291dcc`.

**Superseded decision** (2026-11-30): whether to land `omega-rebase-248a132d`, which brings upstream's Pandoc fix and its new print-back failures on generated inputs, or to stay on the `v3.20.0` stack until upstream moves again. **proposed** (an idea of the engineer's): stay until the next maintenance cycle, since no real document in the measurement reads differently, while the new failure locks a whole document.

**Decided (user, 2026-12-04): label each fork commit's justification.** Why we call a behavior a bug differs in strength (Ω's law: print back or panic; spec text; the references; the formatter's own invariant), so `docs/upstream/panache/README.md` carries a label per draft and every new draft names one. The maintainer's intent is read passively first (his issues, PR comments, commits and docs, for consistency and a change in posture); asking him, politely, is for the cases that matter most to Ω, if any do. Nothing has been asked. **Not yet verified:** the labels for 01 to 21 come from the drafts' summaries, and no draft's spec citation was checked against the spec text except 22 (GFM 0.29, "Tables").

- 2026-12-06: landed the trial (see the decision above): `omega` is upstream `80c2e399` plus one commit, `72809355`; `omega-md` builds on it with no code change in the parser path, and the Ω side changed only in its tests (the `test-failures` hook and the canary). `docs/dependencies.md`, `docs/upstream/panache/` (draft 22's patch regenerated against `80c2e399`; drafts 11 to 21 marked dropped) and the README's state row are updated. The maintenance count is reset to 0.

## Acceptance Evidence
