# rust-shell

A POSIX-style Unix shell written from scratch in Rust — no shell libraries, no `libc` shortcuts for the core interpreter. Tokenizing, parsing, redirection, pipelines, job control, tab completion, and shell variable expansion are all implemented by hand.

This project began as an implementation of the [CodeCrafters "Build Your Own Shell"](https://codecrafters.io/challenges/shell) challenge and was extended well past the base requirements — persistent history, `$VAR`/`${VAR}` expansion, a pluggable tab-completion protocol (including running external completer scripts, à la `bash`'s `complete -C`), and background job tracking with automatic zombie reaping.

## Features

**Core interpreter**
- Hand-written recursive tokenizer: single/double quoting, backslash escaping (with POSIX-correct different escape rules inside vs. outside double quotes), word splitting
- `$VAR` and `${VAR}` shell variable expansion, including unset-variable-expands-to-empty semantics
- `declare NAME=VALUE` / `declare -p NAME` with POSIX identifier validation

**I/O and process control**
- Output redirection: `>`, `1>`, `2>`, append variants `>>`, `1>>`, `2>>`
- Multi-stage pipelines (`cmd1 | cmd2 | cmd3`) connecting real OS pipes between child processes
- Builtins transparently participate in pipelines (piped in-memory via a background writer thread when adjacent to an external process)
- Background job execution (`cmd &`) with a recycled job-numbering table and automatic reaping before each prompt (no zombie processes)

**Interactive shell UX**
- Tab completion for builtins, `$PATH` executables, and filesystem paths (including nested directories and directory-vs-file trailing-character conventions)
- Bash-style ambiguous-completion behavior: bell on first `<TAB>`, full alphabetical listing on the second
- Pluggable external completer scripts via `complete -C <script> <command>`, invoked with the same `argv`/`COMP_LINE`/`COMP_POINT` contract as GNU Readline's programmable completion
- Command history with `history`, `history <n>`, and persistence to disk via `history -r`, `history -w`, `history -a`, and `HISTFILE`
- Arrow-key history recall (built on `rustyline`)

**Builtins implemented:** `cd`, `pwd`, `echo`, `type`, `exit`, `jobs`, `history`, `complete`, `declare`

## Build & Run

```bash
./rust-shell.sh
```

This compiles the project (via `cargo`) and starts the shell. Subsequent runs are fast, since only changed files get rebuilt.

## Example

Every line below is reproducible on a fresh clone — no pre-existing files required, since `demo.txt` is created by the shell itself via output redirection:

```bash
$ declare name=world
$ echo hello $name
hello world

$ echo "first line" > demo.txt
$ echo "second line" >> demo.txt
$ cat demo.txt | grep line
first line
second line

$ sleep 10 &
[1] 84470
$ jobs
[1]+  Running                 sleep 10 &
$ jobs
[1]+  Done                    sleep 10
```

`grep` and `sleep` are ordinary external binaries resolved via `$PATH` — the shell doesn't implement them, only the process-spawning, piping, and job-tracking machinery needed to run any external program correctly.

> **Note on Windows:** the shell's own code is cross-platform — `$PATH`/executable resolution, home-directory lookup, and file redirection all have Windows-specific handling (e.g. `PATHEXT`-based executability instead of Unix permission bits). The example above, however, calls `cat`, `grep`, and `sleep`, which are POSIX utilities, not part of the shell — a bare Windows `cmd.exe`/PowerShell install won't have them on `PATH`. To reproduce the example as-is on Windows, run it inside [WSL](https://learn.microsoft.com/en-us/windows/wsl/install) or [Git Bash](https://git-scm.com/downloads).

## Architecture

See [`docs/design.md`](docs/design.md) for a full breakdown of the tokenizer, parser, execution engine, builtin dispatch, process spawning, and pipe/redirection handling, with diagrams.

## Lessons Learned

This project was my first serious contact with a lot of systems-programming and language-design fundamentals that don't come up in typical coursework:

- **Process creation & control on Unix** — the difference between `spawn()` (fire-and-forget) and `output()` (blocking capture) in Rust's `std::process`, and why pipeline stages must *all* be spawned before *any* are waited on, to avoid deadlocking on a full pipe buffer.
- **File descriptor plumbing** — how `Stdio::piped()` / `Stdio::from(...)` let the OS wire one process's stdout directly to another's stdin with zero involvement from the parent process, and why that's what makes something like `tail -f file | head -n 5` stream live instead of buffering.
- **Zombie processes and reaping** — why an exited child stays in the process table until its parent calls `wait()`/`waitpid()`, and how to reap non-blockingly (`try_wait()`) so a long-running interactive shell doesn't leak process-table entries.
- **`$PATH` searching and executable resolution** — cross-platform differences between Unix's permission-bit executability check and Windows' `PATHEXT`-based convention.
- **Ownership and interior mutability in Rust** — using `RefCell`/`Mutex` behind a `OnceLock` to give trait methods that only receive `&self` (like `rustyline`'s `Completer::complete`) a place to keep and update state across calls.
- **Hand-rolled recursive-descent-style tokenizing** — state-machine design for quote tracking, escape sequences, and operator lookahead (distinguishing `>` from `>>`, `1>` from a literal argument `1` followed by `>`), and how a single missed state reset can produce a stray empty token that silently corrupts downstream parsing.
- **Terminal I/O and line editing** — the gap between what a REPL library like `rustyline` gives you for free (raw-mode input, history recall, Readline-style ambiguous-completion bell/list behavior) versus what you have to build yourself (the completion source itself).

## Acknowledgments
[![progress-banner](https://backend.codecrafters.io/progress/shell/c7fe7eb6-354d-4bfd-8ebd-3220543d01cd)](https://app.codecrafters.io/users/siowy?r=2qF)

Built as an extended solution to the [CodeCrafters "Build Your Own Shell" challenge](https://codecrafters.io/challenges/shell/overview). The base challenge stages provided the scaffolding and test harness; the implementation, extensions (variable expansion, external completer scripts, background job control, history persistence), and this documentation are my own work.
