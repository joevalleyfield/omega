# Panache fixes, as upstream PR drafts

Fixes for parser bugs in [Panache](https://github.com/jolars/panache) that Ω
hit while building `omega-md` on `panache-parser`. Each fix is shaped as an
upstream pull request: one behavior, test first, the full validation command
passing. Task: `tasks/open/261013-panache-local-fixes.md`.

**Status (observed 2026-11-28; PR and issue states read again, unchanged, on
2026-11-30):** upstream has merged the PRs for 01, 02, 03,
05, 06, 07 and 08 (#564, #565, #573, #566, #574, #567, #575, on 2026-10-14 and
10-15). No PR for 04 is among those; the maintainer's own `598fd82d`, "start
HTML blocks after list markers" (2026-10-15), appears to cover it (inferred from
its title and a golden case of the same name). The maintainer fixed #562 and
#563 his own way, so 09 and 10 weren't offered. 11 to 15 haven't been pushed or
filed. Ω carries them on `v3.20.0`, where `omega-md`'s tests for each still
fail without them. The user decides what goes upstream, and when.

**2026-12-06 (landed; `tasks/recurring/runs/261205-panache-fork-maintenance.md`):** Ω's `omega` is upstream `80c2e399` (the two-phase block parser, `b484c5b9`) plus one commit, draft 22 as `72809355`. Drafts 11 to 21 are **dropped, not offered**: upstream's parser alone reads every input of their tests, so no fork commit carries them (their folders, `pr.md` texts and saved patches stay as a record; the patches apply to `ce64d4e0` and no longer to upstream `main`). The old tip is `omega-pre-80c2e399` (`410947ca`). The one saved patch that is current is draft 22's, regenerated against `80c2e399`. PR and issue states, read with `gh` on 2026-12-05: #564 to #567 and #573 to #575 merged; none of ours is open; the only open upstream PR is the release PR #648. Where a draft's notes below say it is "landed on `omega`", that was true of the stack before this date.

**2026-12-08 (`tasks/recurring/runs/261208-panache-fork-maintenance.md`):** Ω's `omega` is upstream `ac0bd340` plus drafts 22 (`13e3c8cf`) and 23 (`af15a5fb`), both still needed there. Their saved patches were regenerated, and each applies alone to `ac0bd340`. The hashes and bases in the notes on 22 and 23 below are those of the dates they were written. PR states, read with `gh`: as on 2026-12-05, with the release PR #648 still the only open upstream PR.

**2026-12-08, later (`tasks/open/261205-rst-view-silent-meaning-changes.md`):** three drafts added and carried on `omega`, none offered upstream: 24 (`e7d2ae66`, GFM bare URL before a quote or backslash), 25 (`97ddde96`, GFM bare URL after an open `[`; needs 24) and 26 (`301f02d1`, escaped `>` in a Pandoc angle destination). **27** (`7ae17061`, the same day; needs 24 and 25; justification: R) links only the bare schemes `cmark-gfm` links, by the user's decision; it narrows a choice upstream made on purpose.

