# X5 user help

X5 is a lightweight tiling workspace for Android: terminal panes, a browser,
a file manager, a proot Alpine tool runtime, a versioned local backup with
git sync, and optional AI harnesses with background agent tasks.

No root, ADB, or Shizuku is needed on the device. Standard Android
permissions only.

## 1. First start

- Open **X5**. It restores the last saved layout (or opens one terminal).
- `HOME` and the shell start in the app files directory
  (`/data/user/0/dev.x5.app/files`).
- To work with real device files (`Download/`, `Documents/`, ...), open the
  file manager and tap **Grant Storage**, then allow **All files access**.
  On Android 8–10 the normal storage permission is requested instead.
- The Alpine tool runtime extracts the first time it is used. The first
  Linux tool command can take a few seconds longer while extraction runs.

## 2. Panes and workspaces

| Action | Keyboard | Touch |
|---|---|---|
| Focus pane | `Alt+Arrow` or `Alt+H/J/K/L` | tap pane |
| Split, new terminal | `Alt+Shift+Arrow` | `T+` button |
| Split, new browser | — | `B+` button |
| Split, file manager | — | `F+` button |
| Resize pane | `Ctrl+Alt+Arrow` or `Ctrl+Alt+H/J/K/L` | drag divider |
| Swap / move pane | `Ctrl+Alt+Shift+Arrow`, `Alt+X` | — |
| Close pane | `Alt+W` or `Ctrl+Shift+W` | `×` |
| New workspace | `Ctrl+Shift+T` | `+` |
| Switch workspace | `Alt+1..9`, `Ctrl+Tab` / `Ctrl+Shift+Tab` | tap chip |
| Close workspace | — | long-press chip |
| Command launcher | `Alt+P` or `Ctrl+Shift+P` | `:` button |
| Copy / paste selection | `Ctrl+Shift+C` / `Ctrl+Shift+V` | long-press terminal |

The top bar shows the workspace, pane count, focused pane, backup (`bk`)
status, and agent (`ag`) status. Tap `BK` or `AG` for details.

## 3. Terminal

The terminal is a custom view with scrollback, 256-color/truecolor,
alternate screen, bracketed paste, and mouse/touch scrolling.

### Shell line editing

The prompt has a small built-in line editor (no external readline needed):

| Key | Action |
|---|---|
| Left / Right | Move cursor |
| Up / Down | Previous / next command from history |
| `Home` / `Ctrl+A`, `End` / `Ctrl+E` | Start / end of line |
| `Ctrl+B` / `Ctrl+F` | Move left / right |
| `Alt+B`, `Ctrl+Left` | Move one word left |
| `Alt+F`, `Ctrl+Right` | Move one word right |
| `Backspace`, `Alt+Backspace` | Delete previous character / word |
| `Delete`, `Alt+D`, `Ctrl+Delete` | Delete under cursor / next word |
| `Ctrl+W` | Delete the word before the cursor |
| `Ctrl+K` | Delete to end of line |
| `Ctrl+U` | Delete to start of line |
| `Ctrl+L` or `Alt+L` | Clear screen and redraw line |
| `Ctrl+C` | Cancel the current line |
| `Ctrl+D` | End shell when the line is empty |
| `Tab` | (passed to commands, no completion) |

History is saved per terminal pane and restored with the workspace.

### Shell and commands

- POSIX sh features: pipes, `&& || ; &`, redirection, variables, `$( )`,
  arithmetic, globbing, `for`, `while`, `if`, `{ }`, `( )`.
- Built-ins: `cd pwd export unset exit echo test [ true false . source set
  shift read jobs fg bg wait : type x5`.
- Core commands: `ls cat cp mv rm mkdir touch echo grep find head tail wc
  chmod true false sleep env` (native Rust, always available).
- Full reference: [`docs/commands-minimal.md`](commands-minimal.md).

### App control from a shell

Run `x5 help` for the list. Main commands:

