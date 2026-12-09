<!-- PR draft for jolars/panache. Not offered upstream or posted: the patch beside this draft is commit `7ae17061` on `omega` (`../panache-omega`), made on top of drafts 24 to 26; apply 24 and 25 first. -->

# fix(parser): link only the bare schemes cmark-gfm links in the CommonMark dialects

## Summary

```markdown
see data:x and ssh://x.test now
```

`cmark-gfm -e autolink` links neither. The parser linked every scheme in its list of known ones. `cmark-gfm` links `http`, `https` and `ftp` before `//`, and `mailto:` and `xmpp:` before an email address.

Justification: **R** (`cmark-gfm`). This narrows, in the CommonMark dialects, a list upstream chose on purpose, so ask before offering it. A `commonmark` reader with `autolink_bare_uris` turned on by hand is also narrowed, where `pandoc` would link more schemes.

## Change

`try_parse_bare_uri_with_hugo` refuses other schemes when reading a CommonMark dialect, and takes `mailto:` and `xmpp:` addresses by `cmark-gfm`'s email rule. The Pandoc dialect and the public `try_parse_bare_uri` are unchanged.

## Tests

Golden case `gfm_bare_uri_schemes`. `cargo test --workspace`, `clippy` and `fmt --check` pass.
