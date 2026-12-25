# Depend on the parser forks by Git URL and commit

Filed as: 261221-pin-parser-forks
FKA:
AKA: pinned git dependencies; publish Ω; fresh clone builds
Legacy index:

keywords: tooling, implementation, historical, compatibility, panache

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

- **decided (user, 2026-12-21):** every pinned commit gets a `pin/<hash>` branch
  on its fork, from the first pin. Pushed: `pin/a87b03ae` (panache),
  `pin/8e3e7e78` (asciidoc-parser).

## Acceptance
- [x] `panache-parser` is pinned to a commit of the public fork; `scripts/check.sh` passes.
- [x] `asciidoc-parser` is pinned the same way (public fork created and pushed with the user's go-ahead, 2026-12-21).
- [x] A clone with no sibling checkouts builds (2026-12-21: a copy of the
  commit with an empty `CARGO_HOME`, `cargo build --locked`).

## Evidence
- observed (2026-12-21): `scripts/check.sh` passed with both pins.
- observed: in that clone, four `omega-rst` projection tests fail without
  `third_party/` (no `docutils`); with it, `cargo test --no-fail-fast` passed
  1290 tests. The README's "Building" section now says to fetch it first
  (user, 2026-12-21).

## Closure
Closed 2026-12-24 (`decided (cycle)`): every acceptance item is met. The pins are kept up by `tasks/recurring/templates/panache-fork-maintenance.md`.
