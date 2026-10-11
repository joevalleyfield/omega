Filed as: 261011-omega-md-panache-front-end
FKA:
AKA: promote panache spike; omega-md parser; markdown embed front end
Legacy index:

keywords: markdown, implementation, active, fidelity, panache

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

## Evidence
`omega roundtrip panache` reports 33/33 exact on Markdown; `scripts/check.sh` passes; `spikes/panache` no longer exists.

## Open Fronts
- The CRLF backslash-break deviation: the user's triage and call.
- Fork or keep depending: revisit in the medium term.

## Next Actions
- Promote the adapter, add the CLI option and test, delete the spike.
- Check issue #306 for a way to keep two-space hard breaks.
