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

**Fixed on the default line** (2026-11-26, user asked for this first). The server now requires its own `Host` on every request, and refuses a `POST` whose `Origin` isn't that address (`docs/block-view-wire.md`, "Which requests it answers"). A `POST` with no `Origin` is still accepted, for scripts and tests; there is no token (the assistant's choice: a program on the same computer isn't kept out).
- observed: two new wire tests failed before the fix and pass with it; a third checks that the server's own addresses are accepted.
- observed in the built-in browser: the view's own page edited and saved; from a page on another local port, four `fetch` requests and a form post got `403`, and the file kept only the own page's edit.
- observed on a scratch merge of the fix with `553feac8`, since removed (conflicts only in the README and workboard, resolved as before): `scripts/check.sh` passed on a second run, 819 tests and 15 page tests. With a foreign `Origin`, `/send`, `/cancel` and `/follow` got `403` and the send command didn't run.
- observed: on the first run there, `cancel_stops_the_running_command_and_its_children` failed ("the send command did not finish", a 5 s wait). It passed 10 times alone, 10 times with the wire tests, and in the second full run. **Cause not found.** Its command starts a child process, and it is cancelled at once.
- The `toas-omega` workspace itself, and the saved merge `trslrknk`, don't have this fix or those for 2 to 4.

### 2. The preview runs script from the document (serious; new)
`inlineHtml` builds HTML from a paragraph's or heading's text. It escapes `&`, `<` and `>` but not quotes, and takes any link target.
- observed: a link target containing a quote added an `onmouseover` attribute, and hovering the link ran its script.
- observed: clicking a link with a `javascript:` target ran the send command.
- It needs the Preview pane on, then a hover or a click. Documents holding agent output are text the user didn't write.

**Fixed** (2026-11-26, `ynyrstvx`). The page builds the preview's elements itself and sets their text; only relative, `http`, `https` and `mailto` targets become links (README, "Preview").
- observed: a new page test with hostile links, attributes and tags ran the document's script before the fix and passes after it (headless Chrome).

### 3. Cancel can kill a later run (new)
Cancel starts a timer that sends SIGKILL after ten seconds if *a* run is going. It doesn't check that it is the run that was cancelled.
- observed: cancel a run, start another at once; the second, never cancelled, ended with `failed (signal: 9 (SIGKILL))` after 10.0 s.

**Fixed** (2026-11-26, `snuulons`). Runs are numbered and the delayed kill applies only to the run that was cancelled. A new wire test failed before and passes after.

**The failed Cancel test** under finding 1, a likely cause:
- observed: outside the server, SIGTERM sent to the group 0 to 20 ms after starting `sh -c 'sleep & sleep; wait'` left a child running in 2 of 1500 tries (macOS, `sh` is bash 3.2). The shell was gone and the child kept the output pipe open.
- inferred: this is what failed the test, which waits 5 s while the SIGKILL comes after 10. The failure itself wasn't caught in the act.
- The test now cancels only once the command's children are up; 20 repeats passed. The server's behaviour is unchanged and the wire document states the limit: such a Cancel takes 10 s.

### 4. A conflict can leave no way out (new)
- observed: with an unsaved edit, an append to the file is merged and clears the undo history. A later rewrite of the file then reports a conflict ("save or undo first"). Save is refused because the file changed, and there is nothing to undo.
- The edit is still on the page, so it can be copied out by hand. The merge also takes away undo for the unsaved edit.
- inferred: "save" in that message never works during a conflict, since Save refuses whenever the file differs from what the server last read.

**Fixed** (2026-11-26, `wxoupozu`; the behaviour is the assistant's proposal, README "When the file changes underneath"). A conflict shows **Take the file's version** (`POST /take`): the file isn't written, and the page's text becomes an undo step. A merged append keeps undo, adding what arrived to each older text; it still clears undo when an older text ends differently in a final newline. The messages no longer say "save".
- observed: three new or extended wire tests failed before and pass after; a page test covers the button.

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

**Fixed** (2026-11-26, PM cycle): both documents corrected. The same pass added the page's follow, Send and Cancel to the README Status section.

### No problem found
`insert_section`, read through: it builds candidate texts and keeps one only through the session's checked path, like the other structural writes. `261126-locked-blocks` has to cover it.

## Desired Reality
The block view acts only on requests from its own page, a document's text can't run script there, and the other findings are fixed or accepted by the user.

## Gap Analysis
Findings 1 to 4 are fixed, and landed with the `toas-omega` work. 7 is fixed. 5 and 6 are open.

## Known Facts / Assumptions / Unknowns
- unknown: whether the user runs this block view with `--send-command` today.
- unknown: what the send command in real use will do with replaced text.

## Investigations
Done for this review: see Findings. The reproduction scripts were throwaways; each finding gives the steps.

## Models / Forecasts / Risks
- risk: fixing 1 without 2 leaves script in the page, which sends requests that pass any origin check.

## Transformations
All **proposed** (assistant). 1 to 4 are made, as described under their findings:
1. (made) Accept only a `Host` of `127.0.0.1:PORT` or `localhost:PORT`. For every `POST`, require the page's own `Origin`, or a token made at startup and sent in a custom header; decide what other local clients (the wire tests, scripts) then send.
2. (made) Build the preview from DOM nodes, not HTML strings, and allow only `http`, `https`, `mailto` and relative link targets.
3. (made) Give each run a number, and let the timer kill only the run it was started for.
4. (made) Give a conflict a real way out (keep the page's text aside, or an explicit choice of side), and keep undo across a merged append or say that it is gone.
5. Skip only blank lines in `through`, stopping at the start of the next line that has text.
6. Stop the run when the server stops, or say that it keeps going.
7. Correct both documents.

**An idea of mine:** with 1 fixed, land `toas-omega` together with fixes for 2 to 4, which can run the command or lose a run or an edit.

## Evidence
For closure: a test per fixed finding. For 1 and 2, requests with a foreign `Origin` or `Host` are refused, and the two link payloads render as inert.

Merged tree with fixes (2026-11-26): `scripts/check.sh` passed on its second run, 822 tests passed, 0 failed, 3 ignored; identity round trip 116/116; 17 page tests. The first run stopped at a Clippy lint in the `/take` code, since corrected.

**Not done:** a hands-on test of the fixes in the built-in browser. It needed an approval nobody was there to give, and the user chose to land without it.

## Decisions
- The user asked for this review before landing (2026-11-26), then for finding 1 to be fixed on the default line.
- The user then said "Fix and land" (2026-11-26), answering whether to land with fixes for the preview, Cancel and conflict bugs, and later to land without the built-in browser test.

## Open Fronts
- None beyond findings 5 and 6.

## Next Actions
- Fix or accept 5 and 6.
- Try the preview and the conflict button by hand.
- Builds of the `toas-omega` workspace as it stands, or of `trslrknk`, still have findings 1 to 4: don't run them with `--send-command`.
