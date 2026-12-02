# Parser fork maintenance, 2026-12-01

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: parked, with the print-back regression fixed on the trial.** Upstream
hadn't moved, so the trial of 2026-11-30 was kept and the cycle traced and
fixed the cause of its 27 generated Pandoc inputs that stop printing back. The
fix is a new commit on the trial branch. `omega` didn't move, because upstream's
own commit still changes how some Pandoc inputs read.

## Sync

- Upstream `main` is `248a132d` ("fix(parser): preserve Pandoc code spans in
  quoted lists"), unchanged since 2026-11-30. The fork's `main` and the local
  clone `../panache`'s `main` were already at it; nothing was pushed. The
  fork's `omega` is `8e291dcc053c61e097c2b59c4ff6e58f0ebb7d04`, the local
  `omega` too (8 ahead, 1 behind upstream `main`).
- Fetching writes under `../panache-omega/.git`, which the command sandbox
  refuses, so the fetches ran outside it. The fetch also showed the fork's
  `fix/html-block-on-list-marker-line` and `fix/marker-only-item-keeps-blocks`
  branches updated and `fix/ordered-list-interrupt-start-in-list-item` new
  (remote state read; none was touched here), and an upstream `block-parser`
  branch.
- Our PRs, read with `gh`: #564 to #567 and #573 to #575 are still merged.
  Upstream's open PRs are the release PR #648 (`v3.20.1`, which would follow
  `248a132d`) and #647 (a formatter fix); neither is about what our patches fix.
  Upstream hasn't fixed anything we carry: with its parser alone, the tests for
  each patch still fail (2026-11-30 measurement, `main` unchanged).

## What's still needed

All eight patches, as on 2026-11-30: upstream's tip is the same commit.

## Tracing the regression

Starting from `>- ```\n```\n\t>`, through a throwaway example that prints the
Pandoc tree. The trial's tree has `WHITESPACE "    "` where the source has a
tab, before the `>` of the last line. The same four spaces appear for `>- x\n\t>`
on the old stack (`8e291dcc`): the fault is older than the trial. Upstream's
commit stops a bare backtick line from closing a code span in a quoted list,
which sends the first shape down the path that already misspelled the tab.

Cause: when a quote marker sits past a list item's content column, its prefix is
folded into the marker's count of leading spaces (`marker_info_for_line`, in
`parser/core/blockquotes.rs`), and each emitter writes that count back as
spaces. A tab in the prefix becomes four spaces. The count is also copied into
the list item's, paragraph's and definition's buffers, which re-emit it the
same way.

Fix, commit `64f9c376` on the trial branch (draft 18): the marker keeps the
prefix text when it holds a tab, apart from its own leading spaces, and every
emitter writes it as it was (directly as `WHITESPACE`, or as the buffer's
prefix segment ahead of the marker). A prefix without a tab is counted as
before. Authored `Claude`, with the `Co-Authored-By` trailer, no `@` mentions
or references. New test file `tests/quote_marker_tab_prefix.rs`, five tests in
three flavors; all fail without the change.

## Checks on the trial (tip `64f9c376`)

