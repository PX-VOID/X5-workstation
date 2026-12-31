# X5 user help

X5 is a lightweight tiling workspace for Android: terminal panes, a browser,
a file manager, a proot Alpine tool runtime, a versioned local backup with
git sync, and optional AI harnesses with background agent tasks.

No root, ADB, or Shizuku is needed on the device. Standard Android
permissions only.

## 1. First start

- Open **X5**. On first launch a short **setup wizard** appears: pick a theme
  (Midnight, Amber, Forest or Slate, with a live terminal preview), a layout
  preset (Single, Dev split or Two terms), and optionally add helpful aliases
  (`ll`, `gs`, `py`, `snap`). Tap **Guide** for quick help or **Start using
  X5** to save and start immediately. You can reopen it later with
  `x5 setup`; `x5 setup reset` makes the next launch show it again.
- Tap **?** in the top bar (or run `x5 guide`) to open the in-app quick
  guide. The same guide is on the docs site:
  https://px-void.github.io/X5-workstation/
- X5 restores the last saved layout (or opens one terminal).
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

The top bar shows the workspace, pane count, focused pane, backup (`bk`),
snapshot (`snapshots=...`) and agent (`ag`) status. Buttons: `+` new
workspace, `T+`/`B+`/`F+` split, `BK` backup detail, `AG` agent detail,
`LY` reload editable layer, `SN` take snapshot (long-press: snapshot
detail), `?` quick guide, `:` command launcher.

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
  shift read jobs fg bg wait : type x5 alias unalias layer`.
- `alias`, `unalias`, and `layer` are also available for editable-layer
  shell commands (see Customizing X5 below).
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
x5 layer status|reload|base|verify|edit REL|list
x5 layout list|save [NAME]|load NAME|reload
x5 snapshot status|take [LABEL]|list|restore latest|ID|keep N|prune|health
x5 source status|fetch|edit|build|install|log
x5 setup [reset|guide] | x5 guide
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

## 9. Customizing X5 (editable layer)

X5 keeps a small immutable **base** (the installed APK, resources, and
native libraries) and an editable **layer** that you can change while X5
is running. Edits are confined to the layer; the base cannot be changed
from the layer.

The layer directory is `files/linux-home/.x5/layer` on the host side,
which is `/root/.x5/layer` inside the Alpine guest and `$X5_LAYER_DIR` in
the X5 shell. X5 creates valid defaults on first launch. Edit files in any
terminal pane (for example `nano "$X5_LAYER_DIR/theme.json"` or `cat`) and
reload without closing X5.

### Edit-and-reload commands

```sh
x5 layer status                 # revision, config errors, all layer paths
x5 layer reload                 # reload theme/config + layout.json + shell rc
layer status                    # shell builtin: app layer status
layer reload                    # reload app layer and shell rc immediately
x5 layer list                   # list editable parts and paths
x5 layer edit theme.json        # print resolved path inside the layer
x5 layer base | verify          # inspect/verify immutable APK base lock
x5 layout list                  # show presets + live layout path
x5 layout save [NAME]           # save current layout live or as preset NAME
x5 layout load NAME             # apply preset layouts/NAME.json
x5 layout reload                # re-apply layer/layout.json
```

You can also tap **LY** in the top bar (same as `x5 layer reload`). After
`x5 layer reload`, a short result appears (for example `layer r2
config=ok layout=unchanged`). Invalid JSON or colors are reported as
errors and X5 keeps the default/previous usable value; X5 stays running.

### What each editable part controls

| Part | File under `$X5_LAYER_DIR` | Reload behavior |
|---|---|---|
| Theme / colors | `theme.json` | Applies live to terminal, top bar, chips, launcher, pane borders, browser and file manager chrome |
| Terminal view | `terminal.json` | `font_size` (8–32), `scrollback` (100–10000), optional 16-color `palette`; resizes live terminals |
| Tiling layout | `layout.json`, `layouts/*.json` | Edit `layout.json` then reload applies the workspace/pane tree live; `x5 layout save/load` manages presets. Seeded presets: `single`, `dev` |
| Browser pane | `browser.json` | `search` template containing `{q}`, `home` URL (default home page if empty), `user_agent` (empty keeps default); home tabs reload on apply |
| File manager | `files.json` | `show_hidden`, `start_path` (`~/...` or absolute; new panes use it, hidden toggle applies immediately) |
| Shell | `shell/rc.sh` | Sourced by `x5sh`; set env vars and aliases (`alias ll='ls -l'`). Auto-reloads when the file changes (before the next prompt) or via `layer reload` |
| Alpine shell | `shell/guest-rc.sh` | Used as `ENV` for interactive Alpine `/bin/sh` |
| Tools / commands | `bin/` | Executable POSIX-sh scripts (or native binaries) first on native and guest `PATH`; override a tool name or add commands (e.g. `bin/mytool`) |

`theme.json` keys are `#RRGGBB` colors: `bg`, `fg`, `cursor`, `selection`,
`top_bar`, `panel`, `panel_alt`, `raised`, `border`, `muted`, `accent`,
`warn`. `terminal.json` `palette` needs exactly 16 `#RRGGBB` entries.
`layout.json` uses the same schema as `x5 layout save` (version, active
workspace, workspace `root`/`focus`, `pane` nodes with kind
`terminal`/`browser`/`files`, `split` nodes with `orientation` `h`/`v`,
`ratio`, `first`, `second`).

### Example: edit theme, shell command, and layout from inside X5

```sh
cd "$X5_LAYER_DIR"

# 1. Theme: write a blue/orange palette, then reload.
echo '{"bg":"#102030","fg":"#E6EDF3","accent":"#FF8800"}' > theme.json
x5 layer reload

# 2. Shell command: add an alias, then reload shell rc.
echo "alias p10='echo phase10-ok'" >> shell/rc.sh
layer reload
p10                              # prints phase10-ok

# 3. Layout: two side-by-side terminals, then reload.
echo '{"version":1,"active":0,"workspaces":[{"focus":1,"root":{"type":"split","orientation":"h","ratio":0.5,"first":{"type":"pane","kind":"terminal"},"second":{"type":"pane","kind":"terminal"}}}]}' > layout.json
x5 layer reload
```

X5 keeps the same process while these edits reload; a theme/config/shell
reload leaves open terminal shells running. A layout change rebuilds the
pane tree (old pane processes close and new panes start). Your changed
theme, layout and aliases persist across an app restart because they live
in the layer files.

### Base lock and safety

- The immutable base is the installed read-only APK plus its native
  libraries. `x5 layer base` shows the lock manifest path and entry count;
  `x5 layer verify` checks SHA-256 hashes (`11 immutable entries` on a
  normal arm64 build). `X5_BASE_LOCKED=1` is exported to shells.
- Path resolution through `x5 layer edit` and the shell `layer edit`
  rejects absolute paths/`..` escapes; for example
  `x5 layer edit ../escape` returns `path escapes editable layer; base is
  locked`. Symlink escapes are also rejected by canonical path checking.
- The editable layer covers configuration/theme/layout/scripts/tools. The
  compiled Kotlin UI and Rust shell/native code are part of the base; source
  can be fetched and edited on device with `x5 source fetch` / `x5 source
  edit`, and rebuilt when an optional JDK/Android SDK/NDK/Rust toolchain is
  installed. No such toolchain is bundled; see `docs/on-device-source.md`.

## 10. Snapshots and self-heal

X5 keeps a small delta snapshot store of the editable layer at
`files/x5-selfheal` (separate from backup `files/x5-backup`). It stores only
the layer (theme, terminal, browser, files, layout, layouts, shell rc and
`bin/` scripts), never user files, rootfs or the immutable APK base.

- **Automatic:** a clean boot or `x5 layer reload` takes a snapshot when the
  layer changed. Manual: tap `SN` or run `x5 snapshot take [label]`.
- **Health check:** boot and reload verify the base lock, required layer
  files, config values (colors, palette, `{q}`, ranges, JSON) and layout
  JSON. `x5 snapshot health` runs the same check on demand.
- **Self-heal:** if boot or reload finds the layer broken, X5 restores the
  last good snapshot automatically (or repairs missing defaults), records
  the heal and reports what happened. A base verification failure is shown
  as an error/warning and is not hidden by layer restore.
- **Retention:** default keep 5 (`files/x5-selfheal/keep`); change with
  `x5 snapshot keep N`. Prune old snapshots and unreferenced chunks with
  `x5 snapshot prune` (or `x5backup prune --store files/x5-selfheal
  --keep N`). `--dry-run` is supported.
- **Commands:**

```sh
x5 snapshot status             # count, latest, store size, keep, last heal
x5 snapshot take before-change # manual snapshot
x5 snapshot list               # id, label, time, size
x5 snapshot restore latest     # or: x5 snapshot restore <id>
x5 snapshot keep 5             # retention count
x5 snapshot prune              # remove old snapshots + unused chunks
x5 snapshot health             # check base/layer/config/layout now
```

`x5 snapshot restore` restores layer files only (`--no-state`); app task
state and layout prefs are left alone. `x5 layer reload` applies the
restored layer and reports the snapshot result. Snapshot labels are for
your reference; ids look like `s<millis>-<rand>-<hex>`.

## 11. On-device source (optional)

X5 does not bundle JDK, Android SDK/NDK or Rust (hundreds of MB). You can
still fetch and edit the source on device using the Alpine `git` runtime:

```sh
x5 source status      # source state + rootfs/git/java/gradle/rust/sdk checks
x5 source fetch       # git clone (or pull) into files/x5-src, background
x5 source log         # background fetch/build log tail
x5 source edit        # open terminal at source (edit with nano/vim)
x5 source build       # build when optional tools exist; else clear refusal
x5 source install     # copy built release APK to Download/X5-dev-<stamp>.apk
```

`x5 source fetch` requires Alpine `git` (`apk add --no-cache git`). A full
on-device build additionally needs JDK 17, Rust/Cargo, Android SDK platform
35 + build-tools (`aapt2`) and NDK, with `ANDROID_HOME`/`ANDROID_NDK_HOME`
set (for example an SDK copied to `/sdcard/Android/Sdk`). Note that the
official Android SDK/NDK tools are Linux x86_64 host binaries and do not
run natively on arm64 Android devices; an on-device full build would need
arm64-native replacements and is not supported or verified. Without them,
`x5 source build` reports the exact missing tools and points to
`docs/on-device-source.md`; build on a host PC with `scripts/build-release.sh`.
`x5 source install` only copies the APK; Android asks you to confirm install
from Files/Downloads.

## 12. Files and folders X5 uses

| Path | Contents |
|---|---|
| app `files/` (`$X5_HOME`) | X5 storage, downloads fallback, layout state |
| `files/x5-state/` | Captured workspace/task state for backup |
| `files/history/` | Per-pane terminal history |
| `files/alpine/` | Extracted Alpine rootfs |
| `files/linux-home/` (`/root` in guest) | Guest home, tools config, `.x5/harnesses`, `.x5/agents`, `.x5/layer` |
| `files/linux-home/.x5/layer/` (`$X5_LAYER_DIR`) | Editable layer: `theme.json`, `terminal.json`, `browser.json`, `files.json`, `layout.json`, `layouts/`, `shell/rc.sh`, `shell/guest-rc.sh`, `bin/` |
| `files/x5-base.lock.json` | Immutable APK/native-library hash manifest for `x5 layer verify` |
| `files/x5-backup/` | Backup store (`X5_BACKUP_DIR` overrides) |
| `files/x5-selfheal/` | Self-heal snapshot store (layer-only, default keep 5) |
| `files/x5-src/` | Optional on-device source checkout (`x5 source fetch`) |
| `files/x5-source.log` | Background `x5 source` log tail |
| `/sdcard` in guest, `/storage/emulated/0` | Device shared storage (needs storage access) |

## 13. Troubleshooting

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
- **Editable layer edit did not apply / shows errors:** run
  `x5 layer reload` and read the error text (e.g. invalid `#RRGGBB` color,
  `palette` not 16 colors, `browser.json` search missing `{q}`, invalid
  layout JSON). Fix the file and reload again; a bad file is reported
  without stopping X5. `x5 layer status` prints the layer directory and
  config state.
- **Base verification mismatch:** `x5 layer base` reports changed/missing
  entries if the installed APK/native libraries differ from the recorded
  manifest (for example after a reinstall/upgrade or tampering). Reinstall
  the matching release APK; the base itself is read-only to the app.
- **Snapshots/self-heal:** `x5 snapshot status` shows store count/latest/
  size and last heal; `x5 snapshot list` lists ids/labels; `x5 snapshot
  restore latest` restores the last good layer. If self-heal itself
  restored something, the notice/status shows the restored snapshot and
  reason. A broken base is not fixed by restoring the layer — reinstall the
  matching release APK.
- **On-device build refuses:** `x5 source status` shows which of
  java/gradle/rust/sdk are missing; install the optional toolchain or build
  on a host PC (`scripts/build-release.sh`). Fetch/edit still work.
- **Check a release build:** from a development machine run
  `scripts/verify-release.sh --tests --device`.
