Filed as: 261221-adoc-inline-structure
FKA:
AKA: AsciiDoc inlines; adoc inline structure; omega sem inline markup for AsciiDoc
Legacy index:

keywords: feature, asciidoc, semantic-tree, inline, embed, front-end

Parent: `261218-asciidoc-third-format`
Depends on: `261220-omega-adoc-sem` (closed 2026-12-20); `261220-asciidoc-parser-fork` (closed 2026-12-20)
Blocks:
Blocked by:
Related: `261218-choose-asciidoc-parser` (closed; the inline-span measurements)

# AsciiDoc inline structure in `omega sem`

Read the inline markup of AsciiDoc paragraphs and titles into the inline kinds Markdown and rST already use (`Text`, `Emphasis`, `Strong`, `InlineCode`, `Link`, `HardBreak`), with everything Ω can't read faithfully (attribute references, passthroughs, cross references, macros outside the vocabulary, marks with roles) held as inline opaque nodes that keep their exact text.

## Current Reality
- observed (2026-12-21, at filing): `omega sem FILE.adoc` gave a paragraph or title a `Text` node only when no inline construct could start in its text; otherwise the whole text was one `Opaque:adoc:INLINE` (over git's 852 documentation files with the fork: 9,845 `INLINE` opaques among 24,315 paragraphs and titles).
- observed: the parser builds an inline tree (`asciidoc_parser::inlines::InlineNode`) with honest spans for a paragraph whose text is a contiguous slice of the source, and falls back to the block's span for every node of an indented or hanging-indent paragraph (9% of inline-bearing blocks in git's documentation; documented upstream behavior, `tasks/closed/261218-choose-asciidoc-parser.md`, decided (cycle) 2026-12-19: such spans are not trusted).
- observed: no Asciidoctor binary or gem is installed, and none was installed. git 2.53.0's installed documentation has Asciidoctor 2.0.23's HTML beside 264 of the 852 `.adoc` files (the `generator` meta tag), used as the oracle.
- observed (2026-12-21, built): `crates/omega-adoc/src/inline.rs` reads each non-plain paragraph and title through the parser's inline tree, on a seed (the lines without indentation and trailing whitespace) mapped back to the source; `embed.rs` calls it and keeps the `INLINE` fallback. Mapping and opaque kinds: README "AsciiDoc (proposed)", "The semantic tree, stage 0", *Inline content*.
- observed (operator read, 2026-12-21): `git-mv.adoc` reads as an AsciiDoc reader expects: `_<source>_` as `Emphasis` over the placeholder, `` `submodule.<name>.path` `` and `` `-n` `` as `InlineCode`, `linkgit:gitmodules[5]` as `Opaque:adoc:MACRO`, the soft breaks as `\n` in `Text`; the corpus's `constructs.adoc` preamble paragraph gives `Strong`, `Emphasis`, `InlineCode` and a `link:` `Link` with its text across a line break, with true spans. `technical/hash-function-transition.adoc`'s `SIGNATURE-----` shows the one parser divergence found (below).
- observed: git's build renders with `compat-mode` (`'help'` is `<em>help</em>` in `git-interpret-trailers.html`; ``` ``fixes up'' ``` is curly double quotes in `git-fast-import.html`), and with its own extensions (`linkgit:`, and code spans rewritten into a `<code>` per word with `<em>` placeholders). Ω reads each file under the default attributes, as the file says by itself.

## Desired Reality
- A paragraph's or title's text is read into Ω's inline kinds wherever the reading is the parser's and certain; each construct Ω does not read is an inline opaque of its own, not the whole paragraph. (Done.)
- Indented and hanging-indent paragraphs are read with true spans. (Done, through the seed.)
- Print-back stays exact; no malformed tree and no lock over the corpus, generated documents and git's documentation. (Done.)
- The reading is measured against Asciidoctor's own output where one exists. (Done, `tools/adoc_inline_oracle.py`.)

## Gap Analysis
- Closed by the build above; what this slice leaves out is under Open Fronts.

