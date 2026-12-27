Filed as: 261226-named-links-as-structure
FKA:
AKA: reference links; link definitions; hyperlink targets; linkReference; `name_`; `[text][label]`
Legacy index:

keywords: model, implementation, historical, usability, compatibility, opaque, roundtrip, markdown, rst

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261226-tables-as-structure` (closed; how a node kind is added); `261224-views-drop-list-spacing-and-link-names` (closed; "A link's name"); `261221-replace-refuses-own-text` (reference links in `replace`); `261205-rst-view-silent-meaning-changes` (cause 15, link text the nesting carrier can't hold); `261218-asciidoc-third-format` (cross references stay opaque)

# Named links and their definitions as structure in rST and Markdown

A link by name, and the place that says where the name leads, become structure in Ω, so that a view in the other format has a working link with readable text and a native definition.

## Current Reality
Observed 2026-12-26 at commit a9719709, with `target/release/omega`:
- rST ``See Docutils_ and `the guide`_.`` is `Opaque:rst:REFERENCE` twice. Its Markdown view is ``[\`the guide\`\_](omega:rst:REFERENCE)``, a dead link that shows escaped source, and the address is in a comment, `<!-- omega:rst TARGET ... -->`.
- Markdown `[link][a]` with `[a]: http://a.org "T"` is `Opaque:md:LINK` and `Opaque:md:REFERENCE_DEFINITION`. Its rST view is ``:omega-md:`LINK [link][a]` `` with the definition in a comment.
- What the names of the 260 `.rst` files under `corpus/` and `third_party/` lead to, by docutils without transforms (directive contents included, which Ω doesn't look into): 2,437 references go to an external target, 1,951 to a section's title, 487 to an inline target or an embedded link, 467 anonymous ones to an external target, 431 to an internal target, 71 to an indirect one; 84 more are aliases (`` `text <name_>`_ ``).

## Desired Reality
Acceptance criteria for the first slice, the common core:
1. The model has a link by name and a definition of a name. `omega sem` shows them for rST simple and phrase references to external targets and for those targets, and for Markdown full, collapsed and shortcut reference links and their definitions, in all three flavors.
2. In the other format's view the link is a native link by name with readable text, and the definition is a native definition in its place. The name stays a name: nothing is inlined.
3. A name that isn't defined, is defined twice in a way the formats read differently, or leads to something outside the slice stays opaque, as before, and README says which shapes those are.
4. `F → F` is byte exact, and every file that kept its meaning through another format and back before still does, over the repository's Markdown (all three flavors) and the 260 `.rst` files. Exceptions are named with the reason.
5. `omega residual`, `style` and `format` accept every file they accepted before, with the same output.
6. Replacing, deleting, moving, putting, saving a view and merging do the right thing or refuse and change nothing. In particular an edit to a definition reaches all its uses, and no write leaves a link without its definition or turns distant text into a link.
7. Addresses agree with other readers: docutils for rST sources and rST views, cmark-gfm and `pandoc` for Markdown views.
8. README (model, matrix, carriers, limits) agrees with the code.

Second slice, if the design carries over: aliases, section titles, anonymous references, internal targets, indirect targets.

Out of scope: images by reference, footnotes, citations, AsciiDoc cross references.

## Gap Analysis
- A name is resolved over the whole document, where every construct Ω reads so far is read in its own place. So a fragment (one block's view, the content of a write) has to be read knowing which names the document defines.
- Reading and writing in both front ends; sessions; a saved view that adds a link and its definition in two places; block view; tests.

## Known Facts / Assumptions / Unknowns
- observed (docutils 0.23 source): names match after lowercasing and collapsing white space; two explicit targets of one name are an error unless they have the same address; an explicit target takes a name from a section title or an embedded link.
- observed (CommonMark spec, panache): labels match on their source, escapes included, after Unicode case folding; the first definition of a label counts. `panache` makes a link only of a label that is defined.

## Investigations
- What the remaining shapes are worth, once the core is in.

## Models / Forecasts / Risks
- risk: a write far away changes what a link means. Read as structure only when the name resolves, so that the comparison every write makes catches it.
- risk: text that a comment used to hide is now read and written, so what already failed elsewhere can surface.

## Transformations
1. README, then the model, both front ends and projectors, sessions, block view, tests.

## Evidence
2026-12-26. "Before" is commit a9719709; both binaries read the same files: this repository's 196 Markdown files as they were at that commit, and the 260 `.rst` files under `corpus/` and `third_party/` (three aren't UTF-8 and are refused by both).
- Tests: `crates/omega-cli/tests/links.rs` (each format's own spelling and what it reads; what stays opaque; comments; writes, saved views and merges; three generated searches of 1,500 cases a run, up to 60,000 once: documents of nodes in all four spellings, documents of written pieces there and back, and `laws::delete`, `move_block` and `put_through` on them), `targets` in `crates/omega-rst/src/names.rs`, `a_links_definition_is_a_block_that_can_be_edited` in `crates/omega-block-view/tests/wire.rs`.
- Opaque in the `.rst` files, before and after: references 4,040 and 2,059 (1,981 are links by name now), targets 2,491 and 716 (1,775 are definitions). Left, by shape: README "Named links", and `261226-names-that-lead-into-the-document`.
- Meaning, files that keep it, before and after. Markdown viewed as rST: 196 and 196 in each flavor, and back 195 and 195. rST viewed as CommonMark 257 and 257, GFM 256 and 256, Pandoc 248 and 248; back 256, 255 and 247 both times. No file got worse in any direction.
- `omega residual`, `style` and `format` accept the same files (196 Markdown; 255, 255 and 245 rST), and the formatted text is the same byte for byte. `residual` and `style` report fewer bytes in opaque constructs.
- docutils (throwaway script): 1,981 of 1,981 links and 1,775 of 1,775 definitions of the `.rst` files have the address docutils resolves the name to, and so have all in 5,500 made-up documents with conflicting names. The 588 rST views of the Markdown files give no message at warning level or above, before and after; the 3 of them with links by name agree on all 6 addresses.
- cmark-gfm (CommonMark, GFM) and `pandoc`: all 1,981 links by name in the Markdown views of the `.rst` files have the right `href`, as have the 282 links with an address of their own.
- `tools/spec_examples.py cross`: the same examples change meaning before and after, in each flavor. Fewer come back byte for byte (CommonMark spec: 215 before, 203 now), since a reference is spelled anew and used to be carried as text.
- Operator read, `docs/user/config.rst` as GFM. Before, and now:

  ```text
  Configuration files are UTF-8-encoded text files.  The [configparser\_](omega:rst:REFERENCE)
  module from [Python\_](omega:rst:REFERENCE)'s standard library is used to read them.

  Configuration files are UTF-8-encoded text files.  The [configparser]
  module from [Python]'s standard library is used to read them.
  ```

  137 of its comments are gone, and their targets are lines such as `[BCP 47]: https://www.rfc-editor.org/rfc/bcp/bcp47.txt`. 111 links to section titles and 37 anonymous ones in it still look as before. And a Markdown file as rST: ``Install ripgrep_ and read `its guide <guide_>`__ first.``, where it said ``Install :omega-md:`LINK [ripgrep]` ``; a link that shows code (``[`rg --help`]``) is an `omega-nest` role and no link to an rST reader.
- `scripts/check.sh` (2026-12-26, in the command sandbox): every step up to the page test passes, 1,507 tests; the page test stops there because Chrome can't start in the sandbox. Run by itself outside it, on the binary the script built: 55 passed.

## Decisions
All **decided (cycle), 2026-12-26**; README "Named links"; tests in `crates/omega-cli/tests/links.rs` unless named.
- **A `Link` has a `reference` in place of a `target`**, and a new kind, `LinkDefinition`, says where the name leads. The link holds only the name, so that an edit to a definition is one edit.
- **A name is read only where it resolves to a definition Ω reads and nothing else claims it.** That makes the comparison every write makes catch a link that loses its definition. The cost: deleting a definition that is in use is refused, where it used to go through and break the links.
- **Names are kept as written, case included**, so `[Docs][docs]` is `` `Docs <docs_>`__ `` in rST and not `Docs_`.
- **A title in rST is a comment before the target**; what no target can say is a comment, with its links as carriers.
- **A part of a document is read knowing the document's names** (`Embed::read_among`, `Among`).
- **A saved view tries refused steps again** after the others.
- **Chained targets** are definitions with the address they end at.
- **The residual keeps links by name and definitions as they are written.** They have their nodes, and their text besides.
- **Section titles, internal and anonymous targets are not in this slice.** They don't carry over cleanly: a title is no definition block, renaming a heading would be refused while links use its words, and anonymous pairs go by order.

Fixed on the way:
- A Markdown view wrote an address or title that holds `&amp;` so that it read back as `&`, and the reader took `\&amp;` there for `&`.
- A link's text beginning with `^` or `@` was read as a footnote or citation in some flavors.

## Open Fronts
- Moved to `261226-names-that-lead-into-the-document`: the other shapes.
- What Panache reads otherwise is in `261126-lossy-markdown-parses`.

## Acceptance (2026-12-26)
Criteria 1 to 8 hold for the first slice. The second slice is its own task. Closed.

## Next Actions
- None.
