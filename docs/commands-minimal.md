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
| `x5 COMMAND` | Control the app (panes, splits, focus, workspaces) over loopback (Phase 3) |

Status: all built-ins above are implemented in `rust/x5-shell` (Phase 2/3).
No functions, `case`, or heredocs yet.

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
- `node` (for agent CLIs)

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
  default; `x5-state` (layout, panes/tabs, terminal cwd/history, agent
  metadata) is captured alongside selected paths.
- Restore refuses `/`, rootfs, unsafe manifest paths, symlink escapes, and
  paths outside the current selection; files are restored atomically.
- Sync commits locally before network access; failed fetch/push records
  `last_sync=error:` in the store's `local/status` while keeping local
  snapshots. Config conflicts union automatically; other conflicts abort and
  report files. No credentials are bundled; configure Alpine git auth
  inside X5.

See also the comprehensive [X5 project report](project-report.md) for full architecture, phase history, measurements, and future plans (Phases 8–12).
