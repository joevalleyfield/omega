Filed as: 261223-attributes-and-escapes-still-unread
FKA:
AKA: pandoc heading attributes; inline code attributes; rst escaped space at a paragraph edge
Legacy index:

keywords: model, markdown, rst, fidelity, correctness, investigation, follow-on

Parent: `261011-omega-requirements`
Depends on: `261222-md-text-missing-from-meaning` (closed)
Blocks:
Blocked by:
Related: `261205-rst-view-silent-meaning-changes`

# Attributes and escapes the front ends still read wrongly or leave out

## Current Reality

Observed on 2026-12-23 while closing `261222-md-text-missing-from-meaning`,
which fixed the info string, link attributes and referenced blanks. These are
of the same family and are not fixed.

**Left out with no diagnostic**:
- Pandoc heading attributes: `# T {#id .c}` read with `--flavor pandoc` has the
  title `T` and nothing else, and `view --as rst --flavor pandoc` prints `T`.
  `T {#id}` over `===` is the same. Real Pandoc documents have these.
- rST's escaped space at an edge of a paragraph: `\  a` is ` a` to docutils
  0.23 (`'\x00  a'` in its tree), and Ω reads `a`. `a \ ` is the same at the
  other end.

**Read as something else**:
- Pandoc inline code attributes join the code: `` `c`{.x} `` is the code value
  `c{.x}`.
- Pandoc attributes after an autolink (`<http://a.example>{.x}`) are read as
  text.
- A fence's language is not decoded: `` ```f&ouml;&ouml; `` has the language
  `f&ouml;&ouml;`, which cmark-gfm shows as `föö`. The same holds for `info`,
  which is kept as written on purpose.
- In CommonMark and GFM, Markdown inside a quoted attribute value after a link
  (`{k="*a*"}`) is read as plain text, where cmark reads emphasis.

**Reported, not carried**: a space at an edge of a link's text (`[a ](u)`)
prints `rst/meaning-changed`; the `omega-nest` carrier could hold it, as it
does for emphasis.

## Desired Reality

Each of the above is read as the format's reference reader reads it, and held
or reported.

## Gap Analysis

- A heading's meaning has no place for attributes.
- The parser fork's handling of code-span and autolink attributes in Pandoc is
  not checked.
- `omega-rst` trims after removing escapes.

## Acceptance Criteria

- Each case above has a test, and either crosses the other format and comes
  back, or is recorded here as accepted with a reason.

## Next Actions

Proposed. Pandoc heading attributes first, as they are the case most likely in
a real document: an `attributes` attribute on the section, carried the way a
link's is.
