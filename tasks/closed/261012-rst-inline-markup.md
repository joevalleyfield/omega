Filed as: 261012-rst-inline-markup
FKA:
AKA: rst inline; emphasis; strong; inline literals; interpreted text; roles; hyperlink references; substitution references; footnote references; standalone URIs
Legacy index:

keywords: rst, implementation, historical, correctness, trivia

Parent: `261011-omega-rst-parser`
Depends on: `261012-rst-tables`
Blocks:
Blocked by:
Related: `261011-rst-nested-blocks`

# omega-rst: inline markup

Recognize inline markup in every text element docutils inline-parses, as CST syntax: emphasis, strong, inline literals, interpreted text with prefix or suffix roles, phrase and simple hyperlink references (with embedded URIs and aliases), anonymous references, inline internal targets, substitution references (optionally as references), footnote and citation references, standalone URIs and email addresses, and docutils' `problematic` start-strings.

## Current Reality
- observed: block structure matches docutils on the whole corpus (17/17 files, 1150/1150 blocks, 4/4 tables). Text inside blocks is generic `TEXT`/`WHITESPACE`/`NEWLINE`.
- observed: definition-list classifiers are split by an approximation (`block::classifier_delimiters` skips backquoted and `*` spans).

## Desired Reality
- Inline nodes inside `PARAGRAPH`, `SECTION_TITLE`, `TERM`/`CLASSIFIER`, `FIELD_NAME`, `ATTRIBUTION` and `LINE`, matching docutils' inline structure on the corpus, with every delimiter its own token.
- Classifier splitting uses the real inline parse (plain text only), replacing the approximation.
- The oracle compares inline structure too.

