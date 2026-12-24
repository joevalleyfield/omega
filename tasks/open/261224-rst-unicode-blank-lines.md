Filed as: 261224-rst-unicode-blank-lines
FKA:
AKA: thin space blank line; U+2009; directive read as text after a whitespace line
Legacy index:

keywords: rst, inception, correctness, fidelity, corpus

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261205-rst-view-silent-meaning-changes`, `261224-views-drop-list-spacing-and-link-names` (closed)

# rST lines holding only Unicode white space are read as text

docutils reads such a line as blank. `omega-rst` reads it as text, so what
follows is misread and a view changes the document with nothing reported.

## Current Reality
- observed (2026-12-24): `printf 'Text.\n\xe2\x80\x89\n.. tip::\n\n  Hi.\n'`
  viewed as Markdown prints `.. tip:` as text and `Hi.` in a code block.
- observed (engineer, same day): docutils' `docs/ref/rst/mathematics.rst` has
  this shape.
- inferred: the source file is unharmed and prints back exactly. Writes that
  address blocks after such a line see the wrong blocks.

## Desired Reality
A line that docutils reads as blank is read as blank, or the difference is
reported.

## Gap Analysis
Which characters docutils treats as blank, and where else `omega-rst` tests for
blank lines or indentation. The oracle does not report this on the corpus, so
the corpus holds no such line.

## Acceptance criteria
- The reproduction reads as a paragraph and a tip directive, as in docutils.
- A test covers the characters docutils strips, and `tools/rst_oracle.py` agrees
  on a corpus file holding one.

## Next Actions
1. Check `str.split`/`str.rstrip` behaviour in docutils' line splitting, then
   fix the blank-line test in `omega-rst`.
