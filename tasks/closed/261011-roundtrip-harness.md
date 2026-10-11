Filed as: 261011-roundtrip-harness
FKA:
AKA: byte-exact harness; parse-print check; fidelity report
Legacy index:

keywords: tooling, implementation, historical, fidelity, roundtrip

Parent: `261011-omega-requirements`
Depends on: `261011-scaffold-rust-workspace`; `261011-assemble-roundtrip-corpus`
Blocks: `261011-evaluate-panache-markdown-front-end`; `261011-choose-rst-concrete-syntax-parser`
Blocked by:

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

## Decisions
- My proposal, built: the adapter trait is one method, `round_trip(&str, Format) -> Result<String, String>`, not separate `parse`/`print`. Each parser has its own tree type; hiding it keeps adapters uniform and comparable. A `handles(Format)` method lets an adapter skip formats it doesn't parse (reported as skipped, not failed).
- Lives in a new crate, `crates/omega-roundtrip` (standard library only), exposed through the CLI as `omega roundtrip`.
- Built-in adapters: `Identity`, `Lossy` (CRLF → LF, strips trailing spaces and tabs, adds a final newline), and `Exec` (any program as a stdin → stdout filter; stdin and stderr handled on their own threads so no pipe can deadlock). `Exec` covers the Python case without a bridge.
- Document sources: `corpus/` (recursive) plus dogfood: repo-root `*.md`, `docs/`, `tasks/`. `--only corpus|dogfood` selects one.
- Mismatch reports give byte offset, line, column, both lengths, and escaped context with `⟨` marking the first difference, so CR, tabs and trailing spaces are visible.
- Exit codes: 0 all exact, 1 any mismatch or failure, 2 usage or I/O error.

## Evidence
`omega roundtrip identity`: 39/39 exact; `--only corpus lossy`: 18/20, mismatching exactly the two adversarial files at 1:13 (CRLF) and 17:60 (trailing spaces). 29 tests pass.
- `cargo test`: 29 passed, 0 failed: compare (7), adapters (5), `check` (3), corpus classification (1), corpus integration (5, including the pinned lossy offsets), CLI exit codes (5), crate smoke tests (3).
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: clean.
- `cargo llvm-cov`: 90.91% regions, 92.31% lines (no gate).
- `omega roundtrip exec -- cat`: 39/39 exact.
- Observed: `lossy` passes all 19 dogfood files, since none has CRLF or trailing whitespace.

## Next Actions
- None; closed. Parser evaluations implement `RoundTrip` adapters in `spikes/`.
