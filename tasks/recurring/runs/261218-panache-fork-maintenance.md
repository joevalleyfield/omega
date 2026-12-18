# Parser fork maintenance, 2026-12-18

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed and pushed.** `omega` in `../panache-omega` moved from
`50d320af` to `69cc1714`: upstream `ea92742f` plus our six commits.

## Sync

- `git fetch upstream` needed the sandbox off (it writes `FETCH_HEAD` in the
  fork's `.git`). The fork's `omega` was `50d320af` (the push of 2026-12-16
  landed) and its `main` `c52d4820`.
- Upstream `main` is `ea92742f`, 3 commits past `c52d4820`: `salsa` 0.29.0 and
  two npm lock-file bumps. Nothing under `crates/panache-parser` changed.
- `omega` was 6 ahead and 3 behind; now 6 ahead, 0 behind.
- Pull requests, read with `gh`: the seven of ours are merged, none open.

## What's still needed

All six: the parser's sources and tests are identical to the earlier cycles, so
the evidence of 2026-12-09 stands.

## Trial and checks

Branch `omega-rebase-ea92742f` in a worktree in the temporary directory
(removed afterward); old tip marked `omega-pre-ea92742f`. All six commits applied
with no conflict, `git range-diff` shows each unchanged. Messages hold no `@`
mention, issue or PR reference or upstream link (the only `@` is in
`Co-Authored-By` trailers, the only URL a synthetic `http://x.test`).

- Fork: `cargo test --workspace` 8133 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0.
- Ω: `scripts/check.sh` from a scratch `jj` workspace with the path dependency
  pointed at the trial, outside the sandbox: exit 0, 48 page tests, all checks
  passed.
- Before and after comparison over documents: not run, since the parser sources
  are identical.

## Landed and pushed

- `omega` is `69cc1714`; the pin stays `=0.38.0`. No trade-off for the user.
- Pushed, outside the sandbox: `git push --force-with-lease=omega:50d320af... fork
  omega` (now `69cc1714` at the fork) and the fast-forward of the fork's `main`
  to `ea92742f`. The local `main` was fast-forwarded too. No tags were pushed
  (the fetch brought upstream's tags into the local clone only).
- Saved patches of drafts 22 to 27 regenerated (commit hashes only).
- The maintenance count is reset to 0.

## The fork's workflow runs

Read with `gh` right after the push: the latest listed runs are still those of
2026-12-10 (`Build and Test`, `Lint`, nightly audit passed); no run is listed
for the pushes of `main` since, as in the previous record. Cause unknown.
