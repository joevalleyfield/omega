# Depend on the parser forks by Git URL and commit

Filed as: 261221-pin-parser-forks
FKA:
AKA: pinned git dependencies; publish Ω; fresh clone builds
Legacy index:

keywords: tooling, implementation, active, compatibility, panache

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261013-panache-local-fixes`

## Current Reality
Ω isn't public. It built its two parsers from sibling checkouts, so a clone needed
a particular folder layout and no Ω commit named the parser code it was tested
with. The user doesn't want Ω out without the repositories it depends on
(2026-12-21).

## Desired Reality
A single clone of Ω builds, and every commit names its parser commits.

## Decisions
- **decided (user, 2026-12-21):** pinned Git dependencies, replacing path
  dependencies (the 2026-12-20 decision, as to path dependencies; the public
  forks stay).
- `decided (cycle)`: fork development overrides the pin per command with
  `cargo --config` (`docs/dependencies.md`, "Building against a local fork"),
  not with a committed or persistent config file, which would rewrite
  `Cargo.lock`.

## Acceptance
- [x] `panache-parser` is pinned to a commit of the public fork; `scripts/check.sh` passes.
- [ ] `asciidoc-parser` is pinned the same way (its public fork doesn't exist yet).
- [ ] A clone with no sibling checkouts builds.

## Open Fronts
- Rebasing `omega` and force-pushing leaves earlier pinned commits unreachable,
  and GitHub may eventually discard them, so older Ω commits would stop building.
  **proposed:** before each such push, push a `pin/<short-hash>` branch for the
  old pinned commit. The maintenance rules currently allow pushing no branch but
  `omega` and `main`.
