# Parser fork maintenance, 2026-12-08

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed.** `omega` in `../panache-omega` moved from `aa6c0807` to
`af15a5fb`: upstream `ac0bd340` plus our two commits. Not pushed.

## Sync

- Upstream `main` is `ac0bd340` (was `80c2e399`), 55 commits on: parser fixes
  (caret-prefixed CommonMark references, reference images in links, Pandoc
  Setext, line blocks, empty alphabetic items, indented code, GFM display math
  in containers, heading attributes and titles, incremental reparsing), many
  formatter fixes, and CI and dependency changes. `panache-parser` is still
  0.37.0, so the pin is unchanged. Upstream split its minimum Rust version
  (1.95 for `panache`, 1.89 for the libraries); Ω's pinned toolchain is newer.
- Before the cycle `omega` was 2 ahead of and 0 behind `80c2e399`, and 2 ahead
  and 55 behind the new tip. It is now 2 ahead, 0 behind. `git ls-remote` shows
  the fork's `omega` at `aa6c0807` and its `main` at `80c2e399`.
- `../panache`'s local `main` fast-forwarded from `31973af7` to `ac0bd340`
  (its checked-out branch was not changed).
- Our PRs, read with `gh`: #564 to #567 and #573 to #575 are merged; none of
  ours is open. The only open upstream PR is the release PR #648. No release
  since `v3.20.0`.

## What's still needed

Both patches. With upstream's `ac0bd340` alone:
- the fork's tests for them, applied to upstream: draft 22's table tests, 3
  fail (`gfm_body_row_without_a_pipe_continues_the_table`,
  `gfm_setext_text_after_a_table_is_a_row_and_the_rule_a_break`,
  `gfm_pipeless_line_without_the_quote_marker_is_not_a_row`); draft 23's unit
  test `pandoc_atx_heading_cannot_be_indented` and golden case
  `atx_heading_indented_pandoc` fail. Everything else in `panache-parser`
  passes.
- Ω's tests (a scratch workspace with `omega-md` pointed at upstream): 1052
  passed, 3 failed, 4 ignored. `a_gfm_table_takes_in_lines_without_a_pipe`
  (draft 22), `an_indented_hash_line_is_not_a_pandoc_heading` and
  `deleting_a_pandoc_section_takes_its_indented_hash_line` (draft 23).

Upstream's formatter commits about indented `#` text do not change the
parser's reading.

## Trial

Branch `omega-rebase-ac0bd340`, in a worktree in the temporary directory.
`13e3c8cf` (draft 22) applied unchanged; `af15a5fb` (draft 23) had one
conflict, two insertions at the same place in the golden case list, and kept
both. Messages are unchanged and were read: no `@` mentions, issue or PR
references or links apart from the `Co-Authored-By` trailer. Test inputs are
synthetic.

## Checks

- Fork: `cargo test --workspace` 8049 passed, 0 failed, 10 ignored;
  `cargo check --workspace`, `cargo clippy --workspace --all-targets
  --all-features -- -D warnings` and `cargo fmt -- --check` exit 0.
- Ω, `scripts/check.sh`, on the trial in a scratch workspace and again in the
  main checkout on the landed branch: 1055 passed, 0 failed, 4 ignored;
  clippy and fmt clean; identity 153/153; the spec print-back gate (652
  CommonMark and 672 GFM examples, three flavors) passes. The page test cannot
  start Chrome inside the sandbox; run outside it, 41 passed. `roundtrip
  panache:{commonmark,gfm,pandoc}` 135/135 exact each (18 skipped).
- A scratch `CARGO_HOME` and target directories were used.

## Real documents

`md_parse_check.py run`, old (`aa6c0807`) against new, 12,776 distinct
documents, release and debug (the two builds give the same summaries).
`markdown_it` isn't installed, so that reference was skipped.

- Not printing back or panicking, before and after: CommonMark 0, GFM 0,
  Pandoc 3 panics (`inlines/core.rs:701`).
- Against the references: CommonMark and GFM summaries unchanged (18 and 19
  structure differences from cmark-gfm). Pandoc structure differences from
  `pandoc` went from 18 to 15.
- Per document, release: no CommonMark or GFM syntax tree, outline or lock
  differs. Pandoc: 9 syntax trees and 3 outlines differ, the 3 going from
  differing from `pandoc` to agreeing.

## Generated inputs

Throwaway scripts, not committed: syntax trees of both parsers over every 1 to
3 line sequence from 63 lines (254,079), 600,000 random runs of 3 to 9 lines,
and 1,000,000 random strings of inline punctuation.

- **Nothing newly fails to print back or panics.** On both parsers: 1 Pandoc
  print-back failure in the random lines and 6 Pandoc panics in the inline
  strings.
- Syntax trees differ (CommonMark / GFM / Pandoc): 13,434 / 331 / 12,426 of
  the exhaustive set, 44,003 / 1,962 / 58,960 of the random lines, 1,110 / 0 /
  498 of the inline strings.
- Samples of the differing inputs judged against the references (short inputs
  are over-represented):
  - Pandoc, 3,998: 1,025 newly agree with `pandoc`, none newly differs.
  - GFM, 1,331: 521 go from differing in blocks to differing only in the lines
    cmark-gfm reports (`[x]: /u` then `---` is a paragraph, no longer a rule);
    none newly differs.
  - CommonMark, 4,000: 1,980 newly agree and 270 more now agree in blocks, but
    **1,562 agreed before and now differ**. In a wider sample of 21,878, all
    8,513 such cases get the same verdict that the old parser gave the same
    input with an ordinary label (`[z` for `[^`). Upstream's `8e27a863` makes
    `[^1]:` a reference definition label when footnotes are off, which is
    right for `[^1]: f`, and the label thereby meets two older faults of
    reference definitions, and cmark-gfm's habit of counting a definition's
    lines into the next paragraph (the "lines" cases).

Older faults that print back, seen here and not fixed (so not in the canary,
which holds print-back failures and panics):
- an unbalanced `)` is accepted as a definition's destination: `[x]:)` (now
  also `[^1]:)`) reads as a definition, where cmark-gfm shows the text;
- `[x]: /u` then a lone `-` reads as a list item, where cmark-gfm reads a
  paragraph.

An idea of mine (proposed): fix the destination's parenthesis balance as a
third fork commit in an ordinary cycle, since a definition the parser invents
hides text from a reader of Ω's views.

## Canary

The one print-back failure in the generated inputs reduces to `>a.`, `:::x`,
` <div>` (Pandoc; the tree drops the space before the tag). Upstream alone and
the old stack have it too, and Ω locks it. Added to
`crates/omega-md/tests/canary.rs`.

## Landed

- `omega` is `af15a5fb3d312cef100d40c5ea2d121aef1627d2`; the old tip is
  `omega-pre-ac0bd340` (`aa6c0807`). Under the user's 2026-12-02 decision, the
  moved CommonMark readings did not park it.
- The saved patches of drafts 22 and 23 were regenerated; each applies alone
  to `ac0bd340`.
- The maintenance count is reset to 0.
- An untracked iCloud conflict copy of a snapshot from a dropped patch stays
  in `../panache-omega`; `icloud-dedupe` found no identical copy to remove.

## For the PM

From `../panache-omega`, after review:

```bash
git push --force-with-lease=omega:aa6c0807dc80cf73fbb288c4c2347acf4a96d30f fork omega
git push fork refs/remotes/upstream/main:refs/heads/main
```

The second is a fast-forward from `80c2e399`. It starts upstream's workflows on
the fork; check the runs as the template says.
