# Ω Workboard

> **Status:** Inception — design and prior-art evaluation
> **Last Sync:** 2026-10-11

## 0. Focus Queue

<!-- WORKBOARD:NOW:START -->
- **[`261011-assemble-roundtrip-corpus`]** `corpus/` holds, per format, a small set of documents with a `corpus/SOURCES.md` listing where each came from, its license, and why it's included: **M...
- **[`261011-choose-rst-concrete-syntax-parser`]** rST is the weakest part of the ecosystem for lossless parsing. Pick a base for Ω's rST front end, or decide to write one.
- **[`261011-evaluate-panache-markdown-front-end`]** Decide whether `panache-parser` can be Ω's Markdown `embed`/`project` foundation as a dependency, needs a fork, or should be passed over.
- **[`261011-gather-candidate-dependencies`]** `docs/dependencies.md`: one row per candidate with name, source URL, pinned version or commit, license, role in Ω, and status (`candidate` / `adopted`...
- **[`261011-omega-requirements`]** `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c...
- **[`261011-python-bridge-spike`]** If the rST front end builds on a Python parser (e.g. `rst-fast-parse`), find the cheapest sound way to connect it to the Rust core.
- **[`261011-roundtrip-harness`]** A small trait in the workspace, roughly `fn parse(&str) -> T` and `fn print(&T) -> String`, with adapters per candidate parser. A runner (a test helpe...
- **[`261011-scaffold-rust-workspace`]** A Cargo workspace that builds and tests clean with zero crates of real logic. `rust-toolchain.toml` pinning a stable toolchain. AGENTS.md lists the re...
- **[`261011-spatial-world-view`]** Capture the original idea that led to Ω: a Godot world that projects the user's working collection, where items can be progressed. It's parked until Ω...
- **[`261011-style-scope-policy`]** Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
<!-- WORKBOARD:NOW:END -->

## 1. Relationship Tree

<!-- WORKBOARD:RELATIONSHIP_ROOTS:START -->
`261011-omega-requirements`
<!-- WORKBOARD:RELATIONSHIP_ROOTS:END -->

<!-- WORKBOARD:RELATIONSHIP_TREE:START -->
- `261011-omega-requirements`: `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c... (related `261011-evaluate-panache-markdown-front-end`, `261011-choose-rst-concrete-syntax-parser`, `261011-spatial-world-view`, `261011-style-scope-policy`)
  - `261011-assemble-roundtrip-corpus`: `corpus/` holds, per format, a small set of documents with a `corpus/SOURCES.md` listing where each came from, its license, and why it's included: **M... (blocks `261011-roundtrip-harness`; related `261011-gather-candidate-dependencies`)
  - `261011-choose-rst-concrete-syntax-parser`: rST is the weakest part of the ecosystem for lossless parsing. Pick a base for Ω's rST front end, or decide to write one. (blocked by `261011-gather-candidate-dependencies`, `261011-roundtrip-harness`; blocks `261011-python-bridge-spike`; related `261011-evaluate-panache-markdown-front-end`)
  - `261011-evaluate-panache-markdown-front-end`: Decide whether `panache-parser` can be Ω's Markdown `embed`/`project` foundation as a dependency, needs a fork, or should be passed over. (blocked by `261011-gather-candidate-dependencies`, `261011-roundtrip-harness`; related `261011-choose-rst-concrete-syntax-parser`)
  - `261011-gather-candidate-dependencies`: `docs/dependencies.md`: one row per candidate with name, source URL, pinned version or commit, license, role in Ω, and status (`candidate` / `adopted`... (blocks `261011-evaluate-panache-markdown-front-end`, `261011-choose-rst-concrete-syntax-parser`; related `261011-scaffold-rust-workspace`)
  - `261011-python-bridge-spike`: If the rST front end builds on a Python parser (e.g. `rst-fast-parse`), find the cheapest sound way to connect it to the Rust core. (blocked by `261011-choose-rst-concrete-syntax-parser`; related `261011-scaffold-rust-workspace`)
  - `261011-roundtrip-harness`: A small trait in the workspace, roughly `fn parse(&str) -> T` and `fn print(&T) -> String`, with adapters per candidate parser. A runner (a test helpe... (blocked by `261011-scaffold-rust-workspace`, `261011-assemble-roundtrip-corpus`; blocks `261011-evaluate-panache-markdown-front-end`, `261011-choose-rst-concrete-syntax-parser`)
  - `261011-scaffold-rust-workspace`: A Cargo workspace that builds and tests clean with zero crates of real logic. `rust-toolchain.toml` pinning a stable toolchain. AGENTS.md lists the re... (blocks `261011-roundtrip-harness`; related `261011-gather-candidate-dependencies`, `261011-python-bridge-spike`)
  - `261011-style-scope-policy`: Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
<!-- WORKBOARD:RELATIONSHIP_TREE:END -->

## 2. Inbox

<!-- WORKBOARD:INBOX:START -->
- _Inbox is empty._
<!-- WORKBOARD:INBOX:END -->

## 3. Recent Closures

<!-- WORKBOARD:CLOSED:START -->
- **[`261011-scaffold-project-disciplines`]** Workboard sync ran cleanly: 4 open, 0 inbox, 1 closed, tree rooted at `261011-omega-requirements`.
<!-- WORKBOARD:CLOSED:END -->
