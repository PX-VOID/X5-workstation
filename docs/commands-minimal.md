# X5 minimal command set

This is the first command set for Phase 2. The X5 shell and these commands
are native Rust programs for Android arm64 (bionic).

## Shell built-ins

| Command | Purpose |
|---|---|
| `cd [DIR]` | Change the current directory |
| `pwd` | Print the current directory |
| `export NAME=VALUE` | Set an environment variable for child processes |
| `unset NAME` | Remove an environment variable |
| `exit [CODE]` | End the shell |
| `echo TEXT` | Print text (built-in, also as a command) |
| `true`, `false` | Return success / failure |
| `test EXPR`, `[ EXPR ]` | Basic file, string and number tests |
| `jobs`, `fg`, `bg`, `wait` | Background job control |
| `. FILE`, `source FILE` | Run a script in the current shell |
| `set`, `shift`, `read`, `:`, `type` | Shell utilities (Phase 2 shell) |
| `x5 COMMAND` | Control the app (panes, splits, focus, workspaces, layer, layout, snapshots, source, setup, guide) over loopback (Phase 3/10/11/12) |
| `alias [NAME=VALUE ...]` | List/set shell aliases (Phase 10; set in `shell/rc.sh` too) |
| `unalias NAME ...` / `unalias -a` | Remove alias(es) (Phase 10) |
| `layer status\|reload\|edit REL\|list\|base\|verify\|help` | Editable layer builtin; `reload` forwards to app and reloads `shell/rc.sh` (Phase 10) |

Status: all built-ins above are implemented in `rust/x5-shell` (Phase 2/3/10).
`x5sh` sources `$X5_LAYER_DIR/shell/rc.sh` at start and auto-reloads it on
change. No functions, `case`, or heredocs yet.

## `x5` app control commands (Phase 3)

Sent by the Rust builtin to the app's loopback `ControlServer` with the token
from `X5_CTL_TOKEN`; responses print `ok: ...` or `err: ...`.

| Command | Purpose |
|---|---|
| `term [DIR]`, `terminal` | Open a terminal pane in the focused pane |
| `browser [URL]`, `web` | Open a browser pane at URL (or home page) |
| `open terminal\|browser [URL]` | Same as above by pane kind |
| `split left\|right\|up\|down [term\|web] [URL]` | Split focused pane and open a pane |
| `focus left\|right\|up\|down` | Focus pane in direction |
| `resize left\|right\|up\|down` | Resize nearest matching split by 5% |
| `move [left\|right\|up\|down\|next]` | Swap/move focused pane |
| `close` | Close focused pane |
| `workspace N\|new`, `new-ws`, `ws ...` | Switch/create workspace |
| `save` | Save layout now |
| `layer status\|reload\|base\|verify\|list\|edit REL` | Inspect/reload editable layer or print a layer path; escapes rejected (`base is locked`) |
| `layout list\|save [NAME]\|load NAME\|reload` | List/save/load layout presets or reload live `layer/layout.json` |
| `snapshot status\|take [LABEL]\|list\|restore [latest\|ID]\|keep N\|prune [--keep N]\|health` | Layer snapshot store, manual restore, retention/prune, health check (Phase 11) |
| `source status\|fetch\|edit\|build\|install\|log` | Optional on-device source fetch/edit/build/install (Phase 12) |
| `setup [reset\|guide]`, `guide` | Open first-run setup wizard, reset done flag, or show quick guide (Phase 11/12) |
| `help` | List commands |

## Core file and text commands (Phase 2)

| Command | Purpose | Priority |
|---|---|---|
| `ls` | List directory entries | P0 |
| `cat` | Print file contents | P0 |
| `echo` | Print text | P0 |
| `mkdir` | Create directories | P0 |
| `rm` | Remove files and directories | P0 |
| `cp` | Copy files | P0 |
| `mv` | Move and rename files | P0 |
| `touch` | Create files and update times | P0 |
| `chmod` | Change file modes | P0 |
| `grep` | Match text lines | P0 |
| `head` | Print the first lines | P0 |
| `tail` | Print the last lines | P0 |
| `wc` | Count lines, words and bytes | P0 |
| `find` | Walk a directory tree | P1 |
| `sleep` | Wait for seconds | P1 |
| `env` | Print the environment | P1 |

P0 means Phase 2 exit criteria need it (`ls | grep x > file` and a POSIX sh
script with loops, tests and pipes). P1 follows in Phase 2 if time permits.

Status: all P0 and P1 commands are implemented in `rust/x5-coreutils`
(Phase 2, shipped as `libx5core.so`).

## Commands from the Phase 6 tool runtime

These come from the proot Alpine userland, not from the Rust core set:

- `git`
- `nano`
- `python3`
- `apk`/other Alpine tools installed with `apk add`
- `node` (if installed on demand for a tool)

The core commands above do not depend on the Alpine userland.

## Backup and sync commands (Phase 7)

`backup`, `sync`, and `x5backup` run the Rust `x5-backup` engine
(`libx5backup.so`); `x5 backup ...` and `x5 sync ...` forward to it too.
The store lives in `$X5_HOME/x5-backup` (`X5_BACKUP_DIR` overrides).

| Command | Purpose |
|---|---|
| `backup add <path>` | Select a file or folder for snapshots |
| `backup remove <path>` | Remove a selected path |
| `backup paths` | List selected paths |
| `backup snapshot [label]` | Capture selected files + workspace/task state |
| `backup list` | List snapshots (id, time, files, logical size, state flag, label) |
| `backup restore <id\|latest> [--no-state]` | Restore files and workspace/task state |
| `backup status` | Store size, latest snapshot, sync status, remote, selected paths |
| `backup remote set <url> [branch]` | Configure a git remote (bare path, LAN, GitHub/self-hosted) |
| `backup remote` | Show configured remote and branch |
| `backup sync [--pull\|--push] [note]` | Commit local store, pull/merge, and push |
| `backup pull [note]` / `backup push [note]` | Pull/merge or push only |
| `backup init` / `backup help` | Initialize store / show usage |

