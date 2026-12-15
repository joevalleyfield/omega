# Parser fork maintenance, 2026-12-14

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed.

**Outcome: landed.** `omega` in `../panache-omega` moved from `fce08a02` to
`069267c2`: upstream `08a6c18c` plus our six commits. `omega` is not pushed by
the engineer; the fork's `main` was.

## Sync

- The last cycle's result had been pushed: `git ls-remote fork` showed `omega` at
  `fce08a02` and `main` at `e65ecf1c`.
- Upstream `main` is `08a6c18c` (release v3.21.0), 14 commits past `e65ecf1c`:
  formatter display-math and sentence-wrap options, config loading, the `panache`
  crate published binary-only, a Quarto lint fix, dependency bumps. In
  `crates/panache-parser` only `Cargo.toml` (version 0.38.0) and `CHANGELOG.md`
  changed; no parser source or test.
- `omega` was 6 ahead and 14 behind; now 6 ahead, 0 behind.
- The fork's `main` was fast-forwarded (`e65ecf1c` to `08a6c18c`, no force), and
  the local `main` of `../panache-omega` and `../panache` too.
- Pull requests, read with `gh`: the seven of ours are merged, none open.

## What's still needed

All six: the parser sources and tests are byte-identical to the earlier cycles,
so the evidence of 2026-12-09 (4 unit and 5 golden failures with upstream's
parser alone) stands.

## Trial and checks

Branch `omega-rebase-08a6c18c` in a worktree in the temporary directory (removed
afterward); old tip marked `omega-pre-08a6c18c`. All six commits applied with no
conflict. Messages unchanged: no `@` mention, issue or PR reference or upstream
link apart from `Co-Authored-By` trailers.

- Fork: `cargo test --workspace` 8131 passed, 0 failed, 10 ignored; check,
  clippy (`-D warnings`) and `fmt --check` exit 0.
- Ω: `scripts/check.sh` against the trial (path dependency pointed at it), outside
  the sandbox: all checks passed, 41 page tests.
- Before and after comparison over real and generated documents: not run, since
  the parser sources are identical.

## Landed

- `omega` is `069267c2`; the pin is `=0.38.0` (version bump only). Nothing newly
  failed, so no trade-off needs the user's decision.
- Saved patches of drafts 22 to 27 regenerated (hashes and index lines only).
- The maintenance count is reset to 0.
- The untracked iCloud conflict copy of a snapshot stays in `../panache-omega`,
  uncommitted, as before.

## For the PM

From `../panache-omega`, after review:

```bash
git push --force-with-lease=omega:fce08a02b37d22eb07822e40d51af01b08e000ad fork omega
```

The fork's `main` workflow runs (`Build and Test`, `Lint`) were not checked.
