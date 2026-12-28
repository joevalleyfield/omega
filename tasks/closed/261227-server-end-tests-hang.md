Filed as: 261227-server-end-tests-hang
FKA:
AKA: hung cargo test; ignored SIGINT; `server_end` tests
Legacy index:

keywords: tooling, hardening, follow-on, correctness

Parent: `261011-omega-requirements`
Depends on:
Blocks:
Blocked by:
Related: `261129-test-run-time`, `261018-block-view-skeleton`

# Block view tests that can wait forever

Two tests of the block view server send it SIGINT and wait for it to end, with no time limit. When the server doesn't end, `cargo test` hangs instead of failing, and the run and its servers stay behind.

## Current Reality
- observed 2026-12-27: a `cargo test &` run hung at `ending_the_server_stops_the_run_with_sigterm` and `a_run_that_ignores_sigterm_is_killed_ten_seconds_after_the_server_ends` (`crates/omega-block-view/tests/wire.rs`). Run again without `&`, the whole suite passed.
- observed the same day: two runs from earlier sessions, about 14 and 4 hours old, were still alive, each with the servers of these two tests under it.
- observed later the same day: another `cargo test &` run hung in the same binary, after ten minutes with nothing printed.
- confirmed 2026-12-28: a non-interactive shell starts `&` jobs with SIGINT ignored, and the server inherits that. A server of a run hung for about 45 hours was sent SIGINT directly and went on.

## Desired Reality
A server that doesn't end fails its test with a message that says so, within a bounded time, and leaves no process behind.

## Decisions
- **The tests reset SIGINT, not the server.** decided (cycle), 2026-12-28: [docs/block-view-wire.md](../../docs/block-view-wire.md), "When the server stops", already says that a signal the server was started ignoring ends neither it nor the run. That is what `nohup` and `&` ask for. Test: `a_signal_the_server_was_started_ignoring_ends_neither_it_nor_the_run`, for SIGINT now as well as SIGHUP.
- **Perl resets it.** A POSIX shell can't reset a signal it was started ignoring, the standard library has no way to, and the workspace forbids unsafe code. The tests that end the server start it through a one-line `perl` command, which becomes the server and keeps its process ID. So these Unix tests need `perl`.

## Acceptance Evidence (2026-12-28)
- Every wait for the server in `wire.rs` (its first line, an answer, its end) has a limit of 60 seconds. When it passes, the test fails and the server is killed; for the end, the message names the signal. `a_server_that_goes_on_fails_its_test_and_is_killed` tests the wait for its end with a short limit; the other two limits have no test of their own.
- `cargo test -p omega-block-view`, started normally and with SIGINT ignored (`trap '' INT`): 107 tests pass each way, and no server, watchdog or run is left.
- The two hung runs, about 45 and 35 hours old, were stopped with everything under them.

## Next Actions
- None.