Notes:

- Rootfs and the backup store itself are excluded from snapshots by
  default; `x5-state` (layout, panes/tabs, terminal cwd/history, agent task
  metadata/logs) is captured alongside selected paths.
- Restore refuses `/`, rootfs, unsafe manifest paths, symlink escapes, and
  paths outside the current selection; files are restored atomically.
- Sync commits locally before network access; failed fetch/push records
  `last_sync=error:` in the store's `local/status` while keeping local
  snapshots. Config conflicts union automatically; other conflicts abort and
  report files. No credentials are bundled; configure Alpine git auth
  inside X5.

## Agent harness commands (Phase 8)

`x5agent` runs the Rust `x5-agent` engine (`libx5agent.so`). No harness
binary or credentials are bundled; harnesses install on demand under
`linux-home/.x5/harnesses` with configs in `linux-home/.config`.
Aliases: `x5agent ...`, `agent ...`, `x5 agent ...`, `x5 agents ...`
(`x5 agent` with no args prints status).

| Command | Purpose |
|---|---|
| `x5agent bootstrap` | Create agent/harness/config layout and managed wrappers |
| `x5agent env [harness]` | Print guest/app harness environment and paths |
| `x5agent harness list` | List built-in (`opencode`, `freebuff`, `luna`) and custom `harness.json` harnesses |
| `x5agent harness info <name>` | Show paths, wrapper, config env, status |
| `x5agent harness env <name>` | Print env for a harness |
| `x5agent harness preflight [name]` | Check runtime/rootfs/arch/guest tools/config/harness files |
| `x5agent harness install <name> [--force]` | Download, SHA-256 verify and install harness |
| `x5agent harness update <name>` | Check/update harness (pinned or `X5_OPENCODE_SHA256` / `X5_FREEBUFF_SHA256`) |
| `x5agent harness uninstall <name> [--purge]` | Remove harness files; `--purge` also removes its config dir |
| `x5agent run [--harness NAME] [--title TEXT] [--cwd DIR] [--soft MB] [--hard MB] [--no-resume] [--session ID] [--note TEXT] -- CMD [ARG...]` | Start a detached, resource-limited background task |
| `x5agent list [--json]` | List tasks with status/RSS/limits/resumes |
| `x5agent status [id]` | Show task detail, pids, RSS/peak/CPU, exit code |
| `x5agent log <id> [lines] [--follow]` | Show/follow task stdout/stderr log |
| `x5agent stop\|kill <id> [--force]` | Terminate task process group |
| `x5agent resume <id>` / `x5agent resume all [--quiet]` | Explicit resume, or auto-resume stale running/queued tasks (`resume all` also runs at app startup) |
| `x5agent resume-argv <id> -- CMD [ARG...]` | Set conversation-resume command for a task |
| `x5agent remove <id>` | Delete task metadata and log |

Limits: defaults by total RAM are RSS soft/hard 200/256 MB (2 GB),
320/384 MB (3 GB), 400/512 MB (4 GB), 768/1024 MB (6 GB), 1536/2304 MB
(above 6 GB), max agents 2/3/4. Override per task with `--soft`/`--hard` or
`X5_AGENT_SOFT_MB`/`X5_AGENT_HARD_MB`; grace with `X5_AGENT_GRACE_SEC` (1–60 s,
default 5); concurrency with `X5_AGENT_MAX`. Tasks start at nice +10; soft RSS
limit or CPU >90% for 30 s lowers to nice +19; hard RSS limit sends SIGSTOP,
waits the grace period, then SIGKILL (`killed_by_limit=true`). No `RLIMIT_AS`.
Task metadata/logs are under `linux-home/.x5/agents` and `x5-state/agents`;
backup `state-dump` captures both.

See also the comprehensive [X5 project report](project-report.md) for full architecture, phase history, measurements, and future plans (Phases 9–12).

## Editable layer commands and paths (Phase 10)

Layer path: `files/linux-home/.x5/layer` host (guest `/root/.x5/layer`,
`$X5_LAYER_DIR`). Files: `theme.json`, `terminal.json`, `browser.json`,
`files.json`, `layout.json`, `layouts/*.json`, `shell/rc.sh`,
`shell/guest-rc.sh`, `bin/` (POSIX-sh scripts or ELF binaries first on
PATH and overriding tools). Base lock manifest: `files/x5-base.lock.json`
(APK + native libs SHA-256, 11 entries). See `docs/user-help.md` section 9
for edit-and-reload examples.


## Snapshots, setup and on-device source (Phase 11/12)

- Self-heal store: `files/x5-selfheal` (layer-only; default keep 5).
  `x5 snapshot status|take [label]|list|restore latest|<id>|keep N|prune|health`.
  Clean boot/reload snapshots when changed; broken layer at boot/reload is
  restored from the last good snapshot or defaults.
- First-run wizard: `x5 setup`; clear done flag with `x5 setup reset`;
  quick guide with `x5 guide` or top-bar `?`. Top-bar `SN` takes a snapshot
  (long-press shows status); `?` opens the guide.
- Optional on-device source: `x5 source status|fetch|edit|build|install|log`.
  Fetch/edit use Alpine git; build needs optional JDK/Android SDK/NDK/Rust
  (not bundled) and otherwise refuses with the missing tool list. See
  `docs/on-device-source.md`.
- `x5backup prune [--keep N] [--dry-run]` removes old manifests and
  unreferenced chunks in any store (including `--store files/x5-selfheal`).
