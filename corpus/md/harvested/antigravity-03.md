The agent itself does not make the decision to use `zsh -c`—that decision is made by the **Antigravity host runtime** on your machine.

Here is the exact mechanism and why `~/.zshenv` is the pivot point:

---

### 1. How Antigravity Selects the Shell

When Antigravity starts up on your machine, the runtime inspects the host environment:
1. **Host OS & Login Shell Resolution**:
   - On macOS, Apple made `/bin/zsh` the default system shell starting in macOS Catalina.
   - Antigravity queries your user account's default shell (from `$SHELL` or the system directory service via `getent`/`dscl`). Because your login shell is `/bin/zsh`, Antigravity designates `zsh` as the execution shell.
2. **System Prompt Contract**:
   Antigravity injects this directly into the agent's system prompt definition:
   > `PROPOSE a command to run on behalf of the user. Operating System: mac. Shell: zsh.`
3. **Execution Invocation**:
   Whenever a command is executed, the agent provides the raw string (`CommandLine: "uv run pytest"`), and the Antigravity backend runner spawns it via:
   ```bash
   /bin/zsh -c "<CommandLine>"
   ```

---

### 2. Why `~/.zshenv` is Unique Across Shells

The startup lifecycle varies dramatically across shells:

| Shell | Interactive (`zsh`) | Non-Interactive (`zsh -c '...'`) |
|---|---|---|
| **`zsh`** | Reads `~/.zshenv` $\rightarrow$ `~/.zprofile` $\rightarrow$ `~/.zshrc` $\rightarrow$ `~/.zlogin` | **Always reads `~/.zshenv`** (unless `-f` is passed) |
| **`bash`** | Reads `~/.bash_profile` or `~/.bashrc` | **Ignores `~/.bashrc` entirely**; *only* reads `$BASH_ENV` if set |
| **`sh`** | Reads `/etc/profile` $\rightarrow$ `~/.profile` | **Ignores `~/.profile`**; *only* reads `$ENV` if set |

Because Antigravity executes non-interactive `zsh -c`, `~/.zshrc` is ignored, but **`~/.zshenv` is unconditionally sourced on every single tool execution**.

---

### 3. Making It Bulletproof for `bash` and `sh` Too

If a script, sub-tool, or process ever spawns a child `bash` or `sh` subshell, you can export `BASH_ENV` and `ENV` directly from `~/.zshenv`:

```zsh
# ~/.zshenv

# 1. Automatically load direnv in all zsh subshells
if [[ -x /opt/homebrew/bin/direnv ]]; then
  eval "$(/opt/homebrew/bin/direnv export zsh 2>/dev/null)"
fi

# 2. Propagate to any child bash or sh subshells that might be spawned
export BASH_ENV="$HOME/.zshenv"
export ENV="$HOME/.zshenv"
```

Because `direnv export` emits POSIX-compliant variable assignments (`export KEY="VALUE"`), `bash` and `sh` can evaluate the exact same file without syntax errors.

---

### 4. The One Sandbox Note

When Antigravity runs commands in **Standard Sandbox Mode**, macOS Seatbelt isolates the process from `~` (which blocks reading `~/.zshenv` and writing to `~/Library/Caches/dev.local`). 

When running unsandboxed (`BypassSandbox: true`), or if `/Users/tim/Library/Caches/dev.local` and `~/.zshenv` are included in your allowed paths, `~/.zshenv` fires seamlessly, and every Gemini thread will inherit `UV_PROJECT_ENVIRONMENT` with zero extra wrapper scripts.
