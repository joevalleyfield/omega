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
| [docutils](https://docutils.sourceforge.io) | rST semantics reference (doctree); not a concrete-syntax parser | sdist `0.23`, SHA-256 `746f5060…` | public domain, with listed BSD-licensed exceptions | **adopted as the rST oracle** (`tools/rst_oracle.py`) | yes: 2336 tests passed, 4 skipped (Python 3.9.6) |

Decisions (2026-10-11):
- **panache:** adopted for `omega-md` (`panache-parser =0.32.0`). The user expects to maintain a fork for a while: the maintainer is opinionated (upstream #306, keeping two-space hard breaks, was closed as not planned) and the formatter normalizes hard breaks to a backslash form its parser misreads before CRLF.
- **tree-sitter-rst:** rejected as a dependency. Its block layer misses tables and option lists and gets list boundaries wrong (details in `tasks/closed/261011-choose-rst-concrete-syntax-parser.md`), and its range-based model differs from Panache's token CST. Ω writes its own rST parser instead (`261011-omega-rst-parser`).
- **docutils:** adopted as the reference oracle for rST structure.

Fork (2026-10-13, `tasks/open/261013-panache-local-fixes.md`): **depend → fork**. `omega-md` moved from crates.io to a local fork (then `panache-parser` 0.33.0; 0.35.0 as of 2026-11-27), because the fork fixed seven parser bugs `omega-md` had been working around. The current stack is under *Ω's fork of the fork* below.
- **Public fork** [`joevalleyfield/panache`](https://github.com/joevalleyfield/panache) (decided, user, 2026-10-13): a clean fork carrying only what we choose to offer upstream, namely `main` (= upstream) and one `fix/*` branch per bug, each shaped as an upstream PR. Mirrored upstream branches were removed. The local clone is `../panache`, with `origin` = the fork and `upstream` = jolars/panache.
- **Ω's fork of the fork** `../panache-omega`: a separate, local-only repository (pushes disabled), whose `omega` branch is, since 2026-11-26, upstream `v3.18.0` (`0fefcb26`) plus two local commits (`2d816eb7`, `364a3313`) fixing fenced code that didn't print back inside a quote and a list (`tasks/closed/261126-fence-in-quoted-list-item.md`; draft 11, not offered upstream yet; upstream `main` at `70aa767c` still has the bug), and a third (`906418a4`) folding a multi-line setext heading in a list item (`tasks/open/261126-lossy-markdown-parses.md`; draft 12, same status). A fourth (`2a779910`, 2026-11-27) ends a quoted paragraph at a CommonMark list item (`tasks/open/261126-lossy-markdown-parses.md`; draft 13, same status, not ported to `main`). A fifth (`6946a5a4`, 2026-11-28) ends an unclosed fence with its CommonMark list item (same task; draft 14, same status, not ported to `main`). The tip without the first two is `omega-pre-1126`, without the third `omega-pre-setext-fold`, without the fourth `omega-pre-quote-list`, and without the fifth `omega-pre-list-fence`; earlier stacks are `omega-pre-318` and older. It's the customization point for anything Ω-only. `omega-md` path-depends on it.
- **Parked, not on `omega`** (observed 2026-11-28): the local branch `omega-quote-leaves-item` holds one more commit (`c878492f`: a `>` line short of a list item's content column ends the item). `omega` stays at `6946a5a4`, which `omega-pre-quote-item` also marks. It waits for the user's decision because some generated inputs newly fail to print back or panic (`tasks/open/261126-lossy-markdown-parses.md`). Its draft 15 and its `omega-md` tests are on the local `jj` bookmark `parked/quote-leaves-item` in this repository. `omega-md` builds whatever `../panache-omega` has checked out, so check out `omega` again after trying the branch.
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
| `panache-parser` | 0.35.0 | MIT | Markdown CST | **adopted via the local fork** (`omega-md`, exact version, path dependency) |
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

## License compatibility

Ω is MIT. Every candidate above is MIT, BSD-2-Clause, Apache-2.0, dual
MIT/Apache, or public domain, all compatible with an MIT project as
dependencies. Copying code from Apache-2.0 sources (e.g. `insta`) would need
its NOTICE terms kept; depending on it doesn't.
