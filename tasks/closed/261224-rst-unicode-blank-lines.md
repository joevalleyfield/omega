Filed as: 261224-rst-unicode-blank-lines
FKA:
AKA: thin space blank line; U+2009; directive read as text after a whitespace line
Legacy index:

keywords: rst, inception, correctness, fidelity, corpus, historical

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

## Cause
`SrcLine::new` (`crates/omega-rst/src/lib.rs`) trimmed only spaces and tabs.
docutils' `string2lines` calls `str.rstrip` on every line, so the difference was
wider than blank lines: a no-break space after `::`, `..`, an underline or a
bullet broke those too.

## Decisions
- **decided (cycle):** Ω strips what docutils strips, at the end of every line and
  not only on blank ones (README, "Unusual spaces in rST"; test
  `a_space_of_any_kind_at_the_end_of_a_line_is_as_a_plain_one`).
- **decided (cycle):** the residual stores these characters as spacing, so
  `omega style` and `omega format` take files that hold them.

## Evidence
*Observed*, 2026-12-25:
- 24 shapes with each of 17 characters, compared with docutils by
  `tools/rst_oracle.py`: 68 of 408 files matched before, 408 after.
- Of 242 third-party rST files, one outline changed: `mathematics.rst` now matches
  docutils in all 280 blocks, where it diverged at block 17.
- `corpus/rst/adversarial/unusual-spaces.rst` matches docutils (19 blocks).
- An unedited Markdown view saved back gives every probe file byte for byte.
- Found on the way and fixed: list spacing across views, and the invisible space
  kept at the end of a title or paragraph.

## Closure
Closed 2026-12-25: the acceptance criteria are met.

## Open Fronts
- A line-separator character (U+001C to U+001E, U+0085, U+2028, U+2029) after
  text or inside it: docutils ends the line there and Ω doesn't. This was so
  before. It is in README's limits.
