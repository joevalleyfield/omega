# Parser fork maintenance, 2026-12-27

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed, pushed and pinned.** `omega` in `../panache-omega` moved
from `24783574` to `c11a856b`: upstream `3617dd9d` (`panache-parser` 0.38.1)
plus our six commits. The PM pushed, and Ω's pin moved with it.

## Sync

- Upstream `main` is `3617dd9d` (`git ls-remote upstream`), 4 commits past
  `d6e8eae2`: a Renovate setting, two npm bumps under `editors/code`, and a
  Neovim note in the language-server guide. `git diff d6e8eae2 upstream/main --
  crates Cargo.toml Cargo.lock` is empty.
- Before the cycle the fork's `omega` and `pin/24783574` were `24783574` and its
  `main` `d6e8eae2` (`git ls-remote fork`).
- `omega` was 6 ahead and 4 behind; now 6 ahead, 0 behind.
- The local `main` was fast-forwarded to `3617dd9d`.
- Pull requests, read with `gh`: the seven of ours are merged, none open.
- The fork's Actions, before the push: no run since 2026-12-10, with every workflow listed as
  active; no pull request or release is listed. As expected (user, 2026-12-23).

## What's still needed

All six (drafts 22 to 27), checked again on upstream's parser alone:

- Ω: `cargo test -p omega-md --no-fail-fast` has 3 failures, for drafts 22
  (GFM table rows without a pipe) and 23 (indented hash line in Pandoc).
- Fork: with the trial's tests laid over upstream's sources, 4 unit tests
  (drafts 22 and 23) and 5 golden cases (drafts 23 to 27) fail.

## Trial and checks

Branch `omega-rebase-3617dd9d` in a temporary worktree (removed afterward; the
branch is kept); old tip marked `omega-pre-3617dd9d`. All six commits applied
with no conflict, and `git range-diff` shows each unchanged. Messages hold no
`@` mention, issue or PR reference or upstream link (the only `@` is in
`Co-Authored-By` trailers, the only URL a synthetic `http://x.test`).

- Fork: `cargo test --workspace` 8134 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0. All in the sandbox.
- Ω: `scripts/check.sh` from the scratch `jj` workspace
  `omega-cycle-20261227-fork`, with the parser patched to the trial (`cargo tree`
  confirmed the path), in the sandbox. Every step before the page tests passed:
  cargo tests 1507 passed, 0 failed, 5 ignored; clippy and `fmt --check` clean;
  identity round trip 222/222 exact; the spec print-back gate passes (652
  CommonMark and 672 GFM examples in three flavors); egress audit, nothing
  flagged. The script then exited 1 at the page tests, because Chrome can't
  start in the sandbox. That one step, run again outside it on the same binary,
  passed all 55 tests. So the script did not exit 0 in a single run.
- Before and after comparison over real documents and generated inputs: not
  run, since nothing under `crates/`, `Cargo.toml` or `Cargo.lock` differs
  between the two upstream tips and the six commits are unchanged.

## Landed

- `omega` is `c11a856b913930630a03b54f47b6fc65d6e7c041`. No trade-off for the
  user.
- Saved patches of drafts 22 to 27 regenerated (commit hashes only).
- The maintenance count is reset to 0.

## Pushed

The PM reviewed the result and made the three pushes:

- `pin/c11a856b`, at `c11a856b`.
- `omega`, with `--force-with-lease` on `24783574`: now `c11a856b`.
- the fork's `main`, a fast-forward from `d6e8eae2` to `3617dd9d`.

Confirmed with `git ls-remote`. The PM read the fork once with `gh` about 20
seconds afterward (reported by the PM): no new workflow run (the latest are
still those of 2026-12-10), no pull request and no release.

## The pin

`crates/omega-md/Cargo.toml` is `=0.38.1` at
`c11a856b913930630a03b54f47b6fc65d6e7c041`. `cargo fetch` took it from the
public fork; `Cargo.lock` changed in the parser's source line only, and
`cargo tree` shows the Git source, with no local override.

Every step of `scripts/check.sh` was run against it, each as its own command
rather than through the script: the steps that build first, one after another,
then the others, some at the same time. Each exited 0:

- `cargo build`, clippy (`-D warnings`) and `fmt --check`;
- `cargo test`: 1507 passed, 0 failed, 5 ignored (the second run, below);
- identity round trip: 223/223 exact;
- the rST oracle's and the spec tool's self-tests;
- the spec print-back gate: 652 CommonMark and 672 GFM examples in three flavors;
- the block view's page tests: 55 passed (outside the sandbox, for Chrome);
- egress audit: nothing flagged.

The first `cargo test` run hung and was stopped. It had been started as a shell
background job (`cargo test &`), and two `server_end` tests in
`crates/omega-block-view/tests/wire.rs` send SIGINT to a server and wait for it
without a limit. inferred: a non-interactive shell starts such jobs with SIGINT
ignored, the server inherited that, and never ended. Run again without `&`, the
whole suite passed. For the next cycle: don't start `cargo test` with `&`.
