# Spikes

Throwaway crates for finding a seam before committing to a design (see
AGENTS.md, "spike first"). Each spike:

- is created by a task, which names it
- is added to `members` in the root `Cargo.toml` explicitly
- has `publish = false`
- is deleted, or promoted into `crates/` through a task, when that task closes
