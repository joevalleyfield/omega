Filed as: 261011-omega-md-panache-front-end
FKA:
AKA: promote panache spike; omega-md parser; markdown embed front end
Legacy index:

keywords: markdown, implementation, historical, fidelity, panache

Parent: `261011-omega-requirements`
Depends on: `261011-evaluate-panache-markdown-front-end`
Blocks:
Blocked by:
Related: `261011-choose-rst-concrete-syntax-parser`

# omega-md on panache-parser

Move the Panache adapter out of the throwaway spike into `omega-md`, so the Markdown front end Ω actually builds on is part of the workspace and the harness.

## Current Reality
- observed: `spikes/panache` holds a `RoundTrip` adapter over `panache-parser =0.32.0` (33/33 byte-exact) and a `--tree` CST dump.
- decided (user, 2026-10-11): depend on `panache-parser` for now; forking stays open for the medium term.

## Desired Reality
- `omega-md` depends on `panache-parser =0.32.0` and exposes the adapter (flavor chosen explicitly, CommonMark by default).
- `omega roundtrip panache[:flavor]` runs it through the CLI, and a test pins the corpus result.
- The CST dump is available somewhere that outlives the spike, if still useful.
- `spikes/panache` is deleted and removed from the workspace members.

## Known Facts / Assumptions / Unknowns
- observed: a backslash hard break before CRLF parses as text, which deviates from the CommonMark spec. It may be a bug or a deliberate choice (the user suggested it may be "a quirky preference"); the user is triaging it and will decide on any upstream report.
- decided (user): short-term workaround is avoidance.
- risk (assistant): avoidance has a trap. Panache's formatter normalizes two-space hard breaks *into* backslash breaks, so formatting a CRLF document can create the bug's input even if the author never wrote a backslash break. Upstream issue #306 ("Option to turn off double-space <> backslash normalisation", closed) may provide a setting; check before using the formatter as a canonical projector on CRLF files.

## Decisions
- `omega-md` wraps Panache behind Ω's own `Flavor` enum (`CommonMark` default, `Gfm`, `Pandoc`) and `parse(source, flavor) -> SyntaxNode`, so Panache's option types don't leak; the `Panache` adapter lives in `omega-md` (which now depends on `omega-roundtrip`).
- CLI: `omega roundtrip panache[:flavor]`, and `omega tree [--flavor F] FILE.md` replaces the spike's `--tree` dump.
- Tests pin the evaluation's findings: every Markdown document exact in all three flavors; the adversarial file has 5 top-level lists in CommonMark and 3 in Pandoc; emphasis and strong delimiters are separate tokens; and the CRLF backslash-break deviation, as **current known behavior**, so an upstream change fails a test instead of passing unnoticed.
- **Upstream #306 settles the avoidance trap: no opt-out.** The request to keep two-space hard breaks was closed as not planned ("Panache is a *mostly* opinionated formatter"). On CRLF documents the formatter will turn two-space breaks into backslash breaks, which the parser then reads as text. So Panache's formatter **can't serve as the canonical projector for CRLF documents with hard breaks** until the deviation is resolved. Also relevant to the user's triage: the formatter itself produces the input its parser mishandles, and the project runs idempotency CI, both of which suggest a bug rather than a preference.

## Evidence
`omega roundtrip panache` reports 34/34 Markdown documents exact (14 rST skipped); `scripts/check.sh` passes; `spikes/panache` is deleted.
- `cargo test`: 37 passed, 0 failed (new: 2 unit and 4 corpus tests in `omega-md`, 3 CLI tests).
- `omega roundtrip panache:gfm` and `panache:pandoc` also exact (pinned by a CLI test).
- `spikes/panache` removed from disk and from workspace `members`.

## Open Fronts
- The CRLF backslash-break deviation: the user's triage and call.
- Fork or keep depending: revisit in the medium term.

## Next Actions
- None; closed.
