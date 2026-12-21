Filed as: 261011-choose-rst-concrete-syntax-parser
FKA:
AKA: rst front end; rst-fast-parse; tree-sitter-rst
Legacy index:

keywords: rst, investigation, historical, fidelity, prior-art

Parent: `261011-omega-requirements`
Depends on: `261011-gather-candidate-dependencies`; `261011-roundtrip-harness`
Blocks: `261011-python-bridge-spike`; `261011-omega-rst-parser`
Blocked by:
Related: `261011-evaluate-panache-markdown-front-end`

# Choose an rST concrete-syntax parser

rST is the weakest part of the ecosystem for lossless parsing. Pick a base for Ω's rST front end, or decide to write one.

## Current Reality
- observed (2026-10-11): `rst-fast-parse` is **unavailable**: its PyPI page lists no files and no source repo was found. See `docs/dependencies.md`.
- observed: `tree-sitter-rst` (`stsewd/tree-sitter-rst`, MIT, fetched at `master@a60f1070`) builds here and is the only remaining concrete-syntax candidate. Known gaps per its README: option lists, nested line blocks; the corpus includes `option_lists.rst` to measure that.
- inferred: with one candidate left, the real choice is now **use and extend tree-sitter-rst** vs **write a parser**, possibly sharing infrastructure (`rowan`/`cstree`) with the Markdown side.
- observed: docutils has the richest rST semantics but isn't a concrete-syntax parser.

## Investigations
- Byte-exact parse → print on a sample of docutils' own test documents and a Sphinx project's docs.
- Coverage of directives, roles, substitutions, and field lists: the constructs Ω will most often need as opaque or extension nodes.
- Fit with the language decision in the parent: a Python parser alongside a Rust core vs. tree-sitter's C/Rust bindings.

## Evidence
Fidelity is fine (14/14 rST files rebuild exactly from leaves plus gaps), but block structure disagrees with docutils on 11 of 16 element kinds.
- Spike (deleted on closing; code in this task's commit `96e5df2f`): `spikes/tree-sitter-rst` (`tree-sitter = "0.26"`, grammar as a git dependency at `a60f1070`). `cargo run -p spike-tree-sitter-rst` runs the harness plus coverage metrics; `-- --tree FILE` dumps a tree; `-- --counts FILE` counts node kinds.
- Differential check against docutils 0.23: `compare_docutils.py` (its docutils side now lives on as `tools/docutils_blocks.py`) counts block elements in both trees per file (docutils' title-promotion and docinfo transforms off; nodes inside docutils error reports excluded, since unknown Sphinx markup otherwise adds copies of the source).

| kind | docutils | tree-sitter-rst |
|---|---|---|
| section | 95 | 95 |
| bullet_list | 38 | 44 |
| enumerated_list | 11 | 14 |
| definition_list | 4 | 7 |
| field_list | 4 | 7 |
| option_list | 4 | 0 |
| table | 9 | 0 |
| literal_block | 43 | 35 |
| doctest_block | 1 | 1 |
| block_quote | 5 | 4 |
| line_block | 15 | 7 |
| comment | 10 | 11 |
| substitution_definition | 5 | 5 |
| transition | 2 | 2 |
| footnote | 12 | 7 |
| citation | 1 | 1 |

## Findings
- observed: **byte fidelity is a non-issue**: tree-sitter records ranges, so leaves plus gaps always rebuild the source; no overlapping or out-of-order ranges, 0 `MISSING` nodes, 2 `ERROR` nodes (both in `section_titles.rst`). Whitespace and indentation live in the gaps rather than as tokens, so Ω would derive that trivia, not read it.
- observed: **what works well:** sections keep both adornment lines as nodes (all 95 match docutils); list markers (`-`, `*`, `#.`, `(a)`) are nodes; roles, interpreted text, literals, substitution references and definitions, comments, transitions, citations; **directives are split into `type` / `arguments` / `options` / `content`**, exactly the parts an opaque or extension node needs. The two Sphinx pages without tables match docutils exactly.
- observed: **tables aren't supported**: grid tables and `list-table` content parse as paragraphs (9 of 9 lost). There are no table node kinds in the grammar.
- observed: **option lists aren't supported** (4 of 4 lost; on the grammar's TODO list).
- observed: **list items separated by blank lines become separate lists** (`COPYING.rst`: one 5-item list → 5 lists; on the TODO list). Very common in real rST.
- observed: **a change of bullet character doesn't start a new list** (`-` then `*` stays one list), the opposite error.
- observed: line blocks (15 → 7) and footnotes (12 → 7) are partly missed; directive content isn't parsed (a documented design choice).
- observed: sections are title-only nodes by design (no hierarchy), so Ω would build section nesting itself, as docutils does.

## Options
1. **Extend tree-sitter-rst** (fork, then upstream): tables, option lists and list rules in its C external scanner and `grammar.js`. Needs Node and the tree-sitter CLI to regenerate. Its model (ranges, whitespace in gaps, no section hierarchy) differs from Panache's token-per-byte CST.
2. **Write Ω's own rST parser in Rust** on `rowan`, producing the same kind of lossless token CST as Panache, so `omega-md` and `omega-rst` share one model. docutils becomes the differential oracle (the comparison script, upgraded from counts to structure). tree-sitter-rst's inline and directive handling serve as reference.
3. **Hybrid:** tree-sitter-rst for inline markup and directives now, a hand-written block layer for lists, tables and option lists.

My recommendation: **option 2**, because the two front ends sharing one CST model matters more to Ω than reusing a grammar whose block layer needs the most work anyway, and docutils makes a strong oracle. The cost is real: an rST block parser is a substantial piece of work. This is the user's call; per AGENTS.md, moving from "fork" to "write" needs a recorded reason.

## Decisions
- **decided (user, 2026-10-11): option 2, write Ω's own rST parser** in Rust on `rowan`, with docutils as the oracle. Reason for moving from "fork" to "write" (AGENTS.md requires one): tree-sitter-rst's block layer, where most of the work is, would need rewriting anyway, and its range-based model differs from the token-per-byte CST that `omega-md` gets from Panache. The user added that, since Panache has an opinionated formatter that can normalize to a form its own parser can't read, a Panache fork is likely to need maintaining for a while too, "better than completely rolling our own... probably."
- tree-sitter-rst stays in `third_party/` as a **reference** for inline markup and directive splitting.
- `spikes/tree-sitter-rst` deleted; the docutils counting moved to `tools/docutils_blocks.py`.
- `261011-python-bridge-spike` closes as not needed.

## Next Actions
- None; closed. Follow-on: `261011-omega-rst-parser`.
