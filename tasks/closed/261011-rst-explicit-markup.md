Filed as: 261011-rst-explicit-markup
FKA:
AKA: rst comments; rst directives; hyperlink targets; substitution definitions; footnotes; citations
Legacy index:

keywords: rst, implementation, historical, correctness, trivia

Parent: `261011-omega-rst-parser`
Depends on: `261011-rst-sections`
Blocks:
Blocked by:
Related:

# omega-rst: explicit markup

Recognize explicit markup (`..` comments, directives, hyperlink targets, substitution definitions, footnotes, citations, and the `__` anonymous-target shorthand) with docutils' extents, and split each construct's first line into tokens.

## Current Reality
- observed: process slip: this task file was written at closing, not before the work started (AGENTS.md: "every change has a task"). The work followed the parent's planned follow-on list.
- observed: before this task, 6 of the 14 corpus files first diverged at a comment, directive or target; oracle 0/14 files, 28/1121 blocks.

## Decisions
- Rules read from docutils 0.23 (`Body.explicit_markup`, `Body.anonymous`, `explicit.constructs`, `comment`, `hyperlink_target`, `substitution_def`, and `StringList.get_indented` for extents). Constructs are tried in docutils' order: footnote, citation, hyperlink target, substitution definition, directive, else comment; explicit markup is tried before adornment lines, so `..` is never a short transition.
- **Extents:** the first line plus following lines that are indented or blank, up to the first unindented text line; hyperlink targets stop at the first blank line; trailing blank lines stay outside the construct. docutils' "tiny but practical wart" is kept: `..` alone followed by a blank line is an empty comment ending there.
- **Fallbacks, as in docutils:** a malformed target (`.. _name` with no colon) or an unclosed substitution name is a comment; a substitution definition whose content isn't an embedded directive (including empty content) is an `ERROR` node (docutils drops it with an error).
- New tokens: `EXPLICIT_MARKER` (`..`), `DIRECTIVE_NAME`, `DOUBLE_COLON`, `TARGET_NAME` (`_name:`, `__:`, a backquoted name, or the `__` shorthand), `SUBSTITUTION_NAME` (`|name|`), `LABEL` (`[1]`, `[#]`, `[#name]`, `[*]`, `[CIT2002]`). Head tokens are emitted only when the head fits on the first line; continued names fall back to `TEXT` with the node kind still right.
- New nodes: `COMMENT`, `DIRECTIVE` (opaque), `TARGET`, `SUBSTITUTION_DEFINITION`, `FOOTNOTE`, `CITATION`.
- **Labels are an outline rule, not a CST difference:** docutils' parser gives a `label` child only to citations and manually numbered footnotes (auto-numbered and auto-symbol labels come from a transform, i.e. semantics), so `outline` emits `label` from the `LABEL` token's text. The CST treats every label the same.
- **Footnote and citation bodies are deferred** to the nesting follow-on: they need nested block parsing. Their full docutils outlines are written as `#[ignore]` tests (4 in all, with block-quote cases) that become that follow-on's acceptance tests.
- Every expected outline in `tests/explicit.rs` was produced by docutils itself first (35 inputs), and all agreed with the rules as read. One gap found that way and fixed: a substitution name continued onto the next line still needs a directive as content.

## Evidence
Oracle: **4/14 files match docutils** (`section_titles.rst`, `list_table.rst`, `header_footer.rst`, `index.rst`), **81/1121 blocks** before first divergence (from 28). Every remaining first divergence is a list, field list, block quote, literal block or table.
- `cargo test`: 117 passed, 0 failed, 4 ignored; `explicit.rs` coverage 98.25% regions, 97.85% lines.
- `omega roundtrip rst` 14/14 exact; losslessness properties pass; `scripts/check.sh` passes.

## Next Actions
- None; closed.
