<p align="center">
  <img src="assets/squash-wordmark.svg" alt="Squash" width="480" />
</p>

# Squash

<img src="assets/squash-logo.svg" alt="Squash logo" width="96" align="right" />

**Squash** is a modern descendant of `sh`, written in Rust. It runs shell
scripts, borrows interactive ideas from zsh, and adds tools of its own.

```
~/code/squash (main) ❯ fn greet(name, greeting=Hello) { echo "$greeting, $name!"; }
~/code/squash (main) ❯ greet world
Hello, world!
~/code/squash (main) ❯ gti status
squash: gti: command not found (did you mean `git'?)
```

## Build and run

From this checkout, with a Rust toolchain installed:

```sh
cargo build --release --locked
./target/release/squash --version
./target/release/squash
cargo test --locked
```

## Install and update with `sq`

Build the standalone manager from this checkout, then let it install Squash.
Put Cargo’s bin directory and `~/.local/bin` on your `PATH`.

```sh
cargo install --path . --locked --bin sq
sq install
sq plugin install bookmarks
sq update
```

`sq install` writes `~/.local/bin/squash` and refuses to overwrite it.
`sq update` checks the existing file against the selected release and replaces
it atomically only when needed. To use a different location, pass the same
prefix to both commands, for example `sq install --prefix "$HOME/tools"` and
`sq update --prefix "$HOME/tools"` for `~/tools/bin/squash`. Neither command
edits startup files or updates `sq` itself.

### Make Squash your login shell

Interactive installs ask whether to switch your login shell. Press Enter
to accept, or answer `n` to keep your current shell. Unattended installs
and regular updates leave your login shell unchanged.

```sh
sq chsh                       # Switch an existing installation
sq chsh --prefix "$HOME/tools" # Use a custom installation prefix
sq install --chsh             # Install and switch without the sq prompt
sq install --no-chsh          # Install without switching
sq update --chsh              # Update and switch, even if already up to date
```

Run `sq` as your own user. It checks that Squash starts, then runs
`chsh -s` with its absolute path. On Linux and macOS, if the path is
missing from the system-wide `/etc/shells` list, `sq` first uses `sudo` to append
it. On Termux it calls `chsh` directly. You may be prompted for a password.
If setup fails, the binary stays installed. Fix the reported issue and
retry `sq chsh` with the same prefix.

Log out and back in for the change to take effect. Keep the executable at
that path until you switch back to your previous shell with `chsh -s` and
its absolute path.

By default, `sq` checks GitHub’s latest stable release. If it has no Squash
binary for this platform (for example, a legacy Nash release), `sq` looks for
a development build. To choose explicitly, use `sq install stable`,
`sq install dev`, or a published tag such as `sq install dev53`. The same
selectors work with `sq update`. Selecting a specific release can downgrade
an existing installation.

Downloads require `curl` and HTTPS. Before installing Squash, `sq` verifies
the binary against the SHA-256 digest in GitHub’s release metadata. GitHub
Actions also packages `sq-<os>-<cpu>`, `squash-<os>-<cpu>`, and `SHA256SUMS`
for Linux and macOS (x86-64 and arm64) and Android/Termux (arm64). Pushes to
main produce development prereleases, and version tags produce stable releases.

To build and install **both** programs directly from source instead, use
`cargo install --path . --locked`. Reinstall from a newer checkout to update
that Cargo-managed installation. `cargo run` still launches the shell.

## Migrating from Nash

Squash does not change existing Nash installations or read their configuration
automatically. Copy and review `~/.nashrc` as `~/.squashrc`, rename shell settings
from `NASH_*` to `SQUASH_*`, and change any explicit `nash` invocations and
shebangs. To migrate history, copy it from the old application-data directory
(`~/.local/share/nash/history` by default) to the corresponding Squash location.
Copy only trusted plugin archives; leave their old cache behind. If you previously
set Nash as your login shell, verify your Squash installation before changing it.
The former installer is not part of Squash.

## What you get

### From sh — the whole language

Pipelines, lists (`&&`, `||`, `;`, `&`), all redirections (`<`, `>`, `>>`, `>|`,
`<>`, `n>&m`, here-docs, `<<-`), `if`/`case`/`for`/`while`/`until`, functions,
subshells and groups, parameter expansion (`${x:-d}`, `${x#pat}`, `${x%%pat}` …),
command substitution, arithmetic, field splitting, globbing, `trap`, `getopts`,
`set -e/-u/-x/-f/-C`, job control (`jobs`, `fg`, `bg`, `wait`, `kill`, Ctrl-Z).

### From bash

- Indexed and associative arrays: `a=(1 2)`, `declare -A m=([k]=v)`, `${!m[@]}`, `${a[@]:1:2}`
- `[[ … ]]` with patterns and `=~` (`BASH_REMATCH`), `(( … ))`, C-style `for ((;;))`
- `${x/pat/rep}`, `${x:off:len}`, `${x^^}`, `${x,,}`, `${!ref}`, `${x@Q}`
- Brace expansion `{a,b}`, `{1..10..2}`, `$'…'`, here-strings `<<<`, `&>`, `|&`
- Process substitution `<(cmd)` / `>(cmd)`
- `local`, `declare`, `printf -v`, `read -r -p -a -n -s -t -d`, `mapfile`, `pushd`/`popd`
- `PIPESTATUS`, `pipefail`, `RANDOM`, `SECONDS`, `LINENO`, `PROMPT_COMMAND`
- `!!` and `!$` history expansion, `PS1` escapes (`\u \h \w \W \$ \t …`)

### From zsh

- Recursive globbing `**/*.rs` and extended globs `!(x)`, `@(a|b)`, `+(…)` — always on
- The last stage of a pipeline runs in the shell: `echo hi | read x` just works
- Floating point arithmetic: `$((10 / 4.0))`, `sqrt()`, `min()`, `max()`, `round()` …
- `autocd`, `RPROMPT`, `precmd` / `preexec` / `chpwd` hook functions
- Menu completion: Tab completes, Tab again opens a menu, Tab/arrows cycle through it
- Up/Down search history by the prefix you have already typed
- Aliases work in scripts too; `setopt` / `unsetopt`

### Squash’s own

| Feature | Example |
| --- | --- |
| Functions with named parameters, defaults and rest args | `fn deploy(env, tag=latest, ...hosts) { … }` |
| Structured error handling | `try { make; make test; } catch { echo "failed: $ERROR"; }` |
| `defer`: run a command when the function returns | `tmp=$(mktemp); defer rm -f "$tmp"` |
| Strict mode in one word | `set -o strict` (errexit + nounset + pipefail) |
| Frecency directory jumping, built in | `z proj` |
| cd without cd | `..`, `...`, `src/` |
| "Did you mean" for mistyped commands | `gti` → `git` |
| History with context | `history --here`, `history --failed`, `history --long` |
| Batteries-included editor | syntax highlighting, autosuggestions, git-aware prompt |
| Picks up where you left off | a new session starts in the directory the previous one was in |
| File-type colours out of the box | `ls`, `la`, `ll`, `grep`, `diff` and the completion menu |
| `.nap` plugin system | installed as ZIP archives, auto-loaded by `squash` |

**Named parameters.** Arguments are bound to local variables and checked:

```sh
fn backup(src, dest=/var/backups, ...flags) {
    rsync -a "${flags[@]}" "$src" "$dest"
}
backup            # squash: backup: missing argument `src'
                  # usage: backup <src> [dest] [flags...]
```

**try / catch.** Inside `try`, the first failing command stops the block (like
`set -e`, but scoped and without its surprises). The status is in `$ERROR`.

```sh
try {
    cd "$dir"
    git pull
    cargo build
} catch {
    echo "update failed with status $ERROR" >&2
}
```

**defer.** Deferred commands run in reverse order when the function exits —
however it exits. At top level they run when the shell exits.

**File-type colours.** Interactive shells get a default `LS_COLORS` that
distinguishes directories, symlinks, executables, archives, images, video,
audio, documents, source code, scripts, config files and temporary files.
`ls`, `la`, `ll`, `lla`, `l`, `dir`, `grep`, `diff` and `tree` are aliased to
their colour-enabled forms, and the Tab completion menu uses the same colours.
All of this happens before `~/.squashrc` is read, so you can override it there
(`export LS_COLORS=…`, `unalias ls`); your own `LS_COLORS` is always respected,
and setting `NO_COLOR` turns the feature off.

**Session directory.** squash remembers the directory you were last in and
starts the next interactive session there. This only happens when the shell
starts in your home directory, so a terminal deliberately opened in a project
folder stays there. Put `SQUASH_RESTORE_DIR=0` in `~/.squashrc` to turn it off.

**History with context.** Every entry records the directory, time, duration
and exit status. Autosuggestions prefer commands you ran in the *current*
directory, so the grey text after your cursor is usually what you want —
press → or End to accept it, Alt-F to accept one word.

**The prompt.** `PS1` is a normal shell variable. Its default is
`\U\C\G\J\M\Q\Z`: `\U` SSH `user@host`, `\C` styled cwd, `\G` git branch,
`\J` running jobs, `\M` duration of slow commands, `\Q` failed exit status,
`\Z` the colored symbol. Edit `PS1` to reorder or drop segments, or mix in bash
escapes (`\u \h \w \W \$ \t …`) plus `\g` (plain git branch), `\?`, `\P`
(pipeline statuses, e.g. `1|0`) and `\L` (duration). `RPROMPT` sets the
right-hand side. The prompt is compiled once and recompiled only when the
string changes; git lookups are cached per directory, so it stays cheap even in
deep trees. `unset PS1` restores the default; `PS1=''` gives an empty prompt.

**Plugins (`.nap`).** A Squash plugin is a regular ZIP archive named `.nap`.
Use a `plugin.toml` manifest with an `entry` (typically `init.squash`) and an
optional `min_squash` version. At startup, interactive sessions load trusted
`.nap` files from the Squash data directory’s `plugins/` folder
(`SQUASH_PLUGINS_DIR` overrides it). Use `--no-plugins` or
`SQUASH_NO_PLUGINS=1` to skip loading. The loader supports legacy `init.nash`
and `min_nash` names and exposes the old `NASH_PLUGIN_*` metadata aliases
while loading a plugin.

Install a plugin by name from [fourtexec/squash-packages](https://github.com/fourtexec/squash-packages).
`sq` reads the registry’s `main` branch, resolves `versions.latest` in the
package manifest, and checks the downloaded archive’s name and version.
If the download fails, the installed copy stays in place. You can also
supply a local archive or a direct HTTPS URL.

```sh
sq plugin install bookmarks
# To use the local example instead, replace the installed copy
sq plugin install examples/plugins/bookmarks.nap --force
```

`sq install ./my-plugin.nap` is shorthand for `sq plugin install ./my-plugin.nap`.
The installer validates the archive and entry script path using the shell’s
loader, then saves it as `<plugin-name>.nap` without running its code. It
honors `SQUASH_PLUGINS_DIR`, `SQUASH_DATA_DIR`, and `XDG_DATA_HOME`.
The shell checks the minimum version on startup. **Only install plugins you
trust.** They execute with your user permissions in new interactive sessions.

Rename a plugin to `<plugin-name>.nap.disabled` to disable it. The installer
will not re-enable a disabled copy, even with `--force`.

See `examples/plugins/bookmarks/` for a complete example plugin with helper
modules, aliases, tab completion, and a `chpwd_functions` hook.

## Line editor keys

| Key | Action |
| --- | --- |
| Tab / Shift-Tab | complete, open and cycle the completion menu |
| → / End / Ctrl-E | accept the autosuggestion |
| Alt-F | accept one word of the autosuggestion |
| ↑ / ↓ | history search by typed prefix (or move within a multi-line command) |
| Ctrl-R | incremental history search |
| Alt-. | insert the last argument of the previous command |
| Alt-Enter | insert a newline |
| Ctrl-A/E/B/F, Alt-B/F, Ctrl-←/→ | movement |
| Ctrl-K/U/W, Alt-D, Alt-Backspace, Ctrl-Y | kill and yank |
| Ctrl-L, Ctrl-C, Ctrl-D, Ctrl-Z | clear, cancel, exit, suspend job |

An unfinished command (open quote, `if` without `fi`, trailing `|` …) simply
continues on the next line; the whole command is edited and recalled as one.

Completion knows commands, files, variables and special parameters
(`$HO<Tab>`, `${PA<Tab>`, `$?<Tab>`), options for `set -o`, git subcommands and
branches, cargo subcommands, and anything registered with
`complete -W "words…" command`. The shell imports its environment once at
startup, so `$TERM`, `$LANG`, `$EDITOR` and friends are available and are passed
on to child processes.

## Files

The data paths below use `$SQUASH_DATA_DIR` when set, or
`$XDG_DATA_HOME/squash` when `XDG_DATA_HOME` points to a directory.

| Path | Purpose |
| --- | --- |
| `~/.squashrc` | read by interactive shells (see `examples/squashrc`) |
| `~/.profile` | read by login shells (`squash -l`) |
| `~/.local/share/squash/history` | history (`$SQUASH_HISTFILE` overrides) |
| `~/.local/share/squash/z` | directory database for `z` |
| `~/.local/share/squash/last_dir` | directory of the previous session |
| `~/.local/share/squash/plugins` | installed `.nap` plugin archives (`$SQUASH_PLUGINS_DIR` overrides) |

## Differences from bash worth knowing

- Arrays are dense (as in zsh): assigning `a[5]` on a short array pads it with empty strings, and `unset 'a[i]'` shifts later elements down.
- `**` is always recursive and extended globs are always enabled.
- Aliases are expanded in scripts as well as interactively.
- The last pipeline stage runs in the current shell when it is a builtin, function or compound command.
- Strings are UTF-8; bytes that are not valid UTF-8 are replaced when read into variables.
- Not implemented: `select`, `coproc`, `ulimit`, `bind`, programmable completion functions (`complete -F`), `[n]{var}>` redirections.

## Source layout

| File | Contents |
| --- | --- |
| `parser.rs`, `ast.rs` | recursive-descent parser and syntax tree |
| `expand.rs`, `glob.rs`, `arith.rs` | word expansion, patterns, arithmetic |
| `exec.rs` | pipelines, redirections, job control, functions |
| `builtins.rs`, `cond.rs` | builtin commands, `test` and `[[ ]]` |
| `bin/sq/` | standalone Squash and plugin installer |
| `plugin.rs`, `nap.rs`, `zip.rs` | runtime `.nap` plugin loader and zero-dependency ZIP/Deflate reader |
| `editor.rs`, `highlight.rs`, `prompt.rs`, `history.rs` | the interactive experience |

Made by fourtexec

## License

MIT
