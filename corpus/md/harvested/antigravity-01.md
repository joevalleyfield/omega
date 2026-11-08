This is a great refinement. Hardcoded heuristics (`chars:4` or `words:0.75`) work well as a baseline, but in practice token density varies dramatically by content:
- **English prose**: ~4.2–4.5 chars/token
- **Dense code / ASTs / YAML / JSON**: ~3.0–3.5 chars/token
- **Unified diffs / indentation-heavy patches / hex**: ~2.2–2.8 chars/token

Because TOAS already captures exact provider usage records in durable history, we have empirical ground truth right at hand.

---

### How Adaptive Calibration Would Work in TOAS

Whenever an `llm_call` completes, TOAS records:
- `usage`: `{"prompt_tokens": P, "completion_tokens": C, "total_tokens": T}`
- Input context (`request_messages`) and response text (`completion`)

From this, an empirical ratio can be calculated:
$$\text{rate} = \frac{\sum \text{characters}}{\sum \text{tokens}}$$

#### Definitions of "Recent" & Edge Cases

1. **Immediate Preceding LLM Turn**:
   - *Pros*: Zero lag; reflects the immediate local vocabulary and formatting density.
   - *Cons*: High variance on tiny turns (e.g., an assistant reply of ````yaml\noperation:\n  status: ok\n```` might produce 12 tokens for 35 chars, skewing the ratio).

2. **Windowed / Token-Floor Accumulator** *(Recommended)*:
   - Walk backwards across recent `llm_call` records until a minimum token threshold is reached (e.g., $\ge 500$ or $1{,}000$ tokens, or the last $N=3$ calls).
   - Divide total text length across that window by total tokens in that window.
   - Avoids sample noise from 1-line tool triggers or error loops.

3. **Clamping & Bayesian Blending**:
   - Clamp the derived ratio to sensible bounds (e.g., $1.8 \le \text{chars/tok} \le 6.0$).
   - If the session is cold (Turn 1 before any LLM has run), cleanly fall back to the configured baseline (`chars:4`).

---

### Config Interface

In `SessionPolicy`:
```python
# Default remains static or becomes adaptive:
telemetry_token_estimator: str = "adaptive"  # or "adaptive:chars", "adaptive:words", "chars:4"
```
- When set to `"adaptive"` (or `"adaptive:chars"`), it calibrates `chars_per_token` from recent windowed history and falls back to `4.0` if no calls exist yet.
- Explicit static strings like `"chars:3.2"` or `"words:0.75"` continue to work as fixed overrides.

---

Would you like to open a task for this and implement the adaptive windowed calibration?
