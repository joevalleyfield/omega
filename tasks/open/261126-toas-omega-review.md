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

**Fixed** (2026-11-29; criteria 5a to 5d below). The offset is now the start of the first line after the block that has text.
- observed on the code before the fix (a probe that sent through every block of 39 short Markdown and rST documents, then 22 more): the offset fell inside a line after paragraphs, quotes and list items in both formats, including inside lists and quotes and in CRLF files. Every block extent in those documents ended after a line ending or at the end of the text.
- observed: inside containers, a line start is not enough to keep a result in the container. An unindented result inserted there can end a list or split a quote, and later text can change kind: a list item's second paragraph leaves the item (a block quote in rST), and an indented code block in an item leaves it and gains two spaces of code (cmark-gfm 'code in item' before, '  code in item' after). In rST, a paragraph inserted after a `::` paragraph turns its literal block into a block quote. The limits are in `docs/block-view-wire.md`, "Send". No product behaviour was added for them (see Open Fronts).

### 6. A run outlives the server (new)
The command gets its own process group, so that Cancel can signal it.
- observed: after SIGINT to the server, the command was still running.
- inferred: Ctrl-C in a terminal doesn't reach it either.

**Fixed on Unix** (2026-11-29; criteria 6a to 6f below; the behaviour is **proposed**, README and `docs/block-view-wire.md`, "When the server stops"). For each run the server starts a watchdog `sh` in its own process group and holds the writing end of its input (`crates/omega-block-view/src/watchdog.rs`). When the server ends, the input closes, and the watchdog sends the run's group SIGTERM, then SIGKILL ten seconds later if the group still has a process. A finished run dismisses its watchdog. The command's shell waits at a gate until the watchdog has been given the group.

### 7. Documents that disagree with the code
- README "Adding blocks" says it is not built in the page yet; the page has the `+` bar, and the page tests cover it.
- The wire document says the send command's output is dropped, then that its standard output is the preview.

**Fixed** (2026-11-26, PM cycle): both documents corrected. The same pass added the page's follow, Send and Cancel to the README Status section.

### No problem found
`insert_section`, read through: it builds candidate texts and keeps one only through the session's checked path, like the other structural writes. `261126-locked-blocks` has to cover it.

## Acceptance criteria for 5 and 6
Written before the implementation (2026-11-29). The design choices in them are **proposed** (assistant, following a direction from the PM that the user has not seen).

### 5. Where a result goes
- [x] 5a. When some later line has text, `OMEGA_SEND_AT` is the byte offset of the start of the first such line after the block. A line holding only spaces, tabs, form feeds or vertical tabs is blank. LF, CRLF and a lone CR end a line. Tests cover Markdown and rST: top-level indented code, list items, nested lists, block quotes, rST indented quotes and literal blocks, CRLF files, and blank lines that hold spaces.
- [x] 5b. When no later line has text, the offset is the end of the text.
- [x] 5c. A command that inserts a result ending in a blank line at the offset leaves a following top-level indented code block with its code unchanged (checked through Send).
- [x] 5d. What happens to containers when a result is inserted at the offset is checked with `omega sem` and stated in the wire document. No prefixing or other new behaviour is added for containers.

### 6. When the server ends
All on Unix.
- [x] 6a. When the server is ended by SIGINT sent to its process group (what Ctrl-C does), SIGTERM or SIGHUP while a run is going, the run's process group gets SIGTERM, and no process in it remains.
- [x] 6b. A run that doesn't stop on SIGTERM gets SIGKILL ten seconds later, as with Cancel, and no earlier.
- [x] 6c. The server still ends at once, with or without a run, and its exit status reports the signal.
- [x] 6d. A signal arriving right after Send leaves no run behind: the command either never starts or is stopped.
- [x] 6e. Ending the server after a run has finished signals nothing that the run left behind.
- [x] 6f. The server's signal handling is unchanged, so a signal that the server was started ignoring still doesn't end it or the run.

