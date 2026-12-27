# X5

**A small, light partial OS for restricted Android devices.** X5 gives an
Android tablet or phone a local Linux-style dev environment: a real shell,
terminal, tiling window manager, browser, and two file managers — all in one
small APK, with no root and no Linux distro.

[![Android 8.0+](https://img.shields.io/badge/Android-8.0%2B-3DDC84?logo=android&logoColor=white)](#requirements)
[![arm64-v8a](https://img.shields.io/badge/ABI-arm64--v8a-blue)](#requirements)
[![Kotlin 2.1](https://img.shields.io/badge/Kotlin-2.1-7F52FF?logo=kotlin&logoColor=white)](#architecture)
[![Rust](https://img.shields.io/badge/Rust-native-000000?logo=rust&logoColor=white)](#architecture)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)
[![Status: Phase 5](https://img.shields.io/badge/status-phase%205%20%C2%B7%20file%20manager-brightgreen)](#status)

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
| 6 | Tools runtime (`git`, `nano`, Python, agent CLIs) | ⏳ Next |
| 7 | Local backup and device sync | Planned |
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
```

Output: `app/build/outputs/apk/debug/app-debug.apk` (~1.75 MB).
`build-rust.sh` installs `libx5sh.so`, `libx5core.so`, `libx5fm.so`, and
`libx5tuitest.so` into `app/src/main/jniLibs/arm64-v8a/`. These are generated
files and are not committed.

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

## Measurements

On a Lenovo TB330FU (Android 14, arm64, 8 GB RAM), clean debug builds:

| Phase | APK | Cold start (median) | PSS at restored layout |
|---|---|---|---|
| 2 — shell only | 1.45 MB | 539 ms | ~39.9 MB |
| 4 — 2 WebViews | 1.51 MB | 1531 ms | ~106.0 MB |
| 5 — terminal + file manager | **1.75 MB** | **985 ms** | **~45.5 MB** |

WebView memory dominates when browser panes are open. Numbers and methods per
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
| [`docs/test-matrix.md`](docs/test-matrix.md) | Device classes and per-phase checks |
| [`docs/commands-minimal.md`](docs/commands-minimal.md) | Shell, core command, and `x5` reference |

## Roadmap

1. **Tools runtime** — proot Alpine userland with `git`, `nano`, Python, and
   agent CLIs in terminal panes.
2. **Backup and sync** — a small git-like delta store for files and task
   state, plus git-based sync between devices.
3. **AI-ready environment** — agent task state, resume after restart, and
   memory/CPU limits.
4. **Customization and self-heal** — edit X5 from inside X5, snapshot before
   changes, boot back to the last good state.

## Known limits

- `arm64-v8a` only; no 32-bit or x86 devices in production builds.
- WebView cannot render PDF from `file://`.
- One file at a time in the file managers; no multi-select or copy progress.
- No SAF picker; storage is X5 storage plus device storage with all-files
  access.
- Low-end Android 8+ devices are not tested yet.

## Contributing

Issues and pull requests are welcome. Keep the design rules from
[`plan.md`](plan.md): lightweight first, keyboard first, standard Android
permissions only, no root. Run the build and a device check before a PR when
the change touches native code or panes.

## License

Licensed under the [Apache License 2.0](LICENSE).

## Code Origins

X5 is primarily handwritten, with debugging done by hand. However, `opencode`, `freebuff`, `antigravity`, and an unreleased version of `luna` (my own harness) were used to write significant portions of the codebase.
