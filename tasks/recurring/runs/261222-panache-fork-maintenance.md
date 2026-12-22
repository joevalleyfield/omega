# Parser fork maintenance, 2026-12-22

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed, pushed and pinned.** `omega` in `../panache-omega`
moved from `a87b03ae` to `09ed5151`: upstream `f9ee0432` (`panache-parser`
0.38.1) plus our six commits. The PM pushed, and Ω's pin moved with it.

## Sync

- `git fetch upstream` ran outside the sandbox (it writes into the fork's
  `.git`). Before it, the fork's `omega` and `pin/a87b03ae` were `a87b03ae` and
  its `main` `bb538f5d` (`git ls-remote fork`).
- Upstream `main` is `f9ee0432`, 4 commits past `bb538f5d`: the 3.21.1 release
  (`panache-parser` 0.38.1, `panache-formatter` 0.32.1), a planning note,
  `jsonschema` 0.67.0 and npm bumps. In `crates/panache-parser` only the version
  and `CHANGELOG.md` changed (the changelog's one entry is the `badness-parser`
  development dependency already carried since 2026-12-16).
- `omega` was 6 ahead and 4 behind; now 6 ahead, 0 behind.
- The local `main` was fast-forwarded to `f9ee0432`.
- Pull requests, read with `gh`: the seven of ours are merged, none open.

## What's still needed

All six (drafts 22 to 27): upstream changed no parser source or test, so it
has fixed none of them, and the evidence of 2026-12-09 stands.

## Trial and checks

Branch `omega-rebase-f9ee0432` in a temporary worktree (removed afterward; the
branch is kept); old tip marked `omega-pre-f9ee0432`. All six commits applied
with no conflict, and `git range-diff` shows each unchanged. Messages hold no
`@` mention, issue or PR reference or upstream link (the only `@` is in
`Co-Authored-By` trailers, the only URL a synthetic `http://x.test`).

- Fork: `cargo test --workspace` 8134 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0.
- Ω: `scripts/check.sh` from the scratch `jj` workspace
  `omega-cycle-20261222-fork`, with the parser patched to the trial and the
  requirement set to `=0.38.1` there (`cargo tree` confirmed the path), outside
  the sandbox (inside it the egress audit's step could not lock the workspace's
  Git index): exit 0; cargo tests 1297 passed, 0 failed, 5 ignored; identity
  round trip 201/201 exact; the spec print-back gate passes (652 CommonMark and
  672 GFM examples in three flavors); 48 page tests; egress audit, nothing
  flagged.
- Before and after comparison over real documents and generated inputs: not
  run, since the parser sources are identical.

## Landed

- `omega` is `09ed5151c4c4c622eccae93bde093443577c9b86`. No trade-off for the
  user.
- Saved patches of drafts 22 to 27 updated (commit hashes only).
- The maintenance count is reset to 0.

## Pushed

The PM reviewed the result and made the three pushes:

- `pin/09ed5151`, at `09ed5151`.
- `git push --force-with-lease=omega:a87b03ae... fork omega`: the fork's
  `omega` is now `09ed5151`.
- the fork's `main`, a fast-forward from `bb538f5d` to `f9ee0432`.

Confirmed afterward with `git ls-remote`. The PM read the fork's workflow runs:
the latest listed are still those of 2026-12-10, so none is listed for this
push of `main`. Cause unknown.

## The pin

`crates/omega-md/Cargo.toml` is `=0.38.1` at
`09ed5151c4c4c622eccae93bde093443577c9b86`. `cargo fetch` took it from the
public fork, and `scripts/check.sh` ran with no override (outside the sandbox):
exit 0; cargo tests 1297 passed, 0 failed, 5 ignored; identity round trip
202/202 exact; the spec print-back gate passes; 48 page tests; egress audit,
nothing flagged.
