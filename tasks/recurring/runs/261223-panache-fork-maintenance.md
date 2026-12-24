# Parser fork maintenance, 2026-12-23

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed, pushed and pinned.** `omega` in `../panache-omega` moved
from `09ed5151` to `e38d7229`: upstream `e3e9e869` (`panache-parser` 0.38.1)
plus our six commits. The PM pushed, and Ω's pin moved with it.

## Sync

- `git fetch upstream` ran outside the sandbox. Before it, the fork's `omega`
  and `pin/09ed5151` were `09ed5151` and its `main` `f9ee0432`
  (`git ls-remote fork`).
- Upstream `main` is `e3e9e869`, 2 commits past `f9ee0432`: npm dependency
  bumps and `uuid` 1.30.0. `git diff f9ee0432 upstream/main -- crates/` is empty.
- `omega` was 6 ahead and 2 behind; now 6 ahead, 0 behind.
- The local `main` was fast-forwarded to `e3e9e869`.
- Pull requests, read with `gh`: the seven of ours are merged, none open.

## What's still needed

All six (drafts 22 to 27), checked again on upstream's parser alone:

- Ω: `cargo test -p omega-md --no-fail-fast` has 3 failures, for drafts 22
  (GFM table rows without a pipe) and 23 (indented hash line in Pandoc).
- Fork: with the trial's tests laid over upstream's sources, 4 unit tests
  (drafts 22 and 23) and 5 golden cases (drafts 23 to 27) fail.

## Trial and checks

Branch `omega-rebase-e3e9e869` in a temporary worktree (removed afterward; the
branch is kept); old tip marked `omega-pre-e3e9e869`. All six commits applied
with no conflict, and `git range-diff` shows each unchanged. Messages hold no
`@` mention, issue or PR reference or upstream link (the only `@` is in
`Co-Authored-By` trailers, the only URL a synthetic `http://x.test`).

- Fork: `cargo test --workspace` 8134 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0. The new `uuid` had to be
  downloaded, so these ran outside the sandbox.
- Ω: `scripts/check.sh` from the scratch `jj` workspace
  `omega-cycle-20261223-fork`, with the parser patched to the trial (`cargo tree`
  confirmed the path), outside the sandbox: exit 0; cargo tests 1346 passed,
  0 failed, 5 ignored; identity round trip 206/206 exact; the spec print-back
  gate passes (652 CommonMark and 672 GFM examples in three flavors); 48 page
  tests; egress audit, nothing flagged.
- Before and after comparison over real documents and generated inputs: not
  run, since nothing under `crates/` differs between the two upstream tips and
  the six commits are unchanged.

## Landed

- `omega` is `e38d722973593c3d2be798cdc8ef1dcaa7dc717b`. No trade-off for the
  user.
- Saved patches of drafts 22 to 27 regenerated (commit hashes only).
- The maintenance count is reset to 0.

## Pushed

The PM reviewed the result and made the three pushes:

- `pin/e38d7229`, at `e38d7229`.
- `git push --force-with-lease=omega:09ed5151... fork omega`: the fork's
  `omega` is now `e38d7229`.
- the fork's `main`, a fast-forward from `f9ee0432` to `e3e9e869`.

Confirmed with `git ls-remote`. Read with `gh` afterward: no workflow run exists
for `e3e9e869` (the latest listed are still those of 2026-12-10), though the
workflows are listed as active; no pull request or release is listed. So the
`Build and Test` and `Lint` runs that the template expects on a push to `main`
did not start, as on 2026-12-22. Cause unknown.

## The pin

`crates/omega-md/Cargo.toml` is `=0.38.1` at
`e38d722973593c3d2be798cdc8ef1dcaa7dc717b`. `cargo fetch` took it from the
public fork, and `scripts/check.sh` ran with no override (outside the sandbox):
exit 0; cargo tests 1346 passed, 0 failed, 5 ignored; identity round trip
207/207 exact; the spec print-back gate passes; 48 page tests; egress audit,
nothing flagged.
