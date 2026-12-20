# Parser fork maintenance, 2026-12-19

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed, not pushed.** `omega` in `../panache-omega` moved from
`69cc1714` to `a87b03ae`: upstream `bb538f5d` plus our six commits. The pushes
wait for the PM.

## Sync

- `git fetch upstream` needed the sandbox off (it writes `FETCH_HEAD` in the
  fork's `.git`). Before the fetch the fork's `omega` was `69cc1714` (read with
  `git ls-remote fork`: the push of 2026-12-18 landed) and its `main` `ea92742f`.
- Upstream `main` is `bb538f5d`, 3 commits past `ea92742f`: a language-server
  fix (VS Code notebook formatting options, `src/lsp/dispatch.rs` and its guide
  page), `smallvec` 1.16.7 in `Cargo.lock`, and an npm bump under `workers/`.
  Nothing under `crates/panache-parser` changed. The lock's `smallvec` bump does
  reach a dependency of the parser (`smallvec = "1.15.2"` in its manifest);
  the fork's tests and Ω's checks below ran with it.
- `omega` was 6 ahead and 3 behind; now 6 ahead, 0 behind.
- The local `main` was fast-forwarded to `bb538f5d`
  (`git fetch --no-tags . refs/remotes/upstream/main:refs/heads/main`).
- Pull requests, read with `gh`: the seven of ours are merged, none open.

## What's still needed

All six: the parser's sources and tests are identical to the earlier cycles, so
the evidence of 2026-12-09 stands.

## Trial and checks

Branch `omega-rebase-bb538f5d` in a worktree in the temporary directory
(removed afterward; the branch is kept); old tip marked `omega-pre-bb538f5d`.
All six commits applied with no conflict, and `git range-diff` shows each
unchanged. Messages hold no `@` mention, issue or PR reference or upstream link
(the only `@` is in `Co-Authored-By` trailers, the only URL a synthetic
`http://x.test`).

- Fork: `cargo test --workspace` 8134 passed, 0 failed, 10 ignored (one more
  than on 2026-12-18; inferred: the language-server fix's test); check, clippy
  (`-D warnings`) and `fmt --check` exit 0.
- Ω: `scripts/check.sh` from the scratch `jj` workspace
  `omega-cycle-20261219-fork`, with the path dependency pointed at the trial
  (`cargo tree` confirmed it resolved there), outside the sandbox: exit 0;
  cargo tests 1254 passed, 0 failed, 4 ignored; identity round trip 187/187
  exact; the spec print-back gate passes (652 CommonMark and 672 GFM examples in
  three flavors); 48 page tests.
- Before and after comparison over documents: not run, since the parser sources
  are identical.

## Landed

- `omega` is `a87b03ae`; the pin stays `=0.38.0`. No trade-off for the user.
- Saved patches of drafts 22 to 27 regenerated (commit hashes only).
- The maintenance count is reset to 0.

## Pushed

The PM reviewed the result and pushed, outside the sandbox:

- `git push --force-with-lease=omega:69cc1714... fork omega`: the fork's
  `omega` is now `a87b03ae`.
- the fork's `main`, a fast-forward from `ea92742f` to `bb538f5d`.
- No tags, no other branch.

## The fork's workflow runs

Read with `gh` about 20 seconds after the push: the latest listed runs are
still those of 2026-12-10, as in the two previous records. No run is listed for
the pushes of `main` since. Cause unknown.
