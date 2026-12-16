# Parser fork maintenance, 2026-12-16

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed.** `omega` in `../panache-omega` moved from `069267c2` to
`50d320af`: upstream `c52d4820` plus our six commits. Nothing was pushed.

## Sync

- The last cycle's result had been pushed: `git ls-remote fork` showed `omega` at
  `069267c2` (the expected tip) and `main` at `08a6c18c`.
- Upstream `main` is `c52d4820`, 4 commits past `08a6c18c`: a formatter fix for
  Quarto include lines and dependency bumps. In `crates/panache-parser` only
  `Cargo.toml` changed, the development dependency `badness-parser` (0.15.0 to
  0.16.0); no parser source or test, and the version stays 0.38.0.
- `omega` was 6 ahead and 4 behind; now 6 ahead, 0 behind.
- The local `main` of `../panache-omega` was fast-forwarded to `c52d4820`. It
  had been at `e65ecf1c`, not at `08a6c18c` as the last record says.
- The sibling clone `../panache` is not there (only `../panache-omega` is), so it
  wasn't fast-forwarded. Cause unknown.
- The fork's `main` was left at `08a6c18c` for the PM.
- Pull requests, read with `gh`: the seven of ours are merged, none open.

## What's still needed

All six: the parser's sources and tests are identical to the earlier cycles, so
the evidence of 2026-12-09 (4 unit and 5 golden failures with upstream's parser
alone) stands.

## Trial and checks

Branch `omega-rebase-c52d4820` in a worktree in the temporary directory (removed
afterward); old tip marked `omega-pre-c52d4820`. All six commits applied with no
conflict, and `git range-diff` shows each unchanged. Messages hold no `@`
mention, issue or PR reference or upstream link (the only `@` is in
`Co-Authored-By` trailers, the only URL a synthetic `http://x.test`).

- Fork: `cargo test --workspace` 8133 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0.
- Ω: `scripts/check.sh` from a scratch `jj` workspace with the path dependency
  pointed at the trial, outside the sandbox: exit 0, 1171 passed, 0 failed, 4
  ignored; identity 172/172; spec print-back gate and 43 page tests passed.
- Before and after comparison over real and generated documents: not run, since
  the parser sources are identical.

## Landed

- `omega` is `50d320af`; the pin stays `=0.38.0`. Nothing newly failed, so no
  trade-off needs the user's decision.
- Saved patches of drafts 22 to 27 regenerated (commit hashes only).
- The maintenance count is reset to 0.
- The workboard's Current Focus entry is left to the PM.

## The fork's workflow runs

Read with `gh`. The latest push runs are for `8dd5c511` (2026-12-10): `Build and
Test` and `Lint` passed. No run is listed for the later pushes of `main`
(`b4b86f13`, `e65ecf1c`, `08a6c18c`) and no scheduled run after 2026-12-10,
although the workflows read as active. Cause unknown. The scheduled `Nightly
Parser and Formatter Audit` failed on 2026-12-08 and 2026-12-09 and passed on
2026-12-10.

## For the PM

From `../panache-omega`, after review:

```bash
git push --force-with-lease=omega:069267c24f207d39c9d00e91b2ddec7666853db3 fork omega
git push fork refs/remotes/upstream/main:refs/heads/main
```
