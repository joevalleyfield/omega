Filed as: 261011-scaffold-rust-workspace
FKA:
AKA: cargo workspace; toolchain; project skeleton
Legacy index:

keywords: tooling, implementation, historical, maintainability, rust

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
- decided (user, 2026-10-11): the proposed crate layout ("That's a go"). Built as `crates/omega-{core,md,rst,cli}`; the CLI binary is `omega`.
- decided (user, 2026-10-11): Rust installed via Homebrew `rustup` (keg-only) plus `cargo-llvm-cov`; toolchain pinned to 1.99.0 with clippy, rustfmt, and llvm-tools.
- Spikes are added to workspace `members` explicitly rather than by glob, so an empty or half-made spike can't break the build (`spikes/README.md`).
- `corpus/` was not created here; it belongs to `261011-assemble-roundtrip-corpus`.
- No license is declared in the manifests: that's the user's decision, not the scaffold's. Recorded under Open Fronts.
- Workspace lints: `unsafe_code = "forbid"`, clippy `all` as warnings (denied in the verification command).

## Evidence
Build, test, clippy and fmt all pass on the empty workspace; `cargo llvm-cov` reports 66.67% regions, and `omega` prints its version.
- `cargo build`: finished with no warnings (rustc 1.99.0).
- `cargo test`: 3 smoke tests passed (core, md, rst), 0 failed.
- `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo fmt --check`: clean.
- `cargo llvm-cov --summary-only`: 66.67% regions; the only uncovered code is the CLI's `main`.
- `cargo run -q -p omega-cli`: printed `omega 0.0.0`.
- AGENTS.md's Verification section lists all of these commands.

## Open Fronts
- ~~License: none declared yet; the user chooses.~~ Resolved 2026-10-11: the user chose MIT. Added `LICENSE` (Copyright (c) 2026 Tim Myers) and `license = "MIT"` in the workspace manifest.
- Python (if hybrid): workspace-level `pyproject.toml` with `uv` like the sibling repos, or only inside a bridge crate? Deferred to `261011-python-bridge-spike`.

## Next Actions
- None; closed.
