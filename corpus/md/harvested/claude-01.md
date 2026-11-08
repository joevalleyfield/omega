Both pieces are committed. Here's the wrap-up.

## Done

**Commit 1 — `9c61424c`** `refactor(transcript): remove standalone rebuild writeback surface` (the rebuild removal from before).

**Commit 2 — `167f46ed`** `test(acceptance): revive bitrotted acceptance scenarios`.

### Acceptance suite is back online — 9 passed in `replay_only` mode, no backend needed

The key finding: **none of the breakage was related to your rebuild removal, and none of it needed a live backend.** All four failures were confirmed pre-existing on `b93f8487`. They survived undetected because the acceptance suite is excluded from the default `pytest` run (`-m "not acceptance"`), so refactors silently drifted away from these tests.

| File | Rot | Fix |
|---|---|---|
| complete-change-request | `replay_only` stub patched `cli.generate_assistant_message` — moved by the cli-thinning refactors | Repoint to `step_generation_runtime.generate_assistant_message` (read by `build_step_cli_deps()`, keeps the full runner pipeline) |
| complete-change-request | asserted `selected_head=` history line — reformatted by `50faa254` | Assert current `history: root-to-head lineage` |
| control-lane | wrote `<repo>/session.md`; default resolves to `.toas/session.md` | Write `.toas/session.md` |
| control-lane | asserted bare `stdout:\nfirst-shell`; stdout now in a `toas-output` fence | Anchor on the durable shell RESULT block |

Default suite still green at **2431 passed, 100% coverage**. Filed [260628-acceptance-suite-revival](tasks/closed/260628-acceptance-suite-revival.md) and dismissed the earlier background-task chip since it's resolved here.

### On the backend you stood up
You don't need it for these — `replay_only` (the default mode) is deterministic and now passes. If you *do* want to exercise your live backend:

```bash
./.codex-local/bin/uvt run pytest tests/acceptance -m acceptance --no-cov \
  --acceptance-backend-mode hybrid -q
```

I left `live_only`/`hybrid` unexercised (noted as a follow-on) since there's no durable live-backend fixture story yet. Want me to try a hybrid run against your backend now, or look into a CI lane so acceptance bitrot gets caught automatically next time?
