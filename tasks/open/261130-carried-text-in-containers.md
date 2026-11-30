# Keep a carried construct's indentation inside containers

Filed as: 261130-carried-text-in-containers
FKA:
AKA: block quote carrier indentation; opaque text changed across formats

keywords: markdown, implementation, active, correctness, roundtrip, escape-hatch, opaque

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261129-foreign-view-writes`

## Current Reality
- observed (2026-11-30): an rST directive in an indented block, viewed as
  Markdown and read back, loses indentation relative to the directive. Exit
  status is 0 and nothing is reported.

  ```text
  Intro.

     .. image:: gnu.png
        :width: 40

  After.
  ```

  `omega view --as md`, then `omega view --as rst` of the result, puts the
  option one column inside `..` where it was three.
- observed: `261129-foreign-view-writes` saw this because its write check
  refused such blocks (11 `Untranslatable` refusals of view edits into
  Markdown), and listed it under Open Fronts without a cause. No task covered
  it.

## Desired Reality
The text a construct carries is the same wherever the carrier sits: at the top
level, in a block quote, in a list item, or in any nesting of those. The
decided law `F → Ω → G → Ω → F = id` holds for it, or the difference is named.

## Acceptance criteria
- [ ] The cause is recorded.
- [ ] A test runs rST and Markdown constructs inside containers (block quotes
  at several indents, list items, nested lists, quotes in lists and lists in
  quotes, a definition body, a block after another in a container; LF and
  CRLF) through `F → G → F`, and compares meaning, carried text included, at
  `G` and again at `F`. It is seen failing before the fix.
- [ ] Every case in that matrix passes, or is listed by name with its reason
  and pinned so that a change in either direction shows.
- [ ] The reason the corpus round trip and the write law didn't report this is
  recorded.
- [ ] `omega view` output has been read in both directions.
- [ ] `scripts/check.sh` passes.

## Out of scope
- New carrier syntax, styles, loss codes, semantic-equality rules (Q7, Q12).
- Changes to the Markdown parser (`panache-omega`).
- Native (not carried) constructs that cross formats differently.
