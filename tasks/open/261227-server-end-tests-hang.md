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
- inferred, not confirmed: a non-interactive shell starts `&` jobs with SIGINT ignored, and the server inherits that.

## Desired Reality
A server that doesn't end fails its test with a message that says so, within a bounded time, and leaves no process behind.

## Next Actions
- Confirm the cause by reading the signal state of a server started that way.
- Bound every wait for the server in `wire.rs`, and kill the server when the limit passes.
- Decide whether the server should end on Ctrl-C even when it was started with SIGINT ignored, or whether the tests should reset the signal before starting it.

## Acceptance Evidence
- `cargo test -p omega-block-view` ends both ways, started normally and with SIGINT ignored, and leaves no process behind.
