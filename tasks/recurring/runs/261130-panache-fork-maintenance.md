# Parser fork maintenance, 2026-11-30

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: parked.** The rebase works and passes every check, but over
generated inputs 27 Pandoc inputs stop printing back, so `omega` didn't move.
Whether to land it waits on the user (Decision).

## Sync

- Upstream `main` is `248a132d` ("fix(parser): preserve Pandoc code spans in
  quoted lists"), one commit past `v3.20.0` (`70aa767c`). `panache-parser` is
  still 0.37.0. `omega` (`8e291dcc`) is 8 ahead and 1 behind.
- The local clone `../panache`'s `main` was fast-forwarded to `248a132d`
  without changing its checked out branch. The cycle's engineer didn't push.
  At the time of writing, the fork's `main` on GitHub was `70aa767c` and its
  `omega` was `8e291dcc`, the same as the local `omega`.
- After reviewing the engineer's result, the PM fast-forwarded the fork's
  `main` from `70aa767c` to `248a132d`, without force or tags. `omega` didn't
  move, so it wasn't pushed. `Lint` and `Build and Test` started on the fork and
  both passed; the publishing jobs were skipped. Afterwards the fork listed no
  release or pull request, its branches were `main`, `omega` and the 13 `fix/*`
  ones, no tag pointed at the new tip, and it had no tag that upstream lacks.
  Actions secrets weren't checked.
- Our PRs, read with `gh`: #564 to #567 and #573 to #575 are merged; issues
  #559 to #563 and #611 to #613 are closed. No open upstream PR or listed
  recent issue is about what our patches fix.
- A scheduled `Build and Test` run on the fork's `main` (2026-11-29)
  succeeded, as had the two runs after the 2026-11-28 push.
- Upstream's new commit touches only Pandoc behaviour. It fixes none of what we
  carry.

## What's still needed

All eight patches. With upstream's parser alone at `248a132d`, `omega-md`'s
tests give 118 passed, 16 failed, 1 ignored. Each patch's own golden fixture
gives a different tree from the patched parsers, in release and debug:

| Commit (old, on `v3.20.0`) | Draft | Upstream alone on the fixture |
|---|---|---|
| `af4cf02f` | 11 | doesn't print back |
| `78f22326` | 11 | doesn't print back |
| `beab8962` | 12 | doesn't print back; debug panics |
| `756179ff` | 13 | prints back, differs in structure from cmark-gfm and markdown-it; patched agrees |
| `418a80d5` | 14 | as above; patched matches their blocks (they disagree on lines) |
| `3a2ae217` | 15 | prints back, differs in structure; patched agrees |
| `a90a7247` | 16 | doesn't print back |
| `8e291dcc` | 17 | prints back, differs in structure; patched agrees |

## Trial rebase

Branch `omega-rebase-248a132d` in `../panache-omega`, tip `729abd7b`: the eight
commits in order, `a1c5ab6f`, `f15e8b65`, `3589188a`, `198aac0d`, `80566095`,
`e002bee3`, `82083dde`, `729abd7b`. One conflict, in
`parser/utils/list_item_buffer.rs`, at the setext commit. Upstream and that
commit had each split `to_paragraph_buffer`, with a flag of a different
meaning. The merged function takes both: `at_line_start` (ours; true only for
the paragraph after a blank marker line, a CommonMark path) and
`strip_quoted_indent` (upstream's; true only for Pandoc). `git range-diff`
shows no other change to our commits beyond that function's name and
arguments.

Noticed: `3a2ae217` (rebased `e002bee3`, draft 15) is authored by the user's
git identity, while the other seven are authored `Claude`, the convention the
user decided on 2026-10-13. It has the `Co-Authored-By` trailer. It was
already so when pushed. The rebase keeps authorship; nothing was changed.

## Checks on the trial

- Fork: `cargo test --workspace` 7214 passed, 0 failed, 10 ignored;
  `cargo check --workspace`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings` and
  `cargo fmt -- --check` clean. The three snapshots that differ from the old
  tip are the ones upstream's commit changed.
- Ω in a scratch workspace pointed at the trial: `scripts/check.sh` passed
  every step up to the page test, which couldn't start Chrome inside the
  command sandbox (995 tests passed, 0 failed, 4 ignored; identity round trip
  134/134; rST oracle self-test 0 failures). The page test alone, outside the
  sandbox: 41 passed.
- Ω as committed, building the unchanged `omega` (`8e291dcc`): the same
  steps pass, 995 tests (0 failed, 4 ignored), identity round trip 135/135
  (the extra file is this record) and, outside the sandbox, 41 page tests. The
  machine's pre-flight hook, which puts the build directory outside the
  sandbox, was skipped with `OMEGA_LOCAL_PRECHECK`, and the build went to a
  scratch directory.
- `md_parse_check.py --self-test` passed in release and debug.
  `markdown_it` is installed only for `/usr/bin/python3`, which ran the tool.

## Real documents

- `md_parse_check.py run`, old and new, release and debug, 9,889 distinct
  documents, sessions about Ω left out. All four report the same counts.
  Differing in structure: CommonMark 3, GFM 6, Pandoc 45. Not printing back:
  CommonMark 0, GFM 1, Pandoc 6, plus 1 Pandoc panic.
- Old and new probes on one snapshot of the same 9,889 documents: no probe
  result and no syntax tree differs, in any flavor, in release or debug.
- The Pandoc panic (`parser/inlines/core.rs:1561`) is on one document that
  upstream `v3.20.0` alone, `248a132d` alone, the old stack and the trial all
  panic on, in both builds. It opens locked. Inferred: the document is newer
  than the earlier runs, which recorded no panic. Not reduced.

## Generated inputs

A throwaway script with fixed seeds: 788,387 inputs, made of container
prefixes (quotes, list markers, indentation, tabs) and line bodies (backtick
and tilde fences and runs, headings, rules, HTML, divs, tables, definitions,
math). They are every two-line pairing, random inputs of three to eight lines,
inputs aimed at quoted lists with backtick runs, 29,974 CRLF copies and 14,996
without a final newline. Old stack against trial, three flavors, release and
debug, comparing whole syntax trees. These counts say nothing about how common
a shape is in real documents.

- CommonMark and GFM: **no tree differs** in either build.
- Pandoc: 13,066 trees differ, the same set in release and debug. Upstream's
  commit alone (`70aa767c` against `248a132d`) changes exactly that set.
  - **27 stop printing back.** For all 27 the trial's tree is the one upstream
    alone makes, and `v3.20.0` alone printed them back. No new panics.
  - 5 start printing back, and 2 stop panicking.
  - Of the changed inputs that print back on the trial (11,131), comparing
    Panache's Pandoc AST with `pandoc` 3.13, normalized as upstream's
    conformance harness does: 730 newly match, **54 newly differ**, 4,538 match
    before and after, and 5,809 match neither before nor after. 51 of the 54
    have upstream's own tree. In the other 3, upstream alone doesn't print
    back; our patches make them print back, with a reading that differs from
    `pandoc` where the old one matched. A projector gap would count as a
    difference.
- Interaction with our patches: in CommonMark and GFM they change the same
  inputs before and after the sync. In Pandoc, 10 inputs that upstream alone
  stops printing back still print back with the stack (these include the 3
  above), and 2 that needed our patches now print back upstream alone.

The new print-back failures reduce to 14 shapes. The commonest (8 of 27) is,
as a JSON string, `">- ```\n```\n\t>"`. For those 13 bytes the trial prints 16:
the last line's tab comes out as four spaces ahead of the `>`. The old tree
printed it back (as a paragraph, which `pandoc` doesn't agree with either).
Through `parse_probe` the trial opens it as one lock over the whole document,
`lock-print-back`. The causes weren't traced in the parser.

What the commit is for does work: on upstream's new conformance case
(`0618-block-bare-backtick-closes-inline`) the old parser's AST differs from
the installed `pandoc` and the trial's matches.

## Landing

Parked, under the template's rule (step 5) that newly failing inputs make this
the user's trade-off. `omega` and Ω's pin are unchanged, so no `omega-pre-…`
branch was made. The trial branch is local and kept; it isn't for pushing.

## Decision for the user

Whether to land `omega-rebase-248a132d`.

- Land: Pandoc gets upstream's fix (730 generated readings newly match
  `pandoc`), and the fork is level with upstream. Cost: 27 generated Pandoc
  inputs lock instead of opening, and 54 are newly misread.
- Stay on the `v3.20.0` stack until upstream moves again: no real document in
  the measurement reads differently either way. The fork stays one commit
  behind.
- Fix the regression locally, or report it upstream: neither was started, and
  anything sent upstream needs the user's request.

**proposed** (an idea of the engineer's): stay parked until the next
maintenance cycle, because the commit changes none of the 9,889 real
documents while its new failure locks a whole document.

If it lands: mark `omega-pre-248a132d` at `8e291dcc`, move `omega` to
`729abd7b`, record the hashes in `docs/dependencies.md` (the pin's version
doesn't change), run `scripts/check.sh`, and push with
`--force-with-lease=omega:8e291dcc053c61e097c2b59c4ff6e58f0ebb7d04`.

## Records and housekeeping

- The saved patches for drafts 11 to 17 were regenerated with
  `git format-patch` from the trial commits, which sit on upstream
  `248a132d`. Applied in order with `git am --keep-cr` to a fresh checkout of
  that commit, they reproduce the trial's tree (`471a4d5b`). The branch
  `omega` still holds the `v3.20.0` commits. This covers the regeneration the
  2026-11-28 run skipped for 13 to 15.
- `../panache-omega` had four untracked `name 2.ext` files. Three were
  confirmed copies (two identical to the tracked file, one a blob in history)
  and were moved to the cycle's scratch directory. One was left in place:
  `golden_parser_cases__parser_cst_setext_multiline_in_list_item_commonmark 2.snap`
  under `crates/panache-parser/tests/snapshots/`. It isn't in history. It
  differs from the tracked snapshot in five token kinds, `WHITESPACE` for
  `LINE_PREFIX`. Inferred: an earlier recording of the same snapshot. `.git`
  also holds `index 2` and `AUTO_MERGE 2`, left alone.
- Not verified: the block view page by hand; Ω's own output on the real
  documents beyond the probes and trees; writes through Ω on the new Pandoc
  shapes; the drafts one at a time on upstream `main` (only as a stack).
- Cadence count reset to 0: synced, and the decision to land is recorded as
  waiting on the user.
- 2026-12-01 (user): the rebase isn't landed now; the next maintenance cycle
  rebases onto current upstream again.
