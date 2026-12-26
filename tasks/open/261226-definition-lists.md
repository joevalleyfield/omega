Filed as: 261226-definition-lists
FKA:
AKA: description lists; definition list node kind; omega:definitions
Legacy index:

keywords: feature, model, definition-list, carrier, cross-format, asciidoc, rst, pandoc

Parent: `261011-omega-requirements`
Depends on: `261225-view-asciidoc` (closed)
Blocks:
Blocked by:
Related: `261218-asciidoc-third-format`; `261216-task-item-checkbox-state` (closed; the marker before a list); `261012-cross-format-projection` (closed)

# Definition lists as structure, in all three formats

Terms and their definitions become nodes Ω understands, addressable and readable in every view, where each format's definition list was one opaque block. It is also the first node kind added since stage 0, so it tests a stated hard problem of the one-pager: each new kind needs an encoding in every format.

## Current Reality
- observed (2026-12-26, small files, commit 2cc67acb): `omega sem` gives `Opaque:rst:DEFINITION_LIST`, `Opaque:md:DEFINITION_LIST` (Pandoc) and `Opaque:adoc:LIST`. The Markdown view of an rST list and the rST view of a Pandoc one hide the whole list in a comment; a view of an AsciiDoc one shows its source.
- observed (same commit): 187 such lists in 243 rST files (the corpus and docutils' own documents), 487 opaque lists in the 868 `.adoc` files of git 2.56.1's documentation, 454 in 212 Pandoc test inputs.
- observed: the three front ends' syntax trees already mark items, and rST's and Pandoc's mark terms; the semantic trees don't look inside.

## Desired Reality
Acceptance criteria:
1. The model has definition lists: items with one or more terms (inline content), rST's classifiers, and zero or more definitions (blocks). `omega sem` shows them for rST, Pandoc Markdown and AsciiDoc.
2. rST and Pandoc write them in their own syntax; CommonMark and GFM in an encoding that a renderer shows as a readable list and that decodes unambiguously. What a format's syntax lacks (several terms, several definitions, classifiers, a term with no definition) has a named, documented spelling there.
3. A list Ω doesn't read stays opaque, and the README says which.
4. `F → F` is byte exact; a document with such lists keeps its meaning across every pair of formats, over the corpus, docutils' documents and generated ones.
5. `omega style`, `residual` and `format` accept every file they accepted before.
6. On and around such a list, delete, replace, move, put, save-view and merge3 do what they did when it was one opaque block, and a write inside a definition works or is refused cleanly. The block view shows the terms.
7. rST's reading agrees with docutils, and Pandoc's with `pandoc`; AsciiDoc's is compared with Asciidoctor's HTML for git's documentation.
8. AsciiDoc views show description lists as lists, and mean what the document means as often as before.
9. README (model, matrix, carrier, limits, status) agrees with the code.

## Gap Analysis
- New node kinds; reading and writing in three front ends and two projectors; the residual walks; the session's and merge's notion of containers; the block view and the CLI; tests and measurements.

## Known Facts / Assumptions / Unknowns
- observed: several terms sharing a definition is AsciiDoc's (`-f::` over `--force::`), several definitions of a term Pandoc's, classifiers rST's.
- unknown until measured: how many of git's lists have directive or attribute lines, which keep a list opaque today.

## Investigations
- What Pandoc and docutils make of each spelling Ω writes.

## Models / Forecasts / Risks
- risk: a structure that was one opaque block now has inner text that a residual or a write can refuse. So the measurements are taken before and after over the same files.
- Field lists and option lists are out of scope, and AsciiDoc stays read only.

## Transformations
1. README, model, rST and Markdown (reading, writing, residual, sessions, block view), tests.
2. AsciiDoc reading and its views.

## Evidence
Slice 1 (2026-12-26; rST, Pandoc, CommonMark and GFM; before is commit 2cc67acb, over the same files):
- Tests: `crates/omega-cli/tests/definitions.rs` (each format's own spelling and what it reads; marks that don't fit; lists side by side; text that looks like a mark; writes inside a definition; 1,500 generated documents a run, 40,000 once, in all four spellings), the residual tests and pinned rules of both front ends, and the containers matrix, which now holds the carried texts inside a definition to those at the top level.
- docutils (throwaway script, 243 rST files: the corpus and docutils' own documents and tests): 1,911 of 1,911 items have the same terms, classifiers, definitions and paragraphs.
- `pandoc` (throwaway script): over 212 Pandoc test inputs of Panache with a `:` line, 149 of the 150 files that hold lists, 1,316 items, agree with `pandoc -t json` in items and definitions; in the other (`unicode/expected.md`) `pandoc` takes the `:` line for the caption of the table after it, and Panache for a definition. Ω's Pandoc views of the rST files: `pandoc` reads the native lists as Ω does (560 items in 44 files); 6 files have at least one list in the marked form, 8 lists outside a pseudo-XML dump, where Ω's reader didn't read the native spelling back.
- Opaque lists: rST 187 to 0, Pandoc 454 to 0.
- Meaning across formats and back, files that keep it, before and after: rST through CommonMark 242 and 242 of 243, GFM 242 and 241, Pandoc 233 and 231; Pandoc Markdown through rST 158 and 203 of 212. The newly failing ones hold, inside a definition, something that already failed inside a list item (a displayed equation two containers deep in GFM, a nested numbered list that doesn't start at 1 in Pandoc, a comment with text after it), checked with the previous binary; a comment used to hide it.
- Residual refusals over the 243 rST files: 6 before, 2 after (both a tab). With the repository's and Panache's `.md` and `.rst` files: 23 before, 13 after. Four shapes inside definition lists first refused five more files; they are covered now (below).
- `omega format --style community-rst` over the 243: 226 before, 229 after. One file is newly refused, Docutils' expected pseudo-XML (not a document): text indented straight after other text, an error in docutils, is now seen inside a definition.
- `merge3` of two edits to different entries of one list: refused before ("both sides changed this"), merged now.

- Block view: a definition list shows its entries, terms, classifiers and definitions; a term's text is edited in place, checked as a block's is (`a_definition_list_shows_its_terms_and_takes_edits_inside` in `crates/omega-block-view/tests/wire.rs`; a screenshot of a small rST file read by the engineer).
- `scripts/check.sh` (2026-12-26): every step passes; the page test (54 passed) ran by itself outside the command sandbox, where Chrome can't start.

## Decisions
All **decided (cycle), 2026-12-26**; README "Definition lists"; tests in `crates/omega-cli/tests/definitions.rs` unless named.
- **Five kinds**: `DefinitionList`, `DefinitionItem`, `Term`, `Classifier`, `Definition`. An item holds what any of the formats can say; which part a format lacks is the projector's business.
- **CommonMark and GFM**: `<!-- omega:definitions -->` before a bullet list, terms on the item's first lines with hard breaks between them, then the definition's blocks. From the escape ladder: a renderer shows all of it, and the comment is an inert place.
- **Several terms in Pandoc** go on one line with a comma and an inline comment, as a manual page writes them; in rST each is an item whose body is a comment, since rST has nothing inert inside a line.
- **The Pandoc view falls back to the marked list** where the native spelling isn't read back.
- **A definition list with an empty term stays opaque in rST.**
- **Spacing isn't kept** through rST for a loose Pandoc list.
- **The residual covers `.. math::` and three link and literal-block shapes** instead of refusing them, so files that were accepted stay accepted (`shapes_that_used_to_be_refused_come_back` in `crates/omega-rst/tests/residual.rs`). `RULES` stand: no earlier prediction changed.
- **In a Pandoc view a comment after code in a tight list item has a blank line before it** (`generated_documents_keep_their_meaning` in `crates/omega-cli/tests/view_adoc.rs` found one read as text, with the previous version too).

## Open Fronts
- None yet.

## Next Actions
- Slice 1: done.
- Slice 2: AsciiDoc.
