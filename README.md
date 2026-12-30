# X5 — Partial OS for Android

<div align="center">

<img src="X5%20logo.png" alt="X5 - Partial OS for Android - a lightweight Linux-style dev environment for restricted Android devices" width="120" align="right">

</div>

## 🎯 **X5: A lightweight Linux-style dev environment for Android 8.0+ devices**

**X5 transforms restricted Android devices into a full local development environment** — featuring a terminal, tiling window manager, browser, two file managers, local versioned backup and git device sync, an on-demand proot Alpine tools runtime (`git`, `nano`, Python), and an optional on-demand AI harness/agent manager with resumable tasks and RSS/CPU limits (OpenCode, Freebuff, Luna-ready), all packaged in a single ~5.26 MB optimized release APK. Built with Kotlin and Rust, arm64-v8a only, minSdk 26.

**Keywords:** Android development, Linux terminal, tiling window manager, Android app, Rust, Kotlin, arm64, dev environment, mobile development, partial OS, lightweight APK, no-root development, Android shell, file manager, WebView browser, GitHub repository, open source

<div align="center">

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Android 8.0+](https://img.shields.io/badge/Android-8.0%2B-3DDC84?logo=android&logoColor=white)](#requirements)
[![arm64-v8a](https://img.shields.io/badge/ABI-arm64--v8a-blue)](#requirements)
[![Kotlin 2.1](https://img.shields.io/badge/Kotlin-2.1-7F52FF?logo=kotlin&logoColor=white)](#architecture)
[![Rust](https://img.shields.io/badge/Rust-native-000000?logo=rust&logoColor=white)](#architecture)
[![Phase 8](https://img.shields.io/badge/status-phase%208%20%C2%B7%20AI%20harnesses%20%26%20agents-brightgreen)](#status)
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
- **Small on purpose.** No AndroidX, no third-party app dependencies, arm64
  only, `minSdk 26`.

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
| 9 | Performance and testing | ✅ Done on TB330FU (T5) · `0.9.0-phase9`; low-end Android 8+ matrix open |
| 10 | Full in-app customization | Planned |
| 11 | Snapshots and self-heal | Planned |
| 12 | Final integration and release | Planned |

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
| `app/` | Kotlin app: tiling layout, panes, terminal view, browser, file manager, control server |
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
| `docs/` | Phase reports, research, test matrix, screenshots |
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
- Release: `app/build/outputs/apk/release/app-release.apk` (**~5.26 MB**;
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
  `save`, `backup`, `help`. `x5 backup ...` and `x5 sync ...` forward to
  the backup tool.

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
(~355 MB `/root` total in the tested install). Numbers and methods per
phase are in the reports below.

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
| [`docs/user-help.md`](docs/user-help.md) | User help: shortcuts, terminal editing, commands, sync, harnesses, troubleshooting |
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
5. **Customization and self-heal** — edit X5 from inside X5, snapshot before
   changes, boot back to the last good state.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans (Phases 9–12).

## Known limits

- `arm64-v8a` only; no 32-bit or x86 devices in production builds.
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
- Low-end Android 8+ devices are not tested yet.
- Backup history has no automatic garbage collection/retention limit yet;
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
| APK Size | ~5.26 MB (release build, includes 3.95 MB Alpine rootfs asset) |
| Cold Start | ~392 ms (median, release build) |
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

- [📖 Full Documentation](docs/)
- [📦 GitHub Releases](https://github.com/PX-VOID/X5-workstation/releases)
- [📊 Phase Reports](docs/phase1-report.md through docs/phase8-report.md)
- [📋 Execution Plan](plan.md)
- [📈 Progress Tracker](PROGRESS.md)
- [🛠️ Build Instructions](scripts/)
- [⚖️ License](LICENSE)

---

*Generated and maintained for optimal search discoverability. Last updated: 2026-12-30*