```sh
x5 term [DIR]            # open a terminal pane
x5 browser [URL]         # open a browser pane
x5 files [PATH]          # open the file manager pane
x5 split right term      # split focused pane (left|right|up|down, term|web)
x5 focus left            # focus pane (left|right|up|down)
x5 resize right          # resize split by 5%
x5 move next             # swap/move pane
x5 close                 # close focused pane
x5 workspace new         # create/switch workspace (x5 ws 2)
x5 save                  # save layout now
```

Browser commands from a shell or launcher: `tab`, `back`, `forward`,
`reload`, `stop`, `home`, `close-tab`.

## 4. Browser pane

- `Ctrl+L` focuses the address bar; Enter or the Go button opens a URL or
  searches. `Esc` leaves the address bar or stops loading.
- `Ctrl+T` new tab, `Ctrl+W` close tab, `Ctrl+PageUp`/`Ctrl+PageDown`
  switch tabs, `Ctrl+R` or `F5` reload, `Ctrl+[` / `Ctrl+]` back/forward.
- Up to 6 tabs per pane; hidden tabs pause and are evicted under memory
  pressure while keeping their URLs.
- Downloads go to the device `Download/` folder when storage access is
  granted, else to the app `files/Downloads/` folder. HTTP/HTTPS and `data:`
  URLs work; cookies persist across restarts.
- Local files: `~/path` or `/path` opens inside X5 storage
  (`filesDir`); with storage access, `file:///storage/emulated/0/...` and
  `/sdcard/...` also work. Other `file://` paths are blocked.
- Known limit: WebView does not render PDF files from `file://`.

## 5. File manager

**GUI pane** (`F+`, `x5 files [path]`):

- `j`/`k` move, `h`/`l` or Enter open, `Tab` switch tree/list,
  `g`/`G` top/bottom, `.` toggle hidden files, `F5` refresh.
- `c` copy, `m` cut, `p` paste, `r` rename, `n` new folder, `d` delete
  (confirm with `y`).
- `b` open the selected file in a browser pane; `t` open a terminal in the
  selected directory; `1..4` bookmarks.
- Touch: tap selects/opens, long-press selects; action row at the bottom.
- The current path is saved with the layout.

**TUI** (`x5fm` or `fm` in a terminal): two-pane manager with `Tab` pane
switch, `j/k`, `h/l`/Enter, `c`, `m`, `n`, `r`, `d`, `b` open in browser,
`q` quit. It shares the same Rust file operations as the GUI.

Limits: one file at a time, no copy progress/cancel, no multi-select.

## 6. Linux tools (proot Alpine)

- `linux` or `alpine` opens an Alpine shell; `linux -c 'CMD'` runs a script.
  `git`, `nano`, `python3`, `apk`, `curl`, `wget`, etc. are dispatched
  automatically from the X5 shell.
- Install tools on demand: `apk add --no-cache git nano python3`. They live
  in the Alpine rootfs (`files/alpine`); `/root` is `files/linux-home`.
- Device storage appears at `/sdcard` inside the guest when available.
- For AI harnesses use `x5agent` (below) instead of installing npm/glibc
  packages into the rootfs.

## 7. Local backup and device sync

```sh
backup add /sdcard/Work              # select files to track
backup snapshot "before refactor"    # capture files + workspace/task state
backup list                          # snapshots and sizes
backup status                        # store, latest snapshot, sync status
backup restore <id|latest>           # restore files and state
backup restore <id> --no-state       # restore files only
```

- Snapshots use content-defined chunking, so repeated snapshots add only
  changed data. Rootfs and the backup store are not included.
- Task state includes layout, panes/tabs, terminal cwd/history, and agent
  task metadata/logs.
- Restore refuses `/`, rootfs paths, unsafe manifest paths, symlink escapes,
  and paths outside the selected set.
- **Device sync with git:**

  ```sh
  backup remote set <git-url-or-path> main
  backup sync "note"                   # commit, pull/merge, push
  ```

  `backup sync --pull` / `--push` limit the direction. A bare repo on
  shared storage (`/sdcard/Download/x5remote.git`) works for two devices;
  GitHub or a self-hosted git remote also works. Credentials stay in the
  Alpine home (configure `git config`, tokens, or SSH keys inside X5).
