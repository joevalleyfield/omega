Filed as: 261011-rst-docutils-oracle
FKA:
AKA: docutils oracle; differential rst testing; block outline comparison
Legacy index:

keywords: rst, tooling, active, correctness, roundtrip

Parent: `261011-omega-rst-parser`
Depends on: `261011-rst-cst-skeleton`
Blocks:
Blocked by: `261011-rst-cst-skeleton`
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

## Evidence
The comparison runs on the whole rST corpus and reports per-file match or first divergence.

## Next Actions
- Write the docutils outline side (extend `tools/docutils_blocks.py`), then the Ω side once the skeleton exists.
