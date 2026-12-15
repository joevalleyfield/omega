Filed as: 261129-foreign-view-writes
FKA:
AKA: PutGet; cross-format writes; writing through a foreign view; put_G; rst(f) mutate

keywords: model, implementation, active, contract, roundtrip, escape-hatch

Parent: `261011-omega-requirements`
Depends on: `261012-cross-format-projection`, `261014-structured-operations`
Blocks:
Blocked by:
Related: `261129-stage-1-styles`, `261015-operation-spelling-style`

# Writes through a foreign-format view, first slice

Write a block of a Markdown document with rST text, and a block of an rST
document with Markdown text, through a session, and measure what the PutGet law
can promise before carriers, styles or a residual format are fixed.

## Current Reality
- decided (user, 2026-10-12): L3 is stateful. A view is a proxy into the
  document, writable through operations (README, "Reading L3"). L3 is the lens
  laws GetPut and PutGet, and "Scope of v0" lists them among the laws v0
  enforces.
- observed: only unedited foreign views are tested (GetPut,
  `omega-cli/tests/cross.rs`). `Session::replace` and `Session::insert_source`
  take text in the document's own format. `Session::insert_node` refuses a
  projector for another format. `omega_core::laws` covers the document's own
  format.
- observed: no open or closed task covers cross-format writes.
  `261012-cross-format-projection` (closed) names them as the next task.
- observed: structural operations (`delete`, `move_block`, `enclose`,
  `nest_item` and the rest, apart from the title text of `enclose_section` and
  `insert_section`) take IDs and no document text.

## Desired Reality
- A caller can replace a block, named by session ID, with new content spelled
  in the other format, and insert such content.
- The write is accepted only when a checked re-read shows the intended meaning
  and the bytes outside the written block are unchanged.
- Every other case is refused with a named reason, and changes nothing.
- The contract states exactly when reading the written block through the same
  view gives back the caller's text byte for byte, and when only its meaning
  comes back.

## Known Facts / Assumptions / Unknowns
- decided: trivia never travels through the view; a write changes only what the
  view can see and keeps the rest from the referent; semantic equality for
  these checks is what `Tree::semantic` compares (the rules are otherwise open,
  Q7).
- assumption: stage 0 has nowhere to keep the view format's spelling of new
  content.
- unknown: how often a write succeeds on real documents, and why it fails.

## Acceptance criteria
- [x] Over every corpus document, both directions: writing a block's own view
  back through the view changes no byte (block-level GetPut).
- [x] Content that means what the block already means changes no byte.
- [x] Every accepted write: the document means the old tree with that block
  replaced by what the view format's front end reads in the content, and a fresh
  embed of the new text agrees with the session's tree.
- [x] Every accepted write: the source bytes outside the written block are
  unchanged and in order. What may be added is listed in the README contract and
  checked.
- [x] Byte-exact PutGet is stated as a condition on the content, and a test
  checks both that it holds where the condition holds and that it fails where it
  doesn't.
- [x] Every refusal has a named reason and changes nothing.
- [x] A block whose view loses part of its meaning can't be changed through
  that view.