### Evidence for 5 and 6 (2026-11-29)
**Tests seen to fail on the code before the fix**, each for the stated reason, then pass with it (`cargo test -p omega-block-view --test wire`; before: 44 passed, 6 failed; after: 50 passed):
- `the_offset_is_the_start_of_the_next_line_that_has_text` (5a, 5b): 17 of its 21 cases were wrong. The 4 that were already right are a following list item, a following `>` line, and the two with no later text.
- `a_result_inserted_at_the_offset_leaves_the_code_after_it_alone` (5c): the file came out as `para\n\n    RESULT\n\ncode line\n`.
- `server_end::ending_the_server_stops_the_run_with_sigterm` (6a, 6c): the run outlived SIGINT to the server's group, SIGTERM, SIGHUP to the group, and SIGKILL.
- `server_end::a_run_that_ignores_sigterm_is_killed_ten_seconds_after_the_server_ends` (6b).
- `server_end::a_signal_right_after_send_leaves_no_run_behind` (6d): the command ran on after a signal 0, 1, 2, 5, 10, 20 and 50 ms after the reply to Send.
- `server_end::the_commands_standard_input_is_empty`: the command read the server's input.

**Tests that passed before the fix** guard against it doing too much:
- `server_end::ending_the_server_leaves_alone_what_a_finished_run_left_behind` (6e). It failed when the fix was altered to drop the watchdog without dismissing it.
- `server_end::a_signal_the_server_was_started_ignoring_ends_neither_it_nor_the_run` (6f, SIGHUP only). It has **not been seen to fail**.

**Further deliberate faults**, each caught: a watchdog left in the server's group (the two tests for 6a and 6b failed); no SIGKILL line (the 6b test failed); a gate that doesn't wait (`watchdog::tests::the_command_starts_when_the_gate_is_opened_and_never_if_it_closes` failed); the old `trim_start` body in the new function (`tests::blank_lines_are_skipped_up_to_the_next_line_with_text` failed). That unit test is the one that covers a lone CR and a block ending inside a line. The two unit tests are of new code, so they couldn't run against the old.

**Limits of the 6d evidence:** the timing test can't be relied on to hit the short interval between starting the command and giving the watchdog its group. That interval is covered by the gate's design and its unit test.

**Repeats:** `cargo test -p omega-block-view` passed 8 times in a row (10 unit and 50 wire tests).

**`scripts/check.sh`:** run with `OMEGA_LOCAL_PRECHECK=/nonexistent`, because the local pre-flight hook puts cargo's target directory where the sandbox can't write. Build, tests (941 passed, 0 failed, 4 ignored), Clippy, format check, identity round trip (128/128) and the rST oracle self-test passed. The script then exited 1: the sandbox kept headless Chrome from starting. `node tools/page_test.mjs target/debug/omega-block-view`, rerun by itself outside the sandbox, passed 41 page tests.

**The real server on temporary files** (a script, not kept):
- Send through a paragraph, with a stand-in that inserts `RESULT` and a blank line at the offset. A Markdown file with a heading and indented code, a CRLF Markdown file and an rST file with an indented quote kept the block after the result. In `- a\n\n  second\n` the second paragraph left the list, as the wire document says. The CRLF file kept its own endings; the stand-in's inserted lines ended in LF, which is the command's to get right.
- Signals during a run whose processes all held a FIFO open, so that end of file shows that all have exited. A check before each signal found the FIFO still held. SIGINT, SIGHUP and SIGQUIT to the server's group, SIGTERM and SIGKILL to the server: the server ended by that signal at once, the run's trap ran, every process had exited within 0.06 s, and the group was gone. Two SIGINTs with a run ignoring SIGTERM: all had exited at 10.11 s. SIGINT and SIGTERM with no run: the server ended by the signal. With the binary from before the fix, the run's processes were still alive 20 s after each of the six signals sent during a run.

