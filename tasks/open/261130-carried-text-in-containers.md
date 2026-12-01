# Keep a carried construct's indentation inside containers

Filed as: 261130-carried-text-in-containers
FKA:
AKA: block quote carrier indentation; opaque text changed across formats

keywords: markdown, implementation, active, correctness, roundtrip, escape-hatch, opaque

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261129-foreign-view-writes`, `261013-panache-local-fixes`, `261126-lossy-markdown-parses`

## Current Reality
- observed (2026-11-30, after the fix below): carried text keeps its
  indentation in the containers tested, except a block quote two or more lists
  deep, where the Markdown parser doesn't read the carrier (Open Fronts). That
  case still changes the document with nothing reported, so the task stays
  open.

As found:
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
- [x] The cause is recorded.
- [x] A test runs rST and Markdown constructs inside containers (block quotes
  at several indents, list items, nested lists, quotes in lists and lists in
  quotes, a definition body, a block after another in a container; LF and
  CRLF) through `F → G → F`, and compares meaning, carried text included, at
  `G` and again at `F`. It is seen failing before the fix.
- [x] Every case in that matrix passes, or is listed by name with its reason
  and pinned so that a change in either direction shows.
- [x] The reason the corpus round trip and the write law didn't report this is
  recorded.
- [x] `omega view` output has been read in both directions.
- [x] `scripts/check.sh` passes.

## Out of scope
- New carrier syntax, styles, loss codes, semantic-equality rules (Q7, Q12).
- Changes to the Markdown parser (`panache-omega`).
- Native (not carried) constructs that cross formats differently.

## Known Facts / Assumptions / Unknowns

**Cause** (observed). `omega-md` removes container prefixes from a construct's
lines and then removes indentation. In two places, `decode::decode_carrier`
(rST carried in Markdown) and `decode::raw_text` (the text of a Markdown
construct that is opaque, which the rST view then carries), the amount to
remove was the construct's column in the source. In a block quote that column
includes the `> `, which was already gone, so that many columns came off the
text's own indentation as well. A list item's indentation mostly stays in the
text, which is why lists alone looked right. A quote inside a list, or a list
inside a quote, was wrong too. The Markdown projector was right: cmark-gfm
reads the exact carried text in every generated view.

The loss could change structure, as suspected: when it reached the indentation
of a directive's options or body, they left the directive. For example the
option of an image in a list item in a quote became a field list, and a
`code-block` body indented by one column became a paragraph, which docutils
reports as "Content block expected".

**For Markdown constructs the loss was at the first reading.** An HTML block in
a plain quote whose later lines were all indented (a `<pre>`, say) lost that
indentation in `Tree::semantic` itself. `G` and the returned `F` then agreed
with the wrong text, so no comparison of readings could show it.

**What must be preserved.** The carried text, byte for byte: README
"Equality" has opaque nodes equal only that way, and `Tree::semantic` compares
it. How far the rST view indents a block quote (three columns in the source,
four in the view) is trivia: `Tree::semantic` doesn't record it, and the
carried text is relative to it. One exception in what docutils reads is under
Open Fronts (tabs).

**Why nothing reported it:**
- The corpus round trip (`cross.rs`) compares meaning, opaque text included,
  and would have failed on an affected document. No corpus or dogfood document
  is affected: all 119 Markdown and 18 rST files give the same `omega sem
  --values` and `omega view` output with the old and new binaries. The rST
  views of two corpus files hold three block carriers inside quotes, none with
  an indented body line (counted by a script, not kept).
- The decoder's unit test modelled a list item's indentation only, where the
  column was right.
- The write law (`putget.rs`) did meet it: the checked write refused 11
  hand-written rST blocks as `Untranslatable`, and the test pinned that count
  as expected. The cause wasn't looked into then.
- `omega view` doesn't check what it writes.

## Transformations
- `omega-md` `decode.rs`: `line_starts` gives the source column at which each
  unprefixed line starts; `raw_text` and `decode_carrier` measure indentation
  from it. No carrier syntax changed.
- `crates/omega-cli/tests/containers.rs`: constructs by containers, LF and
  CRLF, `F → G → F`. It compares meaning at `G` and `F`, and compares the
  carried text in a container with the same construct's at the top level, which
  is what shows a loss at the first reading. Also hand-written carriers (LF),
  and a test pinning the parser misreading below.
- `putget.rs` pins and the README table: rST into Markdown, hand-written, over
  a paragraph and inserted, each go from 425 to 436 of 448 accepted (bytes 351
  to 354, meaning 74 to 82). The 11 `Untranslatable` refusals are gone. No
  other count changed.
- README, "Carriers implemented (v0)": the existing rule about container
  prefixes now says that nothing else is removed, with what was observed. No
  new rule.

## Evidence

All observed 2026-11-30.
- `containers.rs` against the old `decode.rs` and `embed.rs`: the three tests
  of the fix fail (rST 340 cases under CommonMark, the first flavor tried; 72
  Markdown cases; the first hand-written case). With the fix: rST 792
  documents under CommonMark and again under GFM, no mismatch; Markdown 204
  documents, 17 pinned (CRLF inline HTML, below). Four tests pass.
- `OMEGA_LOCAL_PRECHECK=/nonexistent scripts/check.sh` in the sandbox: build,
  999 tests passed (0 failed, 4 ignored), Clippy, format, 136/136 identity
  round trips, oracle self-test (17 files, 0 failures); it stopped at the page
  test because Chrome doesn't start in the sandbox. `node tools/page_test.mjs
  target/debug/omega-block-view` outside the sandbox: 41 passed.

Throwaway surveys, not kept in the repository:
- **Wider matrix**, three flavors, old and new binaries, comparing readings:
  no case newly differs, and no remaining case changed how it differs.
- **Composed containers**, rST into Markdown: quotes, items, later blocks of
  items and `10.` items nested up to three deep, 10 constructs, 684 documents.
  cmark-gfm reads the exact carried text in all of them, with either binary.
  omega changed meaning in 187 with the old binary and 27 with the new, all 27
  being a quote two lists deep.
- **docutils** (full `publish_doctree`, pseudo-XML without source and line),
  original against rST → Markdown → rST over 874 generated documents: 188
  differ before, 10 after, all the `tabs` construct.
- **cmark-gfm HTML**, original against Markdown → rST → Markdown over 380
  generated documents: 73 construct-container pairs differ before, 38 after,
  none new. Apart from reference definitions, the rest are the same with
  leading whitespace ignored.

**Operator check.** `omega view` both ways on a made-up installation guide
(directives in quotes in lists, a comment with its own indentation) and
release notes (`<pre>` in a quote in a list), old and new, files read. The
carriers are the documented comments, with the indentation a reader of the
other format would expect inside them, so a Markdown reader can tell they are
one block to leave alone; they are invisible when rendered, as before. With the
two-deep quote left out, docutils reads the guide's round trip as it reads the
original; the old output lost a directive's options. The old release notes lost
the `<pre>` indentation, which is visible when rendered. With the two-deep
quote left in, the guide's `figure` still comes back broken. In the first
example above, docutils reads the old output like the original although the
carried bytes differed; the narrow `code-block` is one it didn't.

**Not verified:** real third-party documents with these shapes (none in the
repo); Pandoc itself on the carriers; tab-indented containers; locked blocks in
containers; the block view's handling of such blocks beyond its tests.

## Open Fronts

**Remaining case: the parser fork.** It was outside the write scope the PM gave
this cycle. No decision of the user's is known to be needed to attempt a fix.
- In a block quote two or more lists deep, Panache ends any HTML block after
  its first line, blank lines or not; the rest becomes paragraphs. cmark-gfm
  reads one HTML block. So `omega view --as md` writes a correct carrier that
  omega misreads, and `view` back to rST gives a different document with
  nothing reported. Reproduction (Markdown, no Ω syntax needed):

  ```text
  - a

    - b

      > <!-- plain
      > x
      > -->
  ```

  A different comment-based carrier wouldn't help, since any HTML block of
  several lines is affected. Refusing or reporting it in `omega view` would
  need the view to check its own output, which it doesn't do for anything yet.

**A second shape, one list deep** (observed 2026-12-01, PM review of
`261201-rst-tab-indent-in-containers`; found by generated input, and it needs
no tab). Panache also ends this HTML block after its first line, in CommonMark
and GFM, where `cmark-gfm` reads one HTML block:

```markdown
10. > <!-- x
    > delta
    >      alpha
    > -->
