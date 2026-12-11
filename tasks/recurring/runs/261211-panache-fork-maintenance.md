# Parser fork maintenance, 2026-12-11

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed.

**Outcome: landed.** `omega` in `../panache-omega` moved from `3eebbae4` to
`fbc91a41`: upstream `b4b86f13` plus our six commits. Not pushed by the
engineer.

## Sync

- Upstream `main` is `b4b86f13`, one commit past `8dd5c511`: a Renovate bump of
  `tar` in `editors/code/package-lock.json`. No Rust or test file changed.
- `omega` was 6 ahead of and 1 behind it; now 6 ahead, 0 behind. `git ls-remote`
  shows the fork's `omega` at `3eebbae4` (the push of 2026-12-09 landed) and its
  `main` at `8dd5c511`.
- The local `main` of `../panache-omega` and of `../panache` was fast-forwarded
  to `b4b86f13`.
- Pull requests: none of ours was checked again; the seven filed earlier were
  merged on 2026-12-09 and nothing in the sync suggests otherwise.

## What's still needed

All six. Upstream's parser sources and tests are byte-identical to those of the
last cycle, whose test (upstream's parser with our six commits' tests copied
in: 4 unit and 5 golden failures) therefore stands.

## Trial and checks

Branch `omega-rebase-b4b86f13` in a worktree in the temporary directory (removed
afterward); old tip marked `omega-pre-b4b86f13`. All six commits applied with no
conflict; messages unchanged and read again (no `@` mention, issue or PR
reference or upstream link, apart from `Co-Authored-By` trailers and the
`http://x.test` examples of drafts 25 and 27). `git diff 3eebbae4 HEAD` is the
lock file alone.

- Fork: `cargo test --workspace` 8117 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0.
- Ω: `scripts/check.sh` outside the sandbox: all checks passed (1088 tests, 4
  ignored, 41 page tests, spec gate).
- Before and after comparison over real and generated documents: not run, since
  the parser sources are identical, so every reading is too.

## Landed

- `omega` is `fbc91a41`; the pin `=0.37.1` is unchanged. Nothing newly failed,
  so no trade-off needs the user's decision.
- Saved patches of drafts 22 to 27 regenerated (hashes and index lines only).
- The maintenance count is reset to 0.
- The untracked iCloud conflict copy of a snapshot stays in `../panache-omega`,
  uncommitted; `icloud-dedupe -n` finds no original for it, so it is not ours to
  remove.

## For the PM

From `../panache-omega`, after review:

```bash
git push --force-with-lease=omega:3eebbae4cc66cf12aa0a3037c11405b7faa21ea3 fork omega
git push fork refs/remotes/upstream/main:refs/heads/main
```

The second is a fast-forward from `8dd5c511`; check the workflow runs it
starts.
