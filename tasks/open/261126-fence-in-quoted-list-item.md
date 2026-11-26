Filed as: 261126-fence-in-quoted-list-item
FKA:
AKA: fenced code in a block quote in a list item gains spaces; block view writes at the wrong offset
Legacy index:

keywords: implementation, active, markdown, panache, correctness, roundtrip

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261013-panache-local-fixes`, `261108-harvest-conversation-examples`, `261018-block-view-skeleton`

# A fenced code block in a quote in a list item prints back as written

In the CommonMark and GFM flavors, ordinary Markdown (a code fence quoted inside a list item) does not print back, which breaks laws L1 and L2. It was found in real agent chat output (`corpus/md/harvested/antigravity-03.md`).

## Current Reality
Measured 2026-11-26 on `panache-parser` 0.35.0 (`panache-omega` at `v3.18.0`, `0fefcb26`).

- observed: smallest form `- a\n  > ```\n` (11 bytes). The reported 56-byte input gives a 59-byte CST: `CODE_BLOCK` starts with a `LINE_PREFIX` that repeats the list indent already emitted in front of `>`.
- observed: `omega sem` (CommonMark, GFM) fails with `NodeId(9) Paragraph [53..59] is not inside its parent Document [0..56]`.
- observed: the structure should be an ordered list starting at 2 whose item holds `item` and a block quote, the quote holding paragraph `quote` and code `x`; then paragraph `after`. cmark-gfm, markdown-it-py 3.0.0 (`commonmark`) and `pandoc -f commonmark` 3.13 agree.
- observed: the Pandoc flavor's `InlineCode` reading is **right**. `pandoc -f markdown` 3.13 reads the same (`Code "> x >"` inside the item's `Plain`), because Pandoc Markdown wants a blank line before a block quote. With one added, Pandoc reads a quote with a code block, and Panache's `pandoc` flavor then loses bytes too.
- observed: variants of the old parser:

  | Shape | CommonMark, GFM | Pandoc |
  |---|---|---|
  | list > quote > fence, quote on a continuation line (bullet or ordered, ``` or `~~~` or math, closed, unclosed or empty, LF or CRLF, one or two quote levels) | lossy | lossless without a blank line before the quote, lossy with one |
  | list > quote > list > fence | lossy | lossless in the probed minimal form |
  | the same fence when the quote's `>` doesn't reach the item's content column (so no nesting) | lossless | lossless |
  | `- > ```` (quote and fence on the marker line); `- ```` ; `> - a` then an indented fence; top-level quote | lossless | lossless |
  | `- > q` then a fence on the next quoted line | lossy | lossy |
  | quote > list, fence on the marker line (`> - ````) | lossy | lossy |
  | quote > list > quote, fence on the marker line (`> - > ````) | lossy | lossless in the probed minimal form |

- observed: upstream `main` (`70aa767c`, v3.20.0, parser 0.37.0; read-only fetch into a scratch clone) gives byte-identical probe results to `v3.18.0` over 26,622 generated inputs, so upstream has not fixed this. Upstream's `TODO.md` history shows `bc0efc35` fixed an earlier fence-in-list-and-quote losslessness bug.
- observed, **block view**, on temp copies with the unfixed build:
  - on the reported file it prints `serving …`, then panics on the first `GET /state` (`end byte index 59 is out of bounds for string of length 56`, `omega-core/src/session.rs:181`) and the process exits. It shows nothing.
  - with at least three more bytes after the last block (a few trailing blank lines are enough) the shifted spans stay in bounds, so it **serves and shows wrong text**: the code block reads as the fence plus `\n\naf`, and the next paragraph as `er the quote\n\nla`.
  - **writes then reach the wrong bytes and `/save` stores them.** Appending `Z` to the shown code block changed `after the quote` to `afZter the quote`; appending to the shown paragraph changed `last one` to `laZst one`.
  - `/save` with no edit leaves the file byte-identical (the session keeps the source text itself).
- observed: `Session` and the block view never call `Tree::check`; only `omega sem` and tests do.
- observed: `omega roundtrip panache:*` passes 89/89, because no corpus file has the shape except the exempted one's generated nestings: `antigravity-03.md` itself reads fine as written, and `nested_containers` makes the shape by inserting it into containers.

## Desired Reality
A fence inside a quote inside a list item prints back byte for byte in all three flavors, reads as the reference reads it, and the block view shows and edits it correctly.

## Gap Analysis
`prepare_fence_open_line` (`panache-parser`, `blocks/code_blocks.rs`) rebuilds the fence's opening line from scalars and emits prefixes the core has already put in the tree. Fix it there ("depend, then fork, then write"): a local commit on `panache-omega`'s `omega`, with a patch and PR draft in `docs/upstream/panache/`. Nothing is pushed or posted.

## Known Facts / Assumptions / Unknowns
- observed: the core emits a quoted line's `>` markers, and any list indent in front of them, before it dispatches a block.
- unknown at opening: whether Ω should refuse a front-end tree that does not print back (see Evidence, criterion 8).

## Investigations
- A probe built each of 28 block constructs inside 17 container nestings, with three ways of opening a list item and three kinds of preceding content, LF and CRLF, in three flavors (26,622 parses), and checked `tree.to_string() == source`. It also hashed every tree, so a change to an already-lossless tree shows.

## Models / Forecasts / Risks
- risk: the opener is shared with math fences, and prefix handling differs between marker lines and continuation lines. Mitigation: compare every probe tree before and after.
- risk: other lossy shapes stay (the probe finds many that are not about fences). Each can reach the block view the same way. They are listed under Open Fronts.

## Evidence
Acceptance criteria:
1. The reported input, and these variants, print back exactly in all three flavors: bullet and ordered markers; backtick, tilde and math fences; closed, unclosed and empty; LF and CRLF; one and two quote levels; quote > list and quote > list > quote with the fence on the marker line. Pinned by parser golden fixtures and `omega-md` tests that fail before the fix.
2. In the probe, the only fenced inputs still lossy are ones whose cause is not the fence opener, each named under Open Fronts. No tree that was lossless before changes.
3. `omega sem` accepts the reported input in all three flavors; CommonMark and GFM agree with cmark-gfm's structure, and Pandoc with `pandoc -f markdown`.
4. The `nested_containers` exemption is removed and the law passes on every document.
5. The block view, driven over HTTP on temp copies, shows the right blocks, and each edit lands in the block it names.
6. Panache's full validation passes on the fix; the old `omega` tip is kept as a branch; the patch applies to upstream `main` and passes there; patch and draft are in `docs/upstream/panache/`.
7. `scripts/check.sh` passes and `omega roundtrip panache:{commonmark,gfm,pandoc}` is exact.
8. Whether Ω should refuse a tree that does not print back is decided or written up as a proposal.

## Decisions
- decided (2026-11-26, engineer): its own task, not a progress bullet in `261013`, because it breaks L1/L2 and has its own acceptance criteria.

## Open Fronts

## Next Actions
- Failing golden fixtures and `omega-md` tests, then the fix.