```

The same lines under a `-` item, or in a quote outside any list, are read
correctly. So is a `-` item's quote with no extra indentation inside the
comment. With `10. x`, a blank line and then the quote, it fails as above.
The cause is not analyzed, and which indentations and markers fail was not
measured. It is reached from rST: `10. ..`, a blank line, `      delta` and
`           alpha` (an empty comment, then a definition list in a block
quote) gives such a carrier, and viewing it back as rST gives an
`omega:md:HTML_BLOCK` directive holding the carrier, with both commands
succeeding.

Also observed that day: an ordinary rST quote that begins on the marker line
of a list two deep (`- - ..`, a blank line, two lines of text indented 7) is
written as `- - > delta` / `    > delta`, which Ω then locks, so the rST view
of it shows a literal block. The Markdown shape is listed in
`261126-lossy-markdown-parses`.

**Other defects met, not fixed** (none is about the container's indentation):
- **Native code block, silent:** a code block whose lines are all indented
  loses that indentation through rST at the top level (```` ``` ````, `  a`,
  `    b` comes back `a`, `  b`): the rST projector writes a literal block,
  which drops the indentation its lines share. This is the most serious of
  these. The wider survey also met it in a quoted
  reference definition with an indented second line (CommonMark) and in a
  `<pre>` split in a list item (Pandoc flavor).
- **CRLF in inline Markdown HTML:** the CR is dropped when the Markdown
  projector writes the paragraph. Pinned in `containers.rs`.
- **A Markdown view converted to CRLF:** a block carrier whose header line ends
  in CRLF isn't read as a carrier, so the rST view shows an `omega:md`
  HTML block in place of the rST. Whether CR in a carrier body is content or
  the file's line ending is the CRLF question already open in
  `261129-foreign-view-writes` (Q7, Q12).
- **Pandoc flavor:** a carrier on a list marker's line whose raw text has a
  blank line is read as a paragraph (66 generated cases, LF and CRLF counted
  separately). README says base64 is used there; `block_carrier` has no such
  condition (read from the code).
- **Reference definitions with a second line** are read differently inside
  containers (a following code block, or a paragraph), and the paragraph
  reading makes the round trip write the definition as literal text. Parser.
- **A block's own indentation** (an HTML block indented one to three columns)
  isn't part of its text, which changes what a `<pre>` renders. Existing
  convention, at the top level too.
- **Tabs in carried rST text:** the bytes are kept, but the rST view quotes a
  block at a different column, and docutils expands tabs to column stops, so it
  can read different spacing (Q7).

## Next Actions
- Fix the two-deep quote reading in the parser fork
  (`261013-panache-local-fixes`). As with earlier fork fixes, if it brings new
  failures, whether to land it is the user's call. Then move that
  container into the matrices, remove
  `a_quote_two_lists_deep_is_still_misread_by_the_parser` and the README
  sentence, and close this task.
- The code block indentation loss has its own task,
  `261130-rst-literal-shared-indent`.
