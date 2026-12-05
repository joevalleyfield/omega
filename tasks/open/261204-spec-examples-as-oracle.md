Filed as: 261204-spec-examples-as-oracle
FKA:
AKA: spec examples; examples to HTML; knob inventory from the specs

keywords: investigation, corpus, oracle, styles, markdown, spike

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261126-lossy-markdown-parses`, `261129-stage-1-styles`, `261013-panache-local-fixes`, `261108-harvest-conversation-examples`

# Use the CommonMark and GFM spec examples as a corpus, an oracle and a knob inventory

The specs' input-to-HTML examples are an untapped resource: inputs written to probe edge cases, with an expected rendering. Use them for round trip, for checking the references, and for finding which spellings are style axes.

## Current Reality
- observed (2026-12-04): the examples are not in the corpus. `corpus/SOURCES.md` lists them as optional ("only if the files above miss constructs"), and `tools/md_parse_check.py` reads no spec. An earlier statement in this session that the corpus held them was wrong. AGENTS.md names them as BDD material, but nothing is built.
- observed: the GFM spec (0.29) is `cmark-gfm`'s `test/spec.txt`; it holds the CommonMark examples and the extension ones. The specs are recorded in `docs/dependencies.md` (reference material). The licence is CC-BY-SA 4.0.
- observed: parse-structure checks today rest on two tools agreeing (cmark-gfm, markdown-it-py), or on `pandoc` alone; no spec text stands behind them except where a draft cites it (`docs/upstream/panache/README.md`, "Justification").

## Desired Reality
- Every example's input round trips through `omega-md`, and is a case for `md_parse_check.py`, without the text being committed to the MIT tree unless the licence allows (a fetch script into git-ignored `third_party/`, like `scripts/fetch-third-party.sh`).
- The references are measured against the spec's expected HTML, so "two references agree" has a known error rate.
- Each example is related to the spelling axes it touches, so the examples seed the style inventory.

## Gap Analysis
- A script that extracts the examples (input, expected HTML, section, extension tag).
- A mapping from expected HTML to a block skeleton, to compare with Ω's block outline.
- A way to say which differences between inputs are style and which change the rendering.

## Known Facts / Assumptions / Unknowns
- **inferred** (from the trivia invariant in AGENTS.md: trivia is a style selector plus residual; the user remarked on it 2026-12-04, as an observation and not a rule): much of what HTML hides is spelling or style, so there are many knobs, enough that the product of them can't be enumerated. That is no reason to omit the knobs or to stop naming settings.
- **proposed** (assistant, 2026-12-04): a selector should be sparse, a base preset plus the axis values that differ, resolved to a hash by content. Unchecked against how the README's selector is shaped (README, "Stage 1: selector + residual"; L6).
- **proposed** (assistant): keep two kinds of knob apart. A **style** value never changes the rendering. A **conformance** value (dialect behavior, such as whether a table row needs a pipe) does. A mechanical test: flip a style knob and the HTML must not change.
- **derived** (from the join in AGENTS.md "Purpose", which the user restated 2026-12-04; not a separate rule): Ω is the union of the domains because it can represent, in some way, what isn't legal in any one dialect. So the spec examples can't define what Ω holds. They define what each dialect's reading and projection must be, and Ω's tree must hold at least that, plus input no dialect accepts, or reads differently from another. Where cmark-gfm and markdown-it-py disagree, or a spec is silent, the disagreement can be held and named as a dialect axis, not decided.
  - inferred: a spec failure is a bug for Ω only when it is a print-back failure (law L) or when Ω's reading under that dialect is wrong. A reading that differs from a spec but holds all the bytes is a dialect question.
- unknown: how many examples fail print back or panic in `omega-md` today.
- unknown: how closely each reference follows the spec's HTML.
- unknown: whether the block skeleton is enough to be useful (raw HTML blocks and loose or tight lists need care).

## Investigations
1. **Spike A, round trip.** Extract the CommonMark and GFM examples to a git-ignored directory. Run each through `omega roundtrip`-style retraction for `omega-md` in each flavor, and through `md_parse_check.py`. Report: counts, and the first examples that fail to print back or panic.
2. **Spike B, the references.** Run cmark-gfm and markdown-it-py over the examples to HTML and compare with the expected HTML; report the disagreements by section.
3. **Spike C, skeleton.** Map expected HTML to a block skeleton and compare with Ω's outline per flavor. Count where the skeleton agrees and where it can't judge.
4. **Axis inventory.** For example pairs that differ only in spelling and share HTML, list the axes and compare with `omega spellings` and the README's spelling inventory.

## Models / Forecasts / Risks
- risk: licence. Committing the examples puts CC-BY-SA text in an MIT repository; fetch, don't commit, until decided.
- risk: the skeleton hides setext against ATX and loose against tight lists, so a skeleton match is weaker than a structural match.
- risk: Panache's flavors may not be meant to follow the GFM spec in places (maintainer intent is unknown; see `261013-panache-local-fixes`).

## Transformations
None yet.

## Evidence
- Spike A: counts and named failures. Spike B: a table of disagreements by section. Spike C: agreement counts and the cases it can't judge. Axis inventory: the list of axes, each with an example pair.

## Decisions
- decided (user, 2026-12-04): open this task with the axis inventory in scope, and with Ω's role as the union (Known Facts) as a constraint on how the spec is used.

## Open Fronts
- The licence question for committed examples.
- Whether a conformance knob belongs in a style selector or in the dialect definition.

## Next Actions
- Spike A first: it needs no HTML mapping and shows quickly whether the examples find anything new.
