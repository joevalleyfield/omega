Filed as: 261130-rst-code-text-lost
FKA:
AKA: tabs in code through rST; trailing whitespace in code; empty code block dropped

keywords: rst, encoding, investigation, follow-on, correctness, roundtrip, escape-hatch

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`
Blocks:
Blocked by:
Related: `261130-rst-literal-shared-indent`, `261201-rst-tab-indent-in-containers`

# Keep the rest of a code block's text through rST

Some code text still changes on a trip from Markdown through rST, with nothing
reported.

## Current Reality
Since 2026-12-02 (third slice, below) whitespace at the end of a line, lines of
whitespace between lines of code, and code made of whitespace alone (an empty
block included) are kept through rST. Since 2026-12-01 (second slice) tabs
inside lines and blank lines at the ends are too. **Still lost, with nothing
reported:** the whitespace of a line of whitespace alone at the very start or
end of the code (the line is kept, as an empty one); form feeds and vertical
tabs (written as spaces); the characters docutils ends a line at (U+0085,
U+2028 and the like) at the end of a line (dropped; inside a line they are
still read differently by docutils). The table below is the state as found on
2026-11-30; the first four rows no longer hold, except as just said.

As found:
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

## Second slice
Claimed 2026-12-01 (engineer, unattended cycle): tabs, and blank lines at the
ends of code that has other lines. Trailing whitespace, lines of spaces,
empty code and the line-boundary characters are measured and recorded here,
not built.

## Acceptance criteria (second slice)
- [x] The docutils reading of each candidate spelling is recorded.
- [x] README defines each spelling and what Ω reads from it, labelled
  proposed, with its cost, what an editor can do to it, and how to remove it.
- [x] A test runs code with tabs (leading, interior, alone among spaces, with
  shared indentation) and with blank lines at its ends, in every Markdown
  spelling and container of `code_indent.rs`, under CommonMark, GFM and
  Pandoc, with LF and CRLF, through Markdown → rST → Markdown, comparing code
  text and meaning at each stage. Seen failing before the fix.
- [x] Hand-written rST: a directive is read as code only when it is,
  character for character, what the view would write. Near misses, among them
  what an editor makes by converting tabs to spaces or indentation to tabs,
  stay opaque and survive rST → Markdown → rST exactly (those with a tab in a
  container's indentation don't, as before this slice:
  `261201-rst-tab-indent-in-containers`). The test of accepted forms was seen
  failing first; the near-miss test passed before the fix, and its container
  case fails without the new check.
- [x] docutils reads the generated views with no message, and shows the code
  with each tab expanded and the end blank lines gone, and nothing else
  changed. Checked over generated input, as is Ω's reading of generated
  hand-written near misses against docutils'.
- [x] `omega put` and the block view are checked on the new spellings.
- [x] What remains lost is pinned by a test, and this task records the
  measured options for it.
- [x] `omega view` output is read in both directions on a realistic document.
- [x] `scripts/check.sh` and `tools/rst_oracle.py` pass.

## Measurements (2026-12-01)
observed: docutils 0.23 without Pygments, `publish_doctree`, throwaway
scripts. docutils preprocesses the whole file (`string2lines`): it splits
lines, expands tabs to multiples of 8 counted from the start of the file's
line, and strips each line on the right. This happens before any construct is
parsed, so no native spelling shows a tab or trailing whitespace as such.

| Spelling | docutils reads |
|---|---|
| `::` literal block with tab characters | expanded, shared indentation removed |
| `.. code::` with `:class:`, tab characters | expanded from the file column, shared indentation kept, no message |
| `.. code::` with `:tab-width: 4` | error: no such option; the directive is shown as source |
| trailing space, or a line of spaces, in a directive | stripped |
| blank lines at the ends of directive content | dropped, no message |
| directive with no content, or blank lines alone | error "Content block expected"; the directive is shown as source |
| `::` with nothing after it | warning "Literal block expected"; no block |
| class names `omega-tabs-3`, `omega-blank-after-1`, also on a continuation line | accepted, no message |
| U+2028 inside a directive line | read as a line end; a warning follows |

How many columns a leading tab is shown as depends on where the block is:

| Where the block is | `::` block | directive, 3 in | directive, 8 in |
|---|---|---|---|
| top level | 4 | 5 | 8 |
| bullet item | 2 | 3 | 6 |
| `10.` item, quote, nested bullet | 8 | 1 | 4 |
| item in a quote | 6 | 7 | 2 |

## Decisions
- proposed (engineer, 2026-12-01): README, "Tabs and blank lines at the ends
  of code in rST". Tab characters stay in the content of `.. code::`. docutils
  doesn't show the difference between a tab and its expansion, so the code
  itself is the inert place. A class counts the tabs, and classes count the
  blank lines at each end, which aren't written. The cost and how to remove it
  are in the README.
- The tab form is indented 8, so that top-level code is shown as 8-column tab
  stops show it. In a container a first tab is shown as another width, and in
  an item in a quote it is 2, shallower than four spaces. Native rST at those
  columns does the same. A spelling that doesn't depend on its position can't
  avoid it.
- The tab count is there for editor damage. Without it, an editor that expands
  some tabs would leave a form read as code with spaces. With it, any change in
  the number of tabs, or the 8-space indentation turned into a tab, leaves an
  opaque directive. A change that keeps the number is read as the file says.
- Passed over: raw tabs in a `::` block, read literally (changes the meaning of
  existing hand-written rST); a comment recording tab positions over expanded
  spaces (an edit to the code, such as deleting a line, can leave the record
  pointing at other lines; guarding it with a digest would make any edit in rST
  turn the block into a directive).
- A tab in the indentation that belongs to the container of a directive leaves
  the directive opaque. Ω's dedent removes such a tab whole, so it would
  otherwise read code that docutils reads differently
  (`261201-rst-tab-indent-in-containers`, the same fault for opaque blocks).
  Since 2026-12-01 the dedent keeps the columns such a tab reaches, and the
  directive stays opaque only where a tab reaches past its column (that
  task's Decisions).

## What remains: options and recommendation
Built 2026-12-02 (third slice, below): trailing whitespace by option 1, and
whitespace-only blocks by the block carrier. What is still open is the
line-boundary characters and whitespace-only lines at an end of the code.
The text below is as written on 2026-12-01.

**Tentatively decided (user, 2026-12-01: "go for it"):** the recommendations
below. Trailing whitespace uses option 1, and a block of whitespace alone uses
the block carrier holding the Markdown fence. Work may build on them; revisit
on evidence or cost. The README is updated as each lands.

**Whitespace at the end of a line** (and lines of whitespace alone). docutils
strips it in every form.
1. Keep the characters in the directive and count them in a class, as for
   tabs. The code stays visible, shown stripped. An editor that strips
   trailing whitespace on save, a common setting, would turn the block into an
   opaque directive in Ω's reading. That can be detected, but a routine save
   would do it, with nothing visible changed in the file. Not measured:
   whether `omega-rst`'s raw text keeps trailing whitespace on a directive's
   last line.
2. Record line numbers and characters in class names or a comment, over
   stripped lines. It doesn't depend on invisible characters, but an edit that
   moves lines can apply the record to the wrong line unless a digest guards
   it, and then any edit in rST turns the block into a directive.
3. The block carrier. Exact, and safe from editors if it escapes or counts the
   whitespace, but an rST reader sees no code.
4. Leave it, and name the loss once there are loss codes.

Recommendation (engineer's idea): option 1, because a change that can be
detected is better than the present silent one, and it reuses one mechanism.
**Blocker:** the user's say on whether a spelling that an ordinary save can
turn into a directive is acceptable.

**A code block with nothing but whitespace.** docutils has no native empty code
block (measured above), so any spelling is a comment of some kind: the block
carrier, or a marker comment. An rST reader would see nothing, and there is no
code to see. Recommendation (engineer's idea): the block carrier holding the
Markdown fence. **Blocker:** a Markdown carrier for a construct that both
formats have is a choice about the Ω flavor (Q12).

**U+0085, U+2028 (and U+3000 indentation).** docutils reads other lines than
the code has in a native spelling, so it can't show the code as written. The
choices are a carrier (hidden from the rST reader) or a named loss. No
recommendation; how common they are isn't measured.

## Transformations (second slice)
- `omega-rst` `carrier.rs`: `code_directive` returns the directive for code
  with shared indentation, tabs or blank ends, and nothing otherwise;
  `decode_code_directive` accepts what it writes.
- `omega-rst` `project.rs`: uses it. `embed.rs`: leaves opaque a directive with
  a tab in its container's indentation.
- Tests: `code_indent.rs` (tab and blank-end matrices, spelling, hand-written
  and editor-damaged forms, remaining losses); `putget.rs` (one new case; three
  pinned refusal counts each fell by one, all from the code block in
  `corpus/md/harvested/antigravity-04.md` that begins with a blank line).
- README: the two spellings, the mismatch matrix row, the list of known silent
  changes.

## Evidence (second slice)
All observed 2026-12-01.

- Before the fix, five tests in `code_indent.rs` failed; the tab matrix in
  3168 of 3168 documents and the blank-end matrix in 1620 of 1620. The
  near-miss test passed then, as a guard; with the container-tab check
  disabled it fails. With the fix all 12 tests in the file pass.
- Generated Markdown (random code lines with tabs and blank ends, ten
  containers, three flavors), three seeds of 1500: 4492 documents checked (8
  skipped where the Markdown parser doesn't read the code as generated), no
  failure. Ω reads the code at each stage, and docutils shows it with each tab
  expanded and the end blank lines gone, with no message at level 2 or above.
  A further seed with trailing whitespace added: 1483 checked, no failure
  against the code with its lines stripped (code with both keeps its tabs).
- Generated hand-written directives of near shapes, three seeds of 2500: 534
  read as code, each agreeing with docutils, with no message at level 2 or
  above, and returned exactly by rST → Markdown → rST. 296 others didn't
  return exactly; each also fails with the parent build
  (`261201-rst-tab-indent-in-containers`). The rest returned exactly.
- `omega put`, compared with the parent build: an edit to a tab block in its
  rST view is now written (it was refused as hidden); Markdown code with tabs
  can be written into an rST file over a paragraph. Over a block that `::`
  introduces, a bare `::` included, it is refused, as before. If the view's
  tabs are expanded first, `put` stores the whole directive, carried, in place
  of the code block.
- Block view on an rST file with the spelling (server driven over HTTP): the
  block is `code`, and its text is the directive's source. Editing a tab line
  kept it code; adding a tab line without changing the count, or expanding the
  tabs, made it a directive, with no message. Move up, move down and delete
  kept the bytes. Wrapping it in a quote or list worked between two
  paragraphs (the same wrap of a plain `::` block was refused); where the code
  followed a list, wrapping was refused.
- Operator check: a made-up guide (Makefile, Go, expected output ending in a
  blank line in a numbered item, a quoted rule, output with trailing spaces)
  viewed both ways and read. Markdown → rST → Markdown now differs from the
  source only in the dropped languages and the trailing spaces (still lost).
  The parent build also changed every tab and dropped the blank line. docutils
  shows each block, a first tab as 8 columns at the top level and 4 in the
  quote, with no message at level 1; its HTML writer keeps the class names on
  `<pre>`.
- `OMEGA_LOCAL_PRECHECK=/nonexistent scripts/check.sh` in the sandbox: build,
  1012 tests passed (0 failed, 4 ignored), Clippy, format, 139/139 identity
  round trips, oracle self-test (17 files, 0 failures); it stopped at the page
  test because Chrome doesn't start in the sandbox. `node tools/page_test.mjs
  target/debug/omega-block-view` outside the sandbox: 41 passed.
  `python3 tools/rst_oracle.py`: 17/17 files match.

**Not verified:** Sphinx, GitHub or other renderers; docutils with Pygments;
rST linters on tab characters; a real editor's tab conversion (simulated by
editing the text); the block view's page in a browser with the new spelling.

## Third slice (2026-12-02, engineer, unattended cycle)
Claimed on the user's tentative decision of 2026-12-01 ("go for it" on the
recommendations under "What remains"): trailing whitespace in the directive,
counted in a class; a block of whitespace alone in the block carrier holding
the Markdown fence.

Acceptance criteria:
- [x] README, "Tabs, whitespace at the end of a line and blank lines at the
  ends of code in rST" and "Code made of whitespace alone in rST", define the
  spellings and what Ω reads, labelled proposed, with cost, editing and removal.
  (Written before the code.)
- [x] A test runs code with trailing whitespace (spaces, tabs, Unicode
  whitespace, lines of whitespace between code lines, with tabs, shared
  indentation and blank ends) and code of whitespace alone, in every Markdown
  fence spelling and container of `code_indent.rs`, under CommonMark, GFM and
  Pandoc, LF and CRLF, `md → rst → md`. Seen failing before the fix: 2268 of
  2268 and 3564 of 3564 documents.
- [x] Hand-written directives with the class are read as code when exactly as
  the view writes them; editor damage (stripped whitespace, wrong or absent
  count) stays opaque and returns exactly. A hand-written carrier of the md
  kind `CODE_BLOCK` is code only when it is exactly what the view writes.
- [x] docutils reads the generated views with no message and shows the code
  stripped, with tabs expanded (measured, below); the carrier shows no code.
- [x] `omega put` writes both spellings into an rST file (`putget.rs`).
- [x] What still isn't held is pinned by `code_text_that_rst_still_loses`.
- [x] `omega view` read both ways on a realistic document.
- [x] `scripts/check.sh` and `tools/rst_oracle.py` pass.

Decisions made inside the slice (**proposed**, engineer):
- `omega-trail-N`: N is the number of whitespace characters (Python's
  `str.strip` set) ending the content lines, a line of whitespace alone
  counting whole. A trailing tab counts here and in `omega-tabs-N`. The
  directive's indentation is 8 where it holds a tab (as before), else 3.
- Observed: `omega-rst` ends a directive's raw text at its last line with
  text, so trailing whitespace on that line is kept, but a whitespace-only
  last line is not. A whitespace-only line at either end of the code therefore
  can't be written in the directive; it counts as a blank end line and its
  whitespace is lost. Options (not built, for the user): (a) accept and name it
  once there are loss codes; (b) send any code with such an end line to the
  block carrier, which would hide that code from an rST reader; (c) record the
  end lines' characters in the class names (more mechanism). An idea of mine:
  (a), since such lines are rare, and (b) hides real code for a trailing blank.
- Characters docutils ends a line at are dropped from the end of a line (as
  before, when all trailing whitespace was), and form feeds and vertical tabs
  are spaces, not kept.
- The carrier's fence holds the code's language when it is a single word that
  can follow backticks (it survives, which other code languages don't in rST);
  otherwise it is not written, like every code language in rST.
- The carrier's reader makes a `CODE_BLOCK` node (with `value`, `language`)
  only from text exactly as written; any other carrier of that kind is opaque.
  Markdown reads such a hand-written carrier as the Markdown it holds.

Evidence (observed 2026-12-02):
- `code_indent.rs`: 16 tests pass (were 12; six of them fail on the parent
  build). Matrices: trailing 2268 documents, whitespace alone 3564, tabs 3168,
  blank ends 1620, shared indentation 3558 (all pass).
- Generated Markdown (random lines from nine whitespace-heavy pieces; four
  containers; some blocks whitespace-only), three seeds of 1500, each through
  `omega view --as rst` then `--as md`, read with `omega sem --values`: 4500
  documents; per seed about 1050 directives, 390 carriers, 50 literal blocks.
  Ω's code equals the expected text (end whitespace-only lines emptied) at
  both stages in all 4500. docutils 0.23 gave no message at level 2 or above
  in any. For the top-level documents (833 with text) docutils' literal block
  matched the computed display in all but 3, each a plain literal block whose
  first character is U+00A0 (an artifact of my expectation, unchanged code
  path, not touched by this slice). The carrier shows docutils no literal
  block (checked on its top-level cases).
- Operator check on a made-up guide (Makefile with trailing spaces and tabs, an
  empty block, a blank-line block in a numbered item, output with a trailing
  space): the rST reads as intended, the carrier's comment shows the fence, and
  Markdown → rST → Markdown returns the code unchanged (languages dropped as
  before, except the carrier's).
- `OMEGA_LOCAL_PRECHECK=/nonexistent scripts/check.sh` in the sandbox: build,
  1026 tests passed (0 failed, 4 ignored), Clippy, format, 144/144 identity,
  oracle self-test, then Chrome did not start in the sandbox. Outside it,
  `node tools/page_test.mjs target/debug/omega-block-view`: 41 passed.

**Not verified:** Sphinx or other renderers; rST linters on trailing
whitespace; editors that strip whitespace on save (simulated by editing the
text); the block view's page with the new spellings; docutils with Pygments.

## Next Actions
- tentatively decided (user, 2026-12-02): drop by default. The whitespace of a
  line of whitespace alone at the very start or end of code is not carried
  through rST; it becomes a named loss once loss codes exist (option 1). The
  user doubted the utility of keeping such lines, and confirmed it for mixed
  code too (2026-12-02): unless a document is demonstrating contrasting styles,
  normalization and then applying a style is usually right. Not yet built: nothing
  reports the loss today, and the README should say so when it is next touched.
- observed (2026-12-02): stress fixtures pass through `md → rst → md` in all
  containers, flavors and line endings: a program in the language Whitespace
  (all whitespace, so the block carrier) and a Brainfuck line with trailing
  comment whitespace (the directive and `omega-trail-N`).
- The user: say whether U+0085, U+2028, form feed and U+3000 indentation are
  worth a carrier or a named loss (no recommendation; how common they are isn't
  measured). The same default would apply unless the user says otherwise
  (**proposed**).
- Then close this task, or split those into follow-ons.