**Not verified:** a Ctrl-C typed at a real terminal, or a real terminal being closed (the sandbox allows no pseudo-terminal; the signals were sent to the server's process group instead). SIGHUP and SIGINT ignored at startup beyond the one SIGHUP test. A watchdog that can't be started. A build or run on a platform other than macOS, including the non-Unix branch. TOAS's `toas_send.py`, which is outside this repository and reads `OMEGA_SEND_AT`: its text before the offset now ends before the next line's indentation.

## Desired Reality
The block view acts only on requests from its own page, a document's text can't run script there, and the other findings are fixed or accepted by the user.

## Gap Analysis
Findings 1 to 4 are fixed, and landed with the `toas-omega` work. 7 is fixed. The faults reported in 5 and 6 are fixed (2026-11-29), 6 on Unix. What a result does to a list or quote at the offset is a limit that the user hasn't seen or accepted.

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
5. (made) Skip only blank lines in `through`, stopping at the start of the next line that has text.
6. (made, on Unix) Stop the run when the server stops, or say that it keeps going.
7. Correct both documents.

**An idea of mine:** with 1 fixed, land `toas-omega` together with fixes for 2 to 4, which can run the command or lose a run or an edit.

## Evidence
For closure: a test per fixed finding. For 1 and 2, requests with a foreign `Origin` or `Host` are refused, and the two link payloads render as inert.

Merged tree with fixes (2026-11-26): `scripts/check.sh` passed on its second run, 822 tests passed, 0 failed, 3 ignored; identity round trip 116/116; 17 page tests. The first run stopped at a Clippy lint in the `/take` code, since corrected.

**Not done:** a hands-on test of the fixes in the built-in browser. It needed an approval nobody was there to give, and the user chose to land without it.

## Decisions
- The user asked for this review before landing (2026-11-26), then for finding 1 to be fixed on the default line.
- **proposed** (2026-11-29; the direction is the PM's, not yet seen by the user): stop the run when the server is stopped by SIGINT, SIGTERM or SIGHUP, with SIGTERM to the run's group.
- **proposed** (2026-11-29, assistant), how that is done:
  - A watchdog process and a pipe, with no signal handler. The standard library has no way to catch a signal, the workspace forbids `unsafe` code, and neither `signal-hook` nor `ctrlc` was in the local cargo cache (no download was tried). So `docs/dependencies.md` and the lints are unchanged. To undo it, remove `watchdog.rs` and its calls.
  - SIGKILL after ten seconds, the same as Cancel, and only if the group still has a process. The server doesn't wait for this, so a second Ctrl-C has nothing to do. The run can therefore still be winding down after the shell prompt returns.
  - This also stops the run after SIGKILL, SIGQUIT or a crash of the server, which goes beyond the PM's direction. A server stopped after Cancel gives the run a second SIGTERM.
  - The command's standard input is now empty. It was the server's: the gate needs the pipe, and a command in a background process group that reads a terminal is stopped by the system (inferred, not tried).
- The user then said "Fix and land" (2026-11-26), answering whether to land with fixes for the preview, Cancel and conflict bugs, and later to land without the built-in browser test.

## Open Fronts
- **not decided** (needs the user): where Send's result goes for a block inside a list or quote. Options:
  - keep today's offset and leave the whole matter to the command, as now;
  - keep the offset and also tell the command the prefix its lines need to stay in the container (this needs a rule for which container, for blank lines and for lazy lines);
  - give the offset after the outermost container, which keeps containers whole but sends through more text than the chosen block;
  - refuse Send through a block inside a container.

  The `::` case in rST has the same kind of question: whether sending through such a paragraph includes its literal block.
- The task stays open (2026-11-29, assistant). Desired Reality asks for the remaining findings to be fixed or accepted by the user. The user hasn't accepted the container limit above or seen the proposed behaviour for 6, and the hand test in a browser was never done.

## Next Actions
- The user: accept the container limit or choose one of the options under Open Fronts, and accept or change the behaviour proposed for 6.
- Try the preview and the conflict button by hand.
- Builds of the `toas-omega` workspace as it stands, or of `trslrknk`, still have findings 1 to 4: don't run them with `--send-command`.
