# Architecture

This document describes how a command typed at the prompt flows through the shell, from raw keystrokes to process exit.

## High-level pipeline

```mermaid
flowchart LR
    A[rustyline: readline] --> B[Tokenizer]
    B --> C[Pipeline splitter]
    C --> D[Parser: per-segment]
    D --> E{Builtin or\nexternal?}
    E -->|builtin| F[Builtin dispatch]
    E -->|external| G[Process spawning]
    F --> H[Redirection / stream routing]
    G --> H
    H --> I[Prompt loop: reap jobs, next line]
```

Every command line — whether it's a single builtin, a redirected external command, or a multi-stage pipeline mixing both — passes through the same five stages: **tokenize → split on `|` → parse each segment → dispatch each segment → route its output.**

---

## 1. Tokenizer

**File:** `src/tokenizer.rs`

The tokenizer is a single-pass character-by-character state machine (`Peekable<Chars>`), not a regex- or split-based parser. It tracks one piece of state — `QuoteState::{None, Single, Double}` — and uses it to give the same character different meanings depending on context.

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Single: encounter '
    None --> Double: encounter "
    Single --> None: encounter '
    Double --> None: encounter "
    None --> None: whitespace / operators / $ act specially
    Single --> Single: everything is literal
    Double --> Double: only \" \\ \$ are special
```

Key design decisions:

- **Operators (`>`, `>>`, `1>`, `2>`, `2>>`, `|`, `&`) are only recognized in `QuoteState::None`.** Inside quotes they fall through to the literal-character catch-all arm, which is what makes `echo "a > b"` treat `>` as text rather than a redirect.
- **`>` vs `>>` vs `1>` vs `2>` disambiguation uses one character of lookahead** (`chars.peek()`) rather than backtracking — the tokenizer decides "is this append?" before deciding "is this fd 1 or 2?", check the token just built for a bare `"1"`/`"2"`, then emits one of five possible operator tokens.
- **`$NAME` and `${NAME}` expansion happens inside the tokenizer, not as a separate pass**, because expansion must respect the same quote rules as everything else (suppressed inside single quotes, active inside double quotes and unquoted text) and must correctly *not* start a new token when an unquoted expansion resolves to an empty string — otherwise `${unset}` on its own would incorrectly produce a stray empty-string argument.
- **Backslash escaping has two different rule sets depending on context** — outside quotes, `\` escapes any following character unconditionally; inside double quotes, only `\"`, `\\`, `\$`, and `` \` `` are recognized escapes, everything else keeps the backslash literally. This mirrors POSIX shell semantics and is implemented as two separate match arms keyed on `quote_state`.

---

## 2. Pipeline splitting & parsing

**Files:** `src/parser.rs`

Tokens are split into pipeline segments on unquoted `|` tokens *before* per-segment parsing begins:

```
"cat file.txt | grep ERROR > out.txt"
   ↓ tokenize
["cat", "file.txt", "|", "grep", "ERROR", ">", "out.txt"]
   ↓ split on "|"
[["cat", "file.txt"], ["grep", "ERROR", ">", "out.txt"]]
   ↓ parse_cmd() per segment
[ParsedCommand{cmd:"cat", args:["file.txt"], ..},
 ParsedCommand{cmd:"grep", args:["ERROR"], stdout_redirect:Some("out.txt"), ..}]
```

Each segment is independently parsed for its own command name, arguments, and redirect targets — this is what lets redirection and pipelines compose freely (`cmd1 2>err.txt | cmd2 >out.txt`) without special-casing.

---

## 3. Execution engine & builtin dispatch

**Files:** `src/main.rs`, `src/executor.rs`, `src/builtins.rs`

Two execution paths exist and are unified through one convention: **every command handler returns `(stdout: String, stderr: String)`**, regardless of whether it's a builtin or an external process.

```mermaid
flowchart TD
    P[ParsedCommand] --> Q{is_builtin?}
    Q -->|yes| R[builtins::handle_x]
    Q -->|no| S[Command::new + spawn/output]
    R --> T["(stdout, stderr)"]
    S --> T
    T --> U[write_stream: stdout]
    T --> V[write_stream: stderr]
```

This uniform return shape is what makes redirection, pipelines, and terminal output all share a single `write_stream` function — the caller never needs to know whether the text came from a `println!`-free pure function or a captured child process.

---

## 4. Process spawning & redirection

**File:** `src/executor.rs`

External, non-pipelined commands use `std::process::Command::output()`, which blocks until the child exits and captures its stdout/stderr as separate byte buffers — appropriate for a single foreground command where the shell has nothing else to do but wait.

