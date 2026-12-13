# Parser fork maintenance, 2026-12-13

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed.

**Outcome: landed.** `omega` in `../panache-omega` moved from `fbc91a41` to
`fce08a02`: upstream `e65ecf1c` plus our six commits. Not pushed by the
engineer.

## Sync

- The last cycle's result was pushed: `git ls-remote fork` shows `omega` at
  `fbc91a41` and `main` at `b4b86f13`.
- Upstream `main` is `e65ecf1c`, one commit past `b4b86f13`: a Renovate bump of
  npm dependencies (`editors/code/package-lock.json`, `workers/package-lock.json`,
  `workers/package.json`). No Rust or test file changed.
- `omega` was 6 ahead of and 1 behind it; now 6 ahead, 0 behind. The local
  `main` of `../panache-omega` and of `../panache` was fast-forwarded to
  `e65ecf1c`.
- Pull requests, read with `gh`: the seven of ours listed are merged, none open.

## What's still needed

All six. Upstream's parser sources and tests are byte-identical to those of the
last two cycles, so the earlier test (upstream's parser with our six commits'
tests copied in: 4 unit and 5 golden failures) stands.

## Trial and checks

Branch `omega-rebase-e65ecf1c` in a worktree in the temporary directory (removed
afterward); old tip marked `omega-pre-e65ecf1c`. All six commits applied with no
conflict; messages unchanged. Read again: no `@` mention, issue or PR
reference or upstream link, apart from `Co-Authored-By` trailers and the
`http://x.test` examples of drafts 25 and 27.

- Fork: `cargo test --workspace` 8117 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0.
- Ω: `scripts/check.sh` against the trial, outside the sandbox: all checks
  passed (41 page tests).
- Before and after comparison over real and generated documents: not run, since
  the parser sources are identical.

## Landed

- `omega` is `fce08a02`; the pin `=0.37.1` is unchanged. Nothing newly failed,
  so no trade-off needs the user's decision.
- Saved patches of drafts 22 to 27 regenerated (hashes and index lines only).
- The maintenance count is reset to 0.
- The untracked iCloud conflict copy of a snapshot stays in `../panache-omega`,
  uncommitted (`icloud-dedupe -n` reports it differs from its original, so it
  was left).

## For the PM

From `../panache-omega`, after review:

```bash
git push --force-with-lease=omega:fbc91a41b519e05a4000f24ba20a7d116f3628af fork omega
git push fork refs/remotes/upstream/main:refs/heads/main
```

The second is a fast-forward from `b4b86f13` to `e65ecf1c`; check the workflow
runs it starts.
