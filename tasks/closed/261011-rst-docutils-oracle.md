Filed as: 261011-rst-docutils-oracle
FKA:
AKA: docutils oracle; differential rst testing; block outline comparison
Legacy index:

keywords: rst, tooling, historical, correctness, roundtrip

Parent: `261011-omega-rst-parser`
Depends on: `261011-rst-cst-skeleton`
Blocks:
Blocked by:
Related:

# docutils oracle for omega-rst

Compare `omega-rst`'s block structure with docutils', element by element, so each new construct is developed against the reference implementation instead of by eye.

## Current Reality
- observed: `tools/docutils_blocks.py` counts block elements per file. Counts caught tree-sitter-rst's gross errors but can't tell *which* list split or *where*.

## Desired Reality
- docutils side: a **block outline** per file: the nested sequence of block elements with their start lines (e.g. `bullet_list@12 > list_item@12 > paragraph@12`), with error-report nodes excluded and title/docinfo transforms off.
- Ω side: the same outline produced from the `omega-rst` CST (a small `omega` subcommand that prints it).
- A comparison that reports the first divergence per file, and a summary (`N/M files match`), usable as task evidence and eventually as a test.

## Known Facts / Assumptions / Unknowns
- decided (parent): sections are flat in the CST, so the outline comparison **flattens docutils' sections** into a sequence of section titles; section levels get their own check against the semantic layer later.
- questioned: directives whose content docutils parses but `omega-rst` keeps opaque; compare them as opaque on both sides.
- observed: docutils runs from `third_party/docutils` with the system Python 3.9.6; no installation needed.

## Decisions
- `tools/rst_oracle.py` compares **block outlines** (`depth kind line`, document order) from both sides and reports each file's first divergence (depth and kind compared; line numbers shown as hints only, since docutils' are often imprecise).
- **docutils side measures syntax**, matching what the omega-rst CST holds:
  - its rST parser runs directly, **without transforms** (no substitution resolution, footnote numbering or reference resolution);
  - **every directive is opaque**: directive lookup is replaced so any directive becomes one `directive` node with unparsed content (this also stops `.. include::` from reading other files); inside a substitution definition it returns empty text so the `substitution_definition` stays;
  - **sections are flattened** into `section_title` entries; error reports are dropped; text elements, tables and opaque directives are leaves.
- **Ω side:** `omega outline FILE.rst` prints `omega_rst::outline`, which emits every node whose `SyntaxKind::block_name()` is the docutils element name. New block kinds join the outline just by naming themselves.
- observed: docutils emits **no paragraph for a lone `::` line** (the expanded literal-block marker), only the `literal_block`; omega-rst's outline must leave that marker out too.
- **Self-test** (`--self-test`, now run by `scripts/check.sh`): each file's docutils outline must match itself, and copies with one kind changed or the last block dropped must diverge exactly there. Checked against a deliberately broken comparison: 28 of 28 checks failed, as they should.
- `line_number` fixed during this task: an offset between the `\r` and `\n` of a CRLF was counted one line too far (caught by a new unit test).

## Evidence
`python3 tools/rst_oracle.py`: **0/14 files match docutils** (the skeleton has no block nodes yet): the baseline the block follow-ons raise. Self-test: 14 files, 0 failures.
- `cargo test`: 49 passed, 0 failed; `scripts/check.sh` passes, including the oracle self-test.
- docutils outline of `corpus/rst/adversarial/mixed-style.rst` checked by eye: two bullet lists for `-` then `*`, `#.` and `(a)` lists, a substitution definition, both literal-block forms as separate `literal_block`s, one opaque `directive`, a comment.

## Next Actions
- None; closed. Each block follow-on of `261011-omega-rst-parser` uses `python3 tools/rst_oracle.py -v FILE` while developing and reports the new `N/14` as evidence.
