Filed as: 261130-rst-literal-shared-indent
FKA:
AKA: code block indentation lost through rST; shared indentation in literal blocks

keywords: rst, encoding, implementation, historical, correctness, roundtrip, escape-hatch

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

## Acceptance criteria
- [x] The docutils reading of each candidate spelling is recorded, and which
  other projected constructs share the fault.
- [x] README defines the spelling and what Ω reads from it, labelled proposed.
- [x] A test runs code blocks whose non-blank lines all begin with spaces
  (fenced with backticks and tildes, indented, and indented fences; blank
  lines inside; at the top level and in quotes, list items, nested lists,
  sections, and next to the blocks rST could merge them with; LF and CRLF)
  through Markdown → rST → Markdown, comparing each code block's text with the
  expected text and the document's meaning at both stages. Seen failing before
  the fix.
- [x] Hand-written rST: the exact shape is read as code, and each near miss
  stays opaque.
- [x] docutils reads the generated rST views' code blocks with the text intact
  and reports nothing.
- [x] What neither spelling holds is pinned by a test and has its own task.
- [x] `omega view` output has been read in both directions.
- [x] `scripts/check.sh` passes (its page test run separately, see Evidence).

## Out of scope
- Tabs, trailing whitespace, blank lines at the ends of code, empty code
  blocks: they are lost with or without shared indentation
  (`261130-rst-code-text-lost`). This includes indentation made of tabs.
- Code-block languages across formats (a known mismatch in `cross.rs`).
- The Markdown parser (`panache-omega`).

## Known Facts / Assumptions / Unknowns

**Cause** (observed). docutils removes the indentation that the lines of a
literal block share, and omega-rst follows it. The rST projector wrote such a
block for any code.

**Other constructs** (observed; `carried_math_and_locked_text_keep_shared_indentation`).
Block carriers and locked text don't share the fault inside Ω: both are read
from the carrier's own column. That test passed before the fix. Displayed math
whose lines are all indented was already carried (`directive_holds`). The
other literal-like rST constructs (doctest and line blocks, rST's own
directives) reach the rST view as rST source, not as a projection of Ω's code
block. docutils does show a locked block without its shared indentation; that
is display only, and the README now says so.

**docutils 0.23, without Pygments** (observed, `publish_doctree`; throwaway
script). The code is two lines, indented two and four.

| Spelling | docutils reads | Notes |
|---|---|---|
| `::` and a literal block, at any depth | shared indentation removed | |
| quoted literal block (`>` or another mark on each line) | indentation kept | the marks are part of the text shown |
| `.. code::`, no option | removed | |
| `.. code::` with `:class:` or `:name:` | **kept** | no message; class `code` |
| `.. code::` with `:number-lines:` | kept, numbers added to the text shown | |
| `.. code:: python` with an option | warning (no Pygments); the whole directive is shown as source | |
| `.. math::`, no option / with `:class:` | removed / kept | |
| `parsed-literal` | removed | |
| line block | not a literal block | |
| `..` comment over `::` | comment hidden; code shown without the indentation | would hold for Ω |
| `.. code::` after a paragraph ending `::` | read as a quoted literal block of the one line `.. code::`, then an error | the projector must not combine them |

With the `:class:` option, docutils also read the text intact in a bullet
item, a numbered item, a quote and a nested list, and with CRLF. A following
indented quote is absorbed into the directive unless an empty comment
separates them, which the projector already writes. In all literal and
directive forms it expands tabs, strips lines on the right and drops blank
lines at the ends.

**Unknown:** what Sphinx and web renderers (GitHub) do with the form. Sphinx
and Pygments aren't installed.

## Decisions
- proposed (engineer, 2026-11-30): README, "Code with shared indentation in
  rST". `.. code::` with the one option `:class: omega-code`, used only where
  every non-blank line begins with a space. It is a different native spelling,
  so an rST reader is shown the code as written, and no carrier or loss is
  needed. The `..` comment recording the width was passed over because an rST
  reader would be shown different code; the quoted block, because it adds
  characters to the code. The cost: Ω now reads one shape of a directive that
  was opaque, and a hand-written directive of that shape is taken as a code
  block, so its class doesn't survive as spelling. To reverse it, remove
  `shares_indentation`'s branch in `project.rs` and
  `code_directive_value` in `embed.rs`; rST views already written would then
  read as opaque directives.
- Code whose indentation has tabs in it keeps the old spelling. Tabs are lost
  through every native spelling, with or without shared indentation, so they
  went to `261130-rst-code-text-lost`. Code that begins every line with a
  space and has tabs further in now keeps its indentation, and the tabs still
  become spaces.

## Transformations
- `omega-rst` `carrier.rs`: `code_directive`, `decode_code_directive`.
- `omega-rst` `project.rs`: the directive where lines share indentation; no
  `::` on the paragraph before it.
- `omega-rst` `embed.rs`: `code_directive_value` reads whole source lines, so
  tabs expand as in docutils.
- `crates/omega-cli/tests/code_indent.rs`; README (the spelling, the mismatch
  matrix row, the locked block's display, the list of known silent changes).

## Evidence
Closed 2026-11-30: code whose lines all begin with a space keeps its text through rST. All observed that day.

- `code_indent.rs` before the fix: three tests failed
  (`shared_indentation_survives_rst` 3564 of 3564 documents, the spelling test
  and the hand-written test); the other three passed. With the fix all six
  pass, the matrix over 3558 documents under CommonMark, GFM and Pandoc. Six
  documents were then taken out of it: an indented code block after a list
  item's paragraph, whose first line looks like a list marker, which the
  Markdown parser reads as a nested list before rST is involved.
- docutils on `omega view --as rst` of 1500 generated Markdown documents
  (random code lines, ten containers; throwaway script): every literal block's
  text equals the code, with no message at level 2 or above.
- `omega view` both ways on a made-up guide (YAML cut from a larger file, a
  Python fragment in a numbered item, output in a quote), read: the round trip
  differs from the source only in the dropped `yaml` language (known).
  docutils shows each block with its indentation, no message at level 1. The
  rST shows `.. code::` and `:class: omega-code` over ordinary indented code.
  A hand-written directive of the shape became a fence in Markdown, and a bare
  `.. code::` stayed carried.
- `omega put` of a changed rST view into Markdown, and of Markdown code into
  an rST directive, were accepted. Over a block that a `See::` paragraph
  introduces, it was refused.
- `OMEGA_LOCAL_PRECHECK=/nonexistent scripts/check.sh` in the sandbox: build,
  1005 tests passed (0 failed, 4 ignored), Clippy, format, 137/137 identity
  round trips, oracle self-test (17 files, 0 failures); it stopped at the page
  test because Chrome doesn't start in the sandbox. `node tools/page_test.mjs
  target/debug/omega-block-view` outside the sandbox: 41 passed. `python3
  tools/rst_oracle.py`: 17/17 files match.

**Not verified:** Sphinx, GitHub or any renderer besides docutils; docutils
with Pygments installed; the block view's editing of a directive-spelled code
block in an rST file; real third-party documents with this shape (the corpus
and project documents didn't report the loss before the fix).

## Open Fronts
- A checked write of such code over a block that a `::` paragraph introduces
  is refused. Rewriting the paragraph too would be needed.
