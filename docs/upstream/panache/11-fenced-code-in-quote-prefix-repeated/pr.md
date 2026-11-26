<!-- PR draft for jolars/panache. Not pushed or posted: the local branch is Ω's `omega` in `../panache-omega` (the same two changes on `v3.18.0`). Patches (relative to upstream `main` at `70aa767c`, v3.20.0): the two `.patch` files beside this draft. -->

# fix(parser): don't repeat container prefixes before a quoted fence

## Summary

Two shapes of fenced code in a blockquote and a list break losslessness. In each, the fence opener emits prefix bytes the core has already put in the tree, so `tree.text()` is longer than the input and every later range is shifted.

- `- item\n  > ```\n` prints back as `- item\n  >   ```\n`: the item's indent is repeated after `>`. When the opener strips the opening line's `>` markers, it flushes the list indent in front of them as a `LINE_PREFIX`, though the core emitted it along with the markers. It now only skips it. This is the common shape: any fence quoted inside a list item.
- `> - ```\n` prints back as `> - > ```\n`: on a list marker's line, the quote's `>` is repeated. The explicit first-line path no longer re-emits it. In `> - > ```\n` the opener also stripped every `>` before the list indent, which put the inner marker into the fence token. That line now uses `StrippedLines::dispatch_tail`, which strips in stack order.

Math fences share the opener and are fixed too.

### Demo

Input (`demo.md`; `panache parse --flavor commonmark`):

````markdown
- item
  > ```
  > x
  > ```
````

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..31
  LIST@0..31
    LIST_ITEM@0..31
      PLAIN@2..7
      BLOCK_QUOTE@7..31
        CODE_BLOCK@11..31
          CODE_FENCE_OPEN@13..17
          CODE_CONTENT@17..23
          CODE_FENCE_CLOSE@27..31
```

After (this branch), CST nodes:

```
DOCUMENT@0..29
  LIST@0..29
    LIST_ITEM@0..29
      PLAIN@2..7
      BLOCK_QUOTE@7..29
        CODE_BLOCK@11..29
          CODE_FENCE_OPEN@11..15
          CODE_CONTENT@15..21
          CODE_FENCE_CLOSE@25..29
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<ul>
<li>item
<blockquote>
<pre><code>x
</code></pre>
</blockquote>
</li>
</ul>
```

Input (`demo-marker-line.md`; `panache parse --flavor commonmark`):

````markdown
> - ```
>   x
>   ```

> - > ```
>   > x
>   > ```
````

Before (upstream `main`), CST nodes:

```
DOCUMENT@0..53
  BLOCK_QUOTE@0..24
    LIST@2..24
      LIST_ITEM@2..24
        CODE_BLOCK@4..24
          CODE_FENCE_OPEN@6..10
          CODE_CONTENT@10..16
          CODE_FENCE_CLOSE@20..24
  BLANK_LINE@24..25
  BLOCK_QUOTE@25..53
    LIST@27..53
      LIST_ITEM@27..53
        BLOCK_QUOTE@29..53
          CODE_BLOCK@31..53
            CODE_FENCE_OPEN@31..35
            CODE_CONTENT@35..43
            CODE_FENCE_CLOSE@49..53
```

After (this branch), CST nodes:

```
DOCUMENT@0..51
  BLOCK_QUOTE@0..22
    LIST@2..22
      LIST_ITEM@2..22
        CODE_BLOCK@4..22
          CODE_FENCE_OPEN@4..8
          CODE_CONTENT@8..14
          CODE_FENCE_CLOSE@18..22
  BLANK_LINE@22..23
  BLOCK_QUOTE@23..51
    LIST@25..51
      LIST_ITEM@25..51
        BLOCK_QUOTE@27..51
          CODE_BLOCK@29..51
            CODE_FENCE_OPEN@29..33
            CODE_CONTENT@33..41
            CODE_FENCE_CLOSE@47..51
```

CommonMark reference (markdown-it-py, `commonmark` preset):

```html
<blockquote>
<ul>
<li>
<pre><code>x
</code></pre>
</li>
</ul>
</blockquote>
<blockquote>
<ul>
<li>
<blockquote>
<pre><code>x
</code></pre>
</blockquote>
</li>
</ul>
</blockquote>
```

## Tests

- New golden parser case `fenced_code_in_list_item_blockquote_commonmark`: backtick, tilde and unclosed fences in a quote in a list item, one of them two quotes deep.
- New golden parser case `fenced_code_on_quoted_list_marker_line_commonmark`: fences on a quoted list marker's line, including quote, list, quote.
- Both fail the harness's losslessness check before their commit.
- No existing snapshot changes.
- A probe of 28 block constructs in 17 container nestings (26,622 parses over CommonMark, GFM and Pandoc flavors) goes from 3506 lossy parses to 2216. No parse that was lossless changes its tree.

## Not covered

- Two list markers and a quote on one line (`- - > p\n    > q\n`) loses bytes for any block, paragraphs included.
- Pandoc flavor: fenced divs, line blocks and LaTeX environments in a quote in a list item are still lossy.
- The formatter isn't idempotent on an unclosed fence in a blockquote (`> ```\n> x\n\ny\n` gains a `>` on each run). That happens without a list and before this change.

## Related issue

None filed.

## Checklist

- [x] PR is focused and avoids unrelated changes
- [x] Commit messages follow [Conventional
  Commits](https://www.conventionalcommits.org)
- [x] Added or updated tests for behavior changes
- [x] Ran `cargo check`
- [x] Ran `cargo test`
- [x] Ran `cargo clippy --all-targets --all-features -- -D warnings`
- [x] Ran `cargo fmt -- --check`
- [ ] Updated docs or README if needed (no user-visible docs change)
- [x] Did not manually edit `CHANGELOG.md`

Validation on this branch (based on upstream `main`, `70aa767c` (v3.20.0)): `cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo fmt -- --check`, with 7207 tests passed, 0 failed, 10 ignored (baseline on `main`: 7205 passed).
