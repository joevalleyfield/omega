# Parser fork maintenance, 2026-12-05

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: synced, parked with a decision waiting; landed on 2026-12-06 (see "Landed" at the end).** Upstream moved 28
commits, one of them a rewrite of the block parser that makes twelve of our
thirteen patches unnecessary. The trial passes the
fork's checks, but moving `omega` would leave 43 tests in Ω failing, because
they pin parser failures that no longer exist. `omega` stays at `410947ca`.

## Sync

- Upstream `main` is `80c2e399` (was `ce64d4e0`). It includes `b484c5b9`,
  "change to a two-phase block parser model" (about 26,000 lines changed in
  `panache-parser`, 226 files in all), plus parser fixes (lazy fenced div
  closers and pipe tables in quotes, grid rows, table captions, footnotes,
  backticks in lazy quotes) and many formatter fixes. `panache-parser` is still
  0.37.0.
- The fork's `main` (`ce64d4e0`) is an ancestor of upstream's, so it
  fast-forwards; the PM does that, and `../panache`'s `main`. Not done here.
- Before the cycle `omega` was `410947ca` (13 ahead of `ce64d4e0`, 13 ahead
  and 28 behind upstream `main`); `fork/omega` is the same SHA, confirmed by
  `git ls-remote`.
- Our PRs, read with `gh`: #564 to #567 and #573 to #575 are merged; no other
  of ours is open. The only open upstream PR is the release PR #648.

## What's still needed

Twelve of the thirteen are not.
- `omega-md`'s tests against upstream's parser alone (a scratch Ω workspace
  with `omega-md` pointed at a detached worktree of `80c2e399`): all 68
  Markdown-front-end tests pass but one, the GFM table test (draft 22); the
  corpus round trip passes (4 of 4; it panicked on `ce64d4e0`). The other
  failures are the locked-block tests, below.
- The fork's own tests for drafts 11 to 21, applied to upstream: the five
  integration test files pass; the golden file runs 1,058 cases and six
  differ, each only in token kinds (a quote marker or indent as `LINE_PREFIX`
  instead of `BLOCK_QUOTE_MARKER` or `WHITESPACE`, a tab as
  `CODE_TAB_TWO_COLUMNS`), and the text still prints back. **inferred:**
  upstream's new kinds are an intended part of the rewrite.
- Draft 22 is still needed; the new upstream code path (`prepare_pipe_table`)
  differs, so it was ported by hand (a `gfm_pipeless_row` check on the row
  loop; same function, same tests), one commit.

## Trial

Trial branch `omega-rebase-80c2e399` in a worktree in the temporary
directory: upstream `main` plus one commit, `72809355` (draft 22, message
unchanged from `410947ca`). A plain rebase of the twelve parser patches
conflicts at its second commit (`code_blocks.rs`) and the rewrite makes the
rest moot, so they were dropped, not ported. The old tip is marked
`omega-pre-80c2e399`. `omega` was not moved.

Commit message read: no `@` mentions, issue or PR references or links, apart
from the `Co-Authored-By` trailer. The test inputs in it are synthetic.

## Checks on the trial

- Fork: `cargo test --workspace` 7987 passed, 0 failed, 10 ignored;
  `cargo check --workspace`, `cargo clippy --workspace --all-targets
  --all-features -- -D warnings` and `cargo fmt -- --check` exit 0. A scratch
  `CARGO_HOME` (a copy of the registry cache) was used, as before.
