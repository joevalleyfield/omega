Filed as: 261011-scaffold-rust-workspace
FKA:
AKA: cargo workspace; toolchain; project skeleton
Legacy index:

keywords: tooling, implementation, active, maintainability, rust

Parent: `261011-omega-requirements`
Depends on:
Blocks: `261011-roundtrip-harness`
Blocked by:
Related: `261011-gather-candidate-dependencies`; `261011-python-bridge-spike`

# Scaffold the Rust workspace

Stand up a Cargo workspace with the toolchain and verification commands, so the investigations have a place to put spikes and the harness has a home.

## Current Reality
- observed: no code and no toolchain. AGENTS.md's Verification section says to add commands in the change that brings in the toolchain.
- decided (user, 2026-10-11): Rust core, possibly hybrid with Python depending on which rST parser the project builds on.

## Desired Reality
- A Cargo workspace that builds and tests clean with zero crates of real logic.
- `rust-toolchain.toml` pinning a stable toolchain.
- AGENTS.md lists the real verification commands.
- `.gitignore` covers `target/` and `third_party/`.

## Models / Forecasts / Risks
- **My proposal for the layout** (adjust before building):
  - `crates/omega-core`: the Ω model (semantic union, trivia, origin, opaque nodes) with no parser dependencies
  - `crates/omega-md`, `crates/omega-rst`: per-format `embed`/`project`, one crate each so a format's dependencies stay contained
  - `crates/omega-cli`: thin CLI (`omega roundtrip`, `omega embed`, `omega project`)
  - `spikes/`: throwaway crates, workspace members with `publish = false`, deleted or promoted via a task
  - `corpus/`: round-trip test documents (see `261011-assemble-roundtrip-corpus`)
  - reason: keeps `omega-core` independent of any one parser choice, which matters while Panache and the rST parser are still being evaluated.
- Candidate tooling: `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`, `proptest` for the laws, `insta` for snapshots, `cargo-llvm-cov` for coverage.
- risk: over-scaffolding before the model exists. Mitigation: the crates start empty except for a smoke test.

## Decisions
- decided (user, 2026-10-11): **no coverage gate to start**, but coverage tooling (`cargo-llvm-cov`) is set up and its report command documented. Unlike the sibling repos, which enforce 100%.

## Evidence
`cargo build`, `cargo test`, `cargo clippy -- -D warnings` and `cargo fmt --check` all pass on the empty workspace; `cargo llvm-cov` produces a report; AGENTS.md lists all of them.

## Open Fronts
- Python (if hybrid): workspace-level `pyproject.toml` with `uv` like the sibling repos, or only inside a bridge crate? Deferred to `261011-python-bridge-spike`.

## Next Actions
- Confirm or adjust the crate layout, then `cargo new` the workspace.
