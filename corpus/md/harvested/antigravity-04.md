This is a major ergonomic and token-efficiency seam.

Currently, `spill_inert_block` in `src/toas/tools_cluster/rendering.py` does a hard slice:
```python
preview_slice = lines[:preview_lines]  # lines[:30]
```
In practice, **"first 30 lines" is often the worst possible preview**, particularly for developer tools.

---

### 1. Where "First N Lines" Fails Most Acutely

* **Test Runners (`pytest`, `cargo test`, `jest`)**:
  The first 30 lines are just the pytest header, platform banner, and a string of green dots (`....F...`). The actual failure summaries, assertion diffs, and stack traces are in the **last 30 lines**. Head-only previews force the agent to make a redundant `read_file` or `tail` call just to see why the test broke.
* **Stack Traces (Python, Node, Rust)**:
  In Python, the actual exception (`ValueError: ...` or `AssertionError`) is on the **very last line** of the traceback.
* **Long Compiler / Linter Logs**:
  The summary count (`X errors found`) and the final fatal error are typically at the bottom.

---

### 2. Candidate Spillage Options / Modes

Beyond `head`, what preview postures should TOAS support?

| Mode | Behavior | Best Used For |
| :--- | :--- | :--- |
| **`head`** (current) | First $N$ lines (`1..30 of 500`) | File reads, top-ranked search results, document inspection. |
| **`tail`** | Last $N$ lines (`470..500 of 500`) | Fast test runs, compiler output where only final failure matters. |
| **`head_tail` (Bookends)** | First $H$ lines + `[... K lines omitted ...] ` + Last $T$ lines (e.g. 10 head + 20 tail) | General command execution: gives invocation context at the top + exit status/error at the bottom. |
| **`error_focus` / `smart`** | Scans for error anchors (`FAILED`, `Traceback`, `error:`, `panic:`) and centers preview around the first/last error site | Shell commands, large build logs. |
| **`structural_summary`** | Emits a high-level outline (e.g. for `git status`, file trees, or diffs) rather than raw line slicing | Tool results with groupable structure. |

---

### 3. How Should It Be Configured?

We could configure this at three distinct layers:

1. **Global / Session Config (`config.spill.*`)**:
   ```yaml
   spill:
     mode: "head_tail"         # head | tail | head_tail | smart
     threshold_lines: 40
     preview_lines: 30         # total preview budget
     head_lines: 10            # for head_tail mode
     tail_lines: 20            # for head_tail mode
   ```
   * Accessible via `/config set spill.mode head_tail`.

2. **Tool-Adaptive Defaults (Zero-Config Smart Routing)**:
   * `shell` / `shell_script`: Defaults to `head_tail` (or `tail` for test commands like `pytest`).
   * `read_file`: Defaults to `head`.
   * `search`: Defaults to `head` (rank-ordered matches).

3. **Per-Call Tool Argument Overrides**:
   * Allow tools to optionally specify their preferred spill posture:
     ```yaml
     operation: shell
     arguments:
       argv: ["uv", "run", "pytest"]
       spill_mode: tail
     ```

---

### 4. Fencing & Line-Numbering Ergonomics

When spillage is non-contiguous (like `head_tail`), the fence info string should be explicit so the model and operator know exactly what they are looking at:

```text
```text toas-output kind=shell block_id=ib_123456 path=".toas/scratch/ib_123456.txt" lines=1..10,480..500 of 500
[... first 10 lines: test runner setup ...]
--- [470 lines omitted; full output in .toas/scratch/ib_123456.txt] ---
[... last 20 lines: FAILED tests/test_foo.py ...]
```
```

### Questions to Shape the Design

1. Do you prefer **`head_tail` (bookends)** as the default for `shell` outputs, or do you prefer full **`error_focus`** heuristics?
2. Should the configuration be centralized under a new `spill` config namespace (e.g. `spill.mode`, `spill.head_lines`, `spill.tail_lines`)?
3. Should tool calls like `shell` allow an explicit `spill_mode` argument to override the default on specific runs?