**2026-12-09 (`tasks/recurring/runs/261209-panache-fork-maintenance.md`):** Ω's `omega` is upstream `8dd5c511` (`panache-parser` 0.37.1) plus drafts 22 to 27, all still needed there (with upstream's parser alone, 4 unit tests and 5 golden cases of theirs fail). Their saved patches were regenerated: 22 and 23 each apply alone to `8dd5c511`; 24, 25, 26 and 27 apply in that order (the golden case list in `golden_parser_cases.rs` makes each depend on its predecessors' context). PR states: none of ours is open or new; read with `gh`, all seven earlier ones are merged.

**2026-12-11 (`tasks/recurring/runs/261211-panache-fork-maintenance.md`):** `omega` is upstream `b4b86f13` plus drafts 22 to 27 (one upstream commit on, a lock file only); the six remain needed. The saved patches were regenerated against it (only their commit hashes and index lines changed).

**2026-12-13 (`tasks/recurring/runs/261213-panache-fork-maintenance.md`):** `omega` is upstream `e65ecf1c` plus drafts 22 to 27 (one upstream commit on, lock files only); the six remain needed. The saved patches were regenerated against it (only their commit hashes and index lines changed).

**2026-12-14 (`tasks/recurring/runs/261214-panache-fork-maintenance.md`):** `omega` is upstream `08a6c18c` (`panache-parser` 0.38.0; only its version and changelog changed in the parser crate) plus drafts 22 to 27; the six remain needed. The saved patches were regenerated against it (only hashes and index lines changed). PR states: none of ours is open; the seven earlier ones are merged.

**2026-12-16 (`tasks/recurring/runs/261216-panache-fork-maintenance.md`):** `omega` is upstream `c52d4820` (`panache-parser` 0.38.0; in the parser crate only a development dependency's pin changed) plus drafts 22 to 27; the six remain needed. The saved patches were regenerated against it (only commit hashes changed). PR states: none of ours is open; the seven earlier ones are merged.

**2026-12-18 (`tasks/recurring/runs/261218-panache-fork-maintenance.md`):** `omega` is upstream `ea92742f` (three commits on: `salsa` and npm lock files; nothing in the parser crate) plus drafts 22 to 27; the six remain needed. The saved patches were regenerated against it (only commit hashes changed). PR states: none of ours is open; the seven earlier ones are merged.

**2026-12-19 (`tasks/recurring/runs/261219-panache-fork-maintenance.md`):** `omega` is upstream `bb538f5d` (three commits on: a language-server fix, `smallvec` in the lock file and an npm bump; nothing in the parser crate) plus drafts 22 to 27; the six remain needed. The saved patches were regenerated against it (only commit hashes changed). PR states: none of ours is open; the seven earlier ones are merged.

**2026-12-22 (`tasks/recurring/runs/261222-panache-fork-maintenance.md`):** `omega` is upstream `f9ee0432` (`panache-parser` 0.38.1; only its version and changelog changed in the parser crate) plus drafts 22 to 27; the six remain needed. The saved patches were updated (only commit hashes changed). PR states: none of ours is open; the seven earlier ones are merged.

**2026-12-23 (`tasks/recurring/runs/261223-panache-fork-maintenance.md`):** `omega` is upstream `e3e9e869` (two commits on: npm bumps and `uuid` in the lock file; nothing under `crates/`) plus drafts 22 to 27; the six remain needed. The saved patches were regenerated against it (only commit hashes changed). PR states: none of ours is open; the seven earlier ones are merged.

**2026-12-25 (`tasks/recurring/runs/261225-panache-fork-maintenance.md`):** `omega` is upstream `d6e8eae2` (two commits on: npm bumps; nothing under `crates/`) plus drafts 22 to 27; the six remain needed. The saved patches were regenerated against it (only commit hashes changed). PR states: none of ours is open; the seven earlier ones are merged.

**2026-12-27 (`tasks/recurring/runs/261227-panache-fork-maintenance.md`):** `omega` is upstream `3617dd9d` (four commits on: a Renovate setting, npm bumps and a documentation note; nothing under `crates/`) plus drafts 22 to 27; the six remain needed. The saved patches were regenerated against it (only commit hashes changed). PR states: none of ours is open; the seven earlier ones are merged.

Earlier status: the branches were published on the public fork,
[`joevalleyfield/panache`](https://github.com/joevalleyfield/panache).
Issues and PRs follow the plan the user approved: issues first for the larger
changes, PRs for the small ones.

## The drafts

All are based on upstream `main` at `87212acd` (v3.16.0), except 04.
09 and 10 fix the two bugs found along the way (issues #562, #563).

| # | Branch in the fork | Fixes | Justification | Depends on | Upstream |
|---|---|---|---|---|---|
| 01 | `fix/email-autolink-single-char-label` | panic on `<a@b.co>` (a one-character domain label) | L, R |  | [merged #564](https://github.com/jolars/panache/pull/564) |
| 02 | `fix/backslash-hard-break-before-crlf` | backslash hard break before CRLF read as text; formatter not idempotent on CRLF | R, F |  | [merged #565](https://github.com/jolars/panache/pull/565) |
| 03 | `fix/html-block-ends-with-list-item` | an HTML block in a list item runs past the item | R, S |  | [merged #573](https://github.com/jolars/panache/pull/573) (#559) |
| 04 | `fix/html-block-on-list-marker-line` | HTML on a list marker's line is always inline | R, S | 03 | appears fixed upstream by `598fd82d` |
| 05 | `fix/html-block-in-nested-list-item` | an HTML block two list levels deep isn't detected | R |  | [merged #566](https://github.com/jolars/panache/pull/566) |
| 06 | `fix/marker-only-item-keeps-blocks` | a blank-start item ends at a blank line after a non-paragraph block | R, S |  | [merged #574](https://github.com/jolars/panache/pull/574) (#560) |
| 07 | `fix/commonmark-deep-ordered-list-nesting` | a deep ordered marker at the content column becomes a sibling | R, S |  | [merged #567](https://github.com/jolars/panache/pull/567) |
| 08 | `fix/commonmark-lazy-line-needs-paragraph` | lazy continuation without a paragraph; setext byte reordering | S, R, L |  | [merged #575](https://github.com/jolars/panache/pull/575) (#561) |
| 09 | `fix/blockquote-after-list` | a blockquote after a list lands inside the list | R |  | superseded: upstream fixed #562 itself (`0b852ef7`) |
| 10 | `fix/ordered-list-interrupt-start-in-list-item` | inside an item, a non-`1` or empty list interrupts a paragraph | S, R |  | superseded: upstream fixed #563 itself (`2592b04f`) |
| 11 | none yet (suggested: `fix/fenced-code-in-quote-prefix-repeated`) | a fence quoted in a list item, or on a quoted list marker's line, repeats prefix bytes (lossless parsing broken) | L, R |  | not pushed or filed (drafted 2026-11-26) |
| 12 | none yet (suggested: `fix/multiline-setext-in-list-item`) | a setext heading of two or more lines in a list item panics a debug build and reorders bytes | L, R |  | not pushed or filed (drafted 2026-11-26) |
| 13 | none yet (suggested: `fix/list-item-ends-lazy-quote-paragraph`) | a list item after a quote is read as the quoted paragraph's lazy continuation (lossless, misread) | L, R |  | not pushed or filed; not ported to `main` (drafted 2026-11-27) |
| 14 | none yet (suggested: `fix/unclosed-fence-ends-with-list-item`) | an unclosed fence in a list item runs on past the item (lossless, misread) | L, R |  | not pushed or filed; not ported to `main` (drafted 2026-11-28) |

**Justification** says why we call the behavior a bug, because the claims differ
in strength (decided, user, 2026-12-04: label every fork commit with the
provenance of its justification). Strongest first:
- **L**, Ω's law: the tree doesn't print back byte for byte, or the parser
  panics. A fault for Ω whatever any spec says.
- **S**, spec: a spec rule is cited (CommonMark, or the GFM spec 0.29). The
  rule is quoted in the draft.
- **R**, references: cmark-gfm and markdown-it-py (for Pandoc, `pandoc`) agree
  with each other and not with Panache. Evidence of the specs' reading, not the
  maintainer's intent.
- **F**, the formatter's own invariant (idempotence), which upstream's tests
  already assume.

Draft 15 has no section below: its label is **R, L**.

Not yet verified (observed 2026-12-04): the labels for 01 to 21 were read from
the drafts' summaries, not checked against the spec text, so an **S** is only
where the draft cites a section, and some **R**-only drafts may have a spec
rule behind them. A new draft names its label or labels in a "Justification"
paragraph, with the spec text quoted for **S**.

The maintainer's intent is a separate question. Passively (decided, user,
2026-12-04): read the maintainer's utterances (issues, PR comments, commit
messages, docs) for consistency and for a change in posture. Actively,
later and only where the case matters most: ask politely what the rubric or
intention is. Nothing has been asked yet.

Each folder has:
- `pr.md`, the PR body: summary, demo, tests, notes, and the PR template's
  checklist;
- `demo.md` (and for 08, `demo-setext.md`), the demo's input;
- `*.patch`, the branch's commits (`git format-patch`; 04's are relative to
  03).

Authorship follows Panache's own history (four commits authored
`Claude <noreply@anthropic.com>` and merged in July 2026): each commit is
authored by `Claude <noreply@anthropic.com>` with a
`Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` trailer. The person
posting is the committer.

Notes in a draft refer to other drafts by number. Replace those with PR
numbers when posting.

### Interactions

All ten stack cleanly on the `omega` branch of `../panache-omega` (Ω's own
fork of the public fork), which `omega-md` builds on. Stacking needed two snapshot updates, both reviewed, and one hand merge
(10 and 08 add the same `ListItemBuffer::has_open_paragraph` helper; a
second merge drops the duplicate):
- 04 with 05: `list_item_html_div_tab_indent_commonmark`. Both fixes agree
  on the result: the whole item is one HTML block.
- 06 with 08: `empty_list_marker_blank_then_block_commonmark`. The fenced
  code's content becomes `code` instead of ` code`.

**11** (2026-11-26) is two commits, based on upstream `main` at `70aa767c`
(v3.20.0); its folder is `11-fenced-code-in-quote-prefix-repeated/`. Ω builds
on the same two changes on `v3.18.0`, in `../panache-omega`'s `omega` branch
(`main` has since changed the opener's signature, so these patches don't apply
there). No branch is on the public fork and no issue covers it. Task:
`tasks/closed/261126-fence-in-quoted-list-item.md`. It's authored like the
others, with a `Co-Authored-By: Claude Sonnet 5.5` trailer.

**12** (2026-11-26) is one commit, based on upstream `main` at `70aa767c`;
its folder is `12-multiline-setext-in-list-item/`. Ω builds on the same change
on `v3.18.0`, after 11, in `../panache-omega`'s `omega` branch (the tip before
it is `omega-pre-setext-fold`). Its `demo.md` panics an unpatched debug build.
Task: `tasks/open/261126-lossy-markdown-parses.md`.

**13** (2026-11-27) is one commit. Its folder, `13-list-item-ends-lazy-quote-paragraph/`, holds the patch as committed on Ω's `omega` branch (on `v3.18.0` after 11 and 12; the tip before it is `omega-pre-quote-list`). It hasn't been ported to upstream `main`, and whether `main` has the bug wasn't checked. It's authored like the others, with a `Co-Authored-By: Claude Sonnet 5.5` trailer. Task: `tasks/open/261126-lossy-markdown-parses.md`.

**14** (2026-11-28) is one commit. Its folder, `14-unclosed-fence-ends-with-list-item/`, holds the patch as committed on Ω's `omega` branch (on `v3.18.0` after 11 to 13; the tip before it is `omega-pre-list-fence`). It hasn't been ported to upstream `main`, and whether `main` has the bug wasn't checked. It hands following lines to code with older defects that the runaway code block used to hide (its `pr.md`, "What this exposes"), which matters for when to offer it. It's authored like the others, with a `Co-Authored-By: Claude Sonnet 5.5` trailer. Task: `tasks/open/261126-lossy-markdown-parses.md`.

**16** and **17** (2026-11-28; justification: 16 L, 17 L, R) landed on Ω's `omega` branch by the user's decision on 2026-11-29. Each is one commit on top of the `v3.20.0` stack (the tip before them is `omega-pre-marker-code`): `16-quote-marker-before-buffered-break/` holds `a90a7247`, and `17-indented-code-on-marker-line/` holds `8e291dcc`, which sits on 16. Both are on the public fork's `omega` branch; neither is offered upstream, filed or tried on upstream `main`. 17 adds failures on generated inputs, and the user decided to use it regardless (`tasks/open/261126-lossy-markdown-parses.md`, Decisions). Neither has a `demo.md`: its input would join the Markdown that Ω's round-trip checks read, and draft 16's doesn't print back on the parser Ω builds on.

**18** (2026-12-01; justification: L) is one commit, `64f9c376`, on top of 17 on the local branch `omega-rebase-248a132d`; its folder is `18-tab-before-quote-marker-in-list-item/`. It keeps a tab that precedes a quote marker at a list item's content column, which the tree used to write back as four spaces. That fault is older than upstream `248a132d`, whose Pandoc change sends one more document shape down the same path (the 27 inputs that stopped printing back in the 2026-11-30 trial). Not on `omega`, not on the public fork, not offered upstream or tried on `main` alone. Task: `tasks/open/261013-panache-local-fixes.md`.

**19** (2026-12-02; justification: R) is one commit, `c3c0ec32`, on top of 18 on `omega`; its folder is `19-html-block-in-indented-quote/`. It keeps a CommonMark HTML block whole inside a quote whose list indent is four columns or more (a `10.` item, or two lists deep), where the parser ended the block after its first line. Landed on `omega` under the user's 2026-12-02 decision to go forward; not pushed, not offered upstream or tried on `main` alone. Task: `tasks/closed/261130-carried-text-in-containers.md`.

**20** (2026-12-02; justification: L, R) is one commit, `4d46884b`, on top of 19 on `omega`; its folder is `20-quote-on-nested-marker-line/`. It keeps the text of a block quote that opens on the marker line of a list inside a list item (`- - > q`), where the tree stopped after the quote marker and no longer printed back. Landed on `omega`; not pushed, not offered upstream or tried on `main` alone. Task: `tasks/open/261126-lossy-markdown-parses.md`.

**21** (2026-12-03; justification: L, R) is one commit, `54ae68c9`, on top of 20 on `omega`; its folder is `21-list-in-quote-on-marker-line/`. It keeps the text of a list that opens inside a block quote on the marker line of a list item (`- > - > q`, `- > 1. > q`), where the tree stopped after the inner quote marker and no longer printed back; the strip of the marker line now reads every list marker on it as emitted, through a new flag set only for that dispatch. Landed on `omega`; not pushed, not offered upstream or tried on `main` alone. Task: `tasks/open/261126-lossy-markdown-parses.md`.

**22** (2026-12-04; justification: S, R) is one commit, `410947ca`, on top of 21 on `omega`; its folder is `22-gfm-table-rows-without-a-pipe/`. It continues a GFM pipe table over a line without a pipe (a row of one cell, as cmark-gfm and markdown-it-py read it) unless the line starts another block, leaves its container or lacks a quote's marker. Landed on `omega`; not pushed, not offered upstream or tried on `main` alone. Task: `tasks/open/261126-lossy-markdown-parses.md`.

**23** (2026-12-07; justification: R) is one commit, `aa6c0807`, on top of `72809355` on `omega`; its folder is `23-pandoc-indented-atx-heading/`. In the Pandoc dialect a `#` line indented past its container's content column is paragraph text, as `pandoc` reads it, where the parser read a heading. Its patch applies to upstream `80c2e399` alone. Landed on `omega`; not pushed, not offered upstream. Task: `tasks/open/261126-lossy-markdown-parses.md`.

**Saved patches, regenerated 2026-11-30.** The `*.patch` files in folders 11
to 17 are now `git format-patch` output of the eight commits as rebased onto
upstream `248a132d`, on the local branch `omega-rebase-248a132d`. They are one
stack: apply them in folder order (`git am --keep-cr
docs/upstream/panache/1[1-7]-*/*.patch`), since each is relative to those before
it. observed: on a fresh checkout of `248a132d` that reproduces the branch's
tree. None has been tried alone on upstream `main`. The branch is parked, so the
`omega` branch, here and on the public fork, still holds the `v3.20.0` commits
(`tasks/recurring/runs/261130-panache-fork-maintenance.md`). Where the notes
above describe an earlier patch file (its base, or that it wasn't ported), the
file has since been replaced. The `pr.md` texts weren't revised.

**On `v3.20.0`** (2026-11-28): the commits behind 11 to 15 were rebased onto
`70aa767c`, and Ω's `omega` branch, also pushed to the public fork on 2026-11-28, now holds them there (hashes in
[docs/dependencies.md](../../dependencies.md)).

## Reproducing a demo

```bash
python3 tools/panache_demo.py --before UPSTREAM_PANACHE --after PATCHED_PANACHE docs/upstream/panache/04-html-block-on-list-marker-line/demo.md
```

Here `UPSTREAM_PANACHE` is a `panache` binary built from upstream `main`, and
`PATCHED_PANACHE` one built from the branch. The tool prints the demo section
of `pr.md`: CST nodes before and after (`--tokens` keeps tokens), and
markdown-it-py's CommonMark reading as the reference.

To apply a patch to a checkout of upstream `main`:

```bash
git am --keep-cr docs/upstream/panache/01-email-autolink-single-char-label/*.patch
```

`--keep-cr` matters for 02, whose CRLF fixtures otherwise lose their CRs. With
it, each series reproduces its branch's tree exactly (checked 2026-10-13).

## Fixed after filing

The two bugs found along the way, fixed after their issues were filed. Both
branches are on the public fork, but no issue links to them yet; we're
waiting for upstream to respond first.
