# Parser fork maintenance, 2026-12-09

A scheduled maintenance cycle (the count was 4). Procedure:
`../templates/panache-fork-maintenance.md`. Task: `261013-panache-local-fixes`.
Everything below is observed unless labelled otherwise.

**Outcome: landed.** `omega` in `../panache-omega` moved from `7ae17061` to
`3eebbae4`: upstream `8dd5c511` plus our six commits. Not pushed.

## Sync

- Upstream `main` is `8dd5c511` (was `ac0bd340`), 38 commits on: parser fixes
  (Pandoc list item, definition list and footnote continuation boundaries,
  headed single-column multiline tables, MultiMarkdown title keys, carriage
  returns between quote markers, comments after bare list markers, lazy quoted
  definitions after HTML, VitePress rules after reference definitions, table
  caption attachment, Pandoc code fence boundaries), formatter and LSP changes,
  the 3.20.1 release and dependency bumps. `panache-parser` is now 0.37.1, so
  the pin moved from `=0.37.0`.
- Before the cycle `omega` was 6 ahead of and 0 behind `ac0bd340`; against the
  new tip, 6 ahead and 38 behind. It is now 6 ahead, 0 behind. `git ls-remote`
  shows the fork's `omega` at `7ae17061` and its `main` at `ac0bd340`.
- `../panache`'s local `main` fast-forwarded from `ac0bd340` to `8dd5c511`
  (its checked-out branch, `fix/commonmark-lazy-line-needs-paragraph`, was not
  changed).
- Our PRs, read with `gh pr list --author`: the seven we filed (#564 to #567,
  #573 to #575) are merged; none is open.

## What's still needed

All six. A throwaway worktree at upstream `8dd5c511` with only the six
commits' test files (unit tests in `blocks/tests/` and the golden cases and
snapshots) copied in: `cargo test -p panache-parser --no-fail-fast` gives 4
unit failures (`pandoc_atx_heading_cannot_be_indented`, the three
`gfm_...` table tests of draft 22) and 5 golden failures
(`atx_heading_indented_pandoc`, `gfm_bare_uri_schemes`,
`gfm_bare_uri_after_open_bracket`, `gfm_bare_uri_backslash_and_quotes`,
`link_angle_destination_escaped_close_pandoc`). Everything else passes.

## Trial

Branch `omega-rebase-8dd5c511`, in a worktree in the temporary directory. All
six commits applied without a conflict, messages unchanged. Read: no `@`
mentions, issue or PR references or links apart from `Co-Authored-By`
trailers and example addresses in the commit text of draft 25 and 27
(`http://x.test`, no real host). Test inputs are synthetic.

## Checks

- Fork: `cargo test --workspace` 8117 passed, 0 failed, 10 ignored;
  `cargo check --workspace`, `cargo clippy --workspace --all-targets
  --all-features -- -D warnings` and `cargo fmt -- --check` exit 0.
- Ω, `scripts/check.sh`, on the trial in a scratch workspace (`omega-md`'s
  path and pin changed there): 1079 passed, 0 failed, 4 ignored; clippy and fmt
  clean; identity 161/161 exact; the spec print-back gate (652 CommonMark and
  672 GFM examples, three flavors) passes; 41 page tests passed (run outside
  the sandbox). The trial branch and the landed `omega` are the same
  commits; the main checkout only changed the pin (`=0.37.1`) and built.

## Real documents

`md_parse_check.py run`, old (`7ae17061`) against new, release; and a
per-document comparison over the 13,974 distinct documents (release and
debug builds, outlines, locks, print-back, panics). `markdown_it` isn't
installed, so that reference was skipped.

- Not printing back or panicking, before and after: CommonMark 0, GFM 0,
  Pandoc 3 panics (the same 3 documents; the place moved from
  `inlines/core.rs:701` to `:702`). Per document, no print-back or panic
  status changed, in release or debug.
- Against the references: CommonMark structure differences from cmark-gfm 21
  to 18, GFM 22 to 19, Pandoc 15 to 15 (the three that moved were `codex/user`
  documents; they now differ only in lines, or agree). Per document: 3 outlines
  differ in CommonMark and 3 in GFM; none in Pandoc.

## Generated inputs

Throwaway scripts, not committed: every 1 to 3 line sequence of a pool of 62
lines (about 240,000), 300,000 random runs of 3 to 9 lines from it, and
400,000 random strings of inline punctuation (919,660 inputs, each flavor).

- **Nothing newly fails to print back or panics.** On both parsers: 0
  failures in CommonMark and GFM, 3 Pandoc panics (the real documents).
- Outlines differ: CommonMark 650, GFM 581, Pandoc 18,548 (mostly the Pandoc
  list-boundary and multiline-table work upstream did).
- Judged against the references over samples (2,500 for Pandoc, all for the
  other two):
  - CommonMark (650): 585 go from differing in structure to agreeing, 62 to
    differing only in lines, 3 from lines to agreeing; **none newly differs**.
  - GFM (581): 522 newly agree, 29 differ only in lines now, 23 are dialect
    cases before and after, 3 differ before and after, 1 reference error.
    None newly differs.
  - Pandoc (2,500): 1,906 went from a Pandoc-only construct to agreeing with
    `pandoc`, 127 from differing to agreeing, 342 remain dialect cases, 8
    differ before and after. **Not improvements:** 95 went from dialect to
    structure and 22 from structure to dialect, both of the same kind in the
    samples read: a `[^1]: n` footnote definition followed by `<div>` is now
    read as text then raw HTML where `pandoc` shows a div (the old reading was
    a footnote_definition, counted apart as a dialect kind and wrong in the
    same place), and `::: x` or `=== x` after `</div>` now reads as a fenced
    div or a line block where the old reading hid it in raw HTML (closer to
    `pandoc`, counted apart as dialect).

## Landed

- `omega` is `3eebbae4cc66cf12aa0a3037c11405b7faa21ea3`; the old tip is
  `omega-pre-8dd5c511` (`7ae17061`). Nothing newly failed, so no trade-off
  needs the user's decision.
- The saved patches of drafts 22 to 27 were regenerated. 22 and 23 each apply
  alone to `8dd5c511`; 24, 25, 26 and 27 apply in that order (verified with
  `git am`).
- The maintenance count is reset to 0.
- An untracked iCloud conflict copy of a snapshot
  (`golden_parser_cases__parser_cst_setext_multiline_in_list_item_commonmark 2.snap`)
  stays in `../panache-omega`; it is not ours to remove and was not in the way.

## For the PM

From `../panache-omega`, after review:

```bash
git push --force-with-lease=omega:7ae1706154b7e99f97d61b8b49b88792202770a0 fork omega
git push fork refs/remotes/upstream/main:refs/heads/main
```

The second is a fast-forward from `ac0bd340`. It starts upstream's workflows on
the fork; check the runs as the template says.
