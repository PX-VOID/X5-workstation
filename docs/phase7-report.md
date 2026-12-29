# X5 Phase 7 report — local versioned backup and git device sync

Goal: safe local versioned backup of selected files/folders plus workspace
and task state, and git-based sync of shared directories between devices,
with shell commands and top-bar status.

Status: **complete** on the real arm64 tablet (Lenovo TB330FU, Android 14,
API 34, arm64-v8a, 8 GB RAM). Build: `0.7.0-phase7` (versionCode 8),
`arm64-v8a` only, `minSdk 26`, `targetSdk 35`.

Release: published GitHub release
[`v0.7.0-phase7`](https://github.com/PX-VOID/X5-workstation/releases/tag/v0.7.0-phase7)
with asset `x5-v0.7.0-phase7-arm64.apk`. The optimized release APK is
**5,267,243 B** (5.02 MiB), SHA-256
`714696a3b7572e9220441080965514951d0704c76ef50e2296793ab3079e36f5`.

## Deliverables

| Deliverable | Status |
|---|---|
| Local versioned backup store | Done: pure-`std` + `libc` Rust crate `x5-backup` (`libx5backup.so`), content-defined chunking, SHA-256 object store, snapshot manifests, selected-path config. |
| Workspace/task state capture and restore | Done: layout, open panes/tabs/URLs, terminal cwd and per-pane command history, agent session metadata (`x5-state`); restored through the app control channel. |
| Selectable folders/files, rootfs excluded | Done: `backup add`/`remove`/`paths`; Linux rootfs and backup store excluded from snapshots by default; restore rejects `/`, rootfs and paths outside selection. |
| Git-based sync between devices | Done: store itself is a git repository synced through Alpine `git` in `X5_LINUX_BIN`; local bare remotes (including `/sdcard`), LAN/self-hosted and GitHub-style remotes via user-configured URL; pull/merge/push, config union, offline status. |
| Shell commands | Done: `backup`, `sync`, `x5backup`, `x5 backup ...`, `x5 sync ...` in `x5sh`. |
| Top-bar status | Done: compact `bk N snap ... sync ...` summary in status line plus `BK` button showing detailed backup status. |
| Exit criteria | Met: restore file and task state from a snapshot; two stores/device profiles merge one shared directory via a bare git remote; delta history uses less space than full copies (host 2 MiB edit → 256 KiB new chunks; on-device snapshots 187 KiB → 628 B new chunks). |

## Design and implementation

### Backup engine (`rust/x5-backup/`)

- `src/main.rs`: store, manifest and command implementation; `src/chunk.rs`:
  Gear-based content-defined chunking (16–256 KiB chunks, 64-byte rolling
  window); `src/sha256.rs`: SHA-256 implementation; `src/control.rs`:
  loopback control-channel client (`X5_CTL_PORT`/`X5_CTL_TOKEN`).
- Store location is `$X5_HOME/x5-backup` by default (inside app files dir),
  with `X5_BACKUP_DIR` override for separate stores/devices/tests:
  - `objects/<2>/<sha256>` immutable chunk objects (content-addressed);
  - `snapshots/<id>.manifest` per snapshot;
  - `config` newline-separated selected absolute paths;
  - `refs/latest`, `local/status`, `remote` and `local/device`;
  - `local/` and `refs/` ignored by git so sync shares immutable objects,
    manifests and config without clobbering local status.
- Snapshot ids are fixed-width millisecond timestamps plus random suffixes
  (`s<13-digit-ms>-<device>-<hash>`), so chronological sorting is stable
  across synced devices. `latest` uses the newest valid sorted snapshot,
  not a possibly-stale local ref.
- Each manifest records snapshot id/time/label, `state=1`, logical size and
  entries for files, directories and symlinks with mode, mtime, path and
  chunk hashes. Files are split with content-defined chunking; unchanged
  chunks are reused from the object store, so a small edit only adds changed
  chunks plus manifest/config git changes.
- Snapshot excludes the Alpine rootfs (`X5_ROOTFS`), the backup store itself
  and git metadata by default. It captures selected paths plus `x5-state`
  (layout, panes/tabs, terminal state, agent metadata).
- Restore pre-validates every manifest path before touching the filesystem:
  rejects relative/parent paths, `/` selection, rootfs paths (including via
  existing symlinked ancestors), and paths outside the currently selected
  roots plus `x5-state`. Restores files atomically via temporary rename,
  restores directory modes/mtimes deepest-first, and limits symlinks to
  selected trees.
- State restore is triggered after files and local status are finalized
  (`control::notify_refresh` + `state-restore`), because restoring panes may
  terminate the shell that launched the restore.

### Shell and app integration

- `x5sh` dispatches `backup`, `sync`, `x5backup` to `X5_BACKUP_BIN`
  (`libx5backup.so`) and forwards `x5 backup ...` / `x5 sync ...` to the
  same binary. Shell environment exports `X5_BACKUP_BIN`, `X5_HISTORY_FILE`
  and `X5_ROOTFS`.
- `ShellProcess` stores per-pane command history under
  `files/history/term-<id>` (`X5_HISTORY_FILE`), appends commands in
  `x5sh`, exposes cwd/history/seedHistory, and lets the app capture and
  restore terminal cwd/history in `x5-state/terminal-state.json`.
- `MainActivity` control commands `state-dump`, `state-restore`, `backup`
  and `backup-refresh` write/restore `x5-state`:
  - `layout.json`: workspaces, split tree/ratios, active workspace/focus,
    pane kinds, browser tabs/URLs, file-manager paths;
  - `terminal-state.json`: per-pane cwd and history; restored panes seed
    their history file and start at the saved cwd;
  - `meta.txt` and `agent-sessions.json` / `.x5/agents` metadata for agent
    sessions.
- Top bar shows compact backup status (snapshot count, store size, last sync)
  refreshed after backup/sync/restore via control notification; the `BK`
  button opens the detailed status notice (snapshots, latest id, stored vs
  logical bytes, sync result, remote, selected paths).

### Git sync

- The backup store is a git repo (`git init`, local commits on sync).
  Sync calls Alpine `git` through `X5_LINUX_BIN` (`libx5linux.so` wrapper),
  so it works with the existing proot runtime and user-managed git
  credentials/config; no new Android permission or app dependency was added.
- `remote set <url> [branch]` configures a bare local repo/path, LAN remote
  reachable via git, or any HTTPS/SSH remote (GitHub private/public or
  self-hosted). Push/pull/merge use `HEAD:<branch>` and
  `merge --allow-unrelated-histories`.
- Snapshot object names are content-addressed and immutable; snapshot ids
  are unique per timestamp/device, so concurrent snapshots merge cleanly.
  If `config` conflicts (devices selected different paths), sync resolves
  it by set union and commits the merge. Any other conflict aborts the merge
  and reports the conflicted files for manual resolution.
- Local snapshot commits happen before network access; if fetch/push fails
  (offline, missing remote, auth error), the command exits non-zero and
  records `last_sync=error: ...` in `local/status` while keeping local
  commits/snapshots intact. A later successful sync clears the error to
  `ok`.
- For local `/sdcard` bare remotes under proot, Alpine git reports dubious
  ownership; sync adds the store/remote path to global git `safe.directory`
  automatically (tested on device).
- `X5_BACKUP_DIR` allows a second independent store for testing two-device
  sync on one tablet (profile B); each store has its own device id,
  status and git history.

## Shell commands

```
backup add <path>                 select a file or folder for backups
backup remove <path>              remove a selected path
backup paths                      list selected paths
backup snapshot [label]           capture selected files + task state
backup list                       list snapshots
backup restore <id|latest> [--no-state]  restore files and app task state
backup status                     store, selection and sync status
backup remote set <url> [branch]  configure git remote
backup remote                     show configured remote
backup sync [--pull|--push] [msg] commit local store and sync with remote
backup pull [msg]                 pull/merge remote snapshots only
backup push [msg]                 push local snapshots only
```

Aliases `sync`, `x5backup ...`, `x5 backup ...` and `x5 sync ...` work too.

## Verification

### Host integration (`/tmp/opencode/test_backup.sh`)

Ran against the host debug binary with a fake control server, host git
wrapper pretending to be Alpine git, and two stores plus a bare remote:

- Delta space: 2.00 MiB file first snapshot added 13 chunks/2.00 MiB; after
  a middle edit + small text change + new file, second snapshot added only
  3 chunks/256.0 KiB (saved 1.75 MiB); store total 2.25 MiB.
- Task state: `state-dump` captured `layout.json`, `terminal-state.json`
  and `agents/s1.json`; restore to earlier snapshot restored file content
  and invoked `state-restore`.
- Two-device sync: store A initial push; store B fresh store pull; A and B
  each snapshot and sync; B adds a second selected path causing config
  divergence; merge resolves config by union; A pulls merged snapshots and
  restores latest containing both `from A` and `from B` files and base file.
- Safety/offline: `add /` refused; manifest with `../` path refused before
  writing; restore with no selected paths refused; offline sync to missing
  remote exits non-zero, records `last_sync=error:` and keeps its local
  commit; restoring real remote recovers to `last_sync=ok`.

### Device verification (Lenovo TB330FU, release `0.7.0-phase7`)

- Installed release APK over previous build; version reported `versionCode
  8`, `versionName 0.7.0-phase7`.
- Snapshot/list/status: selected `/sdcard/Download/x5p7`; two snapshots
  with `state=yes`; first 187.4 KiB → second added 628 B of new chunks
  (saved 187.0 KiB) (`docs/screenshots/phase7-backup-status.png`).
- File restore: removed `release.txt`, restored latest snapshot, verified
  content `release check change` (`docs/screenshots/phase7-restore.png`).
- Task state restore: split a second pane and created workspace 2, then ran
  `backup restore latest` (captured snapshot with 1 workspace/1 pane);
  app returned to `ws 1/1 panes 1` and the restore log reports
  `state=yes` with 11 files (`docs/screenshots/phase7-state-restore.png`).
  Terminal state file and per-pane history files were written under
  `files/x5-state` and `files/history`.
- Git sync on device: initialized bare remote
  `/sdcard/Download/x5remote.git` with Alpine git; store A snapshot/sync
  pushed and created remote `main`; second store (`X5_BACKUP_DIR` profile
  B) pulled, made local change, snapshotted, synced and merged; store A
  synced again, listed merged snapshots and restored latest containing both
  devices' files (`shared=base shared file`, `a=from device A`,
  `b=from device B`); remote log showed merge commit and both sync commits;
  store git status clean (`docs/screenshots/phase7-sync.png`).
