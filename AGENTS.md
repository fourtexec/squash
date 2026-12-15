# AGENTS.md — Squash

Guidance for AI coding agents working in the `squash` repository.

## Project Overview

`squash` is a modern POSIX `sh`-compatible shell written in Rust, combining `sh`, `bash`, and `zsh` semantics with native extensions (`fn` named/default/rest parameters, `try`/`catch`, `defer`, `set -o strict`, `z`/`zi` frecency jumping, `.nap` plugin loading, syntax-highlighted line editing, and an integer arithmetic JIT).

This repository has one Cargo package: the Squash shell.

## Build, Lint & Test Commands

```bash
# Build (debug / release)
cargo build
cargo build --release

# Run all unit and integration tests
cargo test

# Run specific integration test suites
cargo test --test scripts
cargo test --test plugins

# Static checks (run before finishing changes)
cargo clippy --all-targets
cargo fmt --check
```

### Build Notes
- Squash embeds the transparent PNG and RGBA terminal grid from `assets/`.
- CI sets `SQUASH_RELEASE` at compile time so `squash --version` reports the release tag when built by the release workflow.
- Supported release targets in CI: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `x86_64-apple-darwin`, `aarch64-apple-darwin`, and `aarch64-linux-android`.

## Repository Layout

### `squash` (`src/`)
- `main.rs`: CLI flag parsing (`-c`, `-i`, `-l`, `-s`, `--norc`, `--no-plugins`, `--logo`), `finish()` lifecycle (defers, `EXIT` trap, `last_dir`, job `SIGHUP`/`SIGCONT`, `async_rt.quiesce()`), interactive `!!`/`!$` expansion.
- `parser.rs`, `ast.rs`: UTF-8 byte-indexed recursive-descent parser and AST (`MAX_PARSE_DEPTH = 96`, `MAX_ALIAS_EXPANSIONS = 256`). Commands are parsed incrementally so aliases take effect on the following command.
- `expand.rs`, `glob.rs`, `arith.rs`, `cond.rs`: word/parameter/brace expansion, linear-time `*`/`?` globbing + DP extglob + `**`, arithmetic parser/evaluator, `test`/`[[ ]]` conditionals and POSIX regex.
- `jit.rs`: zero-dependency x86-64 `mmap` JIT compiler (`PROT_READ | PROT_EXEC`, W^X) plus a flat-register bytecode VM fallback for non-x86_64 targets (`aarch64`, etc.). Uses `JitSlot` (`Rc<OnceCell<_>>`) on AST nodes and polls `AtomicBool` signals every `65_536` iterations.
- `exec.rs`, `shell.rs`: `Shell` state (`FxHashMap`), pipelines (last stage runs in-shell when builtin/function/compound), redirections, job control, `try`/`catch`, `defer`, `fn`.
- `builtins.rs`: shell builtins (`BUILTINS`).
- `editor.rs`, `highlight.rs`, `history.rs`, `prompt.rs`, `colors.rs`, `logo.rs`: raw-mode multi-line editor, menu completion, syntax highlighting, context-aware history (`0o600`), compiled `PS1`/`RPROMPT`, default `LS_COLORS`.
- `async_rt.rs`: non-blocking wakeup-pipe worker runtime for async `$PATH` indexing, git branch lookup, and history persistence.
- `plugin.rs`, `zip.rs`: zero-dependency ZIP/Deflate reader and runtime `.nap` loader (`$SQUASH_PLUGINS_DIR`, skips `*.nap.disabled`).
- `sys.rs`: OS/syscall wrappers preferring `rustix` on Linux and falling back to `libc` on macOS/other Unix targets.

### Tests & Examples
- `tests/scripts.rs` + `tests/scripts/*.sh` / `*.out`: golden script tests and security/optimization regression tests.
- `tests/plugins.rs`: end-to-end `.nap` plugin loading and security tests.
- `examples/squashrc`, `examples/plugins/bookmarks/`: reference config and `.nap` plugin.

## Engineering & Security Conventions

1. **Zero-bloat dependencies**: `squash` depends only on `libc` and `rustix`. Do not add external crates (e.g., `tokio`, `serde`, `clap`, `reqwest`, `zip`) unless explicitly requested.
2. **Scoped `unsafe` & bounds checks**: Keep `unsafe` confined to `sys.rs`, `jit.rs`, `async_rt.rs`, `cond.rs`, and `exec.rs`. Always guard `fd >= 0`, `pgid > 0` before `kill(-pgid, ...)`, null pointers from `getpwnam`/`getpwuid`, regex capture offsets, and W^X transitions in `jit.rs`.
3. **POSIX fork safety**: Never leave background worker threads active across `fork()`. Call `async_rt.quiesce()` before forking or exiting.
4. **No shell injection or fail-open verification**:
   - Never pass interpolated paths or URLs to `sh -c`; spawn external binaries directly with `--` option termination where supported.
   - Validate `.nap` ZIP entries against path traversal (`..`, absolute paths, symlinks).
   - Use exclusive `0o600` temp files (`O_CREAT | O_EXCL` with `/dev/urandom` suffixes) and atomic renames for history/state files, and race-free `noclobber` (`set -C`).
5. **DoS & arithmetic edge-case guards**: Preserve recursion/expansion/allocation caps (`MAX_PARSE_DEPTH`, `MAX_ALIAS_EXPANSIONS`, brace Cartesian caps, `printf` width/precision clamps, linear-time globbing) and `i64::MIN` overflow handling.
6. **Cross-platform compatibility**: Keep Linux (`x86_64`/`aarch64`), macOS, and Android/Termux (`aarch64-linux-android`) builds working. Any change to `src/jit.rs` must keep the non-x86_64 bytecode VM fallback working; any change to `src/sys.rs` must keep non-Linux `libc` fallbacks compiling.
7. **Keep docs & tests in sync**:
   - When adding shell syntax or builtins, add `.sh`/`.out` cases in `tests/scripts/` (or tests in `tests/scripts.rs`).
   - Update `README.md` when changing CLI flags, environment variables, builtins, or `.nap` behavior.
