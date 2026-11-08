Filed as: 261108-harvest-conversation-examples
FKA:
AKA:
Legacy index:

keywords: corpus, harvest, jsonl, claude, codex, antigravity, matchers, math, markdown, rst

Parent: 261011-omega-requirements
Depends on:
Blocks:
Blocked by:
Related: 261101-math-expressions

# Harvest example content from past agent conversations

Find real Markdown, rST and math that people and models wrote, by matching over the user's past Claude Code, Codex and Antigravity transcripts, so that the corpus and the next features rest on data instead of guesses.

## Current Reality
- The corpus holds CommonMark spec examples, docutils test documents and the project's own files (`corpus/`). The math inventory found five uses of `:math:`, all inline, and none in the project's own files, so math was motivated by shape and not by data.
- The user's past conversations are on this machine: about 98 MB of Claude Code JSONL (`~/.claude/projects`), 162 MB of Codex sessions (`~/.codex/sessions`), and Antigravity conversation logs (`~/.gemini/antigravity/brain/*/.system_generated/logs/*.jsonl`, 85 whole-conversation files; the `chunks/` directories slice the same logs). Too much to read by hand.

## Desired Reality
- A local tool (`tools/harvest.py`, standard library only) that reads the three formats into one stream of messages (source, session, role, kind, text), runs named matchers over it, reports counts, and writes diverse samples to an ignored directory.
- Matchers for math in every spelling seen (`$…$`, `$$…$$`, `\(…\)`, `\[…\]`, `math` fences, `:math:`, `.. math::`, Unicode math characters, bare LaTeX commands), for Markdown constructs (tables, nested lists, reference links, footnotes, task lists, HTML blocks, fence info strings, setext headings), and for rST constructs (directives, roles, field lists, tables, section underlines).
- A few curated examples promoted into `corpus/`, each recording its source and why it is interesting.

## Gap Analysis
- Three formats with different shapes; assistant prose and user prose are the target, while tool output (file contents) duplicates files already available and is counted apart.
- Matchers will be noisy (`$` as currency). The first pass reports precision by sampling, not by assertion.
- Sampling for diversity needs a signature per hit, so that a hundred copies of the same shape do not crowd out a rare one.

## Known Facts / Assumptions / Unknowns
- decided (user, 2026-11-08): content in these three stores is fair game for the assistant to read, since it has already left the machine to those providers and nothing in it is corporate. The volume, not privacy, is what matters.
- observed: Claude lines carry `type` (`user`, `assistant`, `attachment`, …) and `message.content` as text or blocks; Codex lines are `response_item` payloads with `input_text` and `output_text`; Antigravity lines carry `source` (`USER_EXPLICIT`, `MODEL`), `type` and `content`.
- observed: `~/.gemini/jetski-standalone-oauth-token` is a credential and is never read.
- unknown: how much of the math is assistant-written Unicode versus LaTeX; how often rST appears at all.

## Investigations
- Count hits per matcher and source. Sample 30 hits per matcher by hand for precision.
- observed (2026-11-08), first pass of `python3 tools/harvest.py stats`, with sessions about this project left out (they would count our own talk about math and rST as evidence): 8,300 prose and authored messages in all, about 2,800 from Antigravity assistants. Markdown is everywhere: nested lists (about 2,100 hits), ordered lists that do not start at 1, fences with info strings (about 600), tables (about 100), task lists (about 380), HTML comments, GitHub admonitions (26), footnotes (20), front matter. rST is close to absent: 8 role hits, 3 grid-table hits, no directive, no field list, no section underline.
- observed: 143 distinct LaTeX sources (`python3 tools/harvest.py math-check`); 104 read with no diagnostic and the syntax tree printed all 143 back exactly (L1). Of the rest, most are shell fragments inside Codex tool traces that the `$` matcher takes for math (`\"`, `\n`, backticks). Real gaps: `\dots` (4 sources) and `\xrightarrow{…}` (1), neither in the symbol tables generated from docutils. Most of the math is Antigravity assistant prose and tables, and a few projects account for most of it, so the volume overstates the variety.
- observed: models put math inside table cells (`$S_0 \to D_{0\to 1}$`) and inside bold, which exercises the table and emphasis paths of the Markdown front end together with math.
- observed: Codex "user prose" includes harness trace lines (`[245] tool exec call: …`); a filter would raise precision.

## Models / Forecasts / Risks
- A matcher with low precision wastes review time; report precision with each count.
- Samples may hold secrets pasted into prompts. They stay in an ignored directory, and only curated examples are committed after a look.

## Transformations
- `tools/harvest.py`; an ignored `harvest/` output directory; curated files under `corpus/`.

## Evidence
- The tool runs on all three stores and prints a table of counts; `scripts/check.sh` still passes; curated examples round-trip through the front ends.

## Findings from the corpus
- observed (2026-11-08): all seven promoted messages change meaning on md→rst→md, for two reasons, both now in `KNOWN` in `crates/omega-cli/tests/cross.rs`. (1) Heading levels: chat output starts at `###` or `##`, rST has only the order of its underline styles, so a section at level 3 with nothing above comes back at level 1 (`Section:3` → `Section:1`). Nothing is dropped from the text, but the Markdown level is lost. This is the cross-format law (F → Ω → G → Ω → F = id) failing on ordinary documents, which the older corpus never exercised because its documents start at level 1. (2) Code in strong, the known nested-inline-markup limit.
- decided and built (user, 2026-11-08; the idea was the assistant's): the rST projector writes a comment `.. omega:level 3` before a section whose Ω level differs from the depth its underline gives it, and the rST reader applies it, as Markdown already does with `<!-- omega:level N -->` past level 6. A comment is the inert place rST already has, so the escape ladder (README M7; AGENTS.md) applies. Only where the level is not depth + 1, so ordinary documents carry none. Two of the seven messages now keep their meaning across formats (the `KNOWN` entries for `antigravity-01` and `-02` now name the code block language, which rST has no place for); the other five keep only the code-in-strong reason.
- observed: the `lossy` self-check now fails 6 files, up from 4: two harvested messages end a line in a stray space.

## Decisions
- decided (user, 2026-11-08): proceed.

## Open Fronts
- Whether to feed the findings back as property-test generators.

## Next Actions
- ~~Build the extractor and matchers; run the stats pass; report counts and precision.~~ Done 2026-11-08 (`tools/harvest.py`, `crates/omega-math/examples/read_stdin.rs`).
- proposed: add `\dots` and extensible arrows (`\xrightarrow`, `\xleftarrow`) to the LaTeX reader, which are beyond docutils' tables (README, Math expressions: "added when wanted"); these two are wanted by data.
- proposed: pick curated examples per Markdown matcher by shape and promote a few into `corpus/md/` with their provenance; run them through the front ends and the all-pairs matrix.
- proposed: filter Codex harness lines from prose; add a precision column to `stats` from a hand-labelled sample.
- decided and built (user, 2026-11-08; the carrier was the assistant's design): nested inline markup crosses through rST as an `omega-nest` role holding the construct in a small HTML-like notation. Measured first: docutils and Sphinx read `**`x`**` as a strong holding backquotes, so no native spelling exists. Five more corpus documents (`SOURCES.md`, the one-pager copies, the setext task) keep their meaning, and the harvested files now differ only in code block language. Panache nests all the Markdown cases tried (`***a** b*`, `*a **b** c*`, `**`a`b**`) as CommonMark specifies.