- [x] Content holding markup that a front end reports it couldn't parse is
  refused by name by both writes; a block's own unchanged view stays a no-op
  (added after the project manager's review).
- [x] Success and refusal counts over the corpus are recorded here by category.
- [x] A CLI command runs the write, and its output on real documents, both
  directions, has been read.
- [x] `scripts/check.sh` passes.

## Out of scope
- Saving a whole edited view (needs a diff and the Q6 threshold).
- New carrier syntax, an Ω flavor design (Q12), a stored residual or style
  config.
- Writing headings, sections or section titles through a view.

## Models / Forecasts / Risks
- **proposed (assistant):** the write is `put_G(ω, id, g)`: read `g` with G's
  front end, write what it means in the referent's format F with F's projector,
  and keep a candidate splice only if the checked re-read means exactly the old
  tree with the block replaced.
- risk: a view that drops meaning (a code language in the rST view of a
  Markdown document) would make an edit through it drop that meaning from the
  document. proposed: refuse.
- risk: a block's text can't be replaced alone where its syntax depends on a
  neighbor (an rST literal block and the `::` before it).

## Transformations
- README, "Writes through a foreign view": the contract, *proposed*, with the
  corpus counts.
- `omega-core`: `session/put.rs` (`Via`, `PutError`, `Session::view_blocks`,
  `put`, `put_insert`), `Tree::forest`, two defaulted `Project` methods
  (`declarations`, `in_place`), and the law `laws::put_through`.
- `omega-rst`: its role declarations, and `::` shared with a literal block.
- `omega-md`: a written list keeps the old text's tightness.
- CLI: `omega get`, `put` and `put-insert`.
- Tests: `crates/omega-cli/tests/putget.rs`.
- After review: `Embed::unparsed` and `Embed::reports_error` (defaulted),
  implemented by `omega-rst`, and `PutError::Unparsed`.

## Evidence

All observed 2026-11-29.

- `OMEGA_LOCAL_PRECHECK=/nonexistent scripts/check.sh` in the sandbox: build,
  tests (995 passed, 0 failed, 4 ignored), Clippy, format, 134/134 identity
  round trips and the oracle self-test (17 files, 0 failures) passed; the script
  then stopped because Chrome doesn't start in the sandbox. `node
  tools/page_test.mjs target/debug/omega-block-view`, run by itself outside the
  sandbox: 41 page tests passed. So the script's steps have all passed, in two
  runs and not as one.
- `cargo test -p omega-cli --test putget -- --nocapture`: 16 passed. It prints
  the table in the README and pins the refusal counts by category. The
  documents are the corpus only, which is never reformatted.
- **What the law checks** for each accepted replace: the meaning wanted is
  worked out from the content alone; a fresh embed agrees; the old bytes outside
  the block are there around what was written; outside nodes keep their IDs;
  the view means what was written; and byte-exact PutGet holds exactly when the
  content is the view's own spelling. The insert check in the test is weaker on
  locality (every old line is still there, in order) and doesn't check IDs.

**Refusals, by cause** (categories found by retrying each refused hand-written
block in a neutral three-paragraph document, and by reading the hosts):

| Writes | Count | Cause |
|---|---|---|
| view edits into Markdown, `Hidden` | 26 | the rST view drops part of the block: code languages, a hard break, a link title among the examples read |
| view edits into Markdown, `Untranslatable` | 5 | the added word lands against nested markup (`**`x`**added`), which the CommonMark projector can't spell so that it reads back |
| view edits into Markdown, `Inexpressible` | 1 | an ordered list written `1)` |
| Markdown into rST, `Untranslatable` | 22 | code with a language (most), a hard line break, a titled or reference link, a table read as a CommonMark paragraph |
| Markdown into rST, `Inexpressible`, neutral host too | 2 | fenced code nested in a quote and a list item |
| Markdown into rST, `Inexpressible`, from the host | 13 over, 39 inserted | the host is a paragraph ending in `::`; replacing it, or inserting after it, would leave the literal block unintroduced. Correct refusals. (The hosts of the 13 were read; the 39 are the difference from the neutral host and were not read one by one.) |
| rST into Markdown, `Unparsed` | 1 over, 1 inserted | an indented section title cut out of its context; docutils reports "Unexpected section title or transition" and "Unexpected section title" on it. Both writes were accepted, by meaning only, before the rule |
| rST into Markdown, `Untranslatable` | 11 | indented fragments, which cut out of their context read as quotes holding directives, comments or definition lists. See the carrier defect below |
| rST into Markdown, `Inexpressible`, from the host | ~~11~~ 0 (2026-12-13) | every host was in a CRLF document. The written text took CRLF, so carried rST text of several lines (or ending in a line ending) was no longer byte for byte the same, which v0 equality counts as a change of meaning. Fixed in the carrier decoder, Open Fronts 2 (the pin in `putget.rs` counted 19 refusals over two kinds of write at the time; both are 0 now) |

**The review's gap** (2026-11-29). `**unclosed and `half` through the rST view
of a Markdown file was accepted and stored as two carried constructs, which the
file shows as links. Compared on 31 short rST inputs: `omega put` into a
Markdown file, `omega sem` and `omega tree`, and docutils' messages. After the
fix, on the binary: the ten inputs among them where `omega-rst` makes a
`PROBLEMATIC` or `ERROR` node were refused by `put` and by `put-insert`,
naming the text; carriers typed through the Markdown view of an rST file were
refused; a Markdown file already holding a carried `**` kept it through an edit
of the words, refused a second one and a stray backquote, and let it be removed;
an rST file with `**bad` took an edit of the words through its Markdown view.
Not caught, since `omega-rst` reports nothing (still accepted, while docutils
warns or errors):

