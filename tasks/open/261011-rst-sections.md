Filed as: 261011-rst-sections
FKA:
AKA: rst section titles; transitions; adornments; rst paragraphs
Legacy index:

keywords: rst, implementation, active, correctness, trivia

Parent: `261011-omega-rst-parser`
Depends on: `261011-rst-docutils-oracle`
Blocks:
Blocked by:
Related:

# omega-rst: section titles, transitions, paragraphs

Recognize section titles (underlined, and over- plus underlined) and transitions exactly as docutils' parser does, plus top-level paragraphs as the fallback for other text, test-first against the oracle.

## Current Reality
- observed: the CST has only `LINE` nodes; `tools/rst_oracle.py` reports 0/14 files matching docutils.

## Desired Reality
- `SECTION_TITLE` (flat, per the parent's decision), `TRANSITION`, and `PARAGRAPH` nodes; adornment lines carry an `ADORNMENT` token; trailing whitespace becomes its own `WHITESPACE` token on every line.
- Malformed titles that docutils turns into errors (lines swallowed, no paragraph) become an `ERROR` node that holds the bytes and stays out of the outline.
- Every outline divergence the oracle reports is now *past* the first title or transition it meets.

## Known Facts / Assumptions / Unknowns
Rules, read from docutils 0.23 `parsers/rst/states.py` (`Body.line`, `Text.underline`, `Text.text`, `Line.*`):
- adornment characters: printable 7-bit non-alphanumerics (`!`-`/`, `:`-`@`, `[`-`` ` ``, `{`-`~`), one character repeated, at column 0, trailing spaces allowed.
- underlined title: column-0 text line + adornment line. If the title is wider than the underline: an underline under 4 characters makes it a paragraph; otherwise it's still a title (warning only). Width is display columns (East Asian wide = 2).
- overlined title: adornment, title (may be indented), then an underline equal to the overline after trimming. Missing or mismatched underline, or end of input after the title: an error if the overline is 4+ characters (lines swallowed), otherwise ordinary text.
- adornment directly followed by another adornment line: error (4+), else text.
- transition: adornment line of 4+ characters followed by a blank line or end of input; shorter is text.
- paragraph: column-0 lines until a blank or indented line; adornment lines inside it are just text.
- docutils expands tabs and strips trailing whitespace before parsing; titles are only recognized at top level (nesting comes later).
- assumption: line splitting matches docutils for `\n`, `\r\n`, `\r`. Python's `splitlines()` also splits on `\v`, `\f`, `\x1c`–`\x1e`, `\x85`, ` `, ` `; the lexer doesn't. Not in the corpus; noted as a possible deviation.

## Evidence
Unit tests for every rule above, written before the parser; losslessness properties still pass; the oracle's score and matched-block count go up.

## Next Actions
- Write the rule tests, then the block pass.