Redirection (`>`, `>>`, `2>`, `2>>`) is applied **after** the handler returns, in `write_stream`:

```mermaid
flowchart LR
    A["(text, redirect_path, append)"] --> B{redirect_path?}
    B -->|Some| C{append?}
    C -->|yes| D[OpenOptions: create+append]
    C -->|no| E[File::create: truncate]
    D --> F[write_all if text non-empty]
    E --> F
    B -->|None| G[print!/eprint! to terminal]
```

**Important edge case:** the file must be created/opened **even when there's nothing to write** (e.g. `echo hi 2> log.txt` — stderr is empty, but `log.txt` must still exist afterward). Early-returning on `text.is_empty()` before opening the file is a bug that surfaced twice during development and had to be fixed by moving the emptiness check *inside* each branch rather than short-circuiting the whole function.

---

## 5. Pipe handling

**File:** `src/executor.rs::run_pipeline`

Pipelines are the one place where the "everything returns a String" model breaks down, because real streaming (e.g. `tail -f file | head -n 5` printing new lines as they arrive) requires the OS to connect file descriptors directly — round-tripping bytes through the shell's own memory would force full-buffering and break live output.

```mermaid
flowchart LR
    subgraph Stage 1: external
        A1[Command::spawn] -->|stdout: Stdio::piped| A2[ChildStdout]
    end
    subgraph Stage 2: external
        B1[stdin: Stdio::from ChildStdout] --> B2[Command::spawn]
        B2 -->|stdout: Stdio::inherit, last stage| B3[Terminal]
    end
    A2 --> B1
```

Four connection cases are handled, since a pipeline stage can be a builtin or an external process on either side of a `|`:

| Upstream | Downstream | Mechanism |
|---|---|---|
| external | external | `Stdio::piped()` → `Stdio::from(ChildStdout)` — pure OS-level pipe, streams live |
| external | builtin | builtin drains the upstream `ChildStdout` to completion via `read_to_end` |
| builtin | external | child spawned with `Stdio::piped()` stdin; a **background thread** writes the builtin's buffered bytes and then drops the handle, closing the pipe so the child sees EOF |
| builtin | builtin | the byte buffer is passed directly in-process, no OS involvement |

**Why the builtin→external case needs a thread, not a direct write:** an OS pipe has a bounded kernel buffer (~64KB on Linux). Writing a large buffer synchronously before the child has started reading can block forever waiting for the child to drain it — while the child is doing nothing yet, because the shell hasn't even reached the point of waiting on it. Spawning a thread to perform the write lets it proceed concurrently with the rest of the pipeline setup, and lets the parent later `wait()` on every child without a producer/consumer deadlock.

**The critical spawn-before-wait ordering:** every stage in a pipeline is spawned first, and only *after* every process exists does the shell begin `wait()`-ing on any of them, in a second loop. Waiting on stage 1 before stage 2 has even been spawned risks the exact same full-pipe deadlock described above if stage 1 produces more output than the kernel buffer can hold before anyone is reading it.

---

## 6. Background jobs & reaping

**Files:** `src/jobs.rs`

A trailing `&` token causes `Command::spawn()` (non-blocking) instead of `.output()`/`.wait()`. The spawned `Child` is stored in a shared job table (`OnceLock<Mutex<HashMap<usize, Job>>>`) rather than being dropped, since dropping a `Child` handle does not kill or wait on the underlying process — it would otherwise become unreachable for later inspection.

- **Job numbers are not a monotonic counter** — they're recomputed at insertion time as `max(existing ids) + 1`, or `1` if the table is empty. This is what makes numbers correctly *recycle* once a job finishes and is removed, matching real shell behavior, rather than growing forever across a session.
- **Reaping uses `Child::try_wait()`** — the non-blocking equivalent of `waitpid(pid, &status, WNOHANG)` — checked in two places sharing one code path: automatically before every prompt is drawn, and explicitly inside the `jobs` builtin. Whichever runs first "claims" the one-time `Done` display for a finished job and removes it from the table, so a job is never reported as `Done` twice.

---

## Design tradeoffs & known limitations

- **`cd` inside a pipeline mutates the shell's real working directory** rather than being scoped to a subshell, unlike real bash. Not exercised by the current test suite; documented here as a known simplification.
- **The tab-completion executable cache has a fixed TTL** rather than being invalidated on filesystem changes, trading perfect freshness for avoiding a full `$PATH` re-scan on every keystroke.
- **Variable expansion does not implement command substitution (`` `cmd` ``/`$(cmd)`), arithmetic expansion, or arrays** — scope was deliberately kept to the parameter-expansion subset actually specified.