| Input | docutils says |
|---|---|
| an unindented line right after a list, definition list, line block or explicit markup; a quote ending without a blank line | "... ends without a blank line" |
| `Para::` or `::` with no indented block after it (`::` alone is refused as `Empty`) | "Literal block expected; none found." |
| `.. nosuchdirective::`, ``:nosuchrole:`x` `` (opaque by design) | unknown directive or role |
| `.. note::` with no content, `.. |a| replace::` with none, a bad option on `code-block` | directive errors |
| unclosed `**` in a directive's body or a table cell, which `omega-rst`'s tree doesn't parse | "Inline strong start-string without end-string." |
| `.. _bad target`, read as a comment | "malformed hyperlink target." |

**Operator check** (`omega get` and `put` on real documents, output read):
- `corpus/rst/sphinx/basics.rst` through its Markdown view: writing a list's
  view back changed nothing; an edit and a new item kept the document's `*`; a
  paragraph ending in `::` kept introducing its literal block; a role crossed
  byte for byte; a code language was refused by name; inserted Markdown with
  inline HTML got the role declaration at the top.
- `corpus/md/toas/terminology.md` and `AGENTS.md` through the rST view: a one
  word edit in a wrapped list item changed one line; hand-written rST with
  `.. note::`, a role and a substitution arrived as the documented carriers.
- Found by reading, not by a check:
  - a one-word edit in a literal block re-indented the whole block from three
    spaces to the projector's four;
  - a nested list gained blank lines. That led to the tightness rule: view
    edits of Markdown lists that gained blank lines fell from 53 to 11 of 215.
    The `terminology.md` list was already loose, so its added lines don't change
    how it renders;
  - the carried `.. note::` is an HTML comment, invisible in rendered Markdown;
  - a later paragraph of a list item inside a quote has a span that starts at
    the line's start, prefix included, so every write there was refused. Fixed
    for writes through a view;
  - a displayed equation could be written and then not read back, since
    `is_block` doesn't count `Math`. Fixed for writes through a view.
- **Edits beside the edit:** 64 of 379 accepted view edits into rST and 159 of
  1005 into Markdown changed more than the word or line added. Measured with a
  temporary print in the test (old and new document equal but for one insertion
  of at most 16 bytes holding the added word), not kept in the repository.
- **docutils** (`publish_doctree` through `tools/rst_check.py`'s `messages`, on
  the 827 documents accepted writes into rST gave, each against its original):
  5 have a message of level 2 or higher that the original lacks, all about a
  transition at the start of a section or beside another. `omega insert` also
  accepts `----` at the start of a document.
- **cmark-gfm** (`md_parse_check.compare`, CommonMark, on the 1855 documents
  accepted writes into Markdown gave; markdown-it-py isn't importable here, so
  it is the one reference): block structure agrees in all. 406 differ in a line
  range, all only in the last line of an HTML comment block, which cmark-gfm
  reports one short on a minimal file too. The comparison is of blocks; inline
  structure and list tightness were not compared.

The docutils and cmark-gfm comparisons used scripts outside the repository, on
files the test saves when `OMEGA_PUTGET_DUMP` is set (it saves writes into rST;
for Markdown the condition was inverted for one run). They are not part of
`scripts/check.sh`.

**Not verified:** the GFM and Pandoc flavors through a view (only CommonMark is
measured; the CLI was tried once with `--flavor gfm`); `put_insert` positions
other than after a paragraph over the corpus; writes into locked documents
through a view beyond the existing lock rules.

## Decisions

- **decided (user, 2026-11-30): "Meaning is enough"**, answering what PutGet
  should promise for content not in the view's own spelling. For such content,
  reading back the meaning satisfies the law; for the view's own spelling the
  bytes come back, as built. The alternatives offered were keeping the caller's
  spelling in a stored residual (no format exists) or in the session (to be
  reconciled with L9). Neither is required; the README's L3 statement is
  amended. The rest of this section was not part of the question.

Routine engineering choices, made in this task. All are **proposed**, and the
user has reviewed none.
- The write unit is a block, addressed by ID; sections, headings and list items
  are refused.
- Content that means what the block means changes nothing.
- A block whose view isn't faithful can't be changed through the view. The
  alternative, merging the hidden attributes back from the old block, needs a
  rule for which new node each belongs to.
