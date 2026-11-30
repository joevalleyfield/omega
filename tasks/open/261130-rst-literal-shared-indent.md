Filed as: 261130-rst-literal-shared-indent
FKA:
AKA: code block indentation lost through rST; shared indentation in literal blocks

keywords: rst, encoding, investigation, active, correctness, roundtrip, escape-hatch

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection` (closed)
Blocks:
Blocked by:
Related: `261130-carried-text-in-containers`

# Keep a code block's shared indentation through rST

A Markdown code block whose non-blank lines are all indented loses the shared
indentation on a trip through rST, with nothing reported.

## Current Reality
- observed (2026-11-30, at `444c402b`, engineer and then PM): a fenced block
  with the lines `  a` and `    b`, at the top level of a Markdown file, is
  written by `omega view --as rst` as `::` followed by those lines indented
  further. `omega view --as md` of that result gives `a` and `  b`. Both
  commands succeed.
- This changes the code's literal text, and breaks the decided law
  `F → Ω → G → Ω → F = id` without naming a loss.
- No corpus or project document reported it: the cross-format corpus test
  passes.
- observed (engineer, 2026-11-30): a throwaway survey met the same loss in a
  quoted reference definition with an indented second line (CommonMark) and in
  a `<pre>` split in a list item (Pandoc flavor).

## Desired Reality
The code's text survives the round trip byte for byte, or the view refuses or
names the loss.

## Known Facts / Assumptions / Unknowns
- inferred: an indented rST literal block can't spell shared indentation,
  because its reader removes the indentation that the lines have in common.
  The rST projector writes such a block anyway.
- unknown: which rST spellings could hold it. Not yet checked against
  docutils: a quoted literal block, a `code` or `code-block` directive
  (opaque to Ω today), or a carrier.
- unknown: whether other projected constructs that become literal blocks (math,
  locked blocks, carried text) share the fault.

## Investigations
Follow the escape ladder in AGENTS.md: measure what docutils reads for each
candidate spelling before choosing one or refusing.

## Evidence
- A test, seen failing first, that runs code blocks with shared indentation
  (spaces and tabs, blank lines, at the top level and in containers, LF and
  CRLF) Markdown → rST → Markdown and compares the code's text.
- The docutils reading of the rST view, and the view read by hand.
- `scripts/check.sh`.

## Open Fronts
- If every holding spelling needs new carrier syntax, its design may need the
  user (Q12).

## Next Actions
- Measure the candidate rST spellings, then write acceptance criteria.
