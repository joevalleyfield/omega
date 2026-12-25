# Publish only past an egress audit

Filed as: 261221-egress-audit-gate
FKA:
AKA: publish gate; pre-push audit; publish.sh
Legacy index:

keywords: tooling, implementation, active, contract

Parent: `261011-omega-requirements`
Depends on: `261221-pin-parser-forks` (closed)
Blocks:
Blocked by:
Related:

## Current Reality
Ω is public since 2026-12-21. `scripts/check.sh` looked at correctness alone, so
nothing examined what a push would make public.

## Desired Reality
No push happens without that examination. The user's words: "I don't want
pushing to be more automatic than checking if what we're pushing is appropriate."

## Decisions
- **decided (user, 2026-12-21):** the sentence above; `check.sh` may plug in an
  audit that is a no-op by default.
- `decided (cycle)`: the audit lives outside the repository, so its patterns
  aren't published; `scripts/publish.sh` requires one.

## Evidence
- observed (2026-12-21): on planted commits in a throwaway repository the local
  audit refused a token, a home path, an email address, a `.toas/` file, a new
  `corpus/` file and a home path added and then removed; an ordinary commit
  passed. With no audit, `egress-audit.sh` passed and `--require` failed.

## Open Fronts
- The audit matches patterns. It can't judge whether prose is appropriate,
  except that new `corpus/` files are held for approval.
- A plain `jj git push` still bypasses it (jj runs no Git hooks).
- Pushes to the parser forks don't go through it.
