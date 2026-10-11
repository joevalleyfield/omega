Filed as: 261011-gather-candidate-dependencies
FKA:
AKA: third_party; dependency manifest; candidate crates; vendor
Legacy index:

keywords: tooling, investigation, active, research, prior-art, panache

Parent: `261011-omega-requirements`
Depends on:
Blocks: `261011-evaluate-panache-markdown-front-end`; `261011-choose-rst-concrete-syntax-parser`
Blocked by:
Related: `261011-scaffold-rust-workspace`

# Gather candidate dependencies

Collect the libraries Ω might build on into one place, with pinned versions and licenses recorded, so evaluations read and run real code instead of READMEs.

## Current Reality
- observed: the prior-art survey only read READMEs and front pages.
- AGENTS.md invariant: depend on, then fork, then write. That needs the candidates side by side.

## Desired Reality
- `docs/dependencies.md`: one row per candidate with name, source URL, pinned version or commit, license, role in Ω, and status (`candidate` / `adopted` / `rejected`, with a reason).
- `scripts/fetch-third-party.sh` clones the source-level candidates at their pinned commits into a git-ignored `third_party/`, so they're readable and runnable without being committed.
- Crate-level candidates are only listed; they get added to `Cargo.toml` when a spike actually uses them.

## Known Facts / Assumptions / Unknowns
Candidates to start from. Versions and crate names are unverified until this task checks them.
- **Markdown concrete syntax:** `panache` / `panache-parser` (rowan CST, Pandoc flavors), `tree-sitter-md`.
- **Markdown for comparison (positions, not lossless):** `comrak` (sourcepos), `pulldown-cmark` (offset iterator), `markdown` (markdown-rs, mdast with positions).
- **rST concrete syntax:** `rst-fast-parse` (Python), `tree-sitter-rst`, and `docutils` as the semantic reference.
- **Tree infrastructure:** `rowan`, `cstree`, `tree-sitter` (Rust bindings).
- **Semantic vocabulary reference:** the MyST spec and mdast/unist schemas (documents, not code).
- **Testing:** `proptest`, `insta`, `cargo-llvm-cov`.
- **Python bridge (only if hybrid):** `pyo3`, `maturin`.

## Investigations
- Verify each name, current version, license, and last activity.
- For each source-level candidate, run its own test suite once after fetching, to confirm it builds here.

## Evidence
The manifest exists with every row's version and license filled in; `scripts/fetch-third-party.sh` runs cleanly on a fresh clone; `third_party/` is git-ignored.

## Decisions
- My proposal: a fetch script plus manifest rather than git submodules, because jj handles submodules poorly and these are references for reading and spikes, not build inputs.

## Next Actions
- Verify the candidate list, write the manifest, write the fetch script.
