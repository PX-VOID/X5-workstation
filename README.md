# X5 — Partial OS for Android

<div align="center">

<img src="X5%20logo.png" alt="X5 - Partial OS for Android - a lightweight Linux-style dev environment for restricted Android devices" width="120" align="right">

</div>

## 🎯 **X5: A lightweight Linux-style dev environment for Android 8.0+ devices**

**X5 transforms restricted Android devices into a full local development environment** — featuring a terminal, tiling window manager, browser, two file managers, local versioned backup and git device sync, an on-demand proot Alpine tools runtime (`git`, `nano`, Python), and an optional on-demand AI harness/agent manager with resumable tasks and RSS/CPU limits (OpenCode, Freebuff, Luna-ready), snapshots with self-heal, first-run setup and an editable layer, all packaged in a single ~5.24 MiB optimized release APK. Built with Kotlin and Rust, arm64-v8a only, minSdk 26.

**Keywords:** Android development, Linux terminal, tiling window manager, Android app, Rust, Kotlin, arm64, dev environment, mobile development, partial OS, lightweight APK, no-root development, Android shell, file manager, WebView browser, GitHub repository, open source

<div align="center">

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Android 8.0+](https://img.shields.io/badge/Android-8.0%2B-3DDC84?logo=android&logoColor=white)](#requirements)
[![arm64-v8a](https://img.shields.io/badge/ABI-arm64--v8a-blue)](#requirements)
[![Kotlin 2.1](https://img.shields.io/badge/Kotlin-2.1-7F52FF?logo=kotlin&logoColor=white)](#architecture)
[![Rust](https://img.shields.io/badge/Rust-native-000000?logo=rust&logoColor=white)](#architecture)
[![Phase 12](https://img.shields.io/badge/status-phase%2012%20%C2%B7%20final%20release-brightgreen)](#status)
[![Release](https://img.shields.io/github/v/release/PX-VOID/X5-workstation?label=release&color=2ea043)](https://github.com/PX-VOID/X5-workstation/releases/latest)

</div>

![X5 tiling GUI with a terminal and the file manager](docs/screenshots/phase5-gui-files.png)

## Why X5

Restricted Android devices have plenty of CPU and RAM for a real dev
environment, but no good way to use it. X5 turns the device itself into the
workspace:

- **One window, many panes.** An i3-like binary split layout with workspaces,
  keyboard-first focus, resize, move, and close. Layout and browser tabs
  survive app restarts.
- **A real shell, not a wrapper.** X5 ships its own POSIX `sh`-compatible
  shell and core file/text commands, written in Rust for Android arm64.
- **Two file managers, one engine.** A keyboard-first GUI panel inside the
  tiling window and a two-pane TUI (`x5fm`) in a terminal. Both use the same
  Rust file operations layer and work on real `/storage/emulated/0`.
- **A browser that fits a tile.** WebView pane with tabs, address bar,
  downloads, cookies, X5/device storage access, and low-memory eviction.
- **Real Linux tools, on demand.** An Alpine minirootfs runs through proot
  inside terminal panes: `git`, `nano`, Python, `apk` and agent CLIs such
  as OpenCode. Tools are installed later, not baked into the APK.
- **Versioned backup and device sync.** Pick folders/files; snapshots store
  workspace/task state (layout, open panes/tabs, terminal cwd/history,
  agent metadata) plus content-defined delta chunks. Restore any snapshot,
  or sync through a user-chosen git remote (GitHub/self-hosted or a
  local/LAN bare repo) to merge work between devices, including offline.
- **Optional AI harnesses with bounded tasks.** Install OpenCode or Freebuff
  on demand (nothing bundled, no credentials); tasks run detached with
  metadata/logs, survive app restarts and resume, and are bounded by
  RAM-tuned RSS soft/hard limits and CPU nice throttling. Luna and custom
  harnesses plug in through a manifest/adapter.
- **Editable layer, immutable base.** Customize X5 from inside X5: edit
  theme/terminal colors and font, pane layout, browser/file-manager
  settings, shell rc/aliases, and custom tool scripts under
  `linux-home/.x5/layer`; reload live (`LY` button, `x5 layer reload`,
  `layer reload`) without closing the app. The compiled APK base stays
  read-only and its manifest is hash-verified.
- **Snapshots and self-heal.** Clean boot/reloads snapshot the editable
  layer into a tiny delta store (`SN` button or `x5 snapshot`). If an edit
  breaks X5, boot or reload detects it and restores the last good snapshot
  automatically, or repairs defaults. Keep 5 by default; prune on demand.
- **Pretty first-run setup and guide.** First launch shows a short wizard
  to pick a theme (with terminal preview), layout preset and optional
  aliases, then starts ready to use. `?` or `x5 guide` opens the quick
  guide; `x5 setup` reopens the wizard.
- **On-device source (optional).** `x5 source fetch` clones the repo into
  X5 with Alpine git, `x5 source edit` opens it in a terminal, and
  `x5 source build`/`install` build and copy an APK when an optional
  external toolchain is installed. No heavy SDK/JDK/Rust is bundled.
- **Small on purpose.** No AndroidX, no third-party app dependencies, arm64
  only, `minSdk 26`. Docs and guide are also on the GitHub Pages site.

## Status

| Phase | Area | State |
|---|---|---|
| 1 | Foundations and runtime research | ✅ Done |
| 2 | Shell and terminal core | ✅ Done |
| 3 | Tiling GUI and input | ✅ Done |
| 4 | Browser pane | ✅ Done |
| 5 | File manager (GUI + TUI + device storage) | ✅ Done · `0.5.0-phase5` |
| 6 | Tools runtime (`git`, `nano`, Python, agent CLIs) | ✅ Done · `0.6.1-phase6` (release) |
| 7 | Local backup and device sync | ✅ Done · `0.7.0-phase7` (release) |
| 8 | AI harness and agent optimizations | ✅ Done · `0.8.0-phase8` (release) |
| 9 | Performance and testing | ✅ Done on TB330FU + API 26/28/29/30 emulators + Redmi Note 8 Pro · `0.9.0-phase9`; other real T1–T4 hardware open |
| 10 | Full in-app customization (editable layer + base lock) | ✅ Done · `0.10.0-phase10` (TB330FU + host tests) |
| 11 | Snapshots and self-heal | ✅ Done · `0.12.0-phase12` (TB330FU + host tests) |
| 12 | Final integration and release | ✅ Done · `0.12.0-phase12`; docs site published; low-end emulator + Redmi verified, other real T1–T4 hardware open |

Each finished phase has a report with device checks, bugs found, and
measurements in [`docs/`](docs/).

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│ Kotlin app (one Activity)                                   │
│                                                             │
│  MainActivity ── launcher · shortcuts · x5 control server   │
│  PaneContainer ─ binary split layout · dividers · focus     │
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐  │
│  │ Terminal    │  │ Browser     │  │ File manager (GUI)  │  │
│  │ TerminalView│  │ WebView     │  │ FileManagerPane     │  │
│  │ + PTY       │  │ + tabs      │  │ + tree/list         │  │
│  └──────┬──────┘  └─────────────┘  └──────────┬──────────┘  │
└─────────┼──────────────────────────────────────┼────────────┘
          │ exec                                 │ `libx5fm.so --op`
┌─────────▼──────────────────────────────────────▼────────────┐
│ Rust for Android arm64 (`arm64-v8a`)                         │
│  x5sh    POSIX shell · pipes · jobs · PTY supervisor         │
│  x5core  ls cat cp mv rm mkdir grep find …                   │
│  x5fm    two-pane TUI + shared file-op CLI                   │
│  x5-fs   shared file operations crate (pure std)             │
│  x5backup CDC chunk store · snapshots · task state · git sync│
│  x5agent optional harnesses · detached task runner · resume │
│          · RSS/CPU limits · wrapper env for harnesses       │
│  x5linux proot launcher → Alpine rootfs (git nano python3 …) │
└──────────────────────────────────────────────────────────────┘
```

### Repository layout

| Path | Contents |
|---|---|
| `app/` | Kotlin app: tiling layout, panes, terminal view, browser, file manager, control server, editable layer (`Layer.kt`), snapshots/self-heal (`Snapshots.kt`), onboarding (`Onboarding.kt`), source tools (`SourceTools.kt`) |
| `rust/x5-shell/` | POSIX `sh`-compatible shell (`x5sh`) |
| `rust/x5-coreutils/` | Core commands (`x5core`) |
| `rust/x5-fs/` | Shared file operations crate |
| `rust/x5-fm/` | Two-pane TUI file manager + `--op` CLI |
| `rust/x5-tui-test/` | Escape-code/TUI test program |
| `rust/x5-backup/` | Versioned backup store, task state, git sync (`x5backup`) |
| `rust/x5-agent/` | Optional harness registry/installers, task runner, resume, resource limits (`x5agent`) |
| `rust/x5-linux/` | proot launcher and Alpine runtime bootstrap |
| `vendor/` | proot, loader, talloc, libandroid-shmem and licences |
| `app/src/main/assets/` | Alpine minirootfs tarball |
| `scripts/` | Toolchain install, Rust cross-build, APK build |
| `docs/` | Phase reports, research, test matrix, screenshots, docs/guide site (`index.html`) |
| `PROGRESS.md` | Live checklist |
| `plan.md` | Execution plan, decisions, phase results |

## Screenshots

| Tiling GUI + file manager | Two-pane TUI |
|---|---|
| ![GUI file manager](docs/screenshots/phase5-gui-files.png) | ![TUI file manager](docs/screenshots/phase5-tui.png) |

| Browser pane | Download to device storage |
|---|---|
| ![Browser pane](docs/screenshots/phase4-split-sites.png) | ![Download verified in terminal](docs/screenshots/phase4-download.png) |

| Tools runtime: git | Tools runtime: Python |
|---|---|
| ![git clone and commit in X5](docs/screenshots/phase6-git-clone-commit.png) | ![Python script running in X5](docs/screenshots/phase6-python.png) |

| OpenCode harness | nano |
|---|---|
| ![OpenCode TUI answering in X5](docs/screenshots/phase6-opencode.png) | ![nano editing a file in X5](docs/screenshots/phase6-nano.png) |

| Forced dark mode on a light-mode device | Release tools runtime |
|---|---|
| ![Terminal, browser and file manager dark while Android night mode is off](docs/screenshots/phase6-1-forced-dark-lightmode.png) | ![git and Python versions in the release build](docs/screenshots/phase6-1-release-tools.png) |

| First-run setup wizard | Quick guide + snapshots/self-heal |
|---|---|
| ![X5 first-run setup](docs/screenshots/phase11-onboarding.png) | ![X5 self-heal after broken theme reload](docs/screenshots/phase11-selfheal.png) |

| On-device source status | Release source build check |
|---|---|
| ![x5 source status on device](docs/screenshots/phase12-source-status.png) | ![x5 source build missing-tool message](docs/screenshots/phase12-source-build.png) |

| Backup snapshots and status | Restore from a snapshot |
|---|---|
| ![backup list and backup status in X5 terminal with top-bar status](docs/screenshots/phase7-backup-status.png) | ![Restoring a deleted file from the latest snapshot](docs/screenshots/phase7-restore.png) |

| Task state restore | Two-device git sync |
|---|---|
| ![Workspace restored to one pane with state=yes](docs/screenshots/phase7-state-restore.png) | ![sync push+pull and merged remote log](docs/screenshots/phase7-sync.png) |

| Optional harnesses + preflight | OpenCode TUI answering in X5 |
|---|---|
| ![harness list, Freebuff preflight and doctor passing 7 checks](docs/screenshots/phase8-harnesses.png) | ![OpenCode TUI reply in a terminal pane](docs/screenshots/phase8-opencode-tui.png) |

| Task resume after force-stop | RSS hard limit enforced |
|---|---|
| ![resumed task with resumes: 1 and attempt=2](docs/screenshots/phase8-resume.png) | ![310 MB task killed under 100 MB cap after SIGSTOP grace](docs/screenshots/phase8-limits.png) |

| CPU >90% → nice +19 | Harness storage footprint |
|---|---|
| ![sustained CPU spin lowered to nice +19 after 30 s](docs/screenshots/phase8-cpu.png) | ![du sizes for installed harnesses and configs](docs/screenshots/phase8-storage.png) |

## Requirements

- Android 8.0+ (API 26), **arm64-v8a** device or emulator.
- For building: Linux x86_64 host, Java 17, network for the first build.

## Build

```sh
# First time only: Rust toolchain and Android SDK (installed under .toolchain/)
./scripts/install-rust.sh
./scripts/install-sdk.sh

# Build native programs and the debug APK (arm64-v8a)
. scripts/env.sh
./scripts/build-apk.sh

# Or build the optimized, R8-minified release APK
./scripts/build-release.sh
```

Outputs:
- Debug: `app/build/outputs/apk/debug/app-debug.apk`.
- Release: `app/build/outputs/apk/release/app-release.apk` (**~5.24 MiB / 5.49 MB**;
  includes the 3.95 MB Alpine minirootfs asset; signed with
  `~/.android/debug.keystore` when present for sideloading).
`build-rust.sh` installs `libx5sh.so`, `libx5core.so`, `libx5fm.so`,
`libx5backup.so`, `libx5agent.so`, `libx5linux.so` and the vendored proot runtime libraries
(`libx5proot.so`, `libx5proot-loader.so`, `libtalloc.so`,
`libandroid-shmem.so`) into `app/src/main/jniLibs/arm64-v8a/`. These are
generated files and are not committed. The `x5-tui-test` source stays in the
repo but is no longer built into the APK.

### Run

```sh
. scripts/env.sh
adb install -r app/build/outputs/apk/debug/app-debug.apk
adb shell am start -W -n dev.x5.app/.MainActivity
```

`HOME`/`PWD` start in the app files directory. To work on real device
storage, tap **Grant Storage** in the file manager and allow all-files
access. No root, ADB (at runtime), or Shizuku is needed.

### Release verification

```sh
. scripts/env.sh
./scripts/verify-release.sh --tests --device
```

Checks APK size budget (default 6,000,000 B), required/forbidden entries,
package/version/minSdk, host Rust unit tests, and a device launch/PSS/crash
smoke test.

### Host shell check

```sh
cd rust && cargo build --release --bins && cd ..
X5_CORE_BIN="$PWD/rust/target/release/x5core" \
  ./rust/target/release/x5sh --shell -c 'ls | grep x > result; cat result'
```

## Usage

**Panes and workspaces**

| Action | Keys / touch |
|---|---|
| Focus pane | `Alt+arrow` / `Alt+HJKL`, tap |
| Split | `Alt+Shift+arrow` (new terminal), `T+` / `B+` / `F+` buttons |
| Resize | `Ctrl+Alt+arrow`, drag divider |
| Swap / move | `Ctrl+Alt+Shift+arrow`, `Alt+X` |
| Close pane | `Alt+W`, `Ctrl+Shift+W`, `×` |
| Workspaces | `Ctrl+Shift+T`, `Alt+1..9`, `Ctrl+Tab`, chip tap/long-press |
| Launcher | `Alt+P`, `Ctrl+Shift+P`, `:` button |

**Shell and control**

- Interactive line editing and 200-entry history work at the prompt:
  arrows, `Home/End`, `Ctrl+A/E/B/F/K/U/W/L`, `Alt+B/F/D/Backspace`,
  `Ctrl+Left/Right`, `Up/Down` history recall (see `docs/user-help.md`).
- POSIX sh: pipes, `&& || ; &`, redirection, variables, `$( )`, arithmetic,
  globbing, `for`, `while`, `if`, `{ }`, `( )`, functions are not included.
- Built-ins: `cd pwd export unset exit echo test [ true false . source set
  shift read jobs fg bg wait : type x5`.
- Core commands: `ls cat cp mv rm mkdir touch echo grep find head tail wc
  chmod true false sleep env`.
- `x5 <command>` controls the app from any shell: `term`, `browser [URL]`,
  `files [path]`, `tab`, `back`, `forward`, `reload`, `stop`, `home`,
  `close-tab`, `split`, `focus`, `resize`, `move`, `close`, `workspace`,
  `save`, `layer`, `layout`, `snapshot`, `source`, `setup`, `guide`,
  `backup`, `help`. `x5 backup ...` and `x5 sync ...` forward to the
  backup tool.

**Backup and sync**

- Select paths and snapshot: `backup add /sdcard/Work`,
  `backup snapshot "before refactor"`, `backup list`, `backup status`.
  Snapshots store selected files plus workspace/task state (layout, panes,
  tabs, terminal cwd/history, agent metadata); rootfs and the backup store
  are excluded by default. The top bar shows compact `bk` status; tap `BK`
  for details.
- Restore any snapshot: `backup restore <id|latest>` (add `--no-state` for
  files only). Restore validates manifest paths and refuses `/`, rootfs,
  symlink escapes and paths outside the current selection.
- Device sync via git: initialize a bare or hosted repo, then
  `backup remote set <git-url-or-path> main` and `backup sync "note"`.
  `backup sync --pull` / `--push` limit direction; `backup pull`/`push`
  are aliases. Alpine `git` handles pull/merge/push; chunks and snapshot ids
  merge cleanly across devices, divergent selected paths union automatically,
  and offline sync keeps local commits while recording an error status.
  Credentials stay user-managed in the Alpine home (`git config`, tokens,
  SSH keys). `X5_BACKUP_DIR` points at a separate store for profiles/tests.
- Direct commands: `backup`, `sync`, `x5backup` (see `x5backup help`).

**File managers**

- GUI: `F+` or `x5 files [path]`. `j/k` move, `h/l`/Enter open, `Tab` tree
  and list, `g/G` top/bottom, `c` copy, `m` cut, `p` paste, `r` rename,
  `n` mkdir, `d` delete, `.` hidden, `F5` refresh, `1..4` bookmarks, `b`
  browser, `t` terminal. Tap opens; long-press selects.
- TUI: `x5fm` or `fm` in a terminal. `Tab` switch pane, `j/k` move,
  `h/l`/Enter open, `c` copy, `m` move, `n` mkdir, `r` rename, `d` delete,
  `b` open in browser, `q` quit.

**Browser**

`Ctrl+L` address, `Ctrl+T`/`Ctrl+W` tab, `Ctrl+PageUp/PageDown` switch,
`Ctrl+R`/`F5` reload, `Ctrl+[`/`]` back/forward, `Esc` stop or leave the
address bar. Downloads go to device `Download/` when storage access is
granted.

**Tools runtime (proot Alpine)**

- The Alpine rootfs is extracted on first launch to app storage; guest
  `/root` is the persistent `files/linux-home`.
- `linux` or `alpine` opens an Alpine shell; `linux -c '...'` runs a
  script. Common tools (`git`, `nano`, `python3`, `apk`, `curl`, `wget`,
  `node`, ...) are dispatched automatically from `x5sh`.
- Install tools on demand: `apk add --no-cache git nano python3`. For AI
  harnesses use the `x5agent` manager below instead of installing npm/glibc
  packages into the rootfs.
- Shared storage is mounted at `/sdcard` (and its host path) when
  available; device files also remain accessible from X5's own shell.

**AI harnesses and agents**

Harnesses are optional and never bundled in the APK/rootfs; binaries and
configs live under `linux-home/.x5/harnesses` and `linux-home/.config`.

```sh
x5agent harness list                 # opencode, freebuff, luna (stub), custom
x5agent harness install opencode     # verified musl 1.19.6 (~209 MB)
x5agent harness install freebuff     # verified glibc/Bun 0.2.39 + private glibc 2.44
x5agent harness preflight freebuff   # runtime/rootfs/tools/config/loader checks
x5agent run --title task -- opencode run "check the tests"
x5agent list                         # tasks, status, RSS, limits
x5agent log <id> [--follow]          # task stdout/stderr log
x5agent stop <id>                    # or kill; remove cleans metadata/log
x5agent resume all                   # run automatically at app startup too
```

- Detached tasks write metadata in `.x5/agents/*.json` and logs in
  `.x5/agents/logs/*.log`. The top bar shows `ag none` or `ag N run XM`;
  tap `AG` for details. `x5 agent ...` / `x5 agents ...` forward to
  `x5agent`.
- Running/queued tasks resume after app force-stop/relaunch (`resumes`
  increments, new attempt logged); `--no-resume` opts out, and
  `resume-argv <id> -- CMD` / `--session ID` support harness conversation
  resume. Backup snapshots capture task metadata and log tails.
- Default limits scale with total RAM: soft/hard RSS 200/256 MB (2 GB),
  320/384 MB (3 GB), 400/512 MB (4 GB), 768/1024 MB (6 GB), 1536/2304 MB
  (8 GB+); max agents 2/3/4. Override with `--soft MB --hard MB` or
  `X5_AGENT_SOFT_MB`/`X5_AGENT_HARD_MB`. Tasks start at nice +10; soft RSS
  or CPU >90% for 30 s lowers to nice +19 (still OOM-safe while testing);
  hard RSS sends SIGSTOP, logs a 5 s grace (`X5_AGENT_GRACE_SEC`), then
  SIGKILL. No `RLIMIT_AS`, so V8/Bun reservations work.
- Luna and custom harnesses: `luna` has a wrapper/config stub
  (`/root/.config/luna`) awaiting a binary at `.x5/harnesses/luna/bin/luna`
  or `harness.json`; any `.x5/harnesses/<id>/harness.json` is discovered
  automatically. `x5agent env` prints the harness environment.

**Editable layer (customize X5 from inside X5)**

The editable layer lives at `linux-home/.x5/layer` (guest
`/root/.x5/layer`; path in `$X5_LAYER_DIR`). It is seeded on first launch
with valid defaults; edit files in a terminal pane (e.g. `nano
$X5_LAYER_DIR/theme.json`) and reload without closing X5:

```sh
x5 layer status                 # layer revision, config errors, paths
x5 layer reload                 # reload theme/config + layout.json + shell rc
layer reload                    # same from the shell builtin (also reloads rc)
x5 layer edit theme.json        # resolved path inside the layer; rejects escapes
x5 layer verify | base          # immutable APK/native lib base lock check
x5 layout list | save [NAME] | load NAME | reload
```

| Layer file | Controls |
|---|---|
| `theme.json` | UI/terminal palette (`#RRGGBB`: `bg`, `fg`, `cursor`, `selection`, `top_bar`, `panel`, `panel_alt`, `raised`, `border`, `muted`, `accent`, `warn`) |
| `terminal.json` | Terminal `font_size` (8–32), `scrollback` (100–10000), optional 16-color `palette` |
| `layout.json` | Live tiling layout (`version`, `active`, `workspaces[].root/focus`); same schema as `x5 layout save` |
| `layouts/*.json` | Preset layouts (`single.json`, `dev.json`, plus any saved with `x5 layout save NAME`) |
| `browser.json` | `search` template with `{q}`, `home` URL, `user_agent` |
| `files.json` | `show_hidden`, `start_path` |
| `shell/rc.sh` | Sourced by `x5sh`; env vars, `alias`/`unalias`, custom commands; auto-reloads on change |
| `shell/guest-rc.sh` | Optional `ENV` rc for interactive Alpine `/bin/sh` |
| `bin/` | Executable POSIX-sh scripts or native binaries first on native/guest `PATH`; override tools or add commands |

The base is the compiled APK + native libraries, installed read-only by
Android. A hash manifest (`files/x5-base.lock.json`) is checked by
`x5 layer verify`/`base`; `X5_BASE_LOCKED=1` is exported to shells, layer
path resolution rejects `..`/symlink escapes, and edits through the layer
cannot modify the APK or native libraries. The layer covers config/theme/
layout/scripts/commands; compiled Kotlin/Rust source can be cloned and
edited on device with `x5 source fetch`/`x5 source edit`, but a full
on-device rebuild needs optional tools (JDK/SDK/NDK/Rust) that are not
bundled. See `docs/user-help.md` and `docs/on-device-source.md`.

**First-run setup and snapshots/self-heal**

- On first launch, choose a theme (Midnight, Amber, Forest, Slate with
  terminal preview), layout preset (Single, Dev split, Two terms) and
  optional helpful aliases (`ll`, `gs`, `py`, `snap`), then tap **Start
  using X5**. `x5 setup` reopens the wizard, `x5 setup reset` clears the
  done flag, and `?` / `x5 guide` opens the quick guide.
- `SN` in the top bar takes a manual layer snapshot (long-press shows
  status). Clean boots and reloads also snapshot when something changed.
- `x5 snapshot status|take [label]|list|restore latest|<id>|keep N|prune|health`
  manages the store (`files/x5-selfheal`, default keep 5).
- If a reload or boot detects a broken base/layer/config/layout, X5
  restores the last good snapshot automatically (or repairs defaults) and
  reports the heal. Snapshots cover the editable layer only; user file
  backups remain in `files/x5-backup`.
- Optional on-device source: `x5 source status|fetch|edit|build|install|log`.
  Fetch and edit work with the Alpine `git` runtime; build needs optional
  JDK/SDK/NDK/Rust tools (see `docs/on-device-source.md`) and refuses with a
  clear missing-tool message otherwise.
- Docs/guide website: https://px-void.github.io/X5-workstation/

## Measurements

On a Lenovo TB330FU (Android 14, arm64, 8 GB RAM):

| Phase | Build | APK | Cold start (median) | PSS at terminal prompt |
|---|---|---|---|---|
| 2 — shell only | debug | 1.45 MB | 539 ms | ~39.9 MB |
| 4 — 2 WebViews | debug | 1.51 MB | 1531 ms | ~106.0 MB |
| 5 — terminal + file manager | debug | 1.75 MB | 985 ms | ~45.5 MB |
| 6 — terminal + tools runtime | debug | 6.13 MB | 725 ms | ~39.0 MB |
| 6.1 — optimized + forced dark | **release** | **5.01 MB** | **347 ms** | **~27.1 MB** |
| 7 — backup + git sync | **release** | **5.27 MB** | **406 ms** | **~27.4 MB** |
| 8 — AI harnesses + agents | **release** | **5.26 MB** | **392 ms** | **~26.2 MB** |
| 9 — line editor, terminal/input fixes | **release** | **5.26 MB** | **421 ms** | **~25.6 MB** |
| 10 — editable layer + base lock | **release** | **5.28 MiB** | **332 ms** | **~27.8 MB** |
| 12 — snapshots/self-heal, onboarding, source, trimmed rootfs | **release** | **5.24 MiB** | **355 ms** (fresh) | **~28.6 MB** |

Low-end checks (release `0.12.0-phase12`):
- API 26/28/29/30 x86_64 emulators (1.5–2 GB RAM): onboarding 886–1922 ms,
  cold start 431–1124 ms, PSS 18.8–35.3 MB, 0 crashes; onboarding,
  snapshots and self-heal passed (x86_64 Rust test build; Alpine/proot
  runtime not exercised there).
- Real Redmi Note 8 Pro (Android 11, arm64, 6 GB RAM, soft keyboard only):
  onboarding, terminal input, Alpine git 2.45.4 (`apk add --no-cache git`,
  22 MiB/27 packages), snapshots/self-heal, source fetch/refusal passed;
  cold start 296/224/251 ms (median 251 ms), PSS 50,089 kB / RSS 176,339 kB,
  0 crashes. Battery result is recorded in `docs/test-matrix.md`.
- Full real T1–T4 handset/tablet matrix is still open: only the Redmi
  Note 8 Pro and TB330FU are real devices tested.

WebView memory dominates when browser panes are open (a restored 3-pane
terminal + WebView + file manager layout started in ~704 ms median; Phase 9
measured 70.8 MB PSS with terminal + browser home, 74.0 MB with the file
manager added, and 1,256 ms launch for the restored 3-pane layout). Phase
8/9's ~26 MB figure is the app + terminal shell helper at a prompt;
on-demand tools add their own processes (Python ~7 MB PSS; OpenCode
`--version` 77–84 MB, headless run 557–564 MB, interactive TUI ~610–724 MB
after a reply; Freebuff `--version` 107 MB, `doctor` 155 MB). On-device
rootfs is ~70.7 MB with `git nano python3`; installed harnesses add
OpenCode ~209 MB + config ~14 MB and Freebuff ~134 MB + config ~8 KB
(~355 MB `/root` total in the tested install). Phase 12 fresh-clear
release: cold start 355/347/360 ms (median 355 ms; first launch with
onboarding 1,044 ms), PSS 28,625 kB / RSS 134,888 kB at a terminal prompt.
Phase 10 cold start (320/332/340 ms, restored 2-pane layout with an edited
theme) and PSS 27,811 kB / RSS 133,908 kB were measured on TB330FU with the
same freeform window. Numbers and methods per phase are in the reports below.

## Documentation

| Document | Contents |
|---|---|
| [`docs/phase1-report.md`](docs/phase1-report.md) | Prototype, baseline, runtime research |
| [`docs/research-report.md`](docs/research-report.md) | Tool runtime options and decision |
| [`docs/phase2-report.md`](docs/phase2-report.md) | Shell, terminal, jobs, measurements |
| [`docs/phase3-report.md`](docs/phase3-report.md) | Tiling GUI, workspaces, input |
| [`docs/phase4-report.md`](docs/phase4-report.md) | Browser, tabs, downloads, cookies |
| [`docs/phase5-report.md`](docs/phase5-report.md) | GUI/TUI file managers, device storage |
| [`docs/phase6-report.md`](docs/phase6-report.md) | proot Alpine runtime, git, nano, Python, OpenCode |
| [`docs/phase6-1-report.md`](docs/phase6-1-report.md) | Release shrinking, WebP icons, performance, forced dark mode |
| [`docs/phase7-report.md`](docs/phase7-report.md) | Versioned backup store, task state, git device sync, measurements |
| [`docs/phase8-report.md`](docs/phase8-report.md) | Optional harness registry/installers, agent tasks, resume, RSS/CPU limits, measurements |
| [`docs/phase9-report.md`](docs/phase9-report.md) | Performance, terminal/input fixes, release verification, measurements, device matrix |
| [`docs/phase10-report.md`](docs/phase10-report.md) | Editable layer, base lock, edit/reload flow, device verification, measurements |
| [`docs/phase11-report.md`](docs/phase11-report.md) | Snapshots, health checks, self-heal, onboarding wizard, host/device verification |
| [`docs/phase12-report.md`](docs/phase12-report.md) | Final integration, trimmed rootfs, on-device source flow, docs site, release measurements |
| [`docs/on-device-source.md`](docs/on-device-source.md) | Optional on-device source fetch/edit/build/install flow and limits |
| [Docs/guide site](https://px-void.github.io/X5-workstation/) | GitHub Pages landing/guide (`docs/index.html`) |
| [`docs/user-help.md`](docs/user-help.md) | User help: shortcuts, terminal editing, commands, sync, harnesses, customization, troubleshooting |
| [`docs/test-matrix.md`](docs/test-matrix.md) | Device classes and per-phase checks |
| [`docs/commands-minimal.md`](docs/commands-minimal.md) | Shell, core command, and `x5` reference |

## Roadmap

1. **Tools runtime** — done in Phase 6: proot Alpine userland with `git`,
   `nano`, Python, and OpenCode in terminal panes.
2. **Backup and sync** — done in Phase 7: content-defined delta store for
   files and workspace/task state, plus git-based device sync.
3. **AI-ready harnesses and agents** — done in Phase 8: optional
   OpenCode/Freebuff/Luna-ready harnesses, detached resumable tasks, and
   RSS/CPU limits.
4. **Performance and testing** — done on TB330FU in Phase 9: terminal
   escape/input fixes, shell line editor, `verify-release.sh`, user help; low-end
   Android 8+ device matrix still open.
5. **Customization** — done in Phase 10: editable theme/terminal/layout/
   browser/file-manager configs, shell rc/aliases and tool scripts, live
   reload, and an immutable hash-verified APK base.
6. **Snapshots, self-heal, onboarding and release** — done in Phases 11–12:
   delta layer snapshots, boot/reload self-heal, first-run interactive
   setup and guide, on-device source flow (optional toolchain), trimmed
   rootfs, docs/guide site and `0.12.0-phase12` release. Low-end API
   26/28/29/30 emulator checks and real Redmi Note 8 Pro checks passed; other
   real T1–T4 hardware remains open.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans.

## Known limits

- `arm64-v8a` only; no 32-bit or x86 devices in production builds.
- Editable layer scope is config/theme/layout/scripts/tools: theme,
  terminal typography/scrollback/palette, layout JSON, browser search/
  home/UA, file-manager start path/hidden files, `shell/rc.sh` aliases/env
  and `bin/` scripts. Compiled Kotlin UI or Rust shell/native code is part of
  the immutable APK base; source can be fetched/edited on device with
  `x5 source`, but a full rebuild needs optional JDK/Android SDK/NDK/Rust
  tools that are not bundled (host build remains the verified path).
  The base lock manifest lives in app-private storage and is checkable by
  the app-uid shell, while Android enforces the read-only installed APK;
  it is an integrity/tamper check and path guard, not a security boundary
  against a compromised app sandbox. Layout reload recreates panes (closes
  old pane processes); theme/config reload keeps panes and shells running.
- WebView cannot render PDF from `file://`.
- One file at a time in the file managers; no multi-select or copy progress.
- No SAF picker; storage is X5 storage plus device storage with all-files
  access.
- Runtime tools and harnesses are installed on demand; the default APK has
  no git, Python, nano, or AI harness until installed inside X5. OpenCode
  is ~209 MB on disk and Freebuff ~134 MB, with large RAM footprints
  (hundreds of MB to ~0.7 GB TUI measured, capped by RSS limits); provider
  login is configured by the user inside X5. No credentials are bundled.
- Task resume re-runs the tracked command via saved argv/`resume_argv`; it
  does not checkpoint a harness's internal conversation unless the harness
  supports `--session`/conversation resume. Limits use once-per-second
  `/proc` RSS sampling, not cgroups, so short spikes can overshoot; the
  hard-limit kill has a 5 s SIGSTOP grace. Luna is a ready adapter/stub
  until its binary/manifest is supplied. A legacy Phase 6 OpenCode copy in
  the rootfs can coexist with a harness install; `uninstall` does not delete
  rootfs files.
- Low-end testing covers API 26/28/29/30 x86_64 emulators and one real
  Redmi Note 8 Pro (Android 11, arm64, 6 GB); the full real T1–T4 hardware
  matrix is still open. Battery profiling is a controlled `batterystats`
  estimate; see `docs/test-matrix.md`. Self-heal snapshots cover the
  editable layer only, not user files or the compiled base.
- Backup history has no automatic GC/retention limit yet (self-heal snapshots default keep 5 with `x5 snapshot prune`);
  non-config git merge conflicts are reported for manual resolution.
  `x5sh` captures per-pane history and seeds it on restore, but arrow-key
  history editing in the shell itself is not implemented yet.
- The GitHub release APK is signed with the local Android debug key for
  sideloading; replace it with a private release key for store distribution.

## Contributing

Issues and pull requests are welcome. Keep the design rules from
[`plan.md`](plan.md): lightweight first, keyboard first, standard Android
permissions only, no root. Run the build and a device check before a PR when
the change touches native code or panes.

## License

Licensed under the [Apache License 2.0](LICENSE).

## Code Origins

X5 is primarily handwritten, with debugging done by hand. However, `opencode`, `freebuff`, `antigravity`, and an unreleased version of `luna` (my own harness) were used to write significant portions of the codebase.

## 🔍 SEO & Discoverability

**This repository is optimized for search discoverability with the following metadata:**

- **Primary Name:** `X5` — partial OS for Android
- **Alternative Names:** X5 workstation, X5 Android dev environment, X5 Linux shell
- **Target Platform:** Android 8.0+ (API 26), arm64-v8a devices
- **Tech Stack:** Kotlin, Rust, Android NDK, POSIX shell
- **Category:** Developer tools, Mobile development, Linux terminal, Tiling window manager
- **Audience:** Android developers, system administrators, embedded developers, researchers
- **Use Cases:** Local development without root, Android terminal emulator, Custom shell environments, File management on Android, WebView browsing

### 📬 Profile & Repo Connection

This repository is part of the **PX-VOID** GitHub profile. After recently renaming the GitHub handle, this repository serves as a primary reference point for the X5 project. All repositories under this profile reference X5 to maintain SEO consistency and brand recognition.

### 👥 Portfolio & Contributors

- **X5** — Partial OS for Android, a lightweight Linux-style dev environment for Android 8.0+ devices. See the [GitHub Repository](https://github.com/PX-VOID/X5-workstation) and [Releases](https://github.com/PX-VOID/X5-workstation/releases).
- **pash** — A contributor to the X5 project. Visit their GitHub: [PXPrashantYadav](https://github.com/PXPrashantYadav).

### 🔗 Related Projects

- `plan.md` — Detailed execution plan with phases and decisions
- `PROGRESS.md` — Live project progress tracker
- `docs/` — Comprehensive phase reports and research
- `rust/` — Native Rust native binaries and tools

### 📊 Performance Metrics (for search indexing)

| Metric | Value |
|---|---|
| APK Size | ~5.24 MiB / 5.49 MB (release `0.12.0-phase12`, includes trimmed rootfs asset) |
| Cold Start | ~355 ms (median, fresh release build) |
| Architecture | arm64-v8a only |
| minSdk | 26 (Android 8.0) |
| Languages | Kotlin, Rust |

### 🐜 Search Indexing Tips

For best search engine indexing:

1. **Keep this README updated** — search engines re-index frequently changed content
2. **Use consistent keywords** — "X5", "Android dev environment", "Linux terminal Android", "Rust Android"
3. **Link to from other repos** — cross-linking improves discoverability
4. **Add to profile** — pin this repository to your GitHub profile
5. **Use the official name** — "X5" consistently in issues, discussions, and comments

---

## 📦 Quick Links

- [📖 Docs / Guide Site](https://px-void.github.io/X5-workstation/)
- [📖 Full Documentation](docs/)
- [📦 GitHub Releases](https://github.com/PX-VOID/X5-workstation/releases)
- [📊 Phase Reports](docs/)
- [📋 Execution Plan](plan.md)
- [📈 Progress Tracker](PROGRESS.md)
- [🛠️ Build Instructions](scripts/)
- [⚖️ License](LICENSE)

---

*Generated and maintained for optimal search discoverability. Last updated: 2026-12-31*
