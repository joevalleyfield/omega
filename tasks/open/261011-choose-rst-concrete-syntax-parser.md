Filed as: 261011-choose-rst-concrete-syntax-parser
FKA:
AKA: rst front end; rst-fast-parse; tree-sitter-rst
Legacy index:

keywords: rst, investigation, inception, fidelity, prior-art

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261011-evaluate-panache-markdown-front-end`

# Choose an rST concrete-syntax parser

rST is the weakest part of the ecosystem for lossless parsing. Pick a base for Ω's rST front end, or decide to write one.

## Current Reality
- observed (PyPI/GitHub pages only): `rst-fast-parse` (Python) keeps all concrete syntax tokens with full source mapping and tolerates errors; marked experimental; formatting is "planned."
- observed: `tree-sitter-rst` is under development with known gaps (option lists, nested line blocks).
- observed: docutils has the richest rST semantics but isn't a concrete-syntax parser.

## Investigations
- Byte-exact parse → print on a sample of docutils' own test documents and a Sphinx project's docs.
- Coverage of directives, roles, substitutions, and field lists: the constructs Ω will most often need as opaque or extension nodes.
- Fit with the language decision in the parent: a Python parser alongside a Rust core vs. tree-sitter's C/Rust bindings.

## Evidence
A comparison table here (fidelity, coverage, maturity, language fit) and a recommendation with its reason.

## Next Actions
- Wait on, or run in parallel with, the Panache evaluation, since the two together shape the language decision.