- Offline sync keeps local commits and records an error status; run
  `backup sync` again when online.
- History has no automatic retention/garbage collection yet.

## 8. AI harnesses and agent tasks

Harnesses are optional downloads, not bundled in the APK or rootfs.
Configs live in `linux-home/.config`; binaries in
`linux-home/.x5/harnesses`.

```sh
x5agent harness list                 # opencode, freebuff, luna (stub), custom
x5agent harness install opencode     # ~209 MB, checksum verified
x5agent harness install freebuff     # ~134 MB incl. private glibc
x5agent harness preflight <name>     # runtime/rootfs/config checks
x5agent harness update <name>
x5agent harness uninstall <name> [--purge]
```

- **OpenCode**: `opencode` TUI or `opencode run "prompt"`; 1.19.6 pinned.
- **Freebuff**: `freebuff`; 0.2.39 with private glibc 2.44.
- **Luna**: adapter/config stub at `/root/.config/luna` until its binary or
  `harness.json` is supplied.
- Custom harness: provide a `harness.json` manifest.
- Provider login and API keys are configured by the user inside X5. X5
  bundles no credentials.

**Background tasks:**

```sh
x5agent run --title task -- opencode run "check the tests"
x5agent list                         # id, status, RSS, limits, resumes
x5agent status [id]
x5agent log <id> [lines] [--follow]
x5agent stop <id>                    # or kill
x5agent remove <id>
x5agent resume all                   # also runs automatically on app start
```

- Detached tasks write metadata in `.x5/agents/*.json` and logs in
  `.x5/agents/logs/*.log`. The top bar shows `ag none` or `ag N run XM`.
- Running/queued tasks resume after force-stop/relaunch. `--no-resume` opts
  out; `resume-argv <id> -- CMD` and `--session ID` support harness
  conversation resume. A task is re-run from its saved argv, not a full
  conversation checkpoint.
- **Resource limits** scale with total RAM:

  | RAM | Soft / hard RSS (MB) | Max agents |
  |---|---|---|
  | 2 GB | 200 / 256 | 2 |
  | 3 GB | 320 / 384 | 3 |
  | 4 GB | 400 / 512 | 4 |
  | 6 GB | 768 / 1024 | 4 |
  | 8 GB+ | 1536 / 2304 | 4 |

  Override with `--soft MB --hard MB` or `X5_AGENT_SOFT_MB` /
  `X5_AGENT_HARD_MB`. Tasks start at nice +10. Soft RSS or CPU above 90%
  for 30 s lowers to nice +19. Hard RSS sends `SIGSTOP`, waits 5 s
  (`X5_AGENT_GRACE_SEC`), then `SIGKILL`. Limits sample `/proc` once per
  second; short spikes can overshoot. No `RLIMIT_AS` is set.

## 9. Files and folders X5 uses

| Path | Contents |
|---|---|
| app `files/` (`$X5_HOME`) | X5 storage, downloads fallback, layout state |
| `files/x5-state/` | Captured workspace/task state for backup |
| `files/history/` | Per-pane terminal history |
| `files/alpine/` | Extracted Alpine rootfs |
| `files/linux-home/` (`/root` in guest) | Guest home, tools config, `.x5/harnesses`, `.x5/agents` |
| `files/x5-backup/` | Backup store (`X5_BACKUP_DIR` overrides) |
| `/sdcard` in guest, `/storage/emulated/0` | Device shared storage (needs storage access) |

## 10. Troubleshooting

- **Storage files are not visible:** grant All files access from the file
  manager's **Grant Storage** badge; reopen the pane.
- **A Linux tool is missing:** install it with `apk add --no-cache <name>`
  or use `x5agent harness install opencode`.
- **Harness fails to start:** run `x5agent harness preflight <name>`; check
  disk space and available RAM against the limit table.
- **An app or screen looks wrong after a system theme change:** X5 forces
  dark mode; night-mode changes are overridden on purpose.
- **Sync fails offline:** local snapshots are kept; run `backup sync` again
  when a connection is available.
- **Check a release build:** from a development machine run
  `scripts/verify-release.sh --tests --device`.
