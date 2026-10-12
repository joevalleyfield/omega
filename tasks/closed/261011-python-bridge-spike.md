Filed as: 261011-python-bridge-spike
FKA:
AKA: hybrid rust python; pyo3; maturin; rst-fast-parse bridge
Legacy index:

keywords: rst, spike, historical, compatibility, research

Parent: `261011-omega-requirements`
Depends on: `261011-choose-rst-concrete-syntax-parser`
Blocks:
Blocked by:
Related: `261011-scaffold-rust-workspace`

# Python bridge spike

If the rST front end builds on a Python parser (e.g. `rst-fast-parse`), find the cheapest sound way to connect it to the Rust core.

## Current Reality
- observed: the user expects Rust, "or maybe hybrid rust python depending on what we build on."
- This task only matters if the rST evaluation picks a Python parser. Otherwise close it as not needed.
- observed (2026-10-11): `rst-fast-parse`, the only Python concrete-syntax candidate, is unavailable, so this task is now unlikely to be needed. docutils remains useful as a semantic reference, which doesn't need a bridge (it can be run as a separate tool).

## Models / Forecasts / Risks
Options to compare:
- **Subprocess + JSON:** Python emits its concrete syntax tree as JSON with byte offsets; Rust consumes it. Simplest, and keeps the toolchains separate. Costs process startup per call.
- **PyO3 embedding:** Rust calls Python in-process. Faster, but every Rust build then needs a Python environment.
- **PyO3 extension (maturin):** Ω exposed *to* Python. Useful if Python becomes a first-class consumer, not just a parser host.
- Toolchain: `uv` for the Python side, matching the sibling repos.
- My guess: subprocess + JSON first, because it's enough to evaluate fidelity and is easy to replace.

## Evidence
A spike that runs the rST corpus through the chosen bridge into the round-trip harness, with timing numbers.

## Decisions
- **Closed as not needed (2026-10-11):** the user chose to write Ω's own rST parser in Rust, so no Python parser needs bridging. docutils is used as an external oracle (`tools/docutils_blocks.py`), run as a separate Python process with no bridge.

## Next Actions
- None; closed.
