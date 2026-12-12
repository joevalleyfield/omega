# Recurring: docutils oracle refresh

Task: `261212-docutils-oracle-refresh`. Decided (user, 2026-12-12): docutils is
the rST oracle, not a build dependency, but it shouldn't sit stale for no
reason, so a periodic process moves its pin to the latest tagged release.
Monthly is enough (user). The steps below are the assistant's reading of that,
**proposed** unless labelled otherwise.

## Cadence

Last refreshed: 2026-12-12 (0.23.1)

- Due when a calendar month has passed since the date above.
- It rides the scheduled PM and engineering cycle: a cycle that finds it due
  does the refresh as a small slice before or beside its selected issue, and
  doesn't count it as a fork-maintenance cycle. It is not a replacement for
  that cycle's choice, and it needs no subagent of its own when the bump is
  clean.
- A refresh the cycle couldn't do (no network) leaves the date alone, so the next
  cycle tries again.

## Procedure

1. **Find the latest tagged release** (PyPI, `https://pypi.org/pypi/docutils/json`;
   take a final release, never a pre-release). If it is the pinned one, set
   the date above and stop.
2. **Bump the pin** in both `scripts/fetch-third-party.sh` (`SDIST_SOURCES`: URL
   and SHA-256, from PyPI's `digests`) and the docutils row of
   `docs/dependencies.md`. The script's checkout needs a temp directory, so run
   `scripts/fetch-third-party.sh docutils`.
3. **Re-measure.** Run `python3 tools/rst_oracle.py --self-test` and
   `python3 tools/rst_oracle.py`, regenerate the tables
   (`tools/gen_math_tables.py`, `tools/gen_inline_tables.py`, then `cargo fmt`)
   and compare. A table diff caused by the Python or Unicode version rather
   than by docutils is a separate matter: note it, don't fold it in.
4. **Read the release notes** (`HISTORY.rst` in the sdist) for changes to the
   parser's reading of what Ω reads: inline markup, tables, directives'
   options, tabs and whitespace.
5. **Land or record.** A clean result is a `chore(deps)` commit with the
   README's oracle line (the version in "Structure matches docutils …")
   updated. A divergence is either an oracle patch (each names its task, as
   `tools/rst_oracle.py` does for deviations) or a task, never a silent pin
   left behind. Dated observations in the README keep the version they were
   made with.
6. Set "Last refreshed" above and add a run record under `tasks/recurring/runs/`.