- Top bar: compact status `bk 6 snap 2.2K sync ok` and `BK` button detailed
  status showing snapshots, bytes and remote.
- Alpine git safe.directory fix verified with a fresh install and cleared
  global `safe.directory` config.
- Release smoke: snapshot, sync to bare remote, restore latest on release
  build; screenshot shows `ok: sync push+pull ... commit=merged, pushed`,
  remote log commits and status `sync: ok`.

### Measurements (release `0.7.0-phase7`, TB330FU)

| Metric | Phase 6.1 (`0.6.1-phase6`) | Phase 7 (`0.7.0-phase7`) |
|---|---|---|
| APK size | 5,011,697 B | **5,267,243 B** (+255,546 B) |
| `classes.dex` raw / deflated | 156,784 B / 77,858 B | 165,876 B / 82,309 B |
| `libx5backup.so` raw / deflated | — | 472,976 B / 248,579 B |
| Native libs in APK | 8 libs | 9 libs |
| Cold start, terminal-only (3 runs) | 347 ms median | **406 ms median** (425/404/406) |
| PSS at terminal prompt | ~27.1 MB | **~27.4 MB** (27,432 kB) |

Cold-start runs were taken after force-stop with the terminal-only
workspace; the release build uses R8/shrink and the same local debug
signing key as Phase 6.1. The ~255 KB APK increase is almost entirely the
new `libx5backup.so`; the Alpine asset remains ~3.95 MB (75% of the APK).
The added Rust backup binary has no background process and no startup cost
until a backup command runs. `x5-backup` unit test (`sha256` known vectors)
and workspace tests pass.

