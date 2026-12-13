Filed as: 261201-line-ending-dialects
FKA:
AKA: line endings as spelling; local line-ending dialect; mixed endings experiment

keywords: model, trivia, investigation, experiment, fidelity, research

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261129-stage-1-styles`, `261129-foreign-view-writes`, `261011-style-scope-policy`, `261127-crlf-structural-writes`

# Treat line endings as spelling, possibly local to a section

Line endings are mostly not meaning, but they are spelling, and a document may
use more than one in different places.

## Current Reality
- decided (user, 2026-12-01): line endings are mostly not meaning. They are
  spelling, and could easily be a dialect local to a section of a document.
- observed: Ω handles whole-file CRLF (closed `261127-text-pane-crlf`,
  `261127-crlf-structural-writes`); documents with mixed endings used to get LF
  on lines a structured write adds (fixed 2026-12-13, below); `261129-foreign-view-writes` refuses 11
  writes over line endings inside carried text.
- The README, "Line endings", is proposed and unreviewed apart from the cycle decisions below.

## Desired Reality
A written line ending follows the surrounding spelling, within a section where
that is local, and a style or config can say which. Whether a line ending
counts as meaning is decided once, for carried text, in the equality rules (Q7).

## Experiment Results (2026-12-04)
The measurement is `tools/line_ending_survey.py` (kept; read-only; not in
`scripts/check.sh`): `files NAME=DIR ...` counts by file and by section (a
section runs from one heading to the next), `harvest` counts over the
transcripts through `tools/harvest.py`. Section counts below are for the files
that mix endings. The write experiment was by hand on the built `omega`
binary over two small documents (below), reading the produced bytes.

**How endings occur** (observed):

| Set | Files | Uniform LF | Uniform CRLF | Mixed | Lone CR |
|---|---|---|---|---|---|
| `corpus/` (md, rst) | 39 | 36 | 2 | 1 | 0 |
| `docs/`, `tasks/`, README and the other root files (dogfood) | 109 | 108 | 1 | 0 | 0 |
| `harvest/` (git-ignored samples and picks from transcripts) | 32 | 31 | 0 | 1 | 0 |
| `third_party/` (md, rst, txt, 2842 files, upstream checkouts) | 2842 | 2804 | 34 | 0 | 0 |

(4 third-party files have no line ending; 3 corpus files lack a final one.)

- Every mixed file is deliberate or incidental, none is a human's editing
  history. The corpus one, `md/adversarial/fence-in-quoted-list.md`, was
  built half CRLF (35 LF, 12 CRLF lines). Its two sections are each uniform
  (section-local). The harvest one, `samples/md-fence-info.md` (141 LF, 9
  CRLF), is a conversation with CRLF **segments**: a fenced `yaml` block
  and a `stdout:` tool output from a Windows-side shell inside an LF
  transcript. 2 of its 20 sections mix inside the section; the CRLF runs are
  fenced or output blocks, not prose.
- The one uniform-CRLF file under `docs/` is a bug demo under `upstream/panache/`
  (and 2 in the corpus, added for the CRLF work). No lone CR anywhere.
- Over the harvested transcripts (read-only, `harvest.py messages()`, this
  project's own sessions skipped): the 790 files an assistant wrote
  (`authored`) have no CR at all. Of 4130 user prose messages, 2 mix endings
  (pasted text). Of 30954 tool outputs, 10204 mix, nearly all inside one
  output (an LF envelope or header around CRLF file content); 36 of those
  are section-local by the heading rule, the rest are not meaningful as
  sections. So the section-local shape that does occur is an **embedded
  block of foreign text**, and it was never a prose section in the sample.
- tentatively concluded (inferred from the above, small samples): in the
  corpora available here mixed endings are rare (1 of 39, 1 of 32, 0 of 2842
  upstream), and come from embedding or concatenating foreign text, which
  favors a model that can hold a CRLF run inside an LF document (a local
  dialect) over one that assumes one ending per file. The sample has no
  Windows-editing case (a CRLF file edited on Unix), so that shape is
  untested by data, only by the constructed files.

**What writes do on mixed documents** (observed; binary `omega` on
`m.md` and `m.rst`: a CRLF section "One" (title, paragraph, bullet list)
then an LF section "Two", insert, put, put-insert, split, retype, move,
delete). Controls on an all-CRLF document behave as the README proposes.

| Operation | In the CRLF section of a mixed document | In the LF section | All-CRLF control |
|---|---|---|---|
| `insert` a paragraph (`insert_source`) | new lines end in `\n`, also between CRLF lines | `\n` | `\r\n` |
| `insert` source with its own CRLF | passed through as given: first line `\r\n`, next `\n` if given so | as given | |
| `put` two lines of text (as given: `a\nb`) | the lines keep the `\n` handed in, but the block's original trailing ending stays `\r\n`: one paragraph ends `\n` then `\r\n` | `\n` | |
| `put-insert` | `\n` | `\n` | |
| `retype` paragraph to heading | `## alpha beta\n` (the two CRLF lines become one LF line) | `\n` | `\r\n` |
| `split` a paragraph | the kept first line is re-spelled `\r\n` to `\n` and the new blank line is `\n` | `\n` | blank line `\r\n`, first line untouched |
| `move` a block across sections | its own lines keep their ending (CRLF stays CRLF in the LF section, LF stays LF in the CRLF section); the added blank line takes `\n` | same | |
| `delete` | exact (the block's own lines, CRLF or LF) | exact | |

So the rule in effect (observed) is the README's own line for mixed
documents: a structured write ends added lines in `\n`, the lines it leaves
alone keep theirs. Three results go past that line and are findings:

1. **A write in a CRLF section of a mixed document re-spells lines it did
   not mean to touch** (`split`, `retype`: "alpha\r\n" became "alpha\n"). The
   README's text-edit rule ("a line the edit left alone keeps its ending")
   holds for the Text pane, but not for the structured write here.
2. **A block can end up with two endings** (`put` of several lines in a CRLF
   section; `move` between sections), which is lawful for Ω (trivia) but
   reads as an accident to someone in an editor that shows line endings.
3. **Carried text in a CRLF document** (the 11 refusals in
   `261129-foreign-view-writes`) is the same mechanism seen through equality:
   the writer chooses the document's dominant ending for the text it
   adds. In a *mixed* document the choice is the open part (`\n` today).

Candidate rules for an added line, as options (proposed, not chosen, user
decides): (a) the document's first line, (b) the majority, (c) the nearest
preceding line (the README's text-pane rule, so the same rule as the page),
(d) the enclosing section's ending, with the file's first/majority as
fallback. On the two documents above (c) and (d) give the same result
everywhere except the first line of a section whose predecessor lies in the
other dialect, which is where the options differ. An all-CRLF or all-LF file
is unchanged by every option.

One more observation (inferred, not verified against a reference reader):
`retype` of a paragraph whose lines end in a lone CR makes `## alpha\rbeta
gamma\n`, one title in Panache's reading, but CommonMark counts a lone CR as
a line end, so a reader would see a heading and a paragraph. Pandoc's
CommonMark reader drops the CR and cannot arbitrate. Lone CR is absent from
all samples of the survey above; it is noted for the escape-ladder step (1), a trivia choice.

Update 2026-12-10 (observed): `omega-md` (CommonMark, GFM) and `omega-rst` already read a lone CR as a line end, and the lone-CR documents seen in harness traces (2) agree with both references once the measuring tool numbers lines the same way; Pandoc's reader doesn't end a line there and neither does Ω's Pandoc flavor (see `261126-lossy-markdown-parses`, "Lone CR and the self-test"). What is still open for lone CR is only the writing side.

## Cycle 2026-12-12 (finding 1 fixed, rule choice still open)
- decided (cycle): lines a structured write leaves alone keep their own ending
  ([README, "Line endings"](../../README.md#line-endings)). `split` ends the
  first half with the ending of the line it cut (before: `alpha\r\n` became
  `alpha\n\n`, now `alpha\r\n\n`); `retype` (both directions) ends the
  rewritten lines with the ending of the block's last line (before:
  `## alpha beta gamma\n`, now `\r\n`; in rST the underline too). The added
  blank line still takes `\n`, so options (a) to (d) are untouched.
  Tests: `split_in_a_crlf_section_of_a_mixed_document_*`,
  `retype_in_a_crlf_section_of_a_mixed_document_*`
  (`crates/omega-md/tests/crlf.rs`, `crates/omega-rst/tests/crlf.rs`; the
  split and retype ones were red before the fix, the LF-section ones guard
  against regression). Observed on the binary with `m.md`/`m.rst`.
- Retype folding two CRLF lines into one is a merged line and keeps one
  ending of the block; not a loss.
- Finding 2 not done: `put` writes the text it is given (`a\nb`) with the
  block's own trailing ending, so two endings in one block follow from the
  text handed in, a text-edit rule; `move` adds a blank line in `\n`, an
  added-line choice that waits for the rule. Both depend on options (a)-(d).

## Cycle 2026-12-13 (added-line rule chosen: option (c))
- decided (cycle): a line a structured write only adds takes the ending of the
  line before it, or of the document's first line when none precedes it, and
  `\n` when the document has no line ending
  ([README, "Line endings"](../../README.md#line-endings)). That is option (c),
  the Text pane's own rule, so one rule covers both surfaces. Read against the
  invariants: no named loss, no change to a public or CLI contract, nothing
  dropped (Ω holds the endings as trivia as before); a uniform LF file, a
  uniform CRLF file and a file with no line break are written exactly as
  before (guard tests below). Option (d) was compared on `m.md`/`m.rst`: (c)
  and (d) agree on every write tried (split, insert mid-section and at the end
  of a section, move into and out of each section, both section orders), since
  the line before an added line is in the same section as the place. They can
  differ only where a new line's predecessor lies in the other section, the
  first line of a section (a section's heading is its own predecessor, so an
  insert after the heading is in-dialect; a moved or inserted heading line
  would take the dialect of the line before it, not of the section it joins).
  That edge was not found to give a worse result on the two documents, so
  nothing escalates.
- Built in `Session::insertions_as` and `Session::ending_before`
  (`crates/omega-core/src/session.rs`): `split`'s blank line takes the ending
  of the line it cut; the blank line `move` adds (and a section move's) takes
  the ending before the place; the lines of `insert_source`, `put_insert` and
  a new section heading take it too (source with its own CR is passed as
  given, and a moved block keeps its own endings, so a LF paragraph moved into
  a CRLF section stays LF, and the added blank line is CRLF). Tests (red
  before, green after): `split_in_a_crlf_section_of_a_mixed_document_*`
  (expectation changed), `insert_in_each_section_of_a_mixed_document_*`,
  `move_adds_its_blank_line_in_the_dialect_of_the_place`, and the guard
  `the_added_line_rule_changes_nothing_in_a_document_that_does_not_mix`, in
  `crates/omega-md/tests/crlf.rs` and `crates/omega-rst/tests/crlf.rs`.
- observed (first try, then fixed): added lines in CRLF made two
  `put-insert` writes of foreign text into the CRLF part of
  `corpus/md/adversarial/fence-in-quoted-list.md` come back refused
  (`tests/putget.rs` counted 21 `Inexpressible`, not 19), because a carrier
  comment with CRLF doesn't decode (`decode_carrier` keeps the CR in its
  header; the known carried-text refusals of `261129-foreign-view-writes`).
  `Session::added_insertions` therefore tries the ending-of-the-line-before
  candidates first and the old `\n` ones after, so the rule is a preference
  and never turns a write the document took before into a refusal; the
  count is back at 19. Teaching the decoder CRLF carriers is that task's.
- observed on the built binary, `m.md`/`m.rst` (CRLF section "One", LF
  "Two") and `r.md` (LF first): before, `split` gave `alpha\r\n\n`, `insert`
  in One gave `New one\n\n`, and `insert` at the end of the CRLF section of
  `r.md` gave `- x\r\n\nNew one\n`; after, the same writes give `\r\n` lines
  in One and `\n` lines in Two, and `move` of `delta\nepsilon\n` into One
  leaves its LF lines and adds a CRLF blank line.
- Finding 2: `move` is done (above); `put` of several lines stays a text-edit
  rule (it writes the text it is given), out of scope here.

## Evidence
Closed 2026-12-13: finding 1 (cycle 2026-12-12, omega `f6983e16`) and the added-line rule with finding 2's `move` (cycle 2026-12-13, omega `26aa4f47`), with the tests and the bytes recorded above; `scripts/check.sh` passed.

## Next Actions
- None here. The two remainders moved to `261129-stage-1-styles` ("Line endings as a style dimension"): a style that names the ending, and a bare CR as an added line's ending. decided (user, 2026-12-13): close this task rather than keep it open for them; `put` of several lines stays a text-edit rule.
