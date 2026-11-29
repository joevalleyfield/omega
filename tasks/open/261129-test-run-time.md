# Test run time

Filed as: 261129-test-run-time
FKA:
AKA: slow tests; test profiling
Legacy index:
Related: `261129-stage-1-styles`

keywords: tooling, investigation, active, performance

## Question

decided (user, 2026-11-29): profile the tests. If the time is plain volume, it can probably be left alone. If it shows a wasteful algorithm or plainly redundant tests, probably act on that.

Status: profiled; dev builds are optimized and the three kinds of wasted work are fixed (both decided, user, 2026-11-29). Whether to limit tests over the project's own documents is left open.

## How to read the numbers

All timings are from the user's machine while it was also running `llama-server`. observed (user): that load is mostly on the GPU, and the machine is probably thermally throttling. The same unchanged test took 67 to 144 seconds across runs, so take times as rough. Coverage figures and the comparison between documents within one run don't depend on the load in the same way.

## Findings (observed, tree `1eb4ba96`, debug build)

- 981 tests, each run alone: 1,301 s in total. `omega-md`'s `omega` test binary holds 987 s of it. The fifteen slowest tests hold about 79%.
- `self_assignment_of_every_node_is_a_no_op` is the slowest, at 378 s. It writes each node's own text back, and every such write reads the whole document again, although the text is unchanged. In a sample, 99% of the time was in `Session::replace`: 78% in reading and 18% in matching old IDs to new nodes (`align_by_span`). The cost grows with nodes times document size.
- Documents in that test: 114, 901 KB. The corpus is 106 KB of it and took 12 s of 530 s in a second, slower run. The rest, the project's own documents, took about 98% of the time. `README.md` alone took 287 s.
- On a made-up document of 2 to 18 KB, reading and each write that succeeded grew roughly in line with size. A write cost about one or two reads. The timings were single runs with outliers, and this doesn't test larger or differently shaped documents.
- Most of the other slow tests sampled spend their time reading. In the five sampled, many trials open the same unchanged document again; opening was roughly a fifth to two fifths of the samples in the four whose opening share was read.
- About a dozen places in `crates/omega-core/src/laws.rs` find new or surviving IDs by comparing every node after a write with every node before it.
- Suspected earlier and not borne out: `Tree::parent` searches the whole tree, but took at most about 2% in the six tests sampled.

## Trials (temporary edits, all undone)

| change | test | before | with the change |
|---|---|---|---|
| copy the opened session in place of opening again | `nesting_items_holds_on_every_document` | 81 to 111 s | 59 to 65 s |
| same | `placing_sections_holds_on_every_document` | 67 to 144 s | 38 to 44 s |
| skip the re-read when `replace` leaves the text unchanged | `self_assignment_of_every_node_is_a_no_op` | 378 s | 101 s (one run) |
| look up old IDs in a set, in the `nest_item` check only | `nesting_items_holds_on_every_document` | 111 s | 101 s (one run, within the noise) |

Both nesting and placing reported the same counts of accepted operations with the first change.

Compiler optimization, whole `cargo test`, 977 passed and none failed at each level tried. Debug assertions stay on, since the level doesn't change them.

| `opt-level` | test run | slowest binary | clean test build | rebuild after editing `omega-core/src/lib.rs` (touched) |
|---|---|---|---|---|
| 0 (today) | about 600 s, from the binaries' own times in an earlier run | 458 s | 13.5 s | 2.3 s |
| 1 | 115 s | 76 s | 32 s | 1.8 s |
| 2 | 93 s | 59 s | 38 s | 1.8 s |

The rebuild column used a touched file, so it may understate the cost of a real edit. About 10 s of each run is one block-view test that waits ten seconds by design. The savings from optimization and from the other changes overlap; they weren't measured together.

## Redundancy

- observed: no tests found that plainly repeat one another, going by what the slow ones do. Per-test coverage overlap wasn't measured.
- observed: the repeated reading above is redundant work inside tests, not redundant tests.
- observed: the 18 `every_document` tests in `omega-md`, built at level 1, took 4.7 s on the corpus alone and 41 s with the project's own documents. Those documents added 47 covered lines (4,878 to 4,925 of 6,373 in `omega-core` and `omega-md`). After counting every test that doesn't have `every_document` in its name, the places reached only through own documents are 10 coverage regions, on 7 lines of `session.rs`: 641, 653, 722, 1128, 1129, 1211, 1322. The comparison covers the `omega-md` tests only.
- observed: coverage understates what these inputs do. They have found real bugs: a marker-line bug (`261013-panache-local-fixes`, 2026-10-13) and the skipped-heading-level section move (`261016-section-moves`, 2026-11-29).
- inferred: the project's documents keep growing, so the tests over them will keep getting slower.

## Done: optimized builds (decided, user, 2026-11-29)

`opt-level = 2` is set on the `dev` profile in `Cargo.toml`, which `test` inherits. Setting it on `test` alone would make `scripts/check.sh` compile everything twice, so ordinary dev builds are optimized too. `CARGO_PROFILE_DEV_OPT_LEVEL=0` turns it off for a debugging session.

observed: `scripts/check.sh` took 237 s up to the browser step, where the sandbox stops Chrome; the latest full run before, which stopped at the same step, took 673 s. The build directory wasn't emptied for either. 977 tests passed, none failed, 4 ignored; clippy, format, 133 of 133 round trips and the rST oracle's self-test passed. Run separately outside the sandbox, the 41 page tests passed.

## Done: the wasted work (decided, user, 2026-11-29)

- Tests that open a probe session and then try many writes copy it for each trial (48 places in the Markdown and rST tests), as does the line-ending law. `Session` is now cloneable.
- `Session::replace` keeps its tree when the text is unchanged. The self-assignment test still matches IDs for every node, and the corpus checks that embed every document now also compare two readings, since that test no longer reads twice. A core test counts the reads.
- Eleven lookups in `laws.rs` use a set of the old IDs.

observed, every test run alone, optimized, before and after these three together (same machine, one run each):

| | before | after |
|---|---|---|
| all tests, one at a time | 179 s (981 tests) | 118 s (983 tests, two new) |
| `omega-md`'s `omega` binary | 112 s | 61 s |
| `self_assignment_of_every_node_is_a_no_op` | 44 s | 11 s |
| `nesting_items_holds_on_every_document` | 9.6 s | 6.6 s |
| `placing_sections_holds_on_every_document` | 8.0 s | 4.8 s |

About 32 s of each total is the block-view wire tests, which these changes don't touch. The 51 lines of accepted-operation counts that the Markdown and rST tests print were identical before and after. The three changes weren't measured one at a time in the optimized build.

## Left open

Keeping the project's own documents as test input has a cost that grows with them: it is volume. Revisit if the run gets too slow again.

## Not established

- Why the first full check that was stopped ran for more than ten minutes. It included the since-fixed quadratic spelling inventory.
- Anything about build or run time in CI; there is none.
- The five-test sample covered 25 s of each test.
