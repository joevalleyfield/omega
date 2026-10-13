Filed as: 261013-panache-local-fixes
FKA:
AKA: panache fork; upstream-ready fixes; PR drafts for panache-parser
Legacy index:

keywords: implementation, dependency, upstream, markdown, conformance

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261012-cross-format-projection`, `261011-evaluate-panache-markdown-front-end`

# Fix Panache locally, one upstream-ready PR per bug

Stop building on Panache's known parser bugs. Fix each one in a local fork, as a branch shaped like an upstream PR: one behavior, a failing fixture first, the fix, and a tiny demo for the PR description. Then have `omega-md` build on the fixed parser and retire the matching workarounds.

## Current Reality
- observed: `omega-md` depends on `panache-parser =0.32.0` (Panache v3.15.0). Upstream main is v3.16.0 (`87212acd`, `panache-parser` 0.33.0).
- observed (2026-10-13, probe against upstream main): all seven known deviations still reproduce:
  1. a backslash hard break before CRLF parses as text (`a\\\r\nb`);
  2. CommonMark and GFM: a setext underline in a list item that starts with a lazy line reorders bytes (`*\n]\n -\n`); a debug build panics on its own `debug_assert!`;
  3. CommonMark and GFM: an email autolink with a one-character local part panics (`<a@b.co>`);
  4. an HTML block on a list marker's line is read as inline HTML (`- <!-- c -->`);
  5. an HTML block in a list item nested two levels deep is read as inline HTML;
  6. a list item that starts blank, then an HTML block, loses the blocks after it;
  7. three levels deep, a list at an item's content column after the item's second block becomes the item's sibling.
- observed: Panache passes 652/652 CommonMark spec examples, so none of these is a spec example. Each one is a case the spec's examples don't reach.
- observed: no upstream issue covers any of them (searched 2026-10-13).
- observed: Panache's conventions (its `AGENTS.md`, `CONTRIBUTING.md`): one behavior per PR, test first; parser behavior changes need focused golden parser fixtures (`crates/panache-parser/tests/fixtures/cases/`, insta CST snapshots); conformance allowlists are regression guards, not specs; Conventional Commits; linear history on `main`.
- decided (user, standing): the user triages and posts upstream. Nothing here is posted, pushed or filed upstream by the assistant.

## Desired Reality
- One local branch per bug, based on upstream `main`, each passing Panache's full validation command and containing:
  - a golden parser fixture (and snapshot) for the uncovered case, failing before the fix;
  - the fix, minimal and in the style of the surrounding code;
  - format/losslessness assertions where the bug was a panic or byte reordering.
- A PR draft per branch, kept in this repo: summary, a tiny demo (input; Panache's CST before and after; a CommonMark reference renderer's reading), tests added, and the validation run.
- `omega-md` builds on the fixed parser; each deviation test flips to a regression test and its workaround in `omega-md` is removed or noted as kept for a reason.

## Known Facts / Assumptions / Unknowns
- decided (AGENTS.md "depend, then fork, then write"): moving from depend to fork. Reason: the bugs are in Panache's block and inline parsers and the projector and decoder in `omega-md` carry workarounds for each one; fixing them at the source is cheaper than carrying the workarounds, and upstream benefits. `docs/dependencies.md` already expected a fork.
- inferred: the reference for "correct" is CommonMark 0.31.2 as read by markdown-it-py (already used to confirm each deviation) and, where available, commonmark.js.
- unknown: whether some fixes interact (4, 5 and 6 are all HTML blocks in list items; 7 is list nesting). They may share a cause.

## Models / Forecasts / Risks
- **an idea of mine: the fork lives in a sibling clone, `~/Documents/Projects/panache`, with one `fix/*` branch per bug and an `omega` branch stacking them.** Reason: `third_party/` is a re-fetchable, git-ignored reading copy, and its fetch script could clobber local commits.
- **an idea of mine: export each branch with `git format-patch` into `docs/upstream/panache/` beside its PR draft.** Reason: the fork's commits are local-only, so this repo is where they're durable and reviewable.
- risk: rebasing onto a moving upstream `main`. Mitigation: small branches, one behavior each.
- risk: a local path dependency (`[patch.crates-io]`) makes `omega` build only where the fork is checked out. Accepted for now and recorded in `docs/dependencies.md` when it lands.

## Plan
1. Sibling clone at upstream `main`; confirm its validation command passes as-is.
2. For each bug, simplest first (3, 1, 4, 5, 6, 7, 2): fixture → red → fix → green → full validation → demo and PR draft → patch export.
3. Stack the branches into `omega`; point `omega-md` at it; flip the deviation tests; retire workarounds; `scripts/check.sh`.

## Progress
- 2026-10-13: task opened; sibling clone made; all seven reproduce on upstream main.

## Acceptance Evidence
