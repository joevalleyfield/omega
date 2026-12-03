# Parser fork maintenance, 2026-12-03

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed.** Upstream had moved nine commits. The twelve carried
commits rebased onto it without a conflict, every check passed, and no real
document and no generated input reads differently. `omega` moved from
`54ae68c9` to `b39f244f` locally; it is not pushed.

## Sync

- Upstream `main` is `ce64d4e0` (was `248a132d`). The nine new commits: a
  parser fix for line endings in raw TeX blocks (`a687dd05`, touching
  `block_dispatcher.rs` and `raw_blocks.rs`), three formatter fixes
  (`919522a5`, `bf144faf`, `5b9eaab8`), and dependency bumps. `panache-parser`
  is still 0.37.0.
- The fork's `main` was fast-forwarded with
  `git push fork refs/remotes/upstream/main:refs/heads/main` (`248a132d` to
  `ce64d4e0`, no force), and `../panache`'s `main` with
  `git fetch --no-tags . refs/remotes/upstream/main:refs/heads/main` without
  switching its checkout (it stays on `fix/commonmark-lazy-line-needs-paragraph`).
  Fetches and the push ran outside the command sandbox, as the template says.
- The push started `Build and Test` and `Lint` on the fork. `Lint` passed
  (1m18s); `Build and Test` was still queued after 12 minutes when this was
  written, so it is unreported. No pull request, release, tag or branch
  appeared (not checked beyond the run list).
- Before the rebase the fork's `omega` was `54ae68c9` (12 ahead of `248a132d`,
  `fork/omega` the same), 12 ahead and 9 behind upstream `main`.
- Our PRs, read with `gh`: #564 to #567 and #573 to #575 are still merged; the
  only open upstream PR is the release PR #648 (`v3.20.1`).

## What's still needed

All twelve. With upstream's parser alone at `ce64d4e0` (a scratch workspace of
Ω with `omega-md` pointed at a detached worktree of it), `omega-md`'s tests
show 18 failures: 14 of 68 in the Markdown-front-end test file, 3 of 26 in the
block-view or rST test file, and the corpus round trip (1 of 4, a parser panic
at `parser/core.rs:2636`). The failing tests name each draft's fault (indented
code on a marker line, unclosed fence, lazy quote paragraph, setext heading,
quote on a nested marker line, list in a quote on a marker line, and others).
Nothing in upstream's nine commits touches those paths.

## Rebase

Trial branch `omega-rebase-ce64d4e0` in a worktree in the cycle's scratch
directory, made with `git rebase --onto upstream/main 248a132d`: twelve
commits, no conflicts. The old tip is marked `omega-pre-ce64d4e0` (`54ae68c9`).
`omega` moved by `git reset --hard` in `../panache-omega` (its working tree was
clean apart from the untracked `... 2.snap` file noted before, which was left
alone). The trial branch was deleted after landing; its worktree is removed.
New tip `b39f244f`; `omega` is 12 ahead, 0 behind upstream `main`.

In order: `78225a67`, `62877b7f` (draft 11), `81226701` (12), `f0c3cc26` (13),
`3f9f9398` (14), `9eba07b0` (15), `4587dff8` (16), `c57194d5` (17),
`49aad60f` (18), `18cf22cc` (19), `e0d8e17a` (20), `b39f244f` (21).

Commit messages were read for `@` mentions, issue or PR references and links:
the only match is the `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`
trailer, as before.

## Checks on the trial (tip `b39f244f`)

Upstream's dependency bumps need new crates, and the sandbox refuses writes to
`~/.cargo`, so the cycle used a copy of the registry cache as a scratch
`CARGO_HOME` and fetched the new crates over the network (crates.io hosts
only). Nothing in `~/.cargo` changed.

