# Dependency candidates

Everything Ω might build on, with pins, licenses, and status. Per AGENTS.md:
**depend, then fork, then write**. Record the reason when moving down that
list.

- **Source-level** candidates are fetched into the git-ignored `third_party/`
  by `scripts/fetch-third-party.sh` at the pins below. Keep the script and
  this table in sync.
- **Crate-level** candidates are listed only. They go into `Cargo.toml` when a
  spike or crate actually uses them.

Status values: `candidate`, `adopted`, `rejected` (with a reason),
`unavailable`.

Checked 2026-10-11 against crates.io, PyPI, and GitHub.

## Source-level (fetched into `third_party/`)

| Name | Role in Ω | Pin | License | Status | Builds here? |
|---|---|---|---|---|---|
| [panache](https://github.com/jolars/panache) | Markdown front end: lossless `rowan` CST (`panache-parser`), formatter as a possible canonical projector | reading copy: tag `v3.15.0`, `dbf4d6d6f3d0`; build: the local fork (below) | MIT | **adopted, forked** (`omega-md`, see below) | yes: `panache-parser` suite 3300 passed, 0 failed, 5 ignored (24 s) |
| [tree-sitter-markdown](https://github.com/tree-sitter-grammars/tree-sitter-markdown) | Markdown concrete syntax (crate `tree-sitter-md`), alternative to Panache | tag `v0.5.3`, `f969cd3ae3f9` | MIT | not chosen (Panache adopted) | yes: Rust binding smoke tests pass (the grammar's own corpus tests need the tree-sitter CLI) |
| [tree-sitter-rst](https://github.com/stsewd/tree-sitter-rst) | rST concrete syntax; now the only concrete-syntax rST candidate | `master` at `a60f1070b824` (2026-06-09) | MIT | **rejected as a dependency; kept as reference** for inline markup and directive splitting | yes: Rust binding smoke tests pass (same caveat) |
| [docutils](https://docutils.sourceforge.io) | rST semantics reference (doctree); not a concrete-syntax parser | sdist `0.23.1`, SHA-256 `8a83ac88…` (refreshed monthly, `tasks/recurring/templates/docutils-oracle-refresh.md`) | public domain, with listed BSD-licensed exceptions | **adopted as the rST oracle** (`tools/rst_oracle.py`) | yes: 2336 tests passed, 4 skipped (0.23, Python 3.9.6; not rerun for 0.23.1, the oracle was) |

Decisions (2026-10-11):
- **panache:** adopted for `omega-md` (`panache-parser =0.32.0`). The user expects to maintain a fork for a while: the maintainer is opinionated (upstream #306, keeping two-space hard breaks, was closed as not planned) and the formatter normalizes hard breaks to a backslash form its parser misreads before CRLF.
- **tree-sitter-rst:** rejected as a dependency. Its block layer misses tables and option lists and gets list boundaries wrong (details in `tasks/closed/261011-choose-rst-concrete-syntax-parser.md`), and its range-based model differs from Panache's token CST. Ω writes its own rST parser instead (`261011-omega-rst-parser`).
- **docutils:** adopted as the reference oracle for rST structure.

Fork (2026-10-13, `tasks/open/261013-panache-local-fixes.md`): **depend → fork**. `omega-md` moved from crates.io to a local fork (then `panache-parser` 0.33.0; 0.37.0 as of 2026-11-28), because the fork fixed seven parser bugs `omega-md` had been working around. The current stack is under *Ω's fork of the fork* below.
- **Public fork** [`joevalleyfield/panache`](https://github.com/joevalleyfield/panache) (decided, user, 2026-10-13, as a fork carrying only what we choose to offer upstream; widened by the user on 2026-11-28 to carry `omega` too, so that the work is visible without being offered): `main` (tracks upstream by fast-forward; user, 2026-11-28), `omega`, and one `fix/*` branch per bug, each shaped as an upstream PR. Mirrored upstream branches were removed. The local checkout is `../panache-omega`, with `fork` = the public fork and `upstream` = jolars/panache; `main` and `fix/*` work happens in its worktrees (decided, user, 2026-12-16; the separate `../panache` clone is removed).
- **Ω's fork of the fork** `../panache-omega`: the local checkout whose `omega` branch is also pushed to the public fork (pushing to `upstream` stays disabled). The branch is, since 2026-12-06, upstream `80c2e399` (`panache-parser` 0.37.0) plus one of our commits (two since 2026-12-07, on upstream `ac0bd340` from 2026-12-08, six since the same day's later commits, on upstream `8dd5c511` since 2026-12-09, on `b4b86f13` since 2026-12-11, on `e65ecf1c` since 2026-12-13, and on `08a6c18c` since 2026-12-14), not offered upstream yet; from 2026-11-28 to 2026-12-05 it was upstream `v3.20.0` (`70aa767c`) plus eight, later thirteen, of our commits, listed below as history. `omega-md` depends on the public copy of that branch by commit (decided, user, 2026-12-21; a path dependency before), and it's the customization point for anything Ω-only. In order:
  - `af4cf02f`, `78f22326`: fenced code that didn't print back inside a quote and a list (`tasks/closed/261126-fence-in-quoted-list-item.md`; draft 11);
  - `beab8962`: fold a multi-line setext heading in a list item (draft 12);
  - `756179ff`: end a quoted paragraph at a CommonMark list item (draft 13);
  - `418a80d5`: end an unclosed fence with its CommonMark list item (draft 14);
  - `3a2ae217` (first `015831dd`; only its message changed, before the first push): end a CommonMark list item at a `>` line short of its content column (draft 15; kept by the user's decision despite new failures on generated inputs);
  - `a90a7247`: keep quote markers before a buffered heading or thematic break (draft 16);
  - `8e291dcc`: keep marker-line indented code in one CommonMark block (draft 17; landed by the user's decision on 2026-11-29 despite new failures on generated inputs). The tip before these two is `omega-pre-marker-code`.

  observed (2026-11-30): upstream is one commit further, at `248a132d` (a Pandoc fix). The same eight commits are rebased onto it on the local branch `omega-rebase-248a132d` (tip `729abd7b`), **parked** because over generated inputs 27 Pandoc inputs stop printing back, through upstream's commit; landing waits on the user (`tasks/recurring/runs/261130-panache-fork-maintenance.md`). `omega`, which Ω builds, is unchanged. With upstream's parser alone at `248a132d`, 16 `omega-md` tests fail, and each patch's own test input still shows its fault.

  observed (2026-12-01): upstream is still at `248a132d`. The trial branch gained a ninth commit, `64f9c376` (draft 18: keep a tab before a quote marker at a list item's content column), which removes the print-back failures the trial showed on generated inputs. The branch's tip is `64f9c376` (was `729abd7b`), still **parked**: `omega` (`8e291dcc`, also the fork's last-pushed `omega`) and Ω's pin are unchanged, because upstream's own commit still changes how some Pandoc inputs read, against `pandoc` (`tasks/recurring/runs/261201-panache-fork-maintenance.md`).

  decided (user, 2026-12-02): the path is forward, fixing regressions as they appear rather than holding `omega` on an old upstream. **Landed (2026-12-02):** `omega` moved from `8e291dcc` to `64f9c376`, nine commits on upstream `248a132d` (`a1c5ab6f`, `f15e8b65`, `3589188a`, `198aac0d`, `80566095`, `e002bee3`, `82083dde`, `729abd7b`, `64f9c376`; the first eight are drafts 11 to 17 rebased, the ninth is draft 18). The old tip is `omega-pre-248a132d`. The pin's version is unchanged. The fork's tests (7219 passed), clippy and fmt, and Ω's `scripts/check.sh` (41 page tests) pass; `omega` was pushed to the fork with `--force-with-lease` on `8e291dcc`.

  **Tenth commit (2026-12-02):** `c3c0ec32` (draft 19, `docs/upstream/panache/19-html-block-in-indented-quote/`) keeps a CommonMark HTML block whole in a quote whose list indent is four columns or more (a `10.` item, or two lists deep). `omega` moved from `64f9c376` to `c3c0ec32` by fast-forward (old tip `omega-pre-html-in-indented-quote`; the fork's last-pushed `omega` is `64f9c376`, not yet pushed). Fork tests 7224 passed, 0 failed, 10 ignored; clippy and fmt clean. In the real documents the `md_parse_check.py` results are identical before and after. The pin's version is unchanged. Task: `tasks/closed/261130-carried-text-in-containers.md`.

  **Eleventh commit (2026-12-02):** `4d46884b` (draft 20, `docs/upstream/panache/20-quote-on-nested-marker-line/`) keeps a block quote that opens on the marker line of a list inside a list item (`- - > q`, `1. - > q`): the inner item's finish signal was dropped, so the text after the quote marker was never emitted and the tree stopped printing back. `omega` moved from `c3c0ec32` to `4d46884b` by fast-forward (old tip `omega-pre-quote-on-nested-marker`; the fork's last-pushed `omega` is `c3c0ec32`). Fork tests 7228 passed, 0 failed, 10 ignored; clippy and fmt clean. In the 9,587 real documents of the measurement the `md_parse_check`-style results are identical before and after (release and debug, three flavors). Over 156,360 generated inputs the only change is 15,300 CommonMark, 15,300 GFM and 10,236 Pandoc inputs newly printing back; none newly fails or panics. The same drop in the path that opens a list inside a quote (`- > - > q`, `- > 1. > q`) is not fixed: passing the signal there mislabels text or panics. The pin's version is unchanged. Task: `tasks/open/261126-lossy-markdown-parses.md`.

  **Twelfth commit (2026-12-03):** `54ae68c9` (draft 21, `docs/upstream/panache/21-list-in-quote-on-marker-line/`) keeps a list that opens inside a block quote on the marker line of a list item (`- > - > q`, `- > 1. > q`, `1. > - > q`): the in-quote path dropped the inner item's finish signal, and returning it alone failed because the marker-line strip skipped only the innermost list marker, so `ContainerPrefix` has a new flag, `outer_list_markers_on_line_0`, set only by the marker-line dispatch of a quote's content. `omega` moved from `4d46884b` to `54ae68c9` by fast-forward (old tip `omega-pre-list-in-quote-marker-line`; the fork's last-pushed `omega` is `4d46884b`, not yet pushed; branch `fix/commonmark-list-in-quote-on-marker-line`). Fork tests 7232 passed, 0 failed; clippy and fmt clean. In the 9,595 real documents of the measurement the `md_parse_check.py` report and its failing-document file are identical before and after (release, three flavors). Over 53,760 generated inputs per flavor the only change is 2,240 inputs in each flavor newly printing back (CommonMark: 1,900 match cmark-gfm, 48 differ in lines, 292 in structure); none newly fails or panics, in release or debug. The pin's version is unchanged. Task: `tasks/open/261126-lossy-markdown-parses.md`.

  **Rebased onto upstream `ce64d4e0` (2026-12-03):** upstream moved nine commits past `248a132d` (a Pandoc fix for line endings in raw TeX blocks, three formatter fixes, and dependency bumps; `panache-parser` is still 0.37.0). The twelve carried commits were rebased without a conflict and `omega` moved from `54ae68c9` to `b39f244f` (old tip `omega-pre-ce64d4e0`; the fork's last-pushed `omega` is `54ae68c9`, so the push needs `--force-with-lease=omega:54ae68c9411736447ac92588a18a6a0c40b95231`). In order: `78225a67`, `62877b7f` (draft 11), `81226701` (12), `f0c3cc26` (13), `3f9f9398` (14), `9eba07b0` (15), `4587dff8` (16), `c57194d5` (17), `49aad60f` (18), `18cf22cc` (19), `e0d8e17a` (20), `b39f244f` (21). With upstream's parser alone at `ce64d4e0`, 18 `omega-md` tests fail (14 in one test file, 3 in another, 1 corpus round trip), so all twelve are still needed. Fork tests 7243 passed, 0 failed, 10 ignored; check, clippy and fmt clean. No real-document result and no generated-input result changes (details in `tasks/recurring/runs/261203-panache-fork-maintenance.md`). The pin's version is unchanged.

  **Thirteenth commit (2026-12-04):** `410947ca` (draft 22, `docs/upstream/panache/22-gfm-table-rows-without-a-pipe/`) continues a GFM pipe table over a line without a pipe, which is a one-cell body row in cmark-gfm and markdown-it-py (`| a |` / `|---|` / `| b |` / `c`); Panache ended the table and read a paragraph, setext heading or reference definition. The line must stay in the table's container with its quote markers and open no block that ends a table; the Pandoc dialect is unchanged. `omega` moved from `b39f244f` to `410947ca` by fast-forward (old tip `omega-pre-gfm-table-rows`; pushed to the fork). Fork tests 7249 passed, 0 failed; clippy and fmt clean. Real documents (`md_parse_check.py run`, release and debug identical): 5 GFM documents that differed from both references now agree, none newly differs, no print-back or panic change. Generated inputs (4,200, GFM): 712 now agree, none newly differs. The pin's version is unchanged. Task: `tasks/open/261126-lossy-markdown-parses.md`.

  **Landed on upstream `80c2e399` (2026-12-06; user decision, `tasks/recurring/runs/261205-panache-fork-maintenance.md`):** upstream moved 28 commits past `ce64d4e0`, among them `b484c5b9`, a refactor to a two-phase block parser (about 26,000 lines changed in `panache-parser`, still 0.37.0). Upstream's parser alone reads every input in the twelve commits' tests and in `omega-md`'s tests for them, so drafts 11 to 21 are unnecessary and were dropped; the thirteenth (draft 22) is still needed and was ported by hand to the new code path (`prepare_pipe_table`). **`omega` is now `72809355`: upstream `80c2e399` plus one commit** (draft 22, message unchanged), moved from `410947ca` (old tip `omega-pre-80c2e399`; the fork's `omega` is still `410947ca` until the PM pushes it, which needs `--force-with-lease=omega:410947ca8066431c5a43b4b8e23ba53ba593e489`). The 43 Ω tests that had pinned parser failures now fail a front end by a mark instead (`omega-md`'s `test-failures` feature) and the canary (`crates/omega-md/tests/canary.rs`) lists real failures. Measured on it: fork tests 7987 passed, 0 failed, 10 ignored; Ω `scripts/check.sh`; the CommonMark and GFM spec examples (1,324) all print back in every flavor; over 11,559 real documents CommonMark and GFM print everything back and Pandoc panics on 3 (`inlines/core.rs` lines 420 and 701). The pin's version is unchanged.

  **Second commit on `80c2e399` (2026-12-07):** `aa6c0807` (draft 23, `docs/upstream/panache/23-pandoc-indented-atx-heading/`) reads a `#` line indented past its container's content column as paragraph text in the Pandoc dialect, as `pandoc` does; CommonMark and GFM are unchanged. `omega` moved from `72809355` to `aa6c0807` by fast-forward (old tip `omega-pre-indented-atx`; pushed to the fork 2026-12-07). Fork tests 7990 passed, 0 failed, 10 ignored; check, clippy and fmt clean. Real documents (12,062): 18 Pandoc documents that differed from `pandoc` now agree, nothing else changes. Task: `tasks/open/261126-lossy-markdown-parses.md`.

  **Rebased onto upstream `ac0bd340` (2026-12-08; `tasks/recurring/runs/261208-panache-fork-maintenance.md`):** upstream moved 55 commits, still `panache-parser` 0.37.0. Both commits are still needed (with upstream's parser alone, 3 Ω tests fail). **`omega` is now `af15a5fb`: upstream `ac0bd340` plus `13e3c8cf` (draft 22) and `af15a5fb` (draft 23)**, moved from `aa6c0807` (old tip `omega-pre-ac0bd340`; the fork's `omega` stays `aa6c0807` until the PM pushes with `--force-with-lease=omega:aa6c0807dc80cf73fbb288c4c2347acf4a96d30f`). Fork tests 8049 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes. Over 12,776 real documents CommonMark and GFM print everything back and Pandoc panics on 3; 3 Pandoc documents newly agree with `pandoc`.

  **Three commits on `af15a5fb` (2026-12-08):** `e7d2ae66` (draft 24: in the CommonMark dialects a `scheme://` bare URL keeps a quote inside it and a final backslash, as `cmark-gfm` does), `97ddde96` (draft 25: it is not linked after a `[` that is still open) and `301f02d1` (draft 26: an escaped `>` does not end a Pandoc angle destination). `omega` moved from `af15a5fb` to `301f02d1` by fast-forward (old tip `omega-pre-gfm-bare-uri`; pushed to the fork 2026-12-08, `af15a5fb..301f02d1`). Fork tests 8052 passed, 0 failed, 10 ignored; check, clippy and fmt clean. Over 13,520 real documents 20 GFM trees change, all now with `cmark-gfm`'s link addresses; CommonMark and Pandoc trees are identical, and nothing newly panics or fails to print back. Task: `tasks/open/261205-rst-view-silent-meaning-changes.md`.

  **Bare schemes (2026-12-08):** decided (user): match `cmark-gfm`. `7ae17061` (draft 27) links only `http`, `https`, `ftp`, `mailto:` and `xmpp:` bare addresses in the CommonMark dialects. `omega` moved from `301f02d1` to `7ae17061` (old tip `omega-pre-gfm-bare-schemes`; pushed to the fork the same day by fast-forward). Fork tests 8053 passed, 0 failed, 10 ignored; clippy and fmt clean.

  **Rebased onto upstream `8dd5c511` (2026-12-09; `tasks/recurring/runs/261209-panache-fork-maintenance.md`):** upstream moved 38 commits past `ac0bd340` (`panache-parser` 0.37.1; Pandoc list, definition-list and footnote boundaries, multiline tables, MultiMarkdown title keys, CR between quote markers, and formatter, LSP and dependency changes). All six carried commits are still needed: with upstream's parser alone their tests fail (4 unit tests, 5 golden cases). They rebased without a conflict. **`omega` is now `3eebbae4`: upstream `8dd5c511` plus `7a992c04` (draft 22), `fd654ddb` (23), `4e7b627b` (24), `1ff8f888` (25), `fe67c26d` (26) and `3eebbae4` (27)**, moved from `7ae17061` (old tip `omega-pre-8dd5c511`; the fork's `omega` stays `7ae17061` until the PM pushes with `--force-with-lease=omega:7ae1706154b7e99f97d61b8b49b88792202770a0`). Fork tests 8117 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes (1079 passed, 4 ignored). Over 13,974 real documents CommonMark and GFM print everything back and read 3 documents more like `cmark-gfm`; Pandoc panics on the same 3.

  **Rebased onto upstream `b4b86f13` (2026-12-11; `tasks/recurring/runs/261211-panache-fork-maintenance.md`):** upstream moved one commit past `8dd5c511`, a dependency bump of `editors/code/package-lock.json` that touches no Rust. All six patches are still needed (the evidence of 2026-12-09 holds: nothing in the parser changed) and rebased without a conflict. **`omega` is now `fbc91a41`: upstream `b4b86f13` plus `db44cff2` (draft 22), `9fda1285` (23), `cc03287d` (24), `9af144af` (25), `10abe961` (26) and `fbc91a41` (27)**, moved from `3eebbae4` (old tip `omega-pre-b4b86f13`, which is also the fork's `omega`: the push of 2026-12-09 had landed; the fork's `main` is `8dd5c511`). The tree differs from the old tip only in the lock file. Fork tests 8117 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes (1088 passed, 4 ignored, 41 page tests). No before and after comparison: the parser sources are identical.


  **Rebased onto upstream `e65ecf1c` (2026-12-13; `tasks/recurring/runs/261213-panache-fork-maintenance.md`):** upstream moved one commit past `b4b86f13`, a dependency bump of npm lock files that touches no Rust. All six patches are still needed (nothing in the parser changed since the evidence of 2026-12-09) and rebased without a conflict. **`omega` is now `fce08a02`: upstream `e65ecf1c` plus `cd8268f1` (draft 22), `101f5292` (23), `fa9913ca` (24), `054d72a6` (25), `e6ded693` (26) and `fce08a02` (27)**, moved from `fbc91a41` (old tip `omega-pre-e65ecf1c`, which is also the fork's `omega`: the push of 2026-12-11 had landed, and the fork's `main` is `b4b86f13`). The tree differs from the old tip only in lock files. Fork tests 8117 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes (41 page tests). No before and after comparison: the parser sources are identical.
  **Rebased onto upstream `08a6c18c` (2026-12-14; `tasks/recurring/runs/261214-panache-fork-maintenance.md`):** upstream moved 14 commits past `e65ecf1c` (`panache-parser` 0.38.0; the formatter's display-math and sentence-wrap options, config loading, the `panache` crate now binary-only, a Quarto lint fix, dependency bumps). In `crates/panache-parser` only `Cargo.toml` (the version) and `CHANGELOG.md` changed; no parser source or test. All six patches are still needed (nothing in the parser changed since the evidence of 2026-12-09) and rebased without a conflict. **`omega` is now `069267c2`: upstream `08a6c18c` plus `0fab6791` (draft 22), `dd3c9465` (23), `a39706d0` (24), `ac4d9e4a` (25), `32646504` (26) and `069267c2` (27)**, moved from `fce08a02` (old tip `omega-pre-08a6c18c`, which is also the fork's `omega`: the push of 2026-12-13 landed; the fork's `main` was moved to `08a6c18c` this cycle). Fork tests 8131 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes (41 page tests). No before and after comparison: the parser sources are identical. The pin is now `=0.38.0`.

  **Rebased onto upstream `c52d4820` (2026-12-16; `tasks/recurring/runs/261216-panache-fork-maintenance.md`):** upstream moved 4 commits past `08a6c18c` (`panache-parser` still 0.38.0; formatter changes for Quarto include lines and dependency bumps). In `crates/panache-parser` only the pin of a development dependency, `badness-parser`, changed. All six patches are still needed (nothing in the parser's source or tests changed since the evidence of 2026-12-09) and rebased without a conflict. **`omega` is now `50d320af`: upstream `c52d4820` plus `d4d82247` (draft 22), `2e5e0db5` (23), `b906749d` (24), `98dfeadd` (25), `2d844f1f` (26) and `50d320af` (27)**, moved from `069267c2` (old tip `omega-pre-c52d4820`, which is also the fork's `omega`: the push of 2026-12-14 landed, and the fork's `main` is `08a6c18c`). Fork tests 8133 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes (1171 passed, 4 ignored, 43 page tests). No before and after comparison: the parser sources are identical.

  **Rebased onto upstream `ea92742f` (2026-12-18; `tasks/recurring/runs/261218-panache-fork-maintenance.md`):** upstream moved 3 commits past `c52d4820` (`salsa` 0.29.0 and two npm lock-file bumps); nothing under `crates/panache-parser` changed. All six patches are still needed (the parser's source and tests are unchanged since the evidence of 2026-12-09) and rebased without a conflict. **`omega` is now `69cc1714`: upstream `ea92742f` plus `1dbae1c4` (draft 22), `b8ea3987` (23), `4b56b425` (24), `c6ee7ffe` (25), `1dfa3f30` (26) and `69cc1714` (27)**, moved from `50d320af` (old tip `omega-pre-ea92742f`, which was also the fork's `omega`: the push of 2026-12-16 landed). Both `omega` (`--force-with-lease` on `50d320af`) and the fork's `main` (`ea92742f`, fast-forward) were pushed. Fork tests 8133 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes (48 page tests). No before and after comparison: the parser sources are identical. The pin stays `=0.38.0`.

  **Rebased onto upstream `bb538f5d` (2026-12-19; `tasks/recurring/runs/261219-panache-fork-maintenance.md`):** upstream moved 3 commits past `ea92742f` (a language-server fix for VS Code notebook formatting options, `smallvec` 1.16.7 in `Cargo.lock`, an npm bump); nothing under `crates/panache-parser` changed. All six patches are still needed (the parser's source and tests are unchanged since the evidence of 2026-12-09) and rebased without a conflict. **`omega` is now `a87b03ae`: upstream `bb538f5d` plus `589d6fed` (draft 22), `f0ecd881` (23), `c513ba42` (24), `75e72eec` (25), `8129bd8e` (26) and `a87b03ae` (27)**, moved from `69cc1714` (old tip `omega-pre-bb538f5d`, which is also the fork's `omega`: the push of 2026-12-18 landed). Fork tests 8134 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes (1254 passed, 4 ignored, 48 page tests). No before and after comparison: the parser sources are identical. The pin stays `=0.38.0`. Not pushed: `omega` and the fork's `main` wait for the PM.

  **Rebased onto upstream `f9ee0432` (2026-12-22; `tasks/recurring/runs/261222-panache-fork-maintenance.md`):** upstream moved 4 commits past `bb538f5d` (the 3.21.1 release, a planning note, `jsonschema` 0.67.0 and npm bumps); in `crates/panache-parser` only the version (0.38.1) and `CHANGELOG.md` changed. All six patches are still needed (the parser's source and tests are unchanged since the evidence of 2026-12-09) and rebased without a conflict. **`omega` is now `09ed5151`: upstream `f9ee0432` plus `d85cf1dc` (draft 22), `d4dc8292` (23), `884d3cc1` (24), `47830cad` (25), `1b25d142` (26) and `09ed5151` (27)**, moved from `a87b03ae` (old tip `omega-pre-f9ee0432`, which is also the fork's `omega`). Fork tests 8134 passed, 0 failed, 10 ignored; check, clippy and fmt clean; Ω `scripts/check.sh` passes (1297 passed, 5 ignored, 48 page tests). No before and after comparison: the parser sources are identical. The pin is now `=0.38.1`. `pin/09ed5151`, `omega` and the fork's `main` were pushed by the PM.

  **Rebased onto upstream `e3e9e869` (2026-12-23; `tasks/recurring/runs/261223-panache-fork-maintenance.md`):** upstream moved two commits past `f9ee0432` (npm bumps and `uuid` 1.30.0 in `Cargo.lock`); nothing under `crates/` changed. All six patches are still needed (on upstream's parser alone 3 `omega-md` tests fail, and 4 unit tests and 5 golden cases of the fork's). `omega` moved from `09ed5151` to `e38d7229` (old tip `omega-pre-e3e9e869`): `6c52f2e7` (draft 22), `8d6f6c9a` (23), `3b748194` (24), `2e3f76f2` (25), `c9e68b0a` (26), `e38d7229` (27), each unchanged by `git range-diff`.

  The last six belong to `tasks/open/261126-lossy-markdown-parses.md`. observed (2026-11-28): with upstream `v3.20.0`'s parser alone, `omega-md` tests for each of these drafts fail. The user decided on 2026-11-28 to move `omega` onto `v3.20.0`.
- **Earlier stack** (on `v3.18.0`, tip `omega-pre-320`): the same six were `2d816eb7`, `364a3313`, `906418a4`, `2a779910`, `6946a5a4` and `c878492f`; task files and the patches of drafts 13 to 15 name these. Its tip without the first two is `omega-pre-1126`, without the third `omega-pre-setext-fold`, without the fourth `omega-pre-quote-list`, without the fifth `omega-pre-list-fence`, and without the sixth `omega-pre-quote-item`; stacks before it are `omega-pre-318` and older.
- Maintenance of the stack recurs: `tasks/recurring/templates/panache-fork-maintenance.md`.
- A git dependency on the published fork was considered and dropped. Ω itself is local-only (no remotes), and the integration branch is Ω's, not the public fork's. Revisit if Ω gets published.
- Each fix's patch and PR draft is kept in `docs/upstream/panache/`.

Pin notes:
- **tree-sitter-rst** is pinned to `master`, not the `v0.2.0` tag the crate
  ships: the tag is from 2025-02 and `master` has 16 months of work since.
- **tree-sitter-rst** lives at `stsewd/tree-sitter-rst`. The
  `SilverRainZ/tree-sitter-rst` repo cited during the founding prior-art
  search is a dormant fork (0 stars, last push 2025-03).

## Unavailable or rejected

| Name | Was | Status | Reason |
|---|---|---|---|
| rst-fast-parse (Python) | rST concrete-syntax parser | unavailable | The PyPI project page exists but lists no files (JSON API returns 404), and no source repository could be found on GitHub. Leaves tree-sitter-rst as the only concrete-syntax rST candidate and makes a Rust/Python hybrid less likely. |

## Crate-level (listed, not yet in `Cargo.toml`)

| Crate | Version | License | Role | Status |
|---|---|---|---|---|
| `panache-parser` | 0.38.1 | MIT | Markdown CST | **adopted via the fork** (`omega-md`, exact version, Git dependency pinned by commit) |
| `toml` | 1.2.3 | MIT OR Apache-2.0 | reads style configs | **adopted** (`omega-style`) |
| `sha2` | 0.10.9 | MIT OR Apache-2.0 | SHA-256 of a style config | **adopted** (`omega-style`) |
| `asciidoc-parser` | 0.32.0 | MIT OR Apache-2.0 | AsciiDoc front end: semantic parser with byte spans, tracking Asciidoctor 2.0.26; behind an Ω-side pass for directives, BOM and final newline | **adopted via the local fork** (`omega-adoc`, exact version, Git dependency pinned by commit). Where the fork lives: the public fork [`joevalleyfield/asciidoc-parser`](https://github.com/joevalleyfield/asciidoc-parser), as Panache is kept (decided, user, 2026-12-20; pinned by commit in place of a path dependency, user, 2026-12-21). The sibling checkout `../asciidoc-parser-omega` has remote `upstream` (`asciidoc-rs/asciidoc-parser`, push disabled) and branch `omega`: upstream tag `v0.32.0` (`35e85327`) plus one commit, the two-line (setext) heading patch with its tests (`8e3e7e78`; `docs/upstream/asciidoc-parser/01-setext-headings/`). The public fork was created on 2026-12-21 with upstream's `main` and `omega`; the checkout's `fork` remote is it. Measurements: `tasks/closed/261218-choose-asciidoc-parser.md` |
| `tree-sitter-asciidoc` (cathaysia; Zed's grammar, crate 0.9.0) | 0.9.0 | Apache-2.0 | AsciiDoc block grammar (`parser.c` committed; a separate inline grammar) | not chosen: 808 of 852 git documentation files contain ERROR or MISSING nodes, and indented-line text is left outside every node |
| `rowan` | 0.17.0 | MIT OR Apache-2.0 | lossless tree infrastructure (rust-analyzer's); Panache uses it, and `omega-rst` will | candidate (planned for `omega-rst`) |
| `cstree` | 0.14.0 | MIT OR Apache-2.0 | rowan alternative with interning and thread safety | candidate |
| `tree-sitter` | 0.27.1 | MIT | runtime for the tree-sitter grammars | not chosen |
| `tree-sitter-md` | 0.5.3 | MIT | crate for tree-sitter-markdown | not chosen |
| `tree-sitter-rst` | 0.2.0 | MIT | crate for tree-sitter-rst | rejected (see above) |
| `comrak` | 0.56.0 | BSD-2-Clause | CommonMark/GFM with source positions; comparison, not lossless | candidate (comparison) |
| `pulldown-cmark` | 0.13.4 | MIT | event parser with offsets; comparison | candidate (comparison) |
| `markdown` (markdown-rs) | 1.0.0 | MIT | mdast with positions; mdast is close to Ω's planned vocabulary | candidate (comparison) |
| `proptest` | 1.12.0 | MIT OR Apache-2.0 | property tests for the round-trip laws | candidate |
| `insta` | 1.49.0 | Apache-2.0 | snapshot tests for projections | candidate |
| `pyo3` | 0.29.3 | MIT OR Apache-2.0 | Python bridge, only if hybrid | not needed (no Python parser) |
| `maturin` | 1.15.0 | MIT OR Apache-2.0 | Python packaging, only if hybrid | not needed (no Python parser) |

## Reference material (documents, not code)

| Name | Role |
|---|---|
| [MyST spec](https://mystmd.org/spec) | semantic node vocabulary and directive/role extension model |
| mdast / unist | the base MyST builds on; `markdown-rs` emits it |
| [CommonMark spec](https://spec.commonmark.org) | block and inline syntax of the CommonMark dialect: prose plus examples (input and expected HTML). Authority for what `md_parse_check.py` calls the CommonMark flavor; AGENTS.md names them as BDD material; the corpus doesn't hold them, and `tools/spec_examples.py` fetches this spec (0.31.2) and the GFM one at pinned SHA-256 for the print-back gate in `scripts/check.sh` (`261204-spec-examples-as-oracle`) |
| [GFM spec](https://github.github.com/gfm/) (`cmark-gfm`'s `test/spec.txt`, version 0.29, 2019-04-06) | CommonMark plus tables, strikethrough, task lists and autolinks. Authority for the GFM flavor. Has no footnotes (the fork's footnote handling has no spec here) and says nothing about HTML block type 7 against a table |

## License compatibility

Ω is MIT. Every candidate above is MIT, BSD-2-Clause, Apache-2.0, dual
MIT/Apache, or public domain, all compatible with an MIT project as
dependencies. Copying code from Apache-2.0 sources (e.g. `insta`) would need
its NOTICE terms kept; depending on it doesn't.

## Building against a local fork

Ω builds its parsers from the commits pinned in `crates/omega-md/Cargo.toml`
and `crates/omega-adoc/Cargo.toml`. To try uncommitted or unpushed work in
`../panache-omega`, override the pin for one command:

```bash
cargo --config 'patch."https://github.com/joevalleyfield/panache".panache-parser.path="../panache-omega/crates/panache-parser"' test
```

The override rewrites the parser's entry in `Cargo.lock`; don't commit that
(`jj restore Cargo.lock`). To adopt the work, push `omega` and a
`pin/<8-character hash>` branch at the same commit, set `rev` to the full new
hash, run `cargo fetch`, and commit `Cargo.toml` and `Cargo.lock` together.

The AsciiDoc parser works the same way, with
`patch."https://github.com/joevalleyfield/asciidoc-parser".asciidoc-parser.path="../asciidoc-parser-omega/parser"`.

Each pinned commit keeps its `pin/` branch for good (decided, user,
2026-12-21), so that a rebased and force-pushed `omega` doesn't leave an older Ω
commit pointing at a commit GitHub may discard.
