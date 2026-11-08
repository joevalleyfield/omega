This framing makes the architecture completely coherent. 

When you frame it that way, there is no separate "state execution runtime" for user commands at all:

### 1. Unified Execution & Turn Break
When the frontier is a user turn with executable intent (like `$ cat AGENTS.md`), ordinary TOAS step runs. It executes the command and appends the result the way it always has: as an operator `## TOAS:USER` turn containing the `## RESULT` block.

```markdown
## TOAS:STATE/1
...

## TOAS:USER

$ cat AGENTS.md

## TOAS:USER

## RESULT

[OK] shell: exit=0
stdout:
...
```

That naturally leaves the transcript with a trailing `## TOAS:USER` turn that has no executable intent.

### 2. Backward Horizon Check
On the next step (or whenever the frontier is a user turn without executable intent):
- We look backward across the contiguous user turns.
- In normal conversation mode, the preceding turn is an `ASSISTANT` turn (or session start) $\rightarrow$ conversation inference proceeds.
- Here, the preceding turn is a **`STATE`** turn.

### 3. State Observation Formatting
Because the horizon is a `STATE` turn rather than an `ASSISTANT` turn, we don't project conversation messages. Instead:
- All the user content across those turns (the command, the result block, any prose) is formatted into the state object's **observations**.
- Depending on the CLI flag / setting:
  - **Preview / Staged**: We format and present the consolidated state and observation in the transcript for the operator to inspect.
  - **Direct Inference**: We send that state + observation straight to inference, apply the returned `state_patch`, and advance the state.

This eliminates all the special-casing around "embedding" results or re-parsing intermediate turns: normal turn resolution handles execution, standard frontier finding advances past the result turn, and the backward horizon determines whether the next inference is conversation-shaped or state-shaped.