- Fork: `cargo test --workspace` 7243 passed, 0 failed, 10 ignored (7232 plus
  upstream's 11 new); `cargo check --workspace`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings` and
  `cargo fmt -- --check` exit 0.
- Ω in a scratch workspace with `omega-md` pointed at the trial: `scripts/check.sh`
  steps all pass: 1027 tests passed, 0 failed, 4 ignored; identity round trip
  147/147 exact; rST oracle self-test 17 files, 0 failures. The page test
  step can't start Chrome in the command sandbox, so `node tools/page_test.mjs`
  ran outside it: 41 page tests passed. The machine's pre-flight hook was
  skipped (`OMEGA_LOCAL_PRECHECK` pointed at nothing) and the build went to a
  scratch directory. The path in `crates/omega-md/Cargo.toml` was changed in the
  scratch workspaces only.

## Real documents

`md_parse_check.py run`, old stack (`54ae68c9`) against the trial, 9,867
distinct documents (sessions about Ω left out; `markdown_it` isn't installed
here, so the CommonMark and GFM comparison with it was skipped, as the script
says). In release and in debug: the printed summaries are identical, and so
are the failing-document files (`cmp`). Not printing back: CommonMark 0, GFM 1,
Pandoc 2 (one panic). Differing in structure from the references: CommonMark
14, Pandoc 46 (plus 56 by dialect). This is fewer documents than on
2026-12-01 (10,575), because the transcripts available to the cycle differed;
the comparison is between the two stacks on one set.

Not run: per-document syntax trees over the real documents (the probes carry
outlines and locks).

## Generated inputs

A throwaway generator (not committed), fixed seed: every pairing of two lines
from 33 prefixes and 32 bodies (quotes, list markers, tabs; fences, headings,
rules, HTML, divs, tables, definitions), 100,000 random runs of three to eight
lines, and CRLF and no-final-newline copies of a third each: 2,025,227
inputs per flavor. For each: whether the tree prints back, whether the parser
panics, and a hash of the whole syntax tree, old stack against trial, release.

- CommonMark, GFM and Pandoc: no input differs in any of the three. None
  newly fails to print back, none newly panics, no tree hash changes.
- Common to both stacks and so not new: 32,719 inputs don't print back in
  CommonMark and in GFM, 39,754 in Pandoc, of which 9,325 are panics (all
  Pandoc, none new; the generator's `\` and `$$` lines are inputs the Pandoc
  parser hasn't handled, **inferred**, not traced).
- Not repeated: the comparison of Panache's Pandoc AST with `pandoc`; nothing
  changed in any tree, so there is nothing to compare.

## Landing

Landed, under the template's rule (step 5): the checks pass and nothing that
printed back stops, nothing panics newly, nothing is misread differently. There
is no trade to report this cycle. The pin's version (`=0.37.0`) is unchanged,
so `crates/omega-md/Cargo.toml` and the README's version line don't change.

## For the PM

- `omega` is at `b39f244f` in `../panache-omega`, not pushed. The fork's
  last-pushed `omega` is `54ae68c9411736447ac92588a18a6a0c40b95231`. The push:
  `git push --force-with-lease=omega:54ae68c9411736447ac92588a18a6a0c40b95231 fork omega`,
  from `../panache-omega`, outside the command sandbox, after reading the
  twelve commit messages once more (done here: no references).
- Check the fork's `Build and Test` run on `main` once it runs.

## Records and housekeeping

- Saved patches of drafts 11 to 21 were regenerated with `git format-patch`
  against `ce64d4e0` (only the `From` hash line and the index lines differ; 19's
  and 21's file names keep their earlier spelling).
- `docs/dependencies.md`, `docs/upstream/panache/README.md`, the task and the
  template's count (now 0) are updated.
- The scratch jj workspaces and git worktrees of the cycle were forgotten and
  removed; the old stack's `omega-pre-ce64d4e0` branch stays in `../panache-omega`.
- The earlier "Decision waiting" paragraphs in the task (2026-11-30 and
  2026-12-01) were left as they are; they were resolved on 2026-12-02.
- Not verified: the block view page by hand; writes through Ω on any new
  shapes (none changed); the Pandoc comparison against `pandoc` over generated
  inputs (nothing changed).
