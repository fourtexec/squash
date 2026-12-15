# bookmarks (example squash plugin)

An example `.nap` plugin for `squash` that adds named directory bookmarks, tab
completion, an alias, and a `chpwd_functions` hook.

## Contents

- `plugin.toml` — plugin metadata (`name`, `version`, `description`, `entry`, `min_squash`)
- `init.squash` — entrypoint sourced automatically when an interactive `squash` session starts
- `lib/store.squash` — helper library sourced via `$SQUASH_PLUGIN_DIR/lib/store.squash`

## Install and use

Copy the packaged archive into your trusted Squash plugins folder:

```sh
plugins="${XDG_DATA_HOME:-$HOME/.local/share}/squash/plugins"
mkdir -p "$plugins"
cp examples/plugins/bookmarks.nap "$plugins/"
```

Start a new interactive `squash` session and use the commands:

```sh
cd /tmp
mark tmpdir
cd /
marks          # or: bm
jump tmpdir
echo "$SQUASH_BOOKMARK_ACTIVE"
unmark tmpdir
```

Disable it by renaming it to `bookmarks.nap.disabled`. Remove the archive to
uninstall it.

## Repackaging as `.nap`

```sh
(cd examples/plugins/bookmarks && zip -r ../bookmarks.nap .)
```
