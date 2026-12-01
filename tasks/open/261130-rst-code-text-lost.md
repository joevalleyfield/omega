Filed as: 261130-rst-code-text-lost
FKA:
AKA: tabs in code through rST; trailing whitespace in code; empty code block dropped

keywords: rst, encoding, investigation, inception, correctness, roundtrip, escape-hatch

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261130-rst-literal-shared-indent`

# Keep the rest of a code block's text through rST

Some code text still changes on a trip from Markdown through rST, with nothing
reported.

## Current Reality
observed (2026-11-30, engineer, while working on
`261130-rst-literal-shared-indent`). `omega view --as rst` of a fenced block,
read back by Ω:

| Code | Comes back as |
|---|---|
| a tab, anywhere (`a`, tab, `b`; Makefile or Go indentation) | spaces, as many as reach the next tab stop: counted from the column the rST view put the line in for a literal block, and from the code's own first column in the `code` directive used when every line begins with a space |
| spaces at the end of a line | removed |
| a line holding spaces alone | an empty line |
| blank lines at the start or end of the code | removed |
| an empty code block, or one of blank lines alone | no block at all |

`code_text_that_rst_still_loses` in
`crates/omega-cli/tests/code_indent.rs` pins these (through Ω's readers, LF).

Also observed with the same probe, not pinned:
- A code line holding U+0085, U+2028 or a form feed: docutils 0.23 treats the
  first two as line ends, so it shows different code from the rST view. Ω reads
  U+0085 and U+2028 back as written, so the two readers disagree. Ω reads a
  form feed as a space.
- Lines that begin with U+3000: docutils counts it as indentation in a literal
  block and removes what the lines share. Ω's rST reader counts spaces alone,
  so it disagrees with docutils on `::` blocks like that.

## Desired Reality
The code's text survives the round trip byte for byte, or the view refuses or
names the loss.

## Known Facts / Assumptions / Unknowns
- observed: docutils expands tabs and strips lines on the right before parsing,
  and drops blank lines at the ends of a literal block or directive content. Ω
  follows it (L10).
- inferred: no native rST spelling that docutils reads can hold these, so Ω
  would need to read some block's bytes itself, past what docutils reads.
- proposed (engineer's idea, not measured for these cases): a marker comment
  over a visible literal block, as locked Markdown text has, which records how
  to get the bytes back. An rST reader would still see the code. The other
  choice is the block carrier, which keeps the bytes but hides the code from
  an rST reader. Choosing may need the user (Q7, Q12).

## Next Actions
- Measure what docutils shows under each candidate, then triage. Tabs are
  likely the most common case in real code (not measured).