- Ω in a scratch workspace on the trial: `cargo clippy --all-targets -- -D
  warnings` and `cargo fmt --check` pass; identity round trip 150/150 exact;
  the `panache` adapter 132/132 exact (18 skipped). `cargo test --workspace
  --no-fail-fast`: 998 passed, **36 failed by the summary lines, 43 distinct
  failing tests**, 4 ignored (some test binaries stop at a first failing test, so the
  summary count is the lower). Every one that was read fails on a check that a known
  failing input still fails ("now reads", "the input no longer locks", "the
  parser prints this back now"): `omega-md` `locked.rs` (22 of 26), `crlf.rs`
  (1), `omega-cli` `wire.rs` (7), `cli.rs` (1), `locked_rst.rs` (3), `math.rs`
  (1, `the_math_fence_works_inside_containers`: GFM now prints back that input),
  `spellings.rs` (1), among others. `scripts/check.sh` was not run to its end for
  that reason.

## Real documents

`md_parse_check.py run`, old stack (`410947ca`) against the trial, 10,706
distinct documents, release (not repeated in debug; the printed summaries are
the evidence). `markdown_it` isn't installed, so the comparison with it was
skipped, as the script says.

- Not printing back, or panicking: CommonMark 0 before and after; GFM 1
  document not printing back before and 0 after; Pandoc 2 not printing back and
  1 panic before, 3 panics after (the same documents; the two that did not print
  back now panic). A panic locks the document, as a print-back failure does. New
  panic places: `inlines/core.rs` lines 420 and 701 (reduced: `_**a*_a**_ _`, 1
  document, and 2 documents whose reduced form is a long JSON-like text).
- Differing in structure from the references: CommonMark 15 to 12, GFM 15 to
  13, Pandoc 48 to 33 (53 by dialect, unchanged). Not looked at in detail:
  which documents moved.

Not run: per-document syntax trees; the Pandoc AST comparison over generated
inputs; the generated-input comparison of old stack and trial (the old stack
is no longer the baseline we'd choose, and the new stack prints back
everything generated; see below).

## Generated inputs

Throwaway fuzzers in a scratch workspace, not committed, on the trial:
every 1 to 3 line sequence from 50 lines (127,550 inputs) and 600,000 random
runs of 3 to 9 lines: no input fails to print back or panics in any of the
three flavors. A second, over inline punctuation (1.5 million random strings of
3 to 14 pieces): CommonMark and GFM no failure; Pandoc 5 panics (emphasis,
`_`, `__`, `**`, `~~`, `[^1]`). On `ce64d4e0` the earlier cycle found 32,719
failing inputs in 2 million.

## Why parked

**Decision waiting** for Tim, recorded in the task. Landing is blocked not by a
regression but by what Ω's tests are built on: they say "each first checks
that its input still fails, so a parser fix shows up here". The parser fixed
all of them. There is no failing CommonMark or GFM input to rebuild them on.
An idea of mine (proposed): a test-only way for `omega-md` to fail on a
marked input, so the tests don't depend on a parser bug. The trade:
landing means about 43 tests rewritten (or a design for that second layer),
and brings in a parser with far fewer failures (fewer real documents failing and fewer
structure differences from the references)
and 12 fewer patches to carry; staying means Ω's parser is 28 commits behind.

**Decided (user, 2026-12-06):** land the trial, and give the tests a test-only way for `omega-md` to fail on a marked input (option B), so they stop depending on a parser bug. **Also decided (user, 2026-12-06):** a canary, a short list of inputs the real parser is known to misread, expected empty for CommonMark and GFM today, with a check that the parser still fails on each. The canary has to be shown at least once to fail when it should (a deliberately listed input that the parser reads fine must make it fail). The canary's list is where a future parser bug goes; the 43 tests don't depend on it.

Design notes (proposed, from reading `omega-core/src/lock.rs` and `omega-md/tests/locked.rs`): the core's `Flaky` toy marks a block by a word in its text and mangles it (`!drop`, `!swap`, `!panic`); the `omega-md` hook should mark by a substring of the real Markdown instead, and mangle the block's printed text in a way that leaves the tree consistent (swap the first two characters) or panic. The tests in `omega-cli` that run the binary (`cli.rs`, `wire.rs`) can't use an in-process wrapper, so they need a switch the binary reads, compiled only under a cargo feature; sizing that is the first step.

## Landed (2026-12-06)

The user decided to land the trial, give the tests a way to fail on a marked
input, and keep a canary. All done, in `omega` (Ω) and in `../panache-omega`.

- **The branch.** `omega` in `../panache-omega` moved from `410947ca` to
  `72809355` (`git checkout -B omega omega-rebase-80c2e399`; the old tip is
  `omega-pre-80c2e399`). Not pushed: the fork's `omega` is still `410947ca`.
  The push (the PM's, after review) needs
  `--force-with-lease=omega:410947ca8066431c5a43b4b8e23ba53ba593e489`. The
  fork's `main`, and `../panache`'s, are not fast-forwarded here either.
- **The hook** (sized first). A cargo feature `test-failures` on `omega-md`
  (`src/failures.rs`, about 100 lines): a top-level block of the concrete tree
  holding a mark, a substring of real Markdown, has two characters swapped at
  the mark (so it doesn't print back, lengths agree and the semantic tree is the
  parser's own), or reading panics. In-process: `Panache::failing_on(mark)` and
  `panicking_on(mark)`. For the binaries: `OMEGA_TEST_FAILURES`, read by every
  `Panache::new`, with `omega_md::encode_failures`. The crates' tests turn the
  feature on as a dev-dependency (`omega-md` on itself, `omega-cli`,
  `omega-block-view`); `scripts/check.sh` builds the block view with
  `--features test-failures` for the page test (`tools/page_test.mjs` sets the
  variable). A normal `cargo build` has none of it. The size: one new file, three
  manifest lines, a cfg'd call in `embed.rs`, and a small edit per test file.
- **The conversion.** The 43 tests were converted to marks: `locked.rs` (22 of 26;
  the file's marks are `- - `, a `[!NOTE]` line, a `::: note` line, `- >` and seven
  spaces, and a panic mark for the Pandoc panic), `crlf.rs`, `cli.rs`, `wire.rs`
  (7), `locked_rst.rs` (3), `spellings.rs`, the page test (18 cases), and
  `math.rs`, whose GFM case joined the loop of flavors that read the quoted math
  fence (the one test here that passes on the new parser only, and fails on the
  old one, by design). Three tests in `locked.rs` recorded how the old parser
  damaged a particular reading (a Pandoc TeX block swallowing the rest, an HTML
  comment left open across a blank line, a fence that ends with its damaged item);
  a mark can't stand for that, so they were removed, not weakened. The tests passed on both parsers
  before the branch moved (all but that math case on the old one).
- **The canary** (`crates/omega-md/tests/canary.rs`): a list of inputs the real
  parser misreads, with a check that it still does. CommonMark and GFM: empty.
  Pandoc: three inline-punctuation panics (`__*_*___`, `**_*_***`,
  `_**a*_a**_ _`; the first two found by a small search over punctuation pieces,
  the third reduced earlier). A test shows the check failing on a listed input
  that reads fine, and the demonstration was run once on the real list too (a
  plain input added made the canary fail and name it). Not reduced and not listed:
  the three panicking real documents (`inlines/core.rs` 420 and 701), and the other
  inline panics the generated search saw (`~~`, `[^1]` shapes).
- **Verified.** `cargo test --workspace`: 1,037 passed, 0 failed, 4 ignored
  (the 998 passed and 43 failing of the trial, plus the 2 canary tests, minus
  the 3 removed, with the converted ones passing); clippy `-D warnings`, `fmt
  --check`, identity round trip, the oracle self-tests and the page tests
  (`scripts/check.sh`) exit 0. Spec examples (`tools/spec_examples.py run`,
  fetched specs, nothing committed): CommonMark 652 and GFM 672 examples, 0 print
  back failures, 0 panics, 0 locks, in all three flavors (was 1 and 1 on the old
  stack). `md_parse_check.py run` over 11,559 distinct documents (the set has grown since
  the 10,706 above): not printing back or panicking, CommonMark 0, GFM 0, Pandoc
  3 panics (the same documents); against the references, CommonMark 11,517 agree
  of 11,559 (16 differ in structure, 26 in lines), GFM 11,479 (17 dialect, 17
  structure, 45 lines), Pandoc 11,472 of 11,556 (48 dialect, 33 structure). The old stack was not
  rerun on the larger set.

## For the PM

- `omega` in `../panache-omega` is now `72809355740d257877d5d3ed590aafbdb373c995`
  (was `410947ca8066431c5a43b4b8e23ba53ba593e489`, the fork's `fork/omega`).
  Push with `--force-with-lease=omega:410947ca8066431c5a43b4b8e23ba53ba593e489`
  after reading the commit (its message was read before).
- The fork's `main` and `../panache`'s `main` can fast-forward to `80c2e399`
  (not done: the PM does it). `omega-rebase-80c2e399` and `omega-pre-80c2e399`
  are local only.
- The maintenance count is reset to 0.
