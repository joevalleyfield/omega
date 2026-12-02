# Keep a carried construct's indentation inside containers

Filed as: 261130-carried-text-in-containers
FKA:
AKA: block quote carrier indentation; opaque text changed across formats

keywords: markdown, implementation, historical, correctness, roundtrip, escape-hatch, opaque

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261129-foreign-view-writes`, `261013-panache-local-fixes`, `261126-lossy-markdown-parses`

## Current Reality
- observed (2026-12-02, after the parser fix below): carried text keeps its
  indentation in every container tested, a block quote two lists deep and a
  quote in a `10.` item included. Closed.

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
- Changes to the Markdown parser (`panache-omega`), until 2026-12-02, when the
  user's direction (forward, fix what Ω needs) made the one remaining fix
  in scope.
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
- 2026-12-02: `containers.rs` gained `quote-in-nested`, `quote-in-enumerated-10`
  (both directions) and, for Markdown, `quote-on-enumerated-10-line`; the test
  that pinned the two-deep misreading is removed. README: the sentence naming
  the misreading is gone from the status list and from "Carriers implemented".
- README, "Carriers implemented (v0)": the existing rule about container
  prefixes now says that nothing else is removed, with what was observed. No
  new rule.

## Evidence

**2026-12-02 (parser fix, observed).** `containers.rs` against the parser
before the fix (`omega-pre-html-in-indented-quote`, `64f9c376`): Markdown
into rST fails 30 cases, rST into Markdown 84 cases (the new containers, LF
and CRLF, over every construct). With the fix: rST 880 documents per flavor
(CommonMark and GFM), Markdown 240, no mismatch beyond the 20 pinned CRLF
inline-HTML ones; all three tests pass. The fork's `cargo test --workspace`:
7224 passed, 0 failed, 10 ignored; clippy and fmt clean.
`tools/md_parse_check.py run` over 10,780 real documents (release), before and
after: identical summaries and identical failing-document lists in all three
flavors; `omega tree` of the 127 repository Markdown files in three flavors
(381 pairs) identical. Over 2,982 generated documents (quote and list
containers to three deep, seven HTML block shapes), 588 read differently, 576
now match cmark-gfm's counts of quotes, lists, items and paragraphs, none newly
differ, 12 still differ (an indented line after a blank in a quote in a `10.`
item, read as a paragraph where cmark-gfm reads code; one paragraph fewer than
before). Nothing else about any real document changes.

**Operator check, 2026-12-02.** `omega view` both ways on a made-up install
guide (an image and a note in a quote two lists deep, a `code-block` in a quote
in a `10.` item) and on release notes (comments in a quote two lists deep and
in a quote on a `10.` marker's line). Before: the guide came back with all
three directives replaced by `omega:md:HTML_BLOCK` directives holding the
escaped carrier; the notes lost the blank lines' places and the indentation
inside the comments, and `-->` came back backslash-escaped. After: the Markdown
view is the documented carrier in a `>` quote, indented as a Markdown reader
expects; the guide goes back to rST with its directives intact (carried text
byte-identical, `omega sem --values` equal apart from offsets; the quote sits
three columns further in, which is trivia), and the notes come back identical
to the original, byte for byte.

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

**Resolved (2026-12-02): the parser fork.** In a block quote two or more lists
deep, Panache ended any HTML block after its first line, blank lines or not;
the rest became paragraphs, where cmark-gfm reads one HTML block. So `omega
view --as md` wrote a correct carrier that omega misread, and `view` back to
rST gave a different document with nothing reported. Reproduction (Markdown, no
Ω syntax needed):

```text
- a

  - b

    > <!-- plain
    > x
    > -->
```

**The second shape, one list deep** (observed 2026-12-01, PM review of
`261201-rst-tab-indent-in-containers`; found by generated input, no tab needed)
was the same fault:

```markdown
10. > <!-- x
    > delta
    >      alpha
    > -->
```

- **Cause** (observed 2026-12-02): `parse_commonmark_html_block` checked each
  continuation line for quote markers on the raw line, with
  `count_blockquote_markers`, which reads at most three columns of indentation
  before a marker. A list item whose content column is four or more (`10.`, or
  any item inside another item) puts the marker past that, so every line
  looked unquoted, hence lazy, and raw HTML takes no lazy continuation. This
  was never about the marker or the blank line.
- **Measured before the fix** (CommonMark, a three-line comment in one quote,
  six markers, quote on the marker line or on its own line, 0 to 2 columns
  inside the quote, with and without an indented line; 1,008 inputs): one list
  deep it failed only for `10.` and `10)` (24 of 24 each); two lists deep it
  failed for every marker (all 432 own-line inputs).
- **Fix:** draft 19 of the parser fork (`c3c0ec32`, `ContainerPrefix::
  strip_through_quote_markers`), which reads the list indent before a marker
  as real whitespace of any width. After it none of those fail. The fork's
  `omega` is at `c3c0ec32` locally; the push waits for the PM.
- A quote that begins **on the marker line of a list two deep** (`- - > x`)
  is a different fault, still present: the tree drops bytes there, and an
  ordinary rST quote written that way (`- - ..`, a blank line, text indented 7)
  is written as `- - > delta` and then locked. It's listed in
  `261126-lossy-markdown-parses`; the matrices here don't include it.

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
- None for this task. The code block indentation loss has its own task,
  `261130-rst-literal-shared-indent`; the two-deep marker-line quote is in
  `261126-lossy-markdown-parses`.