## Known Facts / Assumptions / Unknowns
- observed: the parser makes an em dash of `--` before a third `-` (`E---`), where Asciidoctor's rule needs a word character after it and git's Asciidoctor HTML keeps `SIGNATURE-----`. Ω holds that `--` as `Opaque:adoc:REPLACEMENT` (19 in git's documentation) and a canary test pins the parser's behavior (`parser_dashes_before_a_hyphen`); the parser is not patched.
- observed: on two paragraphs of git's documentation the parser's inline nodes overlap (a `{plus}` reference inside double quotes in `gitweb.adoc`; a URL with `<…>` placeholders inside a code span in `technical/bundle-uri.adoc`); Ω keeps those whole as `INLINE`, as it does four paragraphs whose seed reads as a list (`3. Why …` lines in `technical/remembering-renames.adoc`) and one with `//` comment lines inside (`technical/build-systems.adoc`: Asciidoctor drops them, the parser keeps them as text, so a seed with a `//` line is not read; found on the operator read, when that paragraph first read as `Text` with the comment in it).
- unknown (left as the parser reads it): the default reading of `` `x`'s `` possessives (six paragraphs; the parser gives a literal backtick and a typographic apostrophe; git's HTML is compat-mode, so it can't say); a local Asciidoctor would settle it.
- inferred: the man-page `NAME` line (`git-web--browse - …`) is rendered by Asciidoctor's manpage doctype without replacements; Ω reads it as a paragraph of the file, replacements applied.

## Investigations
- Spike (2026-12-21): the parser's inline tree on a probe line: constrained and unconstrained strong, emphasis, code with a `+…+` passthrough, replacements (`--` becomes an em dash and a zero-width space, the apostrophe a right single quote, ` -- ` thin spaces around the dash), links (`https://…[X]`, `link:…[…]`, `<…>`, bare e-mail with `mailto:`), `<<id,T>>` as an `Xref`, an entity, a hard break, and an escaping backslash as a gap between nodes; an undefined `{foo}` is left in a `Text` node as written; `link:x[]` carries the role `bare`.
- Oracle (2026-12-21), below.

## Models / Forecasts / Risks
- risk (handled): attribute references are computation (law L8), and a value can complete a macro or URL with the text after it (`{url}[text]`, `{base}/path`); the opaque reaches over the whole word in its text node and any `[…]` after it. A word that runs on into the next inline node is not followed there, because the parser ends a text node only at markup, which a value can't join (inferred, not measured).
- risk (open): attributes set outside the file (git's `compat-mode`) change the reading; Ω can't see them. See For you in the cycle report and Open Fronts.

## Transformations
- README "AsciiDoc (proposed)": the stage line, *Inline content* under "The semantic tree, stage 0" (with the measurement), and the status row; AGENTS.md (the oracle command).
- `crates/omega-adoc/src/inline.rs` (new: seed and map, the reader, unit tests), `src/embed.rs` (the inline step, module docs, the inline test renamed and extended), `src/lib.rs` (module); `tests/sem.rs` (inline lines in the generator, a proptest over inline markup characters).
- `tools/adoc_inline_oracle.py` (new).

## Evidence
- `cargo test -p omega-adoc`: 34 unit tests (11 in the new `inline.rs`: both forms of strong, emphasis and code with nesting and the literal-monospace idiom; links of every spelling; the reader's text (replacements, references, an escape); a hard break's span; hanging and tab-indented lines with true spans; every opaque kind; titles; seeds that are no plain paragraph or hold a comment line; the seed's map; the attribute gate; the dash canary), and 3 + 5 integration tests (`tests/sem.rs`: generated documents now with inline lines, and 1,000 paragraphs of inline markup characters, embed well formed with no lock).
- git's documentation (852 files of git 2.53.0, read in place), `cargo run --release -p omega-adoc --example repairs -- DIR --variants --sem`: 852/852 print back, variants 0 failed, 0 malformed, 0 locked; `Opaque:INLINE` 9,845 → 8; read: 6,081 `InlineCode`, 335 `Link`, 198 `Emphasis`, 155 `Strong`, 17 `HardBreak`; inline opaques (1,584): 1,097 `MACRO` (mostly `linkgit:`), 170 `ATTRIBUTE_REFERENCE`, 151 `XREF`, 108 `SPAN`, 26 `PASSTHROUGH`, 19 `REPLACEMENT`, 8 `ANCHOR`, 3 `FOOTNOTE`, 2 `INDEX_TERM`.
- Oracle, `python3 tools/adoc_inline_oracle.py -v DIR` over the 264 files with Asciidoctor 2.0.23 HTML: 7,359 paragraphs read with no opaque inside; 6,048 found exactly (1,785 of them with inline markup), 461 more with `<code>`/`<em>` tags ignored (git's code-span extension), 4 as text alone, 846 not found; of those, 811 hold a construct compat-mode reads differently, and the other 35 were read by hand: 14 mail-header paragraphs of `howto/` files (block level: git's build strips them), 9 man-page `NAME` lines, 6 `` `x`'s `` possessives (unverified, above), 3 code spans git's extension splits, the `SIGNATURE-----` dash before its guard (now opaque), and 2 others of the same kinds. 917 paragraphs with an opaque inside are not compared.
- `omega roundtrip adoc`: 6/6 exact.
- `scripts/check.sh` (2026-12-21): build, tests (1,302 in the workspace, 0 failed), clippy, fmt, `roundtrip identity` (198/198), the rST oracle and spec self-tests and the spec print-back gate (1,324 examples, all three flavors) pass. The last step, the block view's page test in headless Chrome, could not start Chrome inside this run's sandbox ("Chrome did not start"), as in earlier sandboxed cycles; `omega-block-view` is not touched by this change. (The scratch workspace needed links to the main checkout's ignored `third_party/` for docutils and the specs, and to `../asciidoc-parser-omega` beside `.workspaces/`, for the path dependency; neither is in the repository.)

## Decisions
All **decided (cycle), 2026-12-21**; README "AsciiDoc (proposed)", "The semantic tree, stage 0", *Inline content*; tests in `crates/omega-adoc/src/inline.rs`. Each follows from "Opaque over wrong" and "Build on, then fork, then write", adds no node kind and no named loss, and changes no CLI contract (`omega sem` prints more nodes where it printed `INLINE`).
- **Build on the parser's inline tree, through a seed.** The parser reads a seed of the text's lines without indentation and trailing whitespace, and a per-line map puts its spans back in the file. Chosen over lexing in Ω (writing, not building on) and over a fork patch for the offset map (`261218-choose-asciidoc-parser`, proposed there; not needed now). The seed must read as one plain paragraph (no title, attributes or style), and the parser's nodes must tile it with only escaping backslashes between them, or the text stays one `INLINE`. Tests: `hanging_and_indented_lines_get_true_spans`, `a_seed_that_is_no_plain_paragraph_is_not_read`, `seeds_map_back_to_the_source`.
- **What maps:** strong and emphasis in both forms, nested, without role, id or attribute; code spans whose content is text (a `+…+` passthrough inside is text); links with no window, role or attribute (the derived `bare` role aside), target as the parser gives it (`mailto:` added for e-mail), text as children or the target when there is none; trailing ` +` as `HardBreak` through the line ending (as Markdown's); text values with the parser's replacements and character references decoded (zero-width and thin spaces kept, as Asciidoctor writes them). Tests: `strong_emphasis_and_code_in_both_forms`, `links_take_their_target_as_written`, `text_is_the_readers_text`, `a_hard_break_covers_its_line_ending`, `titles_are_read_too`.
- **What stays opaque, piece by piece**, with opaque kind names chosen here (`ATTRIBUTE_REFERENCE`, `MACRO`, `PASSTHROUGH`, `XREF`, `SPAN`, `CHARACTER_REFERENCE`, `IMAGE`, `FOOTNOTE`, `ANCHOR`, `INDEX_TERM`, `UI_MACRO`, `STEM`, `REPLACEMENT`): these are names of the opaque's content, not node kinds, so no new `Kind`. Cross references are opaque as Markdown's reference links are in v0. Macro-shaped text the parser left as text is `MACRO`, since an extension can define any name (git's `linkgit:`). Test: `what_omega_does_not_read_is_opaque_and_holds_its_source`.
- **The document-attribute gate**: a document that sets `compat-mode`, `hardbreaks`, `hardbreaks-option` or `hide-uri-scheme` anywhere keeps each text one `INLINE`; `experimental` doesn't gate, because the UI macros it enables are opaque either way. Test: `inline_attributes_are_found_in_entries_only`, `plain_text_is_text_and_the_rest_is_read_by_the_inline_reader`.
- **The dash divergence**: an em dash from `--` without a word character on both sides is `REPLACEMENT` opaque rather than a parser patch (the brief prefers opaque; no faithful read is blocked). Test: `parser_dashes_before_a_hyphen` (a canary).

## Open Fronts
Remainders, for the parent `261218-asciidoc-third-format`:
- Reading attributes set outside the file (git's `compat-mode`): an `omega sem` option, like `--flavor` for Markdown, would be a CLI contract change; it needs the user (see the cycle report).
- Marks, superscript and subscript, smart quotes, roles, cross references, footnotes and `stem:` are opaque until the mismatch matrix maps them (matrix rows "Mark, superscript, subscript", "Cross reference, anchor", "Footnote", "Math").
- Code spans with markup inside are opaque: `InlineCode` has a value and no children.
- The `` `x`'s `` possessive and the parser's dash before `-`: measure with a local Asciidoctor; report the dash upstream when the user wants it.
- Description-list terms and texts, admonition and table cell text are inside opaque blocks and not read yet.

## Acceptance (2026-12-21)
Desired Reality holds: `omega sem FILE.adoc` reads strong, emphasis, code, links and hard breaks into Ω's inline kinds through the parser's inline tree, with true spans for indented text, and holds every construct it doesn't read as an inline opaque of its own; no lock and no malformed tree over the corpus, generated documents and git's 852 files; `roundtrip adoc` exact; the reading measured against Asciidoctor's HTML. Closed; the remainders under Open Fronts belong to the parent, `261218-asciidoc-third-format`.

## Landed late (2026-12-25)
- observed: this work was finished on 2026-12-21 in a scratch workspace, and its two commits stayed on a side head: later work started from the older line, so `main` went on reading every paragraph with markup as one `INLINE` opaque. No task or session records a decision to leave it out. It was brought over on 2026-12-25 with `jj duplicate` (the originals are untouched); only the workboard's generated sections conflicted. Until then the parser fork had become a pinned Git dependency, and `omega-core` and the CLI had changed.
- Measured again on that line, with git 2.53.0's documentation still in place: `cargo run --release -p omega-adoc --example repairs -- DIR --variants --sem` gives 852/852 exact, variants 0 failed, 0 malformed, 0 with locked text, 8 `INLINE`, and the same count of every inline kind and inline opaque as above; `tools/adoc_inline_oracle.py` gives the same 7,359 / 6,048 / 461 / 4 / 846 (811 of them under `compat-mode`) and 917. The invented e-mail addresses in the tests moved to the reserved `.test` domain, which the egress audit added since then asks for. The 35 mismatches that were read by hand on 2026-12-21 were not read again.

## Next Actions
- None for this slice.