## Known Facts / Assumptions / Unknowns
- observed (docutils 0.23 `states.Inliner`): one search pattern finds start-strings (`**`, `*`, ` `` `, `` _` ``, `|`), whole constructs (`name_`, `name__`, `[label]_`) and backquotes (with an optional `:role:` prefix); the matching end-string is searched after it. Recognition rules: a start-string must be at the start or after whitespace, an opener or a delimiter, and not before whitespace; an end-string must not follow whitespace (or an escape) and must be at the end or before whitespace, a closing delimiter, a delimiter or a closer; a start-string between matching quote/bracket characters is ignored. Each scan restarts at the text after the previous construct, where "start of text" rules apply again.
- observed: escapes: `escape2null` turns each backslash into NUL one for one, so match offsets map straight back to source characters.
- observed: implicit markup (standalone URIs, emails) is searched in the plain text between explicit constructs; a URI's scheme must be registered (`urischemes`).
- observed: roles are semantic (which node a role makes is docutils' role registry); the CST keeps `:role:` as a token on an `INTERPRETED_TEXT` node. The oracle makes every role opaque, as it does directives.
- observed (docutils, checked): an unregistered scheme abandons implicit search for the whole text run: `note:this and http://a.com` gets no link, while `note:this and *x* http://a.com` does.

## Models / Forecasts / Risks
- an idea of mine: tokens `INLINE_MARKER` (every start/end string, `_`, `__`, `[`, `]_`, `<`, `>`) and `ROLE` (`:name:`); nodes `EMPHASIS`, `STRONG`, `INLINE_LITERAL`, `INTERPRETED_TEXT`, `REFERENCE`, `EMBEDDED_TARGET`, `INLINE_TARGET`, `SUBSTITUTION_REFERENCE`, `FOOTNOTE_REFERENCE`, `CITATION_REFERENCE`, `PROBLEMATIC`. A substitution used as a reference (`|x|_`) is `REFERENCE` around `SUBSTITUTION_REFERENCE`, as in docutils. Reason: one marker kind keeps the token set small; the node says what the marker means.
- Unicode classes (`\s`, `\w`, openers, closers, delimiters) and the URI scheme list are generated from the Python and docutils the oracle runs (`tools/gen_inline_tables.py`), so both sides classify characters identically.
- risk: inline nodes must fit the CST's token boundaries. A fully minimized `Text::` keeps one colon in docutils' paragraph text, but that colon is inside the `LITERAL_MARKER` token; omega-rst parses inline text up to the marker.

## Transformations
- `src/inline.rs` (+ generated `src/inline/chars.rs`); hooks in `block.rs`, `block/list.rs`; `lib.rs` kinds; `inline_outline`; `omega inlines`; oracle comparison.

## Evidence
- Tests from docutils for each rule; oracle inline comparison on the corpus; `scripts/check.sh`; operator check of `omega tree` on a corpus paragraph.

## Decisions
- **deviation (under the user's rule "follow its spirit where docutils is inconsistent"; recorded in the parent):** after an unregistered URI scheme, keep searching the rest of the text for standalone URIs and emails. docutils' result depends on unrelated earlier text (`note:this and http://a.com` gets no link; `note:this and *x* http://a.com` does), contradicting its documented rule that standalone URIs are recognized. Only the unregistered match itself stays plain text. The oracle applies the same change to docutils' `Inliner.implicit_inline` as a documented patch, so comparisons stay exact.
- Tokens and nodes as proposed (adopted): `INLINE_MARKER` for every start/end string (plus `[`, `]_`, `_`, `__`, `<`, `>`), `ROLE` for `:name:`; nodes `EMPHASIS`, `STRONG`, `INLINE_LITERAL`, `INTERPRETED_TEXT`, `REFERENCE` (phrase, simple, anonymous, `|sub|_`, standalone URI and email), `EMBEDDED_TARGET`, `INLINE_TARGET`, `SUBSTITUTION_REFERENCE`, `FOOTNOTE_REFERENCE`, `CITATION_REFERENCE`, `PROBLEMATIC`. Escapes and line joins stay generic tokens.
- The `Inliner` is ported matcher by matcher (`src/inline.rs`), with each alternative tried in Python's backtracking order: the initial search, quoted start-strings, end-string search on the remaining text (where "start of text" rules apply again), the interpreted-text end with optional suffix role and refend, embedded links, the URI and email patterns, and recursive implicit search.
- Character classes come from generated tables (`tools/gen_inline_tables.py` → `src/inline/chars.rs`): Python 3.9.6's `\s` and `\w` (Unicode 13), docutils' openers, closers, delimiters, closing delimiters, matching pairs and URI schemes. Regenerate when the oracle's Python or docutils changes.
- Inline parsing runs in every text element docutils inline-parses: paragraphs (stopping before a `::` marker), section titles, terms and classifiers, field names, attributions, line-block lines. Classifier splitting now uses the real inline parse (plain text only), replacing the approximation from `261011-rst-nested-blocks`.
- known divergence (not a docutils inconsistency; an artifact of token boundaries): docutils' text for `Text::` keeps one colon, which here belongs to the `LITERAL_MARKER` token, so inline parsing stops before the marker. Only a role suffix ending exactly at the `::` (`` `x`:r:: ``) could differ; none in the corpus.
- **Oracle extended:** `omega inlines` prints the inline outline (`omega_rst::inline_outline`) keyed by block outline index; `tools/rst_oracle.py` compares it with docutils' inline elements per text element, with every role opaque (one `interpreted` node), as directives are. A non-anonymous embedded target is a `target` entry after its reference, and a `|x|_` substitution reference carries the reference's source, both mirroring docutils' tree.
- One of my own test inputs was wrong: a line of four backquotes alone is a transition, not a paragraph, so it has no inline markup. docutils agreed with the parser.

## Evidence
- Oracle on the corpus: **17/17 files, 1150/1150 blocks, 4/4 tables, and 325/325 inline elements match docutils** (substitution references, interpreted text, literals, references, footnote and citation references, emphasis, strong, inline targets). Renaming one kind in omega's output makes 4 files diverge, so the comparison bites.
- `tests/inline.rs`: 86 inline rules from docutils (including `problematic` cases, recognition rules, quoting, escapes, URIs, and each text element) plus 5 token tests; all passed on first run. `inline.rs` coverage 98.6% regions.
- New losslessness property over inline characters: 50,000 cases pass (release).
- `cargo test`: all pass; `omega roundtrip rst` 17/17; `scripts/check.sh` passes.
- Operator check: `omega tree` on `standard.rst`'s inline showcase paragraph: every construct is its own node with its markers, including an anonymous phrase reference spanning two lines and an embedded URI.

## Open Fronts
- Table cell contents (and so inline markup in cells) wait on the non-contiguous-parse decision.

## Next Actions
- None; closed.
