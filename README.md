# X5 — Partial OS for Android

<div align="center">

<img src="X5%20logo.png" alt="X5 - Partial OS for Android - a lightweight Linux-style dev environment for restricted Android devices" width="120" align="right">

</div>

## 🎯 **X5: A lightweight Linux-style dev environment for Android 8.0+ devices**

**X5 transforms restricted Android devices into a full local development environment** — featuring a terminal, tiling window manager, browser, two file managers, and an on-demand proot Alpine tools runtime (`git`, `nano`, Python, agent CLIs), all packaged in a single ~5.0 MB optimized release APK. Built with Kotlin and Rust, arm64-v8a only, minSdk 26.

**Keywords:** Android development, Linux terminal, tiling window manager, Android app, Rust, Kotlin, arm64, dev environment, mobile development, partial OS, lightweight APK, no-root development, Android shell, file manager, WebView browser, GitHub repository, open source

<div align="center">

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Android 8.0+](https://img.shields.io/badge/Android-8.0%2B-3DDC84?logo=android&logoColor=white)](#requirements)
[![arm64-v8a](https://img.shields.io/badge/ABI-arm64--v8a-blue)](#requirements)
[![Kotlin 2.1](https://img.shields.io/badge/Kotlin-2.1-7F52FF?logo=kotlin&logoColor=white)](#architecture)
[![Rust](https://img.shields.io/badge/Rust-native-000000?logo=rust&logoColor=white)](#architecture)
[![Phase 6](https://img.shields.io/badge/status-phase%206%20%C2%B7%20tools%20runtime-brightgreen)](#status)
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
| 7 | Local backup and device sync | ⏳ Next |
| 8 | AI harness and agent optimizations | Planned |
| 9 | Performance and testing | Planned |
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
- Release: `app/build/outputs/apk/release/app-release.apk` (**~5.01 MB**;
  includes the 3.95 MB Alpine minirootfs asset; signed with
  `~/.android/debug.keystore` when present for sideloading).
`build-rust.sh` installs `libx5sh.so`, `libx5core.so`, `libx5fm.so`,
`libx5linux.so` and the vendored proot runtime libraries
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

- POSIX sh: pipes, `&& || ; &`, redirection, variables, `$( )`, arithmetic,
  globbing, `for`, `while`, `if`, `{ }`, `( )`, functions are not included.
- Built-ins: `cd pwd export unset exit echo test [ true false . source set
  shift read jobs fg bg wait : type x5`.
- Core commands: `ls cat cp mv rm mkdir touch echo grep find head tail wc
  chmod true false sleep env`.
- `x5 <command>` controls the app from any shell: `term`, `browser [URL]`,
  `files [path]`, `tab`, `back`, `forward`, `reload`, `stop`, `home`,
  `close-tab`, `split`, `focus`, `resize`, `move`, `close`, `workspace`,
  `save`, `help`.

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
- Install tools on demand: `apk add --no-cache git nano python3`. Install
  a harness only when needed: `apk add --no-cache nodejs npm`, then
  `npm install -g opencode-ai`, then remove `nodejs npm` and caches to
  keep the rootfs small. OpenCode is large in RAM; close it when idle.
- Shared storage is mounted at `/sdcard` (and its host path) when
  available; device files also remain accessible from X5's own shell.

## Measurements

On a Lenovo TB330FU (Android 14, arm64, 8 GB RAM):

| Phase | Build | APK | Cold start (median) | PSS at terminal prompt |
|---|---|---|---|---|
| 2 — shell only | debug | 1.45 MB | 539 ms | ~39.9 MB |
| 4 — 2 WebViews | debug | 1.51 MB | 1531 ms | ~106.0 MB |
| 5 — terminal + file manager | debug | 1.75 MB | 985 ms | ~45.5 MB |
| 6 — terminal + tools runtime | debug | 6.13 MB | 725 ms | ~39.0 MB |
| 6.1 — optimized + forced dark | **release** | **5.01 MB** | **347 ms** | **~27.1 MB** |

WebView memory dominates when browser panes are open (a restored 3-pane
terminal + WebView + file manager layout started in ~704 ms median). Phase
6.1's ~27 MB figure is the app + terminal shell helper at a prompt;
on-demand tools add their own processes (Python ~7 MB PSS; OpenCode
~0.8–1.9 GB while running). On-device rootfs is ~70.7 MB with
`git nano python3`; ~294 MB with OpenCode kept installed. Numbers and
methods per phase are in the reports below.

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
| [`docs/test-matrix.md`](docs/test-matrix.md) | Device classes and per-phase checks |
| [`docs/commands-minimal.md`](docs/commands-minimal.md) | Shell, core command, and `x5` reference |

## Roadmap

1. **Tools runtime** — done in Phase 6: proot Alpine userland with `git`,
   `nano`, Python, and OpenCode in terminal panes.
2. **Backup and sync** — a small git-like delta store for files and task
   state, plus git-based sync between devices.
3. **AI-ready environment** — agent task state, resume after restart, and
   memory/CPU limits.
4. **Customization and self-heal** — edit X5 from inside X5, snapshot before
   changes, boot back to the last good state.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans (Phases 7–12).

## Known limits

- `arm64-v8a` only; no 32-bit or x86 devices in production builds.
- WebView cannot render PDF from `file://`.
- One file at a time in the file managers; no multi-select or copy progress.
- No SAF picker; storage is X5 storage plus device storage with all-files
  access.
- Runtime tools are installed on demand; the default APK has no git, Python,
  nano or harness until `apk add`/npm is run inside X5. The OpenCode harness
  is ~209 MB on disk and uses ~0.8–1.9 GB RAM while running; provider login
  is configured by the user inside X5.
- Low-end Android 8+ devices are not tested yet.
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

### 🔗 Related Projects

- `plan.md` — Detailed execution plan with phases and decisions
- `PROGRESS.md` — Live project progress tracker
- `docs/` — Comprehensive phase reports and research
- `rust/` — Native Rust native binaries and tools

### 📊 Performance Metrics (for search indexing)

| Metric | Value |
|---|---|
| APK Size | ~5.01 MB (release build, includes 3.95 MB Alpine rootfs asset) |
| Cold Start | ~347 ms (median, release build) |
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
- [📊 Phase Reports](docs/phase1-report.md through docs/phase6-1-report.md)
- [📋 Execution Plan](plan.md)
- [📈 Progress Tracker](PROGRESS.md)
- [🛠️ Build Instructions](scripts/)
- [⚖️ License](LICENSE)

---

*Generated and maintained for optimal search discoverability. Last updated: 2026-12-28*