- Fork: `cargo test --workspace` 7219 passed, 0 failed, 10 ignored (7214 before
  plus the five new); `cargo check --workspace`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings` and
  `cargo fmt -- --check` clean.
- Ω in a scratch workspace with `omega-md` pointed at the trial:
  `scripts/check.sh` exit 0 outside the command sandbox (inside it the run was
  cut off by a system call the sandbox refuses): 1017 tests passed, 0 failed,
  4 ignored; identity round trip 143/143 exact; rST oracle self-test 0
  failures; 41 page tests passed. The machine's pre-flight hook was skipped
  with `OMEGA_LOCAL_PRECHECK`, and the build went to a scratch directory. The
  `panache-parser` path in `crates/omega-md/Cargo.toml` was changed for the run
  only and not committed.

## Real documents

- `md_parse_check.py run`, release, old stack (`8e291dcc`) and trial,
  10,575 distinct documents (sessions about Ω left out): the printed summaries
  are identical, and so are the failing-document files. Not printing back:
  CommonMark 0, GFM 1, Pandoc 6, plus 1 Pandoc panic. Differing in structure
  from the references: CommonMark 3, GFM 6, Pandoc 47 (plus 55 by dialect).
- `parse_probe` on one snapshot of 10,576 documents (this record is the
  extra one), release, three flavors: no probe result differs between the old
  stack and the trial, in any flavor.
- Not run: debug builds, and per-document syntax trees (the probes carry
  outlines and locks, not trees).

## Generated inputs

Throwaway generators with fixed seeds, written for this cycle (the 2026-11-30
generator wasn't kept, so these are not the same inputs). Old stack, the trial
without the fix (`729abd7b`) and the trial with it, three flavors, release,
comparing print-back and a hash of the whole syntax tree.

- Set A, 444,972 inputs: every pairing of two lines from 33 prefixes and 32
  bodies (quotes, list markers, tabs; fences, headings, rules, HTML, divs,
  tables, definitions, tab-quote lines), 150,000 random runs of three to eight
  lines, and CRLF and no-final-newline copies.
  - Old to trial without the fix: Pandoc 1 input stops printing back; 2,639
    Pandoc trees change; CommonMark and GFM none.
  - Trial without the fix to the fix: CommonMark 4,833, GFM 4,833 and Pandoc
    5,352 inputs print back that didn't; no input stops printing back; every
    CommonMark and GFM tree change is such a gain. Pandoc has 167 further tree
    changes with unchanged print-back (154 still don't print back, 13 do).
    Old to trial with the fix: no input stops printing back, no new panic.
  - The 13: all contain a tab-prefixed line and a `::: x` line, and a fenced
    div opens in the fixed tree that didn't before (the old stack opens none).
    Counting divs against `pandoc` 3.13: 4 move to agree, 4 move away, and 5 are
    unchanged in agreement. Why the tab-prefixed line now decides whether the
    div opens wasn't traced (**inferred**: the old respelled prefix was the
    wrong length, and the div's closer search saw it).
- Set B, 1,100,000 three-line inputs (10 prefixes, 10 bodies, all triples),
  focused on quoted lists, fences and tabs:
  - Old to the trial without the fix: 132 Pandoc inputs stop printing back.
  - Old to the fix: none stops printing back, no new panic; failures drop from
    242,832 to 678 over the 3,300,000 readings. Every tree that the fix changes
    compared with its parent is a gain in print-back (CommonMark 76,901, GFM
    76,901, Pandoc 88,484).
- Not repeated: the comparison of Panache's Pandoc AST with `pandoc` over the
  changed inputs (the 730 and 54 of 2026-11-30); the tool was a throwaway. The
  fix changes none of the trees that comparison covers except where print-back
  was already failing (inferred from the counts above, not measured).

## Landing

Parked, under the template's rule (step 5): the checks pass and nothing that
printed back stops, but upstream's commit still moves some Pandoc readings away
from `pandoc` (54 newly differ, on the 2026-11-30 numbers), and the fix itself
changes how 13 generated inputs read. `omega` and Ω's pin are unchanged, so no
`omega-pre-…` branch was made. The trial branch `omega-rebase-248a132d` is
local, tip `64f9c376` (was `729abd7b`); it isn't for pushing.

## Decision for the user

Whether to land `omega-rebase-248a132d` at `64f9c376`. The print-back blocker
of 2026-11-30 is gone on everything measured; what remains is a trade of
readings: 730 newly match `pandoc` and 54 newly differ (2026-11-30), and the
fix's 13 div changes, with no real document changing.

**proposed** (an idea of the engineer's): land it. The cost that locked a whole
document is removed, and what is left moves only rare dense inputs.

If it lands: mark `omega-pre-248a132d` at `8e291dcc`, move `omega` to
`64f9c376`, record the hashes in `docs/dependencies.md` (the pin's version
doesn't change), run `scripts/check.sh`, and push with
`--force-with-lease=omega:8e291dcc053c61e097c2b59c4ff6e58f0ebb7d04`. Before
that push, read the new commit's message once more for references (it has none).

## Records and housekeeping

- Saved patches: drafts 11 to 17 are unchanged (their commits are as before);
  draft 18 was added with `git format-patch`.
- The untracked `golden_parser_cases__parser_cst_setext_multiline_in_list_item_commonmark 2.snap`,
  `index 2` and `AUTO_MERGE 2` in `../panache-omega` were not touched.
- Worktrees for the trial, the old stack and the unfixed trial were made in
  the cycle's scratch directory and linked from `../panache-omega`'s git
  directory; they are removed at the end.
- Not verified: the block view page by hand; Ω's own output on the real
  documents beyond the probes; writes through Ω on the new Pandoc shapes; debug
  builds of the fixed parser over real documents.
- Cadence count reset to 0: synced, and the decision to land is recorded as
  waiting on the user.