## Bugs found and fixed during the phase

- `git` under proot on `/sdcard` bare repos failed with "detected dubious
  ownership"; added automatic global `safe.directory` entries for store and
  remote paths.
- `x5backup list | head` under `pipefail` exited 141; restored default
  `SIGPIPE` handling in the CLI.
- `restore latest` could pick a stale local ref after pulling snapshots
  from another device; `latest_snapshot` now picks the newest sorted
  snapshot id with ref fallback.
- Restoring task state could terminate the shell before restore output and
  status metadata were finalized; restore now writes files, `refs/latest`,
  status and refresh notification before sending `state-restore`.
- Per-pane shell history was previously not persistent; added
  `X5_HISTORY_FILE` history files and restore seeding so terminal history
  survives snapshots without cross-pane collisions.
- Restore path validation added for unsafe manifest paths, symlink/rootfs
  escapes, unchecked selection and `/` selection.

## Open items / limits

- `x5sh` still reads input in canonical PTY mode without readline-style
  arrow-key history editing; command history is captured per pane and
  seeded on restore for shells/agents/future line editing, but Up-arrow
  recall in `x5sh` is not implemented yet.
- Content-defined chunks are stored as separate files per chunk; very large
  files/chunk counts will have more filesystem entries and no garbage
  collection/pruning yet. Snapshot retention count remains an open decision.
- Binary/other merge conflicts are detected and reported for manual
  resolution; config conflicts are auto-merged by union. Git authentication
  and remote credentials stay user-managed inside the Alpine runtime.
- Backup UI is status/command driven (top-bar status + `BK` notice); there
  is no full graphical snapshot browser/restore picker yet.
- `X5_BACKUP_DIR` alternate stores are for testing/two profiles; the top-bar
  status reads the default `files/x5-backup/local/status`.
- Rootfs and backup store are excluded by default; low-end Android 8+
  device testing and performance work remain for Phase 9.
