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
- observed (2026-12-05, Spike A): of the 652 CommonMark and 672 GFM examples, one in each spec fails to print back on the current `omega` stack; none panics. See Evidence.
- observed (2026-12-05, Spike B, cmark-gfm only): see Evidence. `markdown-it-py` is not installed here, so its half is unmeasured.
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
- 2026-12-05: `tools/spec_examples.py` (stdlib Python, tracked) fetches the two specs at pinned versions into git-ignored `third_party/specs/`, extracts the examples to git-ignored `harvest/spec-examples/`, runs Spike A through `omega-md`'s `parse_probe` example (the machinery of `md_parse_check.py`), and does the cmark-gfm half of Spike B. `scripts/check.sh` runs its `--self-test` (no spec text needed). No spec text is committed.

## Evidence
Labels: observed unless marked. Specs: CommonMark 0.31.2 (`spec.txt`, 652 examples, SHA-256 `257c41ad...`, the file `third_party/panache` carries too) and GFM 0.29 (`cmark-gfm` tag `0.29.0.gfm.13`, 672 examples: 648 plain, 11 autolink, 8 table, 2 strikethrough, 1 tagfilter, 2 disabled; SHA-256 `7d8e5814...`). Both are fetched by `tools/spec_examples.py fetch`.

**Spike A, print back (project after embed equals the input, byte for byte), release build, 2026-12-05.**

| stack | spec | CommonMark | GFM | Pandoc |
|---|---|---|---|---|
| `omega` (`410947ca`, 13 patches) | CommonMark 652 | 1 fails | 1 fails | 0 |
| `omega` | GFM 672 | 1 fails | 1 fails | 0 |
| trial `omega-rebase-80c2e399` (`72809355`) | CommonMark 652 | 0 | 0 | 0 |
| trial | GFM 672 | 0 | 0 | 0 |

- No example panics, aborts or, in any flavor, is read with a locked part by `Session::open`, on either stack.
- The one failure is CommonMark example 143 (section "Fenced code blocks") and, the same input, GFM example 113: a tilde fence whose info string follows more than one space (the example has four) and carries extra words. Reduced by hand (observed): any fence, tilde or backtick, whose info string is preceded by two or more spaces or a tab (`~~~~` + two spaces + `ruby`) does not print back in all three flavors on `omega`; one space or none is fine. The Pandoc flavor passes the spec example only because the reduction's cause differs there (the example's `$%@#$` text is read differently); not looked at further. The trial parser prints back the reduction.
- inferred: this is a real gap in the fork that `md_parse_check.py` never found in 10,706 real documents (0 CommonMark failures) because real fences seldom have a space run before the info string. It is not covered by drafts 1 to 22; not yet checked against upstream's issue list.
- Trial measurement method: `git archive` of the branch (read only, no worktree, nothing moved in `../panache-omega`) into a scratch directory, a scratch jj workspace with `crates/omega-md/Cargo.toml` pointing at it, its own `target/`; the workspace and files are removed.
- The result agrees with the maintenance record (trial prints back everything generated in CommonMark and GFM), now on spec-authored inputs.

**Spike B, references against the spec's HTML (HTML compared after whitespace normalisation, extension on only for an example tagged with it, disabled examples skipped).**
- `cmark-gfm` 0.29.0.gfm.13 against the GFM 0.29 spec: 670 examples, 0 differ (670 byte-exact). Against the CommonMark 0.31.2 spec: 652 examples, 11 differ, 641 byte-exact: example 28 ("Entity and numeric character references") and examples 354, 389, 417, 425 to 427, 464 to 466, 468 ("Emphasis and strong emphasis"). inferred: those are the rules that changed between 0.29 and 0.31 (emphasis and entity handling), so cmark-gfm is a 0.29 reference and not a 0.31.2 one; not examined.
- `markdown-it-py`: not measured (module missing). The tool reports that and skips.

Spike C and the axis inventory: not started.

## Decisions
- decided (user, 2026-12-04): open this task with the axis inventory in scope, and with Ω's role as the union (Known Facts) as a constraint on how the spec is used.

## Open Fronts
- The licence question for committed examples. For Tim to decide (not decided here): whether any spec text may enter the repository, or the extractor keeps fetching it at run time. Today nothing is committed.
- Whether the spec examples join `scripts/check.sh` as a gate (they take under a second once built; the trial and the current fork differ on them, which also makes them evidence for the parked parser maintenance decision, `tasks/recurring/runs/261205-panache-fork-maintenance.md`).
- Whether a conformance knob belongs in a style selector or in the dialect definition.

## Next Actions
- Done 2026-12-05: Spike A (tool, counts, both stacks) and the cmark-gfm half of Spike B.
- proposed: file the fence info string gap (spaces or a tab before the info string, `omega` only; the trial parser fixes it) in `261013-panache-local-fixes` only if `omega` stays; if the trial lands it disappears.
- proposed: install `markdown-it-py` (`pip install markdown-it-py`) and rerun `tools/spec_examples.py html` to finish Spike B; then Spike C.
- proposed: because the spec examples are the first measurement where `omega` is behind the trial (1 print back failure in 1,324 inputs per flavor), cite them in the maintenance decision for Tim.
- Acceptance criteria refined: Spike A reports counts per spec and flavor and names failing examples by number and section (met); the tool runs from a fresh checkout after `fetch` and skips cleanly without the specs (met).
