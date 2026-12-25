# Parser fork maintenance, 2026-12-25

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed, pushed and pinned.** `omega` in `../panache-omega` moved
from `e38d7229` to `24783574`: upstream `d6e8eae2` (`panache-parser` 0.38.1)
plus our six commits. The PM pushed, and Ω's pin moved with it.

## Sync

- Upstream `main` is `d6e8eae2` (`git ls-remote upstream`), 2 commits past
  `e3e9e869`: npm dependency bumps, touching only the package files of
  `editors/code` and `workers`. `git diff e3e9e869 upstream/main -- crates
  Cargo.toml Cargo.lock` is empty.
- Before the cycle the fork's `omega` and `pin/e38d7229` were `e38d7229` and its
  `main` `e3e9e869` (`git ls-remote fork`).
- `omega` was 6 ahead and 2 behind; now 6 ahead, 0 behind.
- The local `main` was fast-forwarded to `d6e8eae2`.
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

Branch `omega-rebase-d6e8eae2` in a temporary worktree (removed afterward; the
branch is kept); old tip marked `omega-pre-d6e8eae2`. All six commits applied
with no conflict, and `git range-diff` shows each unchanged. Messages hold no
`@` mention, issue or PR reference or upstream link (the only `@` is in
`Co-Authored-By` trailers, the only URL a synthetic `http://x.test`).

- Fork: `cargo test --workspace` 8134 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0. All in the sandbox.
- Ω: `scripts/check.sh` from the scratch `jj` workspace
  `omega-cycle-20261225-fork`, with the parser patched to the trial (`cargo tree`
  confirmed the path), in the sandbox. Every step before the page tests passed:
  cargo tests 1431 passed, 0 failed, 5 ignored; clippy and `fmt --check` clean;
  identity round trip 214/214 exact; the spec print-back gate passes (652
  CommonMark and 672 GFM examples in three flavors); egress audit, nothing
  flagged. The script then exited 1 at the page tests, because Chrome can't
  start in the sandbox. That one step, run again outside it on the same binary,
  passed all 54 tests. So the script did not exit 0 in a single run.
- Before and after comparison over real documents and generated inputs: not
  run, since nothing under `crates/` differs between the two upstream tips and
  the six commits are unchanged.

## Landed

- `omega` is `24783574a0b7b838b3215ce10c7037c58dda9c0e`. No trade-off for the
  user.
- Saved patches of drafts 22 to 27 regenerated (commit hashes only).
- The maintenance count is reset to 0.

## Pushed

The PM reviewed the result and made the three pushes:

- `pin/24783574`, at `24783574`.
- `omega`, with `--force-with-lease` on `e38d7229`: now `24783574`.
- the fork's `main`, a fast-forward from `e3e9e869` to `d6e8eae2`.

Confirmed with `git ls-remote`. Read once with `gh` afterward: no workflow run
exists for `d6e8eae2` (the latest listed are still those of 2026-12-10), though
the workflows are listed as active; no pull request or release is listed.

## The pin

`crates/omega-md/Cargo.toml` is `=0.38.1` at
`24783574a0b7b838b3215ce10c7037c58dda9c0e`. `cargo fetch` took it from the
public fork; `Cargo.lock` changed in the parser's source line only, and
`cargo tree` shows the Git source, with no local override.

Every step of `scripts/check.sh` was run against it, each as its own command
rather than through the script: compilation first, then the steps that don't
depend on each other at the same time. Each exited 0:

- `cargo build`, clippy (`-D warnings`) and `fmt --check`;
- `cargo test`: 1431 passed, 0 failed, 5 ignored;
- identity round trip: 215/215 exact;
- the rST oracle's and the spec tool's self-tests;
- the spec print-back gate: 652 CommonMark and 672 GFM examples in three flavors;
- the block view's page tests: 54 passed (outside the sandbox, for Chrome);
- egress audit: nothing flagged.
