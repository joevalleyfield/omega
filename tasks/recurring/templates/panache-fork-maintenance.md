# Recurring: parser fork maintenance

Task: `261013-panache-local-fixes`. Decided (user, 2026-11-28): about every
fifth run of the scheduled PM and engineering cycle does maintenance on
`../panache-omega` ahead of all other work. The user's words: "we should be
doing maintenance on our panache-omega fork above all else (syncing/rebasing to
current upstream, seeing what's still needed, keeping omega current against our
most up-to-date rebased patch-set)." The details below are the assistant's
reading of that, **proposed** unless labelled otherwise.

**Decided (user, 2026-12-02):** the direction is forward. When a rebase brings
regressions we fix them and move on, and we don't hold `omega` back on an old
upstream. We maintain a patch set that makes Panache what Ω needs, and push
contributions upstream cautiously where that makes the most sense. Ideally we
wouldn't maintain a fork forever, but we want to be in charge of our own
destiny, and we want to be good stewards to the community. So in step 5, a
trial whose checks pass lands even when it moves some readings; park only for
a failure the cycle can't fix, and report the trade.

## Cadence

Cycles since last maintenance: 2

- A cycle that starts with the count at 4 or more is a maintenance cycle: this
  procedure is its selected issue.
- An ordinary cycle that finishes adds 1 to the count, in its last commit.
- A maintenance cycle resets the count to 0 once it has synced and either landed
  the result or recorded a decision that waits on the user. If it couldn't do the
  work (no network, say), it leaves the count alone, so the next cycle tries
  again.
- Maintenance asked for by the user also resets the count.

## Procedure

1. **Sync.** Fetch `upstream` in `../panache-omega`, and bring the fork's `main`
   up to upstream's (below). Record upstream's tip and
   how far `omega` is ahead and behind. Check the state of our upstream PRs and
   read-only whether upstream has fixed anything we carry.
2. **See what's still needed.** Run `omega-md`'s tests against upstream's parser
   alone, and test each patch's behaviour. Drop a patch that upstream has made
   unnecessary, and say what shows it.
3. **Rebase on a trial branch** in a separate worktree. Mark the old tip with an
   `omega-pre-…` branch before `omega` moves.
4. **Verify.** The fork's `cargo test --workspace`, `check`, `clippy` and
   `fmt --check`; Ω's `scripts/check.sh` against the trial; and a before and after
   comparison of the old and new parsers over real documents (`tools/md_parse_check.py`
   in release and debug, plus per-document outlines and syntax trees) and over
   generated inputs. No generated-input comparison tool is committed; earlier
   ones were throwaway scripts. Point Ω at the trial worktree with
   the override in `docs/dependencies.md`, "Building against a local fork"
   (`scripts/check.sh` runs several `cargo` commands, so put the same `patch`
   table in a temporary `.cargo/config.toml` in a scratch `jj` workspace, with a
   link to `third_party/`).
5. **Land or park.** If the checks pass and nothing newly fails to print back,
   panics or is misread, move `omega`, push it (below), then update the version
   and `rev` pins and commit. If
   something does, leave `omega` where it is, keep the trial branch, and report
   the numbers: that trade-off is the user's.
6. **Records.** `docs/dependencies.md` (hashes, what each patch is),
   `docs/upstream/panache/` (PR states; regenerate saved patches with
   `git format-patch` so they apply to current upstream), the README's version,
   the workboard, and a run record in `tasks/recurring/runs/`.
7. **Push `omega`** (below).

## Keeping `main` current

**Decided (user, 2026-11-28):** "No reason not to let my main track
upstream's."

- After fetching, fast-forward the fork's `main` from `../panache-omega`:
  `git push fork refs/remotes/upstream/main:refs/heads/main`. Never force it. If
  the push is refused because `main` has diverged, stop and report.
- Fast-forward the local `main` in `../panache-omega` too, without switching
  the checked out branch:
  `git fetch --no-tags . refs/remotes/upstream/main:refs/heads/main`. If a
  worktree has `main` checked out, run `git merge --ff-only upstream/main` there.
- A push to `main` starts upstream's `Build and Test` and `Lint` workflows on the
  fork (observed 2026-11-28). On the first such push both passed; the release
  job ran, its publishing jobs were skipped, and no pull request, release, tag or
  branch appeared. The fork had no Actions secrets that day. After a later push, check the runs and
  report anything they created or any failure.

**Decided (user, 2026-12-23): leave the fork's Actions settings as they are,
and monitor.** Observed that day: Actions was enabled and every workflow listed
as active, yet no run, pushed or scheduled, had started since 2026-12-10. Why is
unknown; no session transcript searched showed one disabling it. The user noted
that upstream's CI checks things that won't be true in the fork. So a missing run
is expected and needs no fix or proposal. Each maintenance cycle still reads the
run list, and reports it if runs start again, create anything or fail.

## Pushing `omega`

**Decided (user, 2026-11-28):** "We should be pushing our omega branch to our
panache fork on github as well. I'm not trying to hide that work -- just not
looking to create any upstream chaos except when we've got things pretty
polished."

This applies after any cycle that moves `omega`, maintenance or not, once the
change has passed its checks.

- **Pin branches** (decided, user, 2026-12-21: "pin/<hash> is good. arguably
  we should use those right out of the gate."). Every commit Ω pins has a
  branch `pin/<8-character hash>` on the public fork, pushed before Ω commits
  the pin: `git push fork FULL_SHA:refs/heads/pin/SHORT_SHA`. Never move or
  delete one, or older Ω commits may stop building. The AsciiDoc fork follows
  the same rule.
- Apart from its pin branch, push `omega` alone, to the `fork` remote of `../panache-omega`
  (`joevalleyfield/panache`). After a rebase, use
  `git push --force-with-lease=omega:LAST_PUSHED_SHA fork omega`. If the lease
  fails, stop and report.
- Before pushing, read what is new. Commit messages must have no `@` mentions,
  issue or PR references (`#123`, `owner/repo#123`) or upstream links, which can
  notify people upstream. Messages must describe the branch as it is. Test
  inputs must be synthetic, with no transcript text or private paths.
- Don't push tags, which start publishing workflows, or any branch other than
  `omega` and `pin/*` (`fix/*` needs the user's request; `main` moves as described above). Don't push to `upstream`, whose
  push URL stays disabled. Don't open or comment on pull requests or issues.
