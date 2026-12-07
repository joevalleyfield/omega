Filed as: 261204-spec-examples-as-oracle
FKA:
AKA: spec examples; examples to HTML; knob inventory from the specs

keywords: investigation, corpus, oracle, styles, markdown, spike

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261205-rst-view-silent-meaning-changes`, `261126-lossy-markdown-parses`, `261129-stage-1-styles`, `261013-panache-local-fixes`, `261108-harvest-conversation-examples`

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
4. **Spike D, cross-format.** Over every example, in each flavor, take Markdown -> Ω -> rST view -> Ω -> Markdown view and sort the result: panic or refusal, byte-exact, other bytes with the same meaning, another meaning. Reuse `Session::view` (the machinery of `omega view --as`), not a parallel path.
5. **Axis inventory.** For example pairs that differ only in spelling and share HTML, list the axes and compare with `omega spellings` and the README's spelling inventory.

## Models / Forecasts / Risks
- risk: licence. Committing the examples puts CC-BY-SA text in an MIT repository; fetch, don't commit, until decided.
- risk: the skeleton hides setext against ATX and loose against tight lists, so a skeleton match is weaker than a structural match.
- risk: Panache's flavors may not be meant to follow the GFM spec in places (maintainer intent is unknown; see `261013-panache-local-fixes`).

## Transformations
- 2026-12-05: `tools/spec_examples.py` (stdlib Python, tracked; the `cross` and `show` subcommands for Spike D use the `omega-cli` example `cross_probe`) fetches the two specs at pinned versions into git-ignored `third_party/specs/`, extracts the examples to git-ignored `harvest/spec-examples/`, runs Spike A through `omega-md`'s `parse_probe` example (the machinery of `md_parse_check.py`), and does the cmark-gfm half of Spike B. `scripts/check.sh` runs its `--self-test` (no spec text needed). No spec text is committed.

- 2026-12-06 (the landing of the parser trial, slice 1): `omega-md` gets a test-only way to fail on a marked input (cargo feature `test-failures`, `crates/omega-md/src/failures.rs`): a top-level block holding a mark (a substring of real Markdown) has two characters swapped at the mark, so it doesn't print back, or reading panics; `Panache::failing_on` and `panicking_on` in process, and `OMEGA_TEST_FAILURES` for the binaries (`omega`, `omega-block-view`), which the crates' tests and `scripts/check.sh` (the page test's build) turn on. The 43 tests that pinned parser failures now fail by a mark (`locked.rs`, `crlf.rs`, `cli.rs`, `wire.rs`, `locked_rst.rs`, `spellings.rs`, the page test). Three tests that recorded the old parser's particular damage (a Pandoc TeX block swallowing the rest, an HTML comment left open across a blank line, a fence ending with its damaged item) were removed: they described a reading no longer reproducible, and a mark can't stand for it. The canary (`crates/omega-md/tests/canary.rs`) is the one place that records real parser failures.

- 2026-12-06 (the gate): `tools/spec_examples.py gate` is a step of `scripts/check.sh`. It fetches what `third_party/specs/` lacks (three attempts per file, written aside and renamed), then runs both specs in the three flavors through `parse_probe` on the dev profile, with the judging shared with `run`. `scripts/check.sh --skip-spec-examples` skips it; the script's last line then says the gate was skipped, and any other argument is refused (exit 2). The report subcommands now also require the pinned SHA-256 of a cached file. Choices made while building (assistant, unreviewed):
  - **A locked part fails the gate**, as does a panic met only while a part was read apart. The probe's `lossless` field measures Panache's concrete tree; `Session::open` is the path that embeds into Ω, and it locks what it can't read faithfully, a failed print-back of its own among the causes. observed: with `omega-md`'s failure hook swapping two characters, `lossless` stays true and only the lock reports it. No example is locked today, so no list of known cases is needed.
  - The skip is a command-line argument and not an environment variable, so that it can't be inherited unnoticed and shows in whatever invokes the script.
  - The gate removes `OMEGA_TEST_FAILURES` from its environment. observed: `parse_probe` is an example of `omega-md`, examples are built with dev-dependencies, and the crate's dev-dependency on itself turns `test-failures` on, so the variable does change the probe's readings.
  - The number of examples per spec (652, 672) is pinned beside the SHA-256, so that an extractor that finds fewer fails instead of checking less.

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

**Spike D, Markdown -> rST view -> Markdown view (2026-12-05; `tools/spec_examples.py cross`, built on the new `omega-cli` example `cross_probe`, which opens each example as a `Session`, views it as rST, opens that, and views it as Markdown in the same flavor).** "Meaning" is `Tree::semantic`, the corpus test's measure in `crates/omega-cli/tests/cross.rs`. Observed. Stateless byte-exactness is not what L3 promises (README, "Reading L3": F's trivia stays in the referent), so it is reported as a measure and not as a failure; meaning is the law's content.

| spec (examples) | flavor | byte-exact | other bytes, same meaning | meaning changed | panic or refused |
|---|---|---|---|---|---|
| CommonMark (652) | commonmark | 199 | 401 | 52 | 0 |
| | gfm | 198 | 402 | 52 | 0 |
| | pandoc | 206 | 367 | 79 | 0 |
| GFM (672) | commonmark | 210 | 412 | 50 | 0 |
| | gfm | 215 | 407 | 50 | 0 |
| | pandoc | 223 | 372 | 77 | 0 |

- In 51 of the 52 (CommonMark spec, CommonMark flavor) the rST text itself already means something else; so the change is made by the view and not on the way back. No example panics, is refused or read with a locked part in this path.
- The failures by section (CommonMark spec, CommonMark flavor): thematic breaks 61; ATX headings 76; setext headings 81, 82, 95; fenced code blocks 121, 138, 142, 146; backslash escapes 13, 16, 17, 22, 24; entities 32, 34, 39; block quotes 239, 240; list items 283; code spans 330 to 338; links 482 to 567; images 593; hard line breaks 633 to 640. A second run, after the fix below, drops examples 461 and 463 (emphasis).
- Reduced by hand and filed in `261205-rst-view-silent-meaning-changes`: a code span that rST can't hold becomes text (`` `a\` ``); a code span of one backtick becomes a thematic break; a thematic break in a list item becomes a paragraph; an empty quote vanishes; `[a]()` loses its link; an empty list item turns the list into a paragraph; a multi-line setext title is joined. One small bug fixed this cycle: emphasis holding only emphasis (`*_a_*`) came back as strong.
- Read as an operator would: `[a](/u "t")` shows as `` `a </u>`__ `` and returns without its title, which rST users would find normal; `>` giving an empty rST file is not something a rST reader could tell was intentional.

**The gate, 2026-12-06** (`omega` `72809355`). Passing: 652 CommonMark and 672 GFM examples in three flavors all print back, with no panic and nothing locked. Shown to fail, in a scratch jj workspace without `third_party/specs/`:
- fetch refused (proxy pointed at a closed port): `scripts/check.sh` exits 1 at the gate, naming both URLs and `--skip-spec-examples`;
- a cached file with a line appended: reported `stale`, fetched again with network, a failure without it;
- planted in `omega_md::parse`: dropping bytes gives `does not print back`, a panic gives `panic or abort` with its place, `std::process::abort` gives `panic or abort (exit -6)`, each line naming spec, flavor, section and example numbers;
- `OMEGA_TEST_FAILURES='swap:ruby'` with the gate's removal of the variable disabled: `is read with a locked part` for CommonMark 142, 143 and GFM 112, 113 in every flavor;
- `scripts/check.sh --skip-spec-examples` prints `SKIPPED ... did NOT run` and fetches nothing.

observed: through this session's sandbox proxy 6 of 10 downloads were cut off (`IncompleteRead`), which is why the fetch retries; nothing is known about other networks, and a cached file is not fetched again. With a warm cache, after `cargo test` has built the examples, the gate takes about 0.3 s; `scripts/check.sh` exits 0 with it (98 s in all, 41 page tests).

Spike C and the axis inventory: not started.

## Decisions
- decided (user, 2026-12-04): open this task with the axis inventory in scope, and with Ω's role as the union (Known Facts) as a constraint on how the spec is used.
- decided (user, 2026-12-06): spec text is not committed. The extractor fetches lazily into `third_party/specs/` (git-ignored) and keeps a reasonable cache; the pin and SHA-256 stay the single source. Measured: the two specs are 422 KB (94 KB gzipped), so size was not the reason; one source of truth and no second copy to drift were. The licence note (CC-BY-SA 4.0 is ShareAlike and MIT is not a compatible licence, so any committed text would need its own attributed directory, kept as data and out of source files) stays for a later, smaller question.
- decided (user, 2026-12-06): the print-back run joins `scripts/check.sh` as a gate; the cross-format run stays a report until it has a known-mismatch list. The gate does not weaken silently: if the specs cannot be fetched, it fails, and the failure message names the option to pass to skip the run on purpose (the option's name is to be chosen when it is built). This holds in CI above all.
- decided (user, 2026-12-06): land the parked parser trial (`tasks/recurring/runs/261205-panache-fork-maintenance.md`); it also removes the one print-back failure found here (a fence with two or more spaces or a tab before its info string).

## Open Fronts
- Whether a conformance knob belongs in a style selector or in the dialect definition.

## Next Actions
- Done 2026-12-05: Spike A (tool, counts, both stacks), the cmark-gfm half of Spike B, and Spike D (counts, causes filed in `261205-rst-view-silent-meaning-changes`).
- proposed (superseded by the 2026-12-06 decision to land the trial): file the fence info string gap (spaces or a tab before the info string, `omega` only; the trial parser fixes it) in `261013-panache-local-fixes` only if `omega` stays; if the trial lands it disappears.
- proposed: install `markdown-it-py` (`pip install markdown-it-py`) and rerun `tools/spec_examples.py html` to finish Spike B; then Spike C.
- proposed: because the spec examples are the first measurement where `omega` is behind the trial (1 print back failure in 1,324 inputs per flavor), cite them in the maintenance decision for Tim.
- Acceptance criteria refined: Spike A reports counts per spec and flavor and names failing examples by number and section (met); the tool runs from a fresh checkout after `fetch` and skips cleanly without the specs (met).
- Done 2026-12-06: the parser trial landed (`omega` is `72809355`), with the rewrite of the tests that pin parser failures and the canary (`crates/omega-md/tests/canary.rs`); the spec examples now print back in every flavor (0 failures of 1,324 per flavor). The fence-info-string gap is gone with it.
- Done 2026-12-06: the gate from that day's decisions (fetch first, fail on a failed fetch, `--skip-spec-examples`) is in `scripts/check.sh`.
- Acceptance criteria for the gate (met, see Evidence): a failure to print back, a panic, an abort or a locked part in any flavor of either spec fails `scripts/check.sh`, naming spec, example, section and flavor; a checkout without the specs fetches them; a cached file with another SHA-256 is not used; a failed fetch fails and names the skip option; the skip says that nothing was checked; `--self-test` covers the cache, the judging and the skip without network.
- Remaining in this task: Spike C, the `markdown-it-py` half of Spike B, the axis inventory, and a known-mismatch list before the cross-format run can gate.
