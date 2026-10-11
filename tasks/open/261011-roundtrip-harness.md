Filed as: 261011-roundtrip-harness
FKA:
AKA: byte-exact harness; parse-print check; fidelity report
Legacy index:

keywords: tooling, implementation, active, fidelity, roundtrip

Parent: `261011-omega-requirements`
Depends on: `261011-scaffold-rust-workspace`; `261011-assemble-roundtrip-corpus`
Blocks: `261011-evaluate-panache-markdown-front-end`; `261011-choose-rst-concrete-syntax-parser`
Blocked by: `261011-scaffold-rust-workspace`; `261011-assemble-roundtrip-corpus`

# Round-trip harness

One shared harness that runs any parse → print pair over the corpus and reports byte-exact fidelity, so both parser evaluations measure the same thing the same way.

## Current Reality
- observed: both parser investigations list "byte-exact parse → print over a corpus" as their first check. Without a shared harness they'd each build one, and their numbers wouldn't be comparable.

## Desired Reality
- A small trait in the workspace, roughly `fn parse(&str) -> T` and `fn print(&T) -> String`, with adapters per candidate parser.
- A runner (a test helper or CLI subcommand) that reports, per corpus file: exact match, or the first differing byte offset with context.
- A summary line usable as task evidence, e.g. `panache: 640/652 exact`.
- For a Python candidate, the adapter may shell out to a script at first. A real bridge waits for `261011-python-bridge-spike`.

## Models / Forecasts / Risks
- The harness is the seed of the real law tests: the same runner later checks `F → Ω → F` and `F → Ω → G → Ω → F`.
- risk: the harness quietly normalizes (line endings, trailing newline) and reports false passes. Mitigation: compare raw bytes and test the harness itself against a deliberately lossy adapter.

## Evidence
The runner reports correct results for an identity adapter (all pass) and a deliberately lossy adapter (expected failures with offsets).

## Next Actions
- Start once the workspace and a first slice of the corpus exist.
