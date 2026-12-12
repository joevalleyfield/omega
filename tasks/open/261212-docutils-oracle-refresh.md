Filed as: 261212-docutils-oracle-refresh
FKA:
AKA:
Legacy index:

keywords: docutils, oracle, dependencies, recurring

Parent:
Depends on:
Blocks:
Blocked by:
Related: 261013-panache-local-fixes

# Refresh the docutils oracle monthly

docutils, the rST oracle, was pinned at 0.23 in October and never moved; a periodic process keeps it on the latest tagged release.

## Current Reality
- observed (2026-12-12): `scripts/fetch-third-party.sh` and `docs/dependencies.md` pinned docutils 0.23; PyPI's latest final release is 0.23.1 (uploaded 2026-12-01).
- observed: no recurring process covered it; the parser fork has one (`tasks/recurring/templates/panache-fork-maintenance.md`).

## Desired Reality
A monthly refresh (user, 2026-12-12), defined in `tasks/recurring/templates/docutils-oracle-refresh.md`, with the first run done.

## Transformations
- done 2026-12-12: the template; pin moved to 0.23.1 (sdist SHA-256 `8a83ac88…`) in both places; README's oracle line updated.

## Evidence
- observed (2026-12-12), docutils 0.23.1: `rst_oracle.py --self-test` 17 files, 0 failures; `rst_oracle.py` unchanged from 0.23 (17/17 files, 1150/1150 blocks, 4/4 tables, 325/325 inlines, 100/100 sections); `gen_math_tables.py` after `rustfmt` identical to the committed table. docutils' own test suite was not rerun, so the dependencies row's "2336 tests passed" still describes 0.23.
- observed: `gen_inline_tables.py` run on this machine's Python differs from the committed `chars.rs` (the Python and Unicode version, committed with 3.9.6 / Unicode 13.0.0), not caused by docutils; not regenerated.

## Decisions
- decided (user, 2026-12-12): periodic, monthly is enough; the patch update follows from it.
- decided (cycle): it rides the scheduled cycle when due rather than being a cycle of its own.

## Open Fronts
- The scheduled cycle's own prompt (outside the repo) doesn't mention this template yet; until it does, the PM reads the template's date in the "Do" step. Needs the user to add the line.
- The regenerated inline tables depend on the Python and Unicode version; a refresh on a different Python can't tell the two apart.

## Next Actions
- Next refresh due 2027-01-12.