- The old block's trivia isn't kept, apart from the document's bullet, list
  tightness and `::`. The bullet follows the decided rule that writes copy the
  document (user, 2026-11-29); applying it here is proposed.
- A missing role declaration goes at the start of the document, as the
  projector's own preamble does. It is the one addition away from the block.
- The block keeps its ID when it stays one block of the same kind.
- Markup a front end reports it couldn't parse is refused, as the conservative
  choice (the project manager asked for it). A block may keep what its own view
  already reports, counted by text, so an old mistake doesn't block other edits
  and can be removed. The alternative, refusing every such write, would leave a
  block that holds one editable through the view only by removing it. The count
  ignores positions.
- `PutError` is a type of its own, so that `WriteError` and the block view's
  handling of it don't change.

## Open Fronts

**For the user:**
1. ~~What PutGet promises.~~ Decided on 2026-11-30 (Decisions).
2. ~~**CRLF and carried text**~~ (the 11 refusals above). *Decided (cycle)*,
   2026-12-13, without either choice offered here: line endings inside opaque
   text stay meaning, and no base64 is needed. A carrier comment in a CRLF line
   (its header ends in a carriage return) is decoded with that carriage return
   taken off every line, so the carried text has the line breaks it had before
   the document's ending was applied (`decode_carrier` in
   `crates/omega-md/src/decode.rs`; README,
   [Line endings](README.md#line-endings)). Observed on the binary: before,
   `omega put-insert h.md 0 1 in.rst` on a CRLF document with
   `.. note::` and two indented lines was refused ("not written: no way of
   putting the content there reads back as the intended document"); after, it
   is written with `<!-- omega:rst DIRECTIVE^M$ .. note::^M$ ...-->^M$` (every
   line CRLF, `cat -et`) and the view shows it exactly as given. An LF host is
   unchanged; a mixed host keeps its old lines and writes the carrier in the
   dialect of the line before it. Tests:
   `foreign_text_of_several_lines_in_a_crlf_document_*`,
   `foreign_text_in_an_lf_or_mixed_document_*`,
   `rst_text_with_crlf_of_its_own_*` in `crates/omega-cli/tests/putget.rs`,
   `a_carrier_in_a_crlf_document_decodes_*` in
   `crates/omega-md/tests/crlf.rs`, and the corpus pins in `putget.rs` (0
   `Inexpressible` among the hand-written rST writes into Markdown). The README
   observed table is refreshed for those rows (447 of 448 accepted, was 436)
   and for the edit rows (1030 of 1037), which had gone stale. Not covered: a
   carried text whose own lines end in CRLF inside a CRLF host reads back
   with LF (the host's ending is trivia), checked only as a write accepted.
3. **List tightness** isn't in v0 meaning, so no check protects it (Q7). The
   projector hook keeps it in the cases above.

**Engineering, not started:**
- The old block's trivia inside a rewritten block: styles
  (`261129-stage-1-styles`, `261015-operation-spelling-style`) or alignment of
  old and new nodes.
- ~~The CommonMark carrier of an rST opaque inside a block quote drops
  indentation.~~ Fixed 2026-11-30 in `261130-carried-text-in-containers`: the
  decoder took the `> ` columns off the carried text a second time. It caused
  all 11 `Untranslatable` refusals of hand-written rST above, which are now
  accepted; the README table has the current counts, and the counts under
  Evidence here are those of 2026-11-29.
- A transition where docutils won't have one (L10), for every write.
- The errors docutils reports that `omega-rst` doesn't detect (the table under
  Evidence). Catching them is front-end conformance (L10), not something the
  write should check for itself. Writes in the document's own format
  (`replace`, `insert_source`) don't ask about unparsed markup at all.
- `is_block` leaves out a displayed equation, so `delete` and `move_block` don't
  act on one (read from the code, not tried).
- Replacing a block that holds an rST role declaration or empty comment, or an
  ordered list under an `omega:enumtype` annotation: the declaration or comment
  inside the block would go with it, and the annotation outside it would make
  the check refuse most replacements (read from the code, not tried).
- Writes through a view of headings, sections, list items, `split` and titles.
- Saving a whole edited view (Q6): first slice in `261214-save-whole-edited-view`.

## Next Actions
- The user's review of the proposed rules (Decisions, and the README section),
  then close this task, moving open fronts 2 and 3 and the engineering list to
  where they will be worked on, or extend it.
- Front 2 closed 2026-12-13; the remaining engineering items and front 3 stand.
