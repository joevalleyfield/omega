Filed as: 261126-toas-omega-review
FKA:
AKA: block view security; Send action review; review before landing toas-omega
Legacy index:

keywords: review, inception, block-view, security, correctness

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261018-block-view-skeleton`, `261126-locked-blocks`

# Review of the unlanded block-view work

Review the `toas-omega` commits before landing them, and track what the review found.

## Current Reality
Reviewed 2026-11-26: the changes from the fork point to `553feac8`, exercised on the merged tree `trslrknk`. `scripts/check.sh` passes on that tree (`261126-locked-blocks`); none of the findings below is covered by it.

**Read:** the server changes (`main.rs`: Send, Cancel, follow, save, add), the page's preview, editing, follow and send code and a search of the whole page for HTML-writing calls, `Session::insert_section` and its law, the README changes, and the Send, Cancel and follow parts of the wire document.

**Not reviewed:** the page's layout, selection, drag and log code beyond that search, and most of the new tests.

## Findings
Items marked *observed* were reproduced on 2026-11-26 against temporary files, with harmless commands standing in for the send command.

### 1. Other sites' requests are accepted (serious)
The server listens on `127.0.0.1` and checks neither `Host` nor `Origin`, and asks for no token. Block ids are small numbers; the document's was `0`.
- observed (merged tree): requests with a foreign `Origin` and a plain-text content type replaced the whole document and then ran Send. The command read the replaced text.
- observed (merged tree): `GET /state` with a foreign `Host` returned the file's text.
- observed (**default line too**): the same kind of request replaced the document and saved it to the file. This part is not new in `toas-omega`.
- inferred: a web page open in the same browser can send such requests while the server runs. With `--send-command` pointing at an agent, the page chooses the text the agent acts on. A DNS rebinding attack could also read replies.
- not tested: whether a current browser's local-network protections stop a public page from reaching the server. The server shouldn't depend on them.

### 2. The preview runs script from the document (serious; new)
`inlineHtml` builds HTML from a paragraph's or heading's text. It escapes `&`, `<` and `>` but not quotes, and takes any link target.
- observed: a link target containing a quote added an `onmouseover` attribute, and hovering the link ran its script.
- observed: clicking a link with a `javascript:` target ran the send command.
- It needs the Preview pane on, then a hover or a click. Documents holding agent output are text the user didn't write.

### 3. Cancel can kill a later run (new)
Cancel starts a timer that sends SIGKILL after ten seconds if *a* run is going. It doesn't check that it is the run that was cancelled.
- observed: cancel a run, start another at once; the second, never cancelled, ended with `failed (signal: 9 (SIGKILL))` after 10.0 s.

### 4. A conflict can leave no way out (new)
- observed: with an unsaved edit, an append to the file is merged and clears the undo history. A later rewrite of the file then reports a conflict ("save or undo first"). Save is refused because the file changed, and there is nothing to undo.
- The edit is still on the page, so it can be copied out by hand. The merge also takes away undo for the unsaved edit.
- inferred: "save" in that message never works during a conflict, since Save refuses whenever the file differs from what the server last read.

### 5. Send through a block can point inside the next block's indentation (new)
`through` skips all whitespace after the block, including the next line's indentation.
- observed: for `para\n\n    code line\n`, `OMEGA_SEND_AT` was 10, after the four spaces, not 6, the start of the line. A result inserted there would take the code's indentation and leave the code without it.
- not tested: blocks inside lists and quotes.

### 6. A run outlives the server (new)
The command gets its own process group, so that Cancel can signal it.
- observed: after SIGINT to the server, the command was still running.
- inferred: Ctrl-C in a terminal doesn't reach it either.

### 7. Documents that disagree with the code
- README "Adding blocks" says it is not built in the page yet; the page has the `+` bar, and the page tests cover it.
- The wire document says the send command's output is dropped, then that its standard output is the preview.

### No problem found
`insert_section`, read through: it builds candidate texts and keeps one only through the session's checked path, like the other structural writes. `261126-locked-blocks` has to cover it.

## Desired Reality
The block view acts only on requests from its own page, a document's text can't run script there, and the other findings are fixed or accepted by the user.

## Gap Analysis
Findings 1 and 2 decide whether Send is safe to use at all. 1 also needs a fix on the default line.

## Known Facts / Assumptions / Unknowns
- unknown: whether the user runs this block view with `--send-command` today.
- unknown: what the send command in real use will do with replaced text.

## Investigations
Done for this review: see Findings. The reproduction scripts were throwaways; each finding gives the steps.

## Models / Forecasts / Risks
- risk: fixing 1 without 2 leaves script in the page, which sends requests that pass any origin check.

## Transformations
All **proposed** (assistant), none made:
1. Accept only a `Host` of `127.0.0.1:PORT` or `localhost:PORT`. For every `POST`, require the page's own `Origin`, or a token made at startup and sent in a custom header; decide what other local clients (the wire tests, scripts) then send.
2. Build the preview from DOM nodes, not HTML strings, and allow only `http`, `https`, `mailto` and relative link targets.
3. Give each run a number, and let the timer kill only the run it was started for.
4. Give a conflict a real way out (keep the page's text aside, or an explicit choice of side), and keep undo across a merged append or say that it is gone.
5. Skip only blank lines in `through`, stopping at the start of the next line that has text.
6. Stop the run when the server stops, or say that it keeps going.
7. Correct both documents.

**An idea of mine:** fix 1 on the default line first, then land `toas-omega` together with fixes for 2 to 4. 1 is exposed today, and 2 to 4 can run the command or lose a run or an edit.

## Evidence
For closure: a test per fixed finding. For 1 and 2, requests with a foreign `Origin` or `Host` are refused, and the two link payloads render as inert.

## Decisions
- The user asked for this review before landing (2026-11-26). Whether and when to land, and which fixes come first, are open.

## Open Fronts
- Landing order against `261126-locked-blocks` slice 1.

## Next Actions
- The user decides which findings to fix before landing.
- Until 1 and 2 are fixed: don't use `--send-command` on a machine that is also browsing, or with documents from others.
