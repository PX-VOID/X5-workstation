# X5 — Full Project Report

Date: 2026-12-31
Repository: https://github.com/PX-VOID/X5-workstation
Latest public release: `v0.12.0-phase12` (versionCode 12, versionName `0.12.0-phase12`)
Current working tree: Phases 11–12 done on TB330FU + API 26/28/29/30 emulators + Redmi Note 8 Pro + host tests; docs site published; other real low-end hardware open

This is the comprehensive reference report for X5: what the project is, how
it works, why the main pieces were built the way they are, how the work was
done and verified, what is still incomplete, and how the remaining phases
(10–12) were intended to be built (Phases 10–12 are now done; see results).

It is written to be analyzable and honest about evidence:

- **Historical facts** are reconstructed from the repository, git history,
  phase reports, screenshots, and the session record.
- **Direct work in this pass** covers Phase 6.1 (optimization, forced dark
  mode, release) starting from commit `8f6d319`, Phase 7 (local versioned
  backup and git device sync) starting after the `project-report.md`
  baseline commit `c6a767c`, and Phase 8 (AI harness and agent
  optimizations) starting after `v0.7.0-phase7`. Earlier phases (1–6) were
  already implemented/documented in previous work; I did not personally
  implement Phases 1–5 and do not claim first-hand memory of decisions that
  are not recorded in the repository.
- **User decisions captured on 2026-12-28** are listed separately in
  Section 11. Where a future detail has not been decided yet, it is marked
  **open** rather than invented.
- **Verification limits** are called out explicitly. In particular, the
  second Android device that showed the white/barely-visible-text UI was not
  available for direct testing; the fix was verified by forcing the known
  TB330FU device into light system mode instead.

---

## Table of contents

1. [Executive summary](#1-executive-summary)
2. [Product purpose and direction](#2-product-purpose-and-direction)
3. [Design rules and what changed](#3-design-rules-and-what-changed)
4. [Repository and architecture map](#4-repository-and-architecture-map)
5. [How X5 works today](#5-how-x5-works-today)
6. [Why things were built this way](#6-why-things-were-built-this-way)
7. [How the work was done and verified](#7-how-the-work-was-done-and-verified)
8. [Phase-by-phase history](#8-phase-by-phase-history)
9. [Measurements and interpretation](#9-measurements-and-interpretation)
10. [Bugs, limits, risks, and technical debt](#10-bugs-limits-risks-and-technical-debt)
11. [User decisions captured on 2026-12-28](#11-user-decisions-captured-on-2026-12-28)
12. [Phase plans and remaining work (9–12)](#12-phase-plans-and-remaining-work-912)
13. [Release, licensing, and commercial considerations](#13-release-licensing-and-commercial-considerations)
14. [Testing and quality gates going forward](#14-testing-and-quality-gates-going-forward)
15. [Open questions and decisions still needed](#15-open-questions-and-decisions-still-needed)
16. [Reference appendices](#16-reference-appendices)

---

## 1. Executive summary

X5 is a lightweight, open-source, arm64-v8a Android app that turns a
restricted Android device into a keyboard-first Linux-style development
workspace without root, ADB, or Shizuku.

Current working feature set (published release `0.8.0-phase8`):

- **Custom native terminal** (`TerminalView`) with a character grid,
  scrollback, ANSI/CSI/OSC parsing, alternate screen, colors, keyboard and
  soft-keyboard input, copy/paste/selection, resize/SIGWINCH.
- **Own POSIX-style shell** written in Rust (`x5sh`) and **own core
  commands** (`x5core`) — no bundled Linux userland is used for X5's base
  shell.
- **i3-like tiling GUI** in a single Android Activity: binary split tree per
  workspace, directional focus/resize/move/close, multiple workspaces,
  layout persistence, command launcher, and a loopback control channel
  (`x5 ...` shell builtin).
- **Browser pane** using platform Android WebView: tabs, address bar,
  back/forward/reload/stop, cookies, downloads, local X5/shared-storage
  file access confinement, low-memory eviction, dark home page and forced
  dark rendering.
- **Two file managers** sharing one Rust file-operations layer: a GUI pane
  inside the tiling window and a two-pane TUI (`x5fm`) inside a terminal,
  with direct access to `/storage/emulated/0` when All Files Access is
  granted through normal Android Settings.
- **On-demand Alpine 3.20.9 tools runtime** through vendored Termux proot:
  `apk`, `git 2.45.4`, `nano 8.0`, `Python 3.12.13`, and an optional,
  user-installed OpenCode `1.19.6` harness were all verified inside X5
  terminal panes.
- **Local versioned backup and device sync** (`x5-backup`, `backup`
  commands, top-bar status): selectable files/folders + workspace/task
  state (layout, panes/tabs, terminal cwd/history, agent metadata), content-
  defined delta chunks in a SHA-256 object store, restore any snapshot, and
  git-based sync of the store through a user-chosen remote (local/LAN bare
  repo, GitHub/self-hosted URL) with offline handling and config union merge.
- **Forced dark mode** with explicit colors and night-mode override, verified
  to stay dark and readable even when Android's system night mode is off.
- **Optional AI harnesses and agent tasks** (`x5-agent`, `libx5agent.so`):
  on-demand OpenCode (`1.19.6` musl) and Freebuff (`0.2.39` with private
  glibc `2.44` loader) installers with SHA-256 pins and preflight diagnostics,
  a Luna-ready adapter/custom `harness.json` registry, detached task runner
  with metadata/logs and top-bar `ag`/`AG` status, automatic resume after
  app force-stop/relaunch, and RAM-tuned RSS soft/hard limits (nice +10,
  soft limit or sustained CPU >90% → nice +19, hard limit SIGSTOP + 5 s grace
  → SIGKILL, no `RLIMIT_AS`). Nothing harness-related is bundled in the base
  APK/rootfs and no credentials are included. Backup snapshots capture agent
  task metadata and capped log tails.
- **Optimized release build**: 5,512,440 B APK (Phase 8 release), ~392 ms
  median cold start (terminal-only layout), ~26.2 MB total PSS at a terminal
  prompt, 174,296 B raw `classes.dex`, 10 native libs, WebP icons, and the
  Phase 2 test helper removed from the packaged APK.

License: Apache-2.0 for the project, with separate licences for the vendored
proot/talloc/libandroid-shmem binaries and Alpine packages.

What is *not* done yet: full real T1–T4 low-end hardware matrix beyond the
Redmi Note 8 Pro (emulator coverage API 26/28/29/30 and TB330FU are done);
physical power-meter battery measurement; a full on-device Android
SDK/Rust/JDK build (blocked by x86_64-only official SDK/NDK host tools);
private release signing. Editable layer, snapshots/self-heal, onboarding,
docs site and `0.12.0-phase12` release are done.

---

## 2. Product purpose and direction

### 2.1 Where it started

X5 started as a personal tool for using a restricted Android device as a
real local development environment. The original goal was to make the device
itself useful without root/ADB/Shizuku: a terminal and shell, a tiling
window manager, a browser, file managers, and access to real Linux tools.

### 2.2 Direction stated by the user (2026-12-28)

The user stated that X5:

- started as a personal tool;
- is now intended to be released **professionally** publicly;
- may be monetized at some point;
- should also look good in the owner's portfolio.

Exact licensing/monetization model, release channels, signing key, and
version/tagging scheme beyond the current `v0.x.y-phaseN` tags are **not yet
decided** — see Section 13 and Section 15.

### 2.3 Product positioning

The core positioning that has driven the implementation so far:

- **Partial OS / workspace inside one Android app.** One window, many tiles,
  keyboard with touchpad first, touch secondary.
- **Lightweight and offline-capable base.** The APK should work as a base
  system without downloading anything; heavier tools and agent harnesses
  are installed on demand.
- **Restricted-device friendly.** Standard Android permissions only; no
  root, ADB, or Shizuku; arm64-v8a only; minSdk 26; no AndroidX/third-party
  app dependencies at present.
- **Real device engineering.** Every phase has been verified on a real
  arm64 tablet with `adb`, screenshots, measurements, and fixes for bugs
  found during use, not only by compilation.

---

## 3. Design rules and what changed

### 3.1 Original locked rules (plan.md)

The plan originally locked these decisions:

| Area | Rule |
|---|---|
| Linux base | Own shell; no bundled Linux distro for the base shell |
| Terminal | Own native terminal view |
| Browser | Android WebView |
| GUI shell | In-app tiling over terminal/browser panes |
| Device control | Standard Android permissions only; no root, ADB, Shizuku |
| Min Android | Android 8.0 (API 26) |
| CPU target | ARM64 only (`arm64-v8a`) |
| Tech stack | Kotlin app + Rust native shell/tools |
| Dependencies | No AndroidX, no third-party app dependencies (as implemented) |
| AI harness | Terminal runs agent CLIs and scripts; X5 provides the environment |
| File manager | Built-in GUI pane + TUI tool |
| Local backup | Git-like lightweight store for file changes and task state |
| Device sync | Git-based |
| Customization | Small immutable base + editable layer (design to be proven in Phase 10) |
| Snapshots | Before code changes + manual; boot check + last snapshot recovery |

### 3.2 User revision (2026-12-28)

When asked whether the locked rules should stay strict, the user chose
**relax dependencies only**:

- **Stay strict:** own POSIX shell, arm64-v8a only, minSdk 26, standard
  permissions / no root / no ADB / no Shizuku, lightweight-first goal.
- **Relaxed:** AndroidX or small third-party libraries may be used in future
  phases **when they clearly improve reliability/UX and fit the size/RAM
  goals**. This is a permission for future justified use, not a mandate to
  add dependencies now; the current app remains dependency-free.

Other rules that remain active from `plan.md`:

- Lightweight first; use the device's own resources first.
- Keyboard + touchpad primary, touch secondary.
- Android app first; arm64 only.
- Feature order: full customization (Phase 10) and snapshots/self-heal
  (Phase 11) come after the full build through Phase 9.
- Phase 12 release details are explicitly deferred for a future decision.

---

## 4. Repository and architecture map

### 4.1 Top-level layout

| Path | What it contains |
|---|---|
| `app/` | Kotlin Android application (single Activity, custom views/panes, WebView, file manager, control server, runtime extraction) |
| `app/src/main/assets/` | `alpine-minirootfs-arm64.tgz` — Alpine 3.20.9 aarch64 minirootfs asset (3,949,657 B) |
| `rust/` | Rust workspace: shell, coreutils, file operations, file-manager TUI, backup/sync engine, agent manager/harnesses, proot launcher, test/prototype crates |
| `vendor/` | Termux proot arm64, proot loader, libtalloc, libandroid-shmem plus licence files and SHA-256 hashes |
| `scripts/` | Toolchain setup, native build, debug APK build, release APK build, device benchmark helper |
| `docs/` | Phase reports, research report, test matrix, command reference, screenshots, this report |
| `PROGRESS.md` | Live checklist/status and session log |
| `plan.md` | Execution plan, locked decisions, phase tasks/results, risks, open questions |
| `README.md` | Public overview, build/run instructions, usage, measurements, discoverability |
| `X5 logo.png` | Source logo artwork used to generate launcher/top-bar icons |

### 4.2 Kotlin app (`app/src/main/java/dev/x5/app/`)

| File | Role |
|---|---|
| `MainActivity.kt` | Single Activity: top bar/status and `ag`/`AG` agent status, workspaces, panes, launcher, shortcuts, layout save/restore, task-state dump/restore (including agent metadata/logs), backup status, startup task resume, command dispatch, browser/file-manager integration, dark chrome forcing |
| `Layout.kt` | Binary split-tree model and layout persistence data shapes |
| `PaneContainer.kt` | Custom `ViewGroup` that computes pane/divider rectangles directly from the split tree; handles drag resize and focus borders |
| `Panes.kt` | Pane interfaces/contracts (`TerminalPane`, `BrowserPane`, `FileManagerPane` implementations expose state/trim/lifecycle hooks) |
| `TerminalView.kt` | Custom terminal emulator view: UTF-8 decoding, ANSI/CSI/OSC parsing, bracketed paste, colon-form SGR, DCS/APC/PM/SOS skipping, screen grids, scrollback, alternate screen, colors, selection, keyboard/IME, drawing |
| `ShellProcess.kt` | Spawns/manages `libx5sh.so` process pairs, centralizes shared native app env (`X5_AGENT_BIN`, `X5_AGENT_HOME`, `X5_HARNESS_HOME`, harness/XDG paths) for shells/resume helper, and tracks per-pane command history files |
| `BrowserPane.kt` | WebView browser tile: toolbar, tabs (max 6, lazy), URL resolution/security, downloads, cookies, memory trimming, dark mode |
| `FileManagerPane.kt` | GUI file manager tile: bookmarks/tree, file list, keyboard/touch controls, prompts, storage permission badge |
| `FileOps.kt` | Kotlin bridge to `libx5fm.so --op ...` for list/mkdir/copy/move/rename/delete |
| `StorageAccess.kt` | Storage permission checks/requests, allowed paths, default root/download directory |
| `ControlServer.kt` | Loopback HTTP-ish control endpoint on 127.0.0.1 with per-process token so `x5 ...` shell builtin can control panes/workspaces |
| `LinuxRuntime.kt` | Extracts Alpine tarball once into app files, creates `linux-home`/`proot-tmp`/agent harness layout+wrappers, writes `resolv.conf`, manages ready/extracting markers |

### 4.3 Rust workspace (`rust/`)

| Crate | Output in APK | Purpose |
|---|---|---|
| `x5-shell` | `libx5sh.so` | Lexer, parser, expansion, execution, pipelines, redirections, built-ins, job control, PTY supervisor, `x5` control builtin |
| `x5-coreutils` | `libx5core.so` | Core commands (`ls`, `cat`, `cp`, `mv`, `rm`, `mkdir`, `touch`, `echo`, `grep`, `find`, `head`, `tail`, `wc`, `chmod`, `true`, `false`, `sleep`, `env`) |
| `x5-fs` | (library crate) | Shared pure-std file operations: sorted listing, unique-name copy/move, recursive delete, rename/mkdir, formatting/TSV helpers |
| `x5-fm` | `libx5fm.so` | Two-pane TUI file manager and CLI `--op` backend used by both GUI and TUI |
| `x5-backup` | `libx5backup.so` | Pure-`std` + `libc` backup/sync engine: CDC chunk store, SHA-256 objects, snapshot manifests, task state capture/restore, git sync via Alpine git |
| `x5-agent` | `libx5agent.so` | Pure-`std` + `libc` harness registry/installers/wrappers/preflight, detached task supervisor, metadata/logs, auto-resume, `/proc` RSS/CPU monitor and limits |
| `x5-linux` | `libx5linux.so` | Launches proot with Alpine rootfs, bind mounts, guest harness/XDG env, `--check`, `linux`/`alpine` behavior |
| `x5-tui-test` | **not packaged now** | Phase 2 TUI escape-code test helper; source kept for testing |
| `x5-proto` | **not packaged** | Phase 1 prototype shell; source kept as historical prototype |

`rust/Cargo.toml` uses release profile settings: `opt-level = "s"`, LTO,
`codegen-units = 1`, `panic = "abort"`, strip.

### 4.4 Build and tooling

| Item | Value / file |
|---|---|
| Language/build | Kotlin 2.1.20, Gradle 8.13, AGP 8.9.1, Java 17, Rust stable, Android NDK 27.2.12479018 |
| SDK | compileSdk 35, targetSdk 35, minSdk 26 |
| ABI | `arm64-v8a` only |
| App id | `dev.x5.app` |
| Version | `versionCode 9`, `versionName "0.8.0-phase8"` (published release `v0.8.0-phase8`) |
| Native build | `scripts/build-rust.sh` builds arm64 binaries and copies them and vendored libs into `app/src/main/jniLibs/arm64-v8a/` with `lib*.so` names |
| Debug APK | `scripts/build-apk.sh` → `app/build/outputs/apk/debug/app-debug.apk` |
| Release APK | `scripts/build-release.sh` → `app/build/outputs/apk/release/app-release.apk` (R8 minify + shrink resources, signed with `~/.android/debug.keystore` if present) |
| Benchmark helper | `scripts/device-bench.sh` |

Generated `jniLibs` and build outputs are not committed.

---

## 5. How X5 works today

### 5.1 Process architecture

- One Android app process runs `MainActivity`, the tiling custom views,
  terminal rendering, WebView panes, and file-manager UI.
- Each terminal pane starts a **supervisor + shell pair** from the same
  `libx5sh.so` binary:
  - supervisor creates a PTY, runs `x5sh --shell` on the slave, bridges
    stdin/stdout, and translates resize requests to `TIOCSWINSZ` +
    `SIGWINCH`;
  - shell interprets commands and forks/execs children.
- Hidden workspaces keep their layout but do not start their shells until
  first shown (lazy start), saving processes/RAM.
- Core commands are executed by invoking the sibling `libx5core.so` with the
  applet name as first argument (or `X5_CORE_BIN` override).
- The `x5 <command>` builtin talks to `ControlServer` on loopback using the
  per-process `X5_CTL_PORT` / `X5_CTL_TOKEN`, allowing shell scripts to
  manipulate the app UI.
- The Alpine runtime runs as proot processes spawned from terminal commands
  via `x5sh` dispatch to `libx5linux.so`.
- Detached agent tasks add a `libx5agent.so supervise <id>` supervisor plus
  child process group (one per running/queued task), independent of any
  terminal pane; app startup runs `x5agent resume all --quiet` to restart
  stale tasks.

### 5.2 Tiling layout and workspaces

- A workspace is a binary tree of either leaves (panes) or splits
  (orientation, ratio clamped 0.08–0.92, two children).
- `PaneContainer` computes rectangles for all leaves/divider hit areas
  directly rather than nesting view groups per split. Focus is shown with a
  blue border; dividers have a larger touch hit area than their visual gap.
- Operations: split left/right/up/down, spatial directional focus, 5%-step
  keyboard resize, divider drag, swap/move, close pane/workspace, multiple
  workspaces with top-bar chips, status line `ws N/M panes K focus ...`.
- Layout JSON is stored in `x5_state` SharedPreferences under `layout_v1`
  (active workspace, split tree/ratios, pane kinds, browser tabs/URLs,
  active tab, current file-manager path, focused leaf). Structural/navigation
  changes save immediately; Phase 6.1 switched saves from synchronous
  `commit()` to `apply()`.

### 5.3 Terminal and shell

- `TerminalView` implements:
  - UTF-8 incremental decoding; CSI/OSC/ESC parsing; cursor motion, erase,
    insert/delete, scroll regions, SGR 16/256/truecolor, save/restore cursor,
    DSR/DA replies, DEC modes `?1 ?7 ?25 ?1047 ?1049 ?1048`, REP;
  - main screen + alternate screen; 1000-line scrollback; tab stops; deferred
    wrap; block cursor; dark palette;
  - hardware key mapping, soft keyboard via `BaseInputConnection`, copy/paste
    shortcuts, long-press/drag word selection, scroll wheel/touch scroll;
  - redraw uses a reusable `CharArray` buffer (Phase 6.1) to avoid per-run
    allocations;
  - Phase 8 added bracketed paste (DECSET 2004), colon-form SGR colors and
    DCS/APC/PM/SOS string skipping for agent TUIs.
- `x5sh` supports quotes, escapes, variables, `$()`/backticks, simple
  arithmetic, globbing, pipelines, redirections (`<`, `>`, `>>`, `2>`,
  `2>&1`), lists (`&&`, `||`, `;`, `&`), `if`/`elif`/`else`, `while`/`until`,
  `for`, `{ }`, `( )`, functions not included, no `case`, no heredocs,
  `set -e`, background jobs and job control (`jobs/fg/bg/wait`, Ctrl+C/Ctrl+Z).
- Line editing is PTY canonical mode; no readline/arrow-key history yet.
  `x5sh` appends each interactive command to the per-pane history file from
  `X5_HISTORY_FILE` (`files/history/term-*`). Phase 7 captures and seeds
  these files on task-state restore so restored panes and future
  line-editing/agent resume retain shell history. `x5 backup ...`/`x5 sync
  ...` forward to `libx5backup.so`.

### 5.4 Browser pane

- Platform `WebView` embedded in a tile with:
  - toolbar Back/Forward/Reload-Stop, URL/search bar, 2dp progress bar,
    transient status line;
  - tab strip with lazy WebViews, `MAX_TABS = 6`, hidden-tab pause, and
    `onTrimMemory` handling: clear hidden caches at `RUNNING_LOW`, destroy
    hidden WebViews (keeping URLs for lazy reload) at `RUNNING_CRITICAL` or
    `>= MODERATE`;
  - URL resolution for `http(s)`, `about:`, `data:`, `content:`,
    localhost/IPv4, DuckDuckGo search fallback, and X5/device file paths;
  - `file://` and local path access strictly confined by canonical path
    checks to `filesDir` (X5 storage) plus granted shared storage; attempts
    like `file:///etc/hosts` are blocked;
  - HTTP/HTTPS downloads (up to 5 manual redirects, cookies, user agent) and
    `data:` decoding into `files/Downloads/` or device `Download/` with
    atomic `.part` rename, `Content-Disposition` filename parsing and
    `MimeTypeMap` fallback;
  - `CookieManager` first/third-party cookies flushed on hide/pause/destroy
    and persisted;
  - forced dark mode: algorithmic darkening (API 33+), `FORCE_DARK_ON`
    (API 29–32), dark `color-scheme` meta, dark home page and explicit dark
    input styling.

### 5.5 File managers and storage

- Shared `x5-fs` semantics drive both managers:
  - sorted listing (dirs first, case-insensitive), unique destination names
    (`name-1.ext`), copy-into-self guard, symlink handling, recursive delete,
    rename/mkdir.
- TUI (`x5fm`/`fm`): raw mode/alternate screen, two panes, keyboard
  navigation, copy/move/mkdir/rename/delete with confirmation, hidden toggle,
  open in browser, `q` quit; `--op` CLI is the bridge used by Kotlin.
- GUI (`FileManagerPane`): toolbar (parent/Storage/Download/Documents/X5
  Home/new folder/refresh/hidden), bookmark+child-directory column, list
  view with type/size/mtime, inline prompts, touch action row, keyboard-first
  bindings (`j/k/h/l`, `c/y`, `x/m`, `p/v`, `r`, `n`, `d`, `.`, `F5`,
  `1..4`, `b`, `t`).
- Device storage permissions: `MANAGE_EXTERNAL_STORAGE` requested via the
  standard All Files Access Settings intent on Android 11+; legacy
  `READ/WRITE_EXTERNAL_STORAGE` on API 26–29/32; `MediaStore.Downloads`
  fallback for downloads on API 29+; `filesDir` fallback. `[Grant Storage]`
  badge appears when access is missing and opens the system page. No root,
  ADB, or Shizuku.
- Browser can open `file://` paths from X5 storage and granted shared
  storage; GUI/TUI can open a selected file in a browser or open a terminal
  at a directory. WebView cannot render PDF from `file://`; text/XML/HTML/
  images work.

### 5.6 Alpine tools runtime

- Asset: Alpine 3.20.9 minirootfs aarch64 (3,949,657 B compressed). It is
  extracted once by `LinuxRuntime` into `files/alpine` with symlink/hardlink
  and mode restoration and path traversal guards; extraction starts in the
  background from `MainActivity`.
- User home for the guest is `files/linux-home` (`/root` inside guest), so
  rootfs extraction/replacement does not wipe user config. Guest `/tmp` is
  `files/alpine/tmp`; proot temp dir is `files/proot-tmp`.
- Vendored Termux proot 5.1.107.106 + loader + `libtalloc` +
  `libandroid-shmem`, shipped as `lib*.so` jniLibs with licence files.
- `rust/x5-linux` launches proot with `-0 -l -r files/alpine -w <guest-cwd>`,
  binds `/dev /proc /sys`, `X5_HOME` at its host path, `linux-home:/root`,
  `X5_STORAGE` and `/sdcard`, sets `LD_LIBRARY_PATH` to `nativeLibraryDir`,
  `PROOT_TMP_DIR`, `PROOT_LOADER`, `PROOT_L2S_DIR=rootfs/.l2s`.
- Android 10+ W^X fix: proot and loader live in `nativeLibraryDir`; proot's
  `libtalloc.so.2` NEEDED entry is normalised to `libtalloc.so`; guest ELFs
  are mapped by the static loader rather than `execve`'d from app data.
- SELinux hardlink fix: link2symlink (`-l`) with `.l2s`.
- `x5sh` dispatches common Linux tools (`git`, `nano`, `vi`, `vim`,
  `python3`, `pip`, `node`, `npm`, `apk`, `ssh`, `curl`, `wget`, `tar`,
  `gzip`, `zip`, `unzip`, `make`, `gcc`, ...) and forwards unknown commands
  to `libx5linux.so`; `linux`/`alpine` open an Alpine shell; `linux -c ...`
  runs scripts; `--check` validates the rootfs.
- Tools are installed on demand with `apk add --no-cache ...`; current
  on-device verification used `git 2.45.4`, `nano 8.0`, `Python 3.12.13`.
- OpenCode `1.19.6` standalone musl binary was installed on demand via a
  temporary node/npm bootstrap in Phase 6, then node/npm/duplicate/cache
  files were removed. Since Phase 8, `x5agent harness install opencode`
  downloads the pinned standalone archive directly under
  `linux-home/.x5/harnesses`. OpenCode is optional and not in the APK; it is
  large (~209 MiB binary, ~0.6–1.9 GB RAM while running). Freebuff failed
  under Alpine gcompat in Phase 6 and is supported in Phase 8 via a private
  glibc `2.44` loader under its harness directory (`0.2.39`, ~134 MB).

### 5.7 Dark mode, theming, and device compatibility

- Phase 6.1 fix was driven by a report that another Android device showed a
  white interface with barely visible text. The root issue was allowing
  platform-default widget/theme rendering to leak through on devices/ROMs.
- Current implementation:
  - `values/colors.xml` defines explicit dark palette (`#0B0F14` background,
    `#161B22` panel, `#E6EDF3` text, `#8B949E` muted, `#58A6FF` accent,
    `#264F78` selection, etc.).
  - `values/styles.xml` uses dark platform theme and explicitly sets
    window/background/status/navigation colors, text/control/selection
    colors, `windowLightStatusBar=false`, etc.
  - API-qualified resources: `values-v27/styles.xml` disables light
    navigation bar; `values-v29/styles.xml` sets `forceDarkAllowed=false` so
    OEM force-dark cannot invert explicit colors, and disables status/nav
    bar contrast enforcement.
  - `MainActivity.attachBaseContext()` forces `UI_MODE_NIGHT_YES` in the
    configuration and (API 31+) calls
    `UiModeManager.setApplicationNightMode(MODE_NIGHT_YES)`.
  - `forceDarkChrome()` sets window/decor dark, clears light system-bar
    appearance flags (API 30+ `WindowInsetsController`, legacy flags below),
    and disables contrast enforcement on API 29+.
  - Explicit dark selection/highlight colors on launcher, URL bar and
    file-manager inputs.
  - WebView dark configuration as described in Section 5.4.

### 5.8 Security and permission model

- Permissions declared: `INTERNET` (WebView + loopback control server),
  `READ_EXTERNAL_STORAGE` (maxSdk 32), `WRITE_EXTERNAL_STORAGE` (maxSdk 29),
  `MANAGE_EXTERNAL_STORAGE`.
- `ControlServer` binds loopback and requires a random per-process token.
- Local browser `file://` access is canonicalized and restricted.
- Downloads are streamed to disk atomically.
- Backup restore pre-validates every manifest entry before writing: refuses
  `/` selection, relative/parent paths, Linux rootfs targets (including via
  symlinked ancestors) and entries outside the current selected paths plus
  `x5-state`; restore writes files via temporary rename. Rootfs and the
  backup store are excluded from snapshots by default. Git credentials are
  never bundled; sync uses the user's Alpine git config/remote URL.
- No root, ADB, Shizuku, or privileged daemon. Guest fake uid 0 exists only
  inside proot's namespace; the Android app remains an ordinary
  `untrusted_app`.
- `allowBackup=false`; app storage is private sandbox; shared storage is
  only used with the standard user-granted all-files access.

### 5.9 Local backup and git device sync (Phase 7)

- Rust crate `rust/x5-backup/` (`libx5backup.so`, 472,976 B) uses only
  `std` + `libc` (no new app dependency). Store default is
  `$X5_HOME/x5-backup` with `X5_BACKUP_DIR` override for separate
  profiles/tests:
  - `objects/<prefix>/<sha256>`: immutable content-addressed chunks from
    Gear content-defined chunking (16–256 KiB chunks, 64-byte window);
  - `snapshots/<id>.manifest`: snapshot id/time/label, `state` flag,
    logical size, entries (files/dirs/symlinks with mode, mtime, path,
    chunk hashes);
  - `config`: newline-separated selected absolute paths;
  - `local/status`, `refs/latest`, `remote`, `local/device`;
  - `.git` repo; `local/` and `refs/` are ignored so sync never clobbers
    per-device state.
- Snapshot ids combine 13-digit millisecond timestamps with device/hash
  suffixes, so lexical sorting is chronological across devices and
  `restore latest` picks the newest sorted snapshot (falling back to
  `refs/latest`). Unchanged chunks are reused, so small edits add only
  changed chunks; host test on a 2.00 MiB file edit added 3 chunks /
  256.0 KiB; device test 187.4 KiB → 628 B new chunks.
- Snapshot content: selected files/folders plus `x5-state` — `layout.json`
  (workspaces, split tree/ratios, focus, pane kinds, browser tabs/URLs,
  file-manager paths), `terminal-state.json` (per-pane cwd/history),
  `meta.txt`, agent session metadata. Rootfs and the backup store are
  excluded by default. Restore finalizes files/status before asking the app
  to restore task state (`state-restore`) because that recreates panes and
  may terminate the launching shell.
- Git sync: the store itself is a git repo. `backup sync` commits locally
  first, then uses Alpine `git` via `X5_LINUX_BIN` to fetch/merge/push
  `HEAD:<branch>` to a user-configured remote (local/LAN bare repo path or
  GitHub/self-hosted URL). Immutable object names + unique snapshot ids
  merge concurrent snapshots cleanly; `config` conflicts resolve by union;
  other merge conflicts abort and report files. Offline/fetch/push failures
  return non-zero, record `last_sync=error: ...` in `local/status` while
  keeping local commits, and recover on the next successful sync. Local
  `/sdcard` bare remotes under proot require global git `safe.directory`,
  which sync configures automatically for store/remote paths.
- UI/shell: `x5sh` dispatches `backup`, `sync`, `x5backup`, and forwards
  `x5 backup`/`x5 sync`; app control commands `state-dump`, `state-restore`,
  `backup`, `backup-refresh`; top bar compact `bk N snap ... sync ...`
  summary and `BK` detailed status notice. `X5_HISTORY_FILE` per-pane
  history files are captured/restored with terminal state.

### 5.10 AI harness registry and agent task manager (Phase 8)

- Rust crate `rust/x5-agent/` (`libx5agent.so`, 459,328 B raw / 240,036 B
  deflated) uses `std` + `libc` and adds no bundled harness binary or
  credentials. Files: `main.rs` (CLI, detached supervisor, `/proc` monitor
  loop, resume, flock), `harness.rs` (registry, wrappers, preflight, pinned
  installers, RAM-based defaults), `task.rs` (line-oriented JSON metadata
  and log helpers), `monitor.rs` (process-tree RSS/CPU sampling, signals,
  nice, wait status, RAM detection).
- **Harness registry**: built-in `opencode`, `freebuff`, `luna` (adapter
  stub) plus any `.x5/harnesses/<id>/harness.json` manifest. Harness files
  live under `linux-home/.x5/harnesses/<id>` and wrappers under
  `linux-home/.x5/bin`; configs stay in `linux-home/.config/<name>`.
  Commands: `harness list|info|env|preflight|install|update|uninstall`
  (`--force`, `--purge`). Pins: OpenCode `1.19.6` musl SHA-256
  `45407388777dfc1894591c9727c169f202ad92c75757038950630a0fbb12ca97`
  (with `2.6.7` `5395ecbc685f6ead39d783c8fbb9cbdd0fbbd09b6435283e1ca7cb15f96074cc`
  also recorded); Freebuff `0.2.39`
  `812dd8bf7d75dedea5b663e60addc8a816320be9da085e106e0a27228a8bf61c`;
  private glibc `2.44` apk
  `fb4186dc80c50f3e721aff402e1e50fb190d86f21c7a500634142ada7f612f60`.
  Overrides `X5_OPENCODE_SHA256`/`X5_FREEBUFF_SHA256` exist for other
  versions. Freebuff extracts only its glibc loader/libc/libm/libdl/
  libpthread into `.x5/harnesses/freebuff/glibc` and runs through that
  loader, avoiding Alpine `gcompat`. OpenCode wrapper prefers the harness
  copy, then legacy `/root/.local/bin/opencode` and `/usr/local/bin/opencode`
  (keeping Phase 6 rootfs installs working).
- **Guest/agent environment**: `PATH` starts with
  `/root/.x5/bin:/root/.local/bin`; guest and app/native env export
  `X5_AGENT_HOME`, `X5_HARNESS_HOME`, `X5_HARNESS`, `XDG_CONFIG_HOME`,
  `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, plus per-harness
  config vars (`OPENCODE_CONFIG_DIR`, `FREEBUFF_CONFIG_DIR`,
  `LUNA_CONFIG_DIR`). `LinuxRuntime` creates the layout and managed
  wrappers; user-edited wrappers are preserved.
- **Task lifecycle**: `x5agent run` checks max concurrent tasks
  (`X5_AGENT_MAX` or RAM-based 2/3/4), writes JSON metadata under
  `linux-home/.x5/agents/<id>.json`, and spawns a detached supervisor
  (`setsid`, per-task `flock`) plus its child process group at nice +10.
  stdout/stderr go to `.x5/agents/logs/<id>.log`. Metadata includes id,
  harness/title/cwd, argv and `resume_argv`, log path, limits, RSS/peak/CPU,
  `limit_state`, `killed_by_limit`, `resumes`, `auto_resume`, pids, exit
  code, session/note. CLI: `run`, `list [--json]`, `status [id]`,
  `log <id> [lines] [--follow]`, `stop`/`kill`, `resume <id>`,
  `resume all`, `resume-argv`, `remove`; `x5sh` exposes `x5agent`, `agent`,
  `x5 agent` (default `status`), `x5 agents`.
- **Resume**: `MainActivity` calls `x5agent resume all --quiet` on startup.
  Stale `running`/`queued` tasks with `auto_resume=true` restart from saved
  `resume_argv`/argv with `resumes` incremented and a new attempt log; limit-
  killed tasks are skipped. `--no-resume` opts out; `--session ID` stores
  harness session metadata. Supervisors monitor child liveness through
  `/proc`, treating SELinux `EACCES`/`EPERM` as alive rather than dead.
- **Resource limits**: defaults derive from total RAM — RSS soft/hard
  200/256 MB (0–2048 MB), 320/384 MB (2049–3072), 400/512 MB (3073–4096),
  768/1024 MB (4097–6144), 1536/2304 MB (above 6144); max concurrent
  2/3/4. Overrides `--soft MB --hard MB` or `X5_AGENT_SOFT_MB`/
  `X5_AGENT_HARD_MB`. The supervisor samples `/proc/<pid>/stat` and
  `/proc/<pid>/status` once per second across the process tree: soft RSS →
  `limit_state=soft` + nice +19 (warn once); hard RSS → `limit_state=hard`,
  SIGSTOP the tree, log grace period (`X5_AGENT_GRACE_SEC`, default 5 s),
  then SIGKILL and mark `killed`/`killed_by_limit=true`; CPU >90% for 30 s →
  nice +19 (`cpu_niced=true`). No `RLIMIT_AS` is applied for V8/Bun.
- **App state/backup integration**: top bar polls `x5agent status` and shows
  `ag none` / `ag N run XM` / `ag N stale` / `ag 0/N`; `AG` shows up to three
  task summaries with RSS/peak/limit and log hint for 3 s (sticky notice
  timer). `state-dump` copies agent JSON metadata and capped 512 KiB log
  tails into `x5-state/agents`; `state-restore` copies them back.
- **Terminal support**: `TerminalView` adds bracketed paste (DECSET 2004),
  colon-form SGR colors (`38:2::r:g:b`, `38:5:n`) and DCS/APC/PM/SOS string
  skipping so agent TUIs render/accept input correctly.

### 5.11 Editable layer and base lock (Phase 10)

- **Base**: compiled APK (dex/resources/Alpine asset) + 10 native `.so`
  libraries installed read-only by Android. `Layer.kt` writes a SHA-256
  manifest (`files/x5-base.lock.json`) of the APK and native libs (11
  entries), refreshes it read-only on app version changes, and verifies it
  with `x5 layer verify`/`base`; `X5_BASE_LOCKED=1` is exported.
- **Layer**: `files/linux-home/.x5/layer` (guest `/root/.x5/layer`,
  `$X5_LAYER_DIR`) seeded with valid defaults and user files preserved.
  Files: `theme.json` (12 palette colors), `terminal.json` (font size,
  scrollback, 16-color ANSI palette), `layout.json` + `layouts/*.json`
  (live tiling layout and presets, migrated from pre-Phase-10 prefs),
  `browser.json` (search template, home, UA), `files.json` (hidden,
  start path), `shell/rc.sh` (env/aliases, auto-reloaded), optional
  `shell/guest-rc.sh` (`ENV` for Alpine sh), and `bin/` (POSIX scripts or
  ELF tools first on native and guest PATH, overriding built-ins/tools).
- **Live reload**: `x5 layer reload` (and top-bar `LY`) reloads JSON
  configs, applies a changed `layout.json`, reports errors without
  crashing, bumps revision, and refreshes theme/chrome/panes; `Theme` and
  `LayerConfig` drive `TerminalView` metrics/colors/scrollback,
  `MainActivity` chrome/chips/launcher, `BrowserPane` and
  `FileManagerPane`; `Pane.applyLayerConfig()` propagates. `x5 layout
  list|save [NAME]|load NAME|reload` manages presets/live layout.
- **Shell/tools**: `x5sh` adds `alias`/`unalias` with expansion and a
  `layer` builtin forwarding status/reload/base/verify/list/edit over the
  control channel, confines `layer edit` paths, sources `shell/rc.sh`
  at start and auto-reloads on mtime/size change before prompts, and
  resolves layer `bin/` before applet/x5fm/backup/agent/linux dispatch.
  `x5-linux` exports `X5_LAYER_DIR`/`X5_BASE_LOCKED`, prepends
  `/root/.x5/layer/bin` to guest PATH and uses `shell/guest-rc.sh` as
  interactive `ENV`.
- **Verification**: `scripts/test-layer.sh` host integration tests
  (defaults JSON, rc/aliases/bin override, alias builtin, path guard,
  interactive auto-reload) wired into `scripts/verify-release.sh --tests`;
  TB330FU release verified live theme, alias, layout changes from inside
  X5 with same PID, base verify/escape rejection, and restart persistence
  (`docs/phase10-report.md`, `phase10-*.png`). Optional on-device
  full-source rebuild flow remains deferred.

---

## 6. Why things were built this way

This section explains the engineering rationale behind the major choices.

### 6.1 Native Rust shell/core + proot Alpine for third-party tools

Phase 1 measured three options on real arm64 hardware:

| Option | Footprint / speed | Conclusion |
|---|---|---|
| Static bundled ARM64 Linux binary (busybox) | tiny/fast, but no practical path to dynamic Python/Node/agent CLIs without per-tool work | Kept as fallback only |
| proot + Alpine minirootfs | ~3.95 MB compressed base + proot libs, runs full `apk`/git/Python/Node ecosystem | Chosen for third-party tools |
| Native bionic Rust binaries | smallest/fast for own code, but every third-party tool would need an Android port | Chosen for X5's own shell/core/tools |

Why this split: X5's own layer needs to be small, fast, and fully
controlled, while third-party developer tools need the full Linux package
ecosystem. Porting git/Python/Node/wget/openssl/etc. natively would be
massive and brittle. Running proot with a small offline Alpine minirootfs
gets real Linux tools without root and without bloating the APK with all
packages up front. The cost is the 3.95 MB rootfs asset (now ~78% of the
APK) and W^X/SELinux engineering to make proot work under modern Android.

### 6.2 Own terminal view instead of an emulator library

- Keeps the app dependency-free and small; avoids AndroidX/third-party
  terminal libraries.
- Gives full control over character grid drawing, ANSI/VT support, keyboard
  and IME paths, selection/copy/paste, and pane resizing integration.
- Tradeoff: X5 must implement and maintain terminal emulation itself;
  escape-sequence gaps remain a Phase 9 task.

### 6.3 Single Activity with custom binary split-tree container

- A custom `PaneContainer` calculates exact pane/divider rectangles from a
  binary tree, instead of adding heavy nested view hierarchies/fragments.
- Fits the i3-like keyboard-first model: directional focus/resize/move,
  workspaces, persisted split tree/ratios.
- Multiple workspaces live in one Activity; hidden workspaces avoid spawning
  shells until shown, controlling process/memory use.
- Tradeoff: custom measuring/touch/drag/input code must be maintained and
  tested; custom code is small and predictable compared to a full tiling
  framework dependency.

### 6.4 Platform WebView browser pane

- Android already ships WebView; using it avoids bundling a browser engine
  and keeps APK small.
- Each browser tab is lazy; max 6 tabs; hidden tabs paused; memory-pressure
  callbacks destroy hidden WebViews while retaining URLs for lazy reload.
- Local file access uses canonical path checks to prevent arbitrary
  `file://` reads, while allowing X5 storage and user-granted shared
  storage.
- Tradeoff: WebView memory dominates RAM (~102 MB PSS with 2 live WebViews
  in Phase 4), old Android 8 devices may have old WebView, and PDF from
  `file://` is unsupported. Those are recorded as open issues for Phase 9
  and beyond.

### 6.5 Two file managers over one Rust file operations layer

- `rust/x5-fs` is pure `std` with crystallized semantics (unique names,
  copy-into-self guard, recursive delete, sorted listing).
- The TUI (`x5fm`) is useful in terminal-only workflows; the GUI pane fits
  keyboard/touch workflows in the tiling layout.
- Kotlin GUI calls `libx5fm.so --op ...` instead of reimplementing file
  operations, guaranteeing identical behavior in both managers.
- Direct device storage uses Android's standard all-files access flow
  because that is the only non-root way to provide real file management
  beyond app sandbox/SAF; legacy permissions cover older APIs.

### 6.6 Separate Linux tools runtime and persistence layout

- Keeping Alpine assets and tools out of the APK keeps the base lightweight
  and installable offline.
- Keeping guest `/root` in `files/linux-home` separates user config from the
  extracted rootfs so rootfs updates/re-extraction don't delete user data.
- proot-specific fixes (nativeLibraryDir loader, link2symlink, canonical
  cwd mapping, pgrp setup) were all consequences of Android 10+ W^X, SELinux
  hardlink rules, `/data/user/0` vs `/data/data` path aliases, and
  interactive job-control races — discovered by real-device failures, then
  fixed and re-verified.

### 6.7 Harness policy and choices made in Phase 8

- OpenCode is kept optional because it is large on storage/RAM (~209 MiB
  binary, ~0.6–0.7 GB measured TUI RSS after a reply, up to ~1.9 GB seen in
  Phase 6) and not needed for the base system. Bundling it would contradict
  the lightweight goal.
- Node/npm were only a temporary installation bootstrap for the standalone
  OpenCode binary; removing them saved ~100+ MB caches and extra packages.
  Phase 8's installer downloads the pinned standalone musl archive directly
  and verifies SHA-256, so no node/npm or rootfs package changes are needed.
- Freebuff was removed in Phase 6 because its 137 MB glibc/Bun binary failed
  under Alpine gcompat. Phase 8 solves compatibility without altering the
  rootfs or using gcompat: the installer extracts a private glibc `2.44`
  loader + libraries under the Freebuff harness directory and the wrapper
  runs the official binary explicitly through that loader with
  `--library-path`. This keeps Freebuff optional and isolated.
- Luna: rather than guessing a future interface, `luna` is a built-in
  adapter entry with config `/root/.config/luna` that accepts either a
  binary at `.x5/harnesses/luna/bin/luna` or a `harness.json` manifest, plus
  generic custom-manifest discovery. Installing `luna` downloads nothing.
- Task execution is a separate detached supervisor per task rather than
  shell background jobs, so tasks survive app/terminal restarts and can be
  resumed. Metadata is line-oriented JSON and logs are plain files so the
  backup engine and CLI can inspect/copy them without a database.
- Limits use `/proc` sampling + signals/setpriority rather than cgroups
  (unavailable to ordinary Android apps) or `RLIMIT_AS` (breaks V8/Bun
  virtual-memory reservations). Tradeoff: once-per-second RSS sampling can
  miss short spikes, and hard-limit kill deliberately provides a 5 s
  SIGSTOP grace so work can be inspected before SIGKILL.
- The top-bar `ag`/`AG` summary + CLI was chosen over a full task-manager UI
  to stay lightweight; `AG` gives an immediate status and log command hint.

### 6.8 Release optimization and forced dark mode choices

Phase 6.1 was driven by two user asks: make the app lightweight/optimized
for storage/performance, and fix white/barely-visible UI by forcing dark
mode; then publish a release.

Optimization choices and rationale:

- **R8 minify + resource shrinking** for release: cut `classes.dex` from
  ~2.37 MB raw to 156,784 B raw (~93% smaller) with no runtime downsides
  observed in release verification. Debug build stays unminified for
  easier debugging.
- **WebP icons**: lossy quality 95 conversion shrank 16 icons from 90,913 B
  to 28,744 B while keeping the X5 logo artwork intact; generated resources
  use framework WebP support present since API 14 (minSdk 26 is safe).
- **Drop `libx5tuitest.so`**: it was only a Phase 2 test helper; source
  stays in repo but no longer gets built/packaged (~152 KB compressed
  saved).
- **Reusable `CharArray` in `TerminalView.onDraw`**: removes per-text-run
  `StringBuilder` allocation in a hot draw path.
- **`SharedPreferences.apply()` instead of `commit()`**: avoids blocking UI
  on layout saves; acceptable because writes are in-memory-first and
  serialized by Android.
- **Local debug-key signing for release now**: there is no private release
  key yet and the user deferred release signing/distribution decisions;
  `build.gradle.kts` uses `~/.android/debug.keystore` if present so the
  GitHub APK is directly installable. This is explicitly documented as
  temporary for sideloading, not for store distribution.
- **Forced dark mode**: explicit colors + night-mode override + WebView dark
  mode + rejecting OEM force-dark inversion is the most reliable way to
  guarantee contrast across ROMs/devices without trusting platform theming.
  The fix was tested by turning Android system night mode off on the
  tablet; the reported second device was not available to test directly.

### 6.9 Backup store and sync choices

- **Rust + pure `std`/`libc`** kept the APK dependency-free and reused the
  existing native build pipeline (`libx5backup.so`) rather than adding an
  Android library or a new runtime.
- **Content-defined chunking (Gear, 16–256 KiB)** instead of full-copy
  snapshots or fixed blocks: edits shift chunk boundaries only locally, so
  large-file edits add only a few changed chunks; chunk files are named by
  SHA-256 so identical chunks deduplicate across files and snapshots.
  Chunk-level immutability also means concurrent devices never overwrite
  each other's objects.
- **Git for sync, not as the object format**: the backup store itself is a
  small git repo whose files are immutable chunks/manifests plus a tiny
  `config`; git handles transport, history, pull/merge/push and works with
  any user-chosen remote (bare local/LAN path, GitHub/private, self-hosted)
  using Alpine git already present in Phase 6. Ignoring `local/` and `refs/`
  prevents merge conflicts on per-device status/refs; unique snapshot ids
  avoid manifest filename collisions; only `config` can diverge, resolved
  by path union. This gives conflict-free normal sync without inventing a
  custom network protocol or bundling credentials.
- **Task state via the existing control channel**: the app already owns
  layout JSON and pane objects, so backup commands call `ControlServer`
  (`state-dump` before snapshot, `state-restore` after restore) rather than
  reimplementing layout semantics in Rust. Restore orders file/status
  finalization before `state-restore` because restoring panes can replace
  the shell process that invoked it.
- **Safety first on restore**: manifests are validated against selected
  roots and rootfs before any write; restore uses temp files + rename and
  supports `--no-state`. Rootfs is excluded by default to keep backups small
  and avoid restoring Linux userland files accidentally.
- **History as state, not shell editing yet**: x5sh has no readline line
  editor, so per-pane history files are appended and seeded on restore for
  task continuity/agents, without pretending arrow-key recall exists.

---

## 7. How the work was done and verified

### 7.1 Working method used across phases

The project's recorded workflow (visible in all phase reports and git
history) is:

1. **Read the plan and current code first.** Check `plan.md`, `PROGRESS.md`,
   existing reports, and current working tree/device state before changing
   anything. In this pass: verified commit `8f6d319` was clean, inspected
   UI/theme code, build scripts, resources, APK contents, and device state.
2. **Make focused code changes** matching existing structure/style (Kotlin
   without AndroidX/third-party deps; Rust crates per responsibility).
3. **Build natively and package the APK**, typically a clean build to avoid
   stale incremental packaging bytes (a Phase 2 bug). Tools: `. scripts/env.sh`
   + `./scripts/build-apk.sh` or `./scripts/build-release.sh`.
4. **Install on the real device (Lenovo TB330FU, Android 14, arm64-v8a).**
   `adb install -r ...`; launch with `am start -W`.
5. **Drive the app via ADB/shell/UI** (`adb shell input` text/keyevents/
   keycombination/taps, `x5 ...` shell commands, `am force-stop`,
   `am send-trim-memory`, `cmd uimode night`, screenshots) and verify real
   behavior against exit criteria.
6. **Fix bugs found on device**, rebuild, reinstall, re-verify.
7. **Measure**: cold start (3 runs after force-stop, `am start -W`), memory
   (`dumpsys meminfo`, `smaps_rollup`), APK/native sizes, guest storage/RAM/
   startup times.
8. **Capture screenshots** into `docs/screenshots/phaseN-*.png`.
9. **Document**: write/update phase report, `README.md`, `PROGRESS.md`,
   `plan.md`; record decisions, open items, exact commands/numbers.
10. **Commit, push, and (when requested) publish GitHub release with tag and
    APK asset.**

### 7.2 How the Phase 6.1 pass specifically worked

Direct work in this pass:

- **Audited state:** confirmed clean tree at `8f6d319`, existing Phase 6
  release docs, available `gh` CLI login, device `HA21NC63`, current APK/
  resource/native sizes, storage state on device, and Android night mode.
- **Dark-mode investigation & implementation:** found theme relied on
  `Theme.Material.NoActionBar` basics; added explicit dark palette and
  platform attributes, API-qualified v27/v29 styles, forced night mode in
  `MainActivity`, dark system-bar handling, dark input selection colors,
  WebView dark mode, and `<meta name="color-scheme" content="dark">`.
- **Optimization implementation:** removed `x5-tui-test` from build/package
  and env; converted icons to WebP; added release build type with R8 +
  resource shrinking + ProGuard rules + local signing config and
  `scripts/build-release.sh`; replaced terminal draw `StringBuilder` with
  reusable `CharArray`; switched layout saves to `apply()`.
- **Verification:** built debug and release; installed on TB330FU; set
  `adb shell cmd uimode night no` to simulate a light-mode device and
  confirmed terminal/browser/file-manager panes stayed dark and readable;
  verified split browser (`example.com`), GUI file manager, layout
  persistence, and release tools (`git 2.45.4`, `Python 3.12.13`).
- **Measurements:** release benchmark (terminal-only cold start median
  347 ms; 3-pane restored layout median 704 ms; terminal prompt PSS
  ~27.1 MB total), APK content breakdown (5,011,697 B; classes.dex 156,784
  B; resources 28,744 B; 8 native libs; 3.95 MB Alpine asset).
- **Cleanup and docs:** cleaned guest apk/tmp/cache; wrote
  `docs/phase6-1-report.md`, updated `README.md`, `PROGRESS.md`, `plan.md`;
  captured screenshots.
- **Commit/push/release:** commit `3b79a47`, pushed `origin/main`, pushed
  tag `v0.6.1-phase6`, created GitHub release with
  `x5-v0.6.1-phase6-arm64.apk` (size 5,011,697 B; digest
  `sha256:37a32e30aee6ba43988076d26c03eaa02d64dac93a5743951022fd59f8176a68`).
- **Restored device state:** turned Android night mode back on after tests.

### 7.3 How the Phase 7 pass specifically worked

Starting from the clean `project-report.md` baseline commit `c6a767c`:

- **Implementation:** added `rust/x5-backup/` (`main.rs`, `chunk.rs`,
  `sha256.rs`, `control.rs`) with snapshot/restore/status/sync commands and
  safety validation; wired `scripts/build-rust.sh` to package
  `libx5backup.so`; added `x5sh` dispatch (`backup`, `sync`, `x5backup`,
  `x5 backup`, `x5 sync`) and per-pane `X5_HISTORY_FILE` history append;
  added app control commands (`state-dump`, `state-restore`, `backup`,
  `backup-refresh`), `x5-state`/history capture+restore and top-bar `BK`
  status in `MainActivity.kt`/`ShellProcess.kt`/`Panes.kt`.
- **Host verification:** built host `x5backup`; `/tmp/opencode/test_backup.sh`
  with a fake control channel and two stores/bare remote verified 2 MiB
  delta savings (256 KiB new chunks), state dump/restore, two-device sync
  merge, config union, unsafe path/root/outside-selection refusals, offline
  sync error/commit retention and recovery; `cargo test --workspace` passes.
- **Device verification & fixes:** built debug and release APKs, installed
  release `0.7.0-phase7` on TB330FU, and ran snapshot/list/status, file
  restore, task-state restore (2 panes + workspace 2 → 1 workspace / 1 pane,
  `state=yes`), and two-store git sync through a bare remote on `/sdcard`
  with Alpine git. Fixed discovered bugs: proot `/sdcard` dubious ownership
  (auto global `safe.directory`), SIGPIPE exit 141 in `list | head`, latest
  snapshot selection after pulls, state-restore ordering killing the
  restore shell, and missing persistent per-pane history.
- **Measurements & docs:** release APK 5,267,243 B (SHA-256
  `714696a3b7572e9220441080965514951d0704c76ef50e2296793ab3079e36f5`,
  +255,546 B mostly `libx5backup.so`), cold start 425/404/406 ms (median
  406 ms), PSS 27,432 kB at terminal prompt; captured 4 phase7 screenshots;
  wrote `docs/phase7-report.md` and updated `README.md`, `PROGRESS.md`,
  `plan.md`, `docs/project-report.md`, `docs/test-matrix.md`,
  `docs/commands-minimal.md`.
- **Release status:** committed and pushed to `origin/main`; GitHub release
  `v0.7.0-phase7` published with asset `x5-v0.7.0-phase7-arm64.apk`.

### 7.4 How the Phase 8 pass specifically worked

Starting after release `v0.7.0-phase7`:

- **Implementation:** added `rust/x5-agent/` with harness registry and
  pinned installers (OpenCode musl, Freebuff official glibc/Bun + private
  glibc loader, Luna stub/custom manifests), managed wrappers, guest env,
  detached task supervisors, `/proc` RSS/CPU monitor, RAM-based limits,
  nice/SIGSTOP/SIGKILL enforcement, JSON metadata/logs, resume and per-task
  flock. Wired `scripts/build-rust.sh`, `x5sh` dispatch, `x5-linux` guest
  env, `ShellProcess.applyNativeEnv`, `LinuxRuntime` layout/wrappers,
  `MainActivity` top-bar `ag`/`AG`, startup resume and state dump/restore of
  agent metadata/logs, and `TerminalView` bracketed paste/colon SGR/DCS/APC
  handling.
- **Host verification:** `cargo test --workspace` passes; host `x5agent`
  smoke tests covered SIGPIPE, task limit kill (300 MB allocation under
  60/100 MB cap → SIGSTOP + 5 s grace → SIGKILL, `killed_by_limit=true`),
  stale-task resume (`resumes=1`, `attempt=2`), `--no-resume`, stop/remove,
  and sustained one-core CPU spin → nice +19 at 30 s (after fixing CPU
  percentage scaling).
- **Device verification & fixes (TB330FU, release `0.8.0-phase8`):**
  installed OpenCode `1.19.6` (~209 MB) and Freebuff `0.2.39` + private
  glibc (`~134 MB`); verified preflight, `--version`, `freebuff doctor`
  (7 checks passed), OpenCode interactive TUI reply and headless run, legacy
  rootfs OpenCode fallback, force-stop/relaunch task resume, hard-limit
  kill at 310 MB peak under 100 MB cap, soft/CPU nice +19 (device CPU spin
  log at 99% after 30 s), `state-dump`/`state-restore` of task metadata/logs,
  top-bar `ag`/`AG`, harness update/uninstall `--purge`, and storage `du`.
  Fixed SIGPIPE, SELinux `EACCES` alive check, duplicate default-limit
  branch, sticky notice timing, wrapper preservation, missing `.local/state`
  layout, duplicate-supervisor race (`flock`), and CPU percent truncation.
- **Measurements & docs:** release APK 5,512,440 B (SHA-256
  `ebe8b279fef01e522e344c7d2b2f8e66b17c6db26d3a72e5e42e68ea5e043643`,
  +245,197 B mostly `libx5agent.so` 240,036 B deflated), cold start
  393/389/392 ms (median 392 ms), PSS 26,122–26,266 kB (~26.2 MB, 3
  processes) at terminal prompt; 9 phase8 screenshots; wrote
  `docs/phase8-report.md` and updated `README.md`, `PROGRESS.md`,
  `plan.md`, `docs/project-report.md`, `docs/test-matrix.md`,
  `docs/commands-minimal.md`.
- **Release status:** committed and pushed to `origin/main`; GitHub release
  `v0.8.0-phase8` published with asset `x5-v0.8.0-phase8-arm64.apk`.

### 7.5 Evidence and honesty notes

- Phases 1–5 were implemented in previous work and are documented in
  `docs/phase1-report.md` through `docs/phase5-report.md`; this report
  summarizes them from repository evidence, not from invented memory.
- The second Android device that showed white/barely-visible UI was not
  connected here. The forced-dark fix was tested by reproducing light
  system mode on TB330FU; it should still be checked on the actual reported
  device when possible.
- Measurements are specific to the Lenovo TB330FU (Android 14, 8 GB RAM);
  low-end Android 8+ results are still unknown.
- Where design details for future phases were not decided by the user,
  this report labels them proposed/open instead of presenting them as
  commitments.

---

## 8. Phase-by-phase history

### Git history and releases

| Commit/tag | Date | Summary |
|---|---|---|
| `96bdfc9` | 2026-12-27 | Initial public release: X5 partial OS (Phases 1–5), docs, scripts, vendor, Rust workspace; commit message notes Codebuff/Co-Authored-By |
| `1d2433a` | 2026-12-27 | Remove opencode/freebuff references from documentation (later superseded as harnesses returned to docs) |
| `122d41b` | 2026-12-27 | Add code origins transparency note to README |
| `35c3229` | 2026-12-27 | SEO optimization: X5 logo, meta keywords, discoverability, Code Origins |
| `5c6ca1b` | 2026-12-28 | Plug X5 logo into APK: launcher/adaptive/round icons + top-bar logo |
| `8f6d319` | 2026-12-28 | Phase 6: proot Alpine tools runtime (git, nano, Python, OpenCode) |
| `3b79a47` (tag `v0.6.1-phase6`) | 2026-12-28 | Phase 6.1: force dark UI, optimize release APK (5.01 MB), publish release |
| `c6a767c` | 2026-12-28 | Add comprehensive `docs/project-report.md` and cross-links to all markdown docs |
| `6c9450f` (tag `v0.7.0-phase7`) | 2026-12-29 | Phase 7: local versioned backup and git device sync; publish release |
| Phase 8 commit (tag `v0.8.0-phase8`) | 2026-12-30 | Phase 8: optional AI harnesses, resumable agent tasks, RSS/CPU limits; publish release |

GitHub releases:

- `v0.5.0-phase5` — earlier release with `app-debug.apk` 1,751,008 B.
- `v0.6.1-phase6` — `x5-v0.6.1-phase6-arm64.apk`
  5,011,697 B, SHA-256
  `37a32e30aee6ba43988076d26c03eaa02d64dac93a5743951022fd59f8176a68`.
- `v0.7.0-phase7` — `x5-v0.7.0-phase7-arm64.apk`
  5,267,243 B, SHA-256
  `714696a3b7572e9220441080965514951d0704c76ef50e2296793ab3079e36f5`.
- `v0.8.0-phase8` — latest release; `x5-v0.8.0-phase8-arm64.apk`
  5,512,440 B, SHA-256
  `ebe8b279fef01e522e344c7d2b2f8e66b17c6db26d3a72e5e42e68ea5e043643`.

### Phase 1 — Foundations and research (2026-12-27)

- Goal: prove hard parts on a real device before building the full app.
- Created Kotlin + Rust skeleton, arm64-v8a only, minSdk 26, targetSdk 35;
  debug APK 1,162,961 B; native prototype `libx5proto.so` 295,120 B.
- Built custom `TerminalView` prototype and Rust `x5-proto` child process;
  verified prompt/input/output on API 30 x86_64 emulator (ARM translation)
  and real TB330FU tablet.
- Real-device baseline: cold start 458–497 ms (median 466 ms), PSS
  34.6–36.0 MB, RSS 136.9–138.0 MB.
- Tested runtime options A/B/C with real arm64 numbers; chose B (proot
  Alpine) for third-party tools and C (native Rust) for own shell/core;
  A (static busybox) as fallback. Recorded provisional agent limits
  (RSS soft/hard caps per device RAM, max concurrent agents, nice +10/19,
  no `RLIMIT_AS` for V8/Bun).
- Produced `docs/research-report.md`, `docs/test-matrix.md`,
  `docs/commands-minimal.md`, prototype screenshots.
- Open: low-end Android 8+ device tests; real soft IME composition paths;
  rotation/process death/multi-window edge cases in prototype.

### Phase 2 — Shell and terminal core (2026-12-27)

- Goal: working shell in a working terminal.
- Built `rust/x5-shell` (`libx5sh.so`): lexer/parser/expansion/execution,
  pipelines, redirections, if/while/for, variables, command substitution,
  simple arithmetic, globbing, built-ins, background jobs/job control, PTY
  supervisor with resize protocol `ESC ] 9002 ; cols ; rows BEL`.
- Built `rust/x5-coreutils` (`libx5core.so`) with full P0+P1 core command
  set.
- Expanded `TerminalView` to UTF-8/CSI/OSC parser, scrollback, alternate
  screen, 16/256/truecolor, copy/paste/selection, hardware + soft keyboard,
  resize/SIGWINCH.
- Added tabs (later replaced by workspaces in Phase 3) and Phase 2 TUI test
  program `x5-tui-test`.
- Bugs fixed: touch-jitter word selection truncation; background job
  reporting exit 148 after `fg`→Ctrl+Z→`bg` (non-interactive `WUNTRACED`);
  stale incremental APK bytes (switched to clean build script).
- Verified on TB330FU: pipe/redirect, POSIX script, TUI keys/colors/resize,
  copy/paste, tabs, Ctrl+C/Ctrl+Z/jobs/fg/bg/wait, soft keyboard.
- Metrics: APK 1,450,262 B; cold start median 539 ms; total PSS ~39.9 MB,
  RSS ~146.1 MB, 3 processes.
- Open: shell functions/case/heredocs/readline history; cursor blinking;
  OSC/escape gaps; scrollback cap; removal of test helper (later done in
  Phase 6.1); low-end device checks.

### Phase 3 — Tiling GUI and input (2026-12-27)

- Goal: i3-like tiling layout in one app window, keyboard+touchpad primary.
- Built `Layout.kt`, `PaneContainer.kt`, workspace manager, directional
  split/focus/resize/move/close, divider drag, workspace chips/lazy shells,
  command launcher (`Alt+P`/`Ctrl+Shift+P`/`:`), top-bar touch buttons and
  status row.
- Added loopback `ControlServer` + `x5` shell builtin for UI control.
- Added minimal browser pane (`WebView` + URL bar + dark home) as Phase 3
  shell; expanded in Phase 4.
- Layout persistence in SharedPreferences `x5_state` `layout_v1`.
- Device fixes: disabled Android default focus highlight so only pane
  border shows focus.
- Verified keyboard-only 3-pane split/resize/move/close/restore, workspace
  switching/lazy start, launcher, browser URL, shell `x5` commands.
- Metrics: APK 1,487,230 B; cold start median 1,060 ms (restored 3-pane +
  WebView); total PSS ~99.8 MB, RSS ~237.3 MB, 5 processes.
- Open: browser minimal until Phase 4; no physical touchpad; no dedicated
  close-workspace shortcut; terminal session content not persisted;
  full-screen rotation/low-end devices.

### Phase 4 — Browser pane (2026-12-27)

- Goal: full WebView browser tile with navigation, tabs, cookies, downloads,
  X5-storage file access, keyboard controls, low-memory limits.
- Built toolbar/URL/search/progress/status, tab strip (max 6, lazy hidden
  WebViews), strict `file://` confinement, HTTP/data downloads (`.part`
  atomic rename, content-disposition, MIME fallback, cookies), cookie
  persistence, `onTrimMemory` eviction, shortcuts and `x5` browser commands.
- Device bugs fixed: arbitrary `file://` path access; URL bar overwritten by
  attachment downloads; Back/Forward persistence skipped; `download.bin`
  extension fallback; unwanted IME popup on browser split with URL; added
  home history/progress/stop/critical trim.
- Verified split sites (`example.com` + `iana.org`), 6-tab limit, local file
  storage + blocked `/etc/hosts`, local HTTP server downloads with cookies,
  restore after force-stop, trim memory levels.
- Metrics: APK 1,512,078 B; cold start median 1,531 ms with 2 live WebViews;
  total PSS ~106.0 MB, RSS ~244.8 MB.
- Open: PDF from `file://` unsupported; no download cancel/progress UI;
  file chooser not end-to-end tested; old WebView on Android 8 untested;
  physical touchpad untested.

### Phase 5 — File managers and device storage (2026-12-27)

- Goal: GUI + TUI file managers over one shared file-operations layer with
  real device storage.
- Built `rust/x5-fs` shared crate, `rust/x5-fm` TUI + `--op` CLI,
  `FileOps.kt`, `FileManagerPane.kt`, `StorageAccess.kt`.
- Added storage permissions and fallbacks; browser downloads can save to
  real device `Download/`; open selected file in browser/terminal; persist
  file-manager path in layout.
- Device bugs fixed: stale top status after fm navigation; operation
  message overwritten by async refresh (2.5 s hold); `focus fm:0` label.
- Verified GUI/TUI copy/move/mkdir/rename/delete on real
  `/storage/emulated/0` and `Download/`, open in browser/terminal, grant
  storage flow, layout restore. Measurements via `adb shell` confirmed
  changes.
- Metrics: APK 1,751,008 B; cold start median 985 ms; total PSS ~45.5 MB,
  RSS ~158.2 MB, 3 processes.
- Open: PDF rendering, multi-select, copy progress/cancel, SAF for non-
  storage providers, expandable tree, exact permissions/xattr preservation,
  in-memory listing for `x5fm --op list`.

### Phase 6 — Tools runtime (2026-12-28)

- Goal: `git`, `nano`, Python, and agent CLI harness run inside X5 terminal
  panes over the Phase 1 proot Alpine runtime.
- Bundled Alpine minirootfs asset + extraction; vendored Termux proot/loader/
  talloc/libandroid-shmem with licences; built `rust/x5-linux` launcher;
  `x5sh` dispatch; fixed Android 10+ W^X, SELinux hardlink/link2symlink,
  canonical cwd alias, interactive SIGTTOU race; adjusted `ShellProcess`
  env exports.
- Installed/verified on device: `git 2.45.4` (HTTPS clone, commit, branch,
  local bare remote push/pull), `nano 8.0` (interactive edit/save/exit),
  `Python 3.12.13` (script output + file write), OpenCode `1.19.6`
  standalone musl TUI (accepted `hi`, answered with built-in free model).
- Trimmed: removed Claude Code (326.7 MB), freebuff (137 MB glibc, failed
  under gcompat), duplicate glibc opencode (~212 MB), node/npm, npm cache
  (~100 MB), Bun `/tmp` files (~23 MB).
- Metrics: APK 6,134,311 B (debug); cold start median 725 ms; terminal
  prompt PSS ~39.0 MB total; rootfs ~70.7 MB with git/nano/python;
  ~296 MB with OpenCode kept; OpenCode RAM ~0.8–1.9 GB; guest startup
  git ~0.01 s, nano ~0.00 s, python3 ~0.07 s, opencode --version 1.64 s;
  python3 PSS ~7.0 MB.
- Open: OpenCode size/RAM on low-RAM devices, login config inside X5,
  W^X dependency on future Android policy, low-end Android 8+ checks.

### Phase 6.1 — Optimization, forced dark mode, release (2026-12-28)

- Goal: lightweight storage/performance optimization, fix white/barely
  visible UI and force dark mode, publish release.
- Optimizations: R8 minify/shrink resources + local debug signing config +
  `scripts/build-release.sh`; WebP icons; dropped `libx5tuitest.so` from
  package/build; reusable draw char buffer; `apply()` layout saves; guest
  cache cleanup.
- Forced dark mode across theme/Activity/system bars/inputs/WebView; tested
  with system night mode off on TB330FU.
- Release: APK 5,011,697 B (4.78 MiB, -18.3% vs Phase 6 debug); classes.dex
  156,784 B raw; resources 28,744 B; 8 native libs 1,884,720 B raw /
  954,214 B compressed; Alpine asset 3,949,657 B (78.4% APK).
- Measurements: cold start terminal-only 346/347/332 ms (median 347 ms);
  3-pane WebView+FM restored layout 704 ms median; PSS ~27.1 MB total at
  terminal prompt.
- Verification: release install, flat dark UI in light-mode Android, git/
  python in release, layout restore; screenshots
  `phase6-1-forced-dark-lightmode.png`, `phase6-1-release-tools.png`.
- Published GitHub release `v0.6.1-phase6`.

### Phase 7 — Local backup and device sync (2026-12-29)

- Goal: safe local versioned backup of selected files/folders plus workspace
  and task state, and git-based sync of shared directories between devices,
  with shell commands and top-bar status.
- Implemented pure-`std` + `libc` `rust/x5-backup/` (`libx5backup.so`
  472,976 B): Gear content-defined chunking (16–256 KiB, 64 B window),
  SHA-256 content-addressed object store (`$X5_HOME/x5-backup`,
  `X5_BACKUP_DIR` override), snapshot manifests, selected-path config,
  millisecond snapshot ids, full command set (`add/remove/paths/snapshot/
  list/restore/status/remote/sync/pull/push`), restore safety validation
  (`/` refusal, rootfs/symlink/outside-selection/unsafe manifest guards),
  rootfs/store exclusion.
- Task state: app control commands `state-dump`/`state-restore`/`backup`/
  `backup-refresh`; `x5-state` captures layout/tabs/workspaces, terminal
  cwd/history and agent metadata; per-pane `X5_HISTORY_FILE` history files
  captured and seeded on restore; top bar compact `bk` summary + `BK`
  detailed status.
- Git sync: store as git repo; Alpine `git` via `X5_LINUX_BIN` syncs with
  local/LAN bare repos or GitHub/self-hosted URLs; pull/merge/push,
  automatic config union, manual conflict reporting, offline local commits
  with `last_sync=error:` and recovery, automatic global `safe.directory`
  for proot `/sdcard` remotes.
- Verification: host integration suite (2 MiB delta edit adds 256 KiB;
  state capture/restore; two-store bare-remote merge/config union; safety
  refusals; offline error/recovery) and TB330FU release device tests (delta
  snapshot 187.4 KiB → 628 B new chunks; file restore; state restore after
  disturbing layout to 2 panes + workspace 2; two stores merging through a
  bare remote on `/sdcard`; release smoke). Four screenshots
  `docs/screenshots/phase7-*.png`; device test details in
  `docs/phase7-report.md`.
- Measurements: release APK 5,267,243 B (SHA-256
  `714696a3b7572e9220441080965514951d0704c76ef50e2296793ab3079e36f5`);
  `classes.dex` 165,876 B raw / 82,309 B deflated; `libx5backup.so`
  248,579 B deflated; cold start terminal-only 425/404/406 ms (median
  406 ms); PSS 27,432 kB at terminal prompt. Published GitHub release
  `v0.7.0-phase7`.

### Phase 8 — AI harnesses and agent optimizations (2026-12-30)

- Goal: optional on-demand OpenCode/Freebuff/Luna-ready harnesses, agent-ready
  shell env, detached resumable agent tasks with metadata/logs, backup state
  capture, and measured RSS/CPU limits without bloating the base APK/rootfs.
- Implemented `rust/x5-agent/` (`libx5agent.so`, 459,328 B raw / 240,036 B
  deflated) with registry/preflight/pinned installers/wrappers, task
  metadata + logs, detached supervisors, startup resume, `/proc` monitor,
  RAM-tuned limits (soft/hard RSS, max agents, nice +10, soft/CPU >90% for
  30 s → nice +19, hard SIGSTOP + 5 s grace → SIGKILL, no `RLIMIT_AS`),
  per-task flock; wired `x5sh`, `x5-linux`, `LinuxRuntime`,
  `ShellProcess.applyNativeEnv`, `MainActivity` top-bar `ag`/`AG`, startup
  resume and state-dump/restore metadata/log tails; added terminal bracketed
  paste, colon SGR and DCS/APC skipping.
- Verification: host `cargo test --workspace` + x5agent smoke (limit kill,
  resume, SIGPIPE, CPU spin) and TB330FU release `0.8.0-phase8`: OpenCode
  `1.19.6` TUI/headless, Freebuff `0.2.39` doctor 7 checks, legacy fallback,
  task resume after `am force-stop` (`resumes: 1`, `attempt=2`), 310 MB task
  killed under 100 MB cap after SIGSTOP grace, device CPU spin → nice +19 at
  99%, soft limit nice +19, top-bar/`AG`, state dump/restore of agent files,
  harness install/update/uninstall, storage `du`. Nine screenshots
  `docs/screenshots/phase8-*.png`; details in `docs/phase8-report.md`.
- Measurements: release APK 5,512,440 B (SHA-256
  `ebe8b279fef01e522e344c7d2b2f8e66b17c6db26d3a72e5e42e68ea5e043643`);
  `classes.dex` 174,296 B raw / 86,321 B deflated; 10 native libs; cold
  start terminal-only 393/389/392 ms (median 392 ms); PSS 26,122–26,266 kB
  (~26.2 MB, 3 processes) at terminal prompt. On-device harnesses with both
  installed: OpenCode 209 MB + config 14.3 MB, Freebuff 134 MB + config
  7.5 KB, `/root` total 354.8 MB. Published GitHub release
  `v0.8.0-phase8`.

---

## 9. Measurements and interpretation

### 9.1 Cross-phase table (TB330FU unless noted)

| Phase | Build | APK size | Cold start median | Total PSS at restored layout / prompt |
|---|---|---|---|---|
| 1 prototype | debug | 1,162,961 B | 466 ms | ~34.6–36.0 MB app PSS |
| 2 shell + terminal | debug | 1,450,262 B | 539 ms | ~39.9 MB (3 procs) |
| 3 tiling + 1 WebView | debug | 1,487,230 B | 1,060 ms | ~99.8 MB (5 procs) |
| 4 1 terminal + 2 WebViews | debug | 1,512,078 B | 1,531 ms | ~106.0 MB (3 procs) |
| 5 terminal + GUI fm | debug | 1,751,008 B | 985 ms | ~45.5 MB (3 procs) |
| 6 terminal + tools runtime | debug | 6,134,311 B | 725 ms | ~39.0 MB (3 procs) |
| 6.1 optimized/dark | release | 5,011,697 B | 347 ms terminal-only | ~27.1 MB (3 procs) |
| 7 backup + git sync | release | 5,267,243 B | 406 ms terminal-only | ~27.4 MB (3 procs) |
| 8 AI harnesses + agents | release | **5,512,440 B** | **392 ms** terminal-only | **~26.2 MB** (3 procs) |
| 9 line editor + terminal/input fixes | release | 5,518,772 B | 421 ms terminal-only | ~25.6 MB terminal-only; 74.0 MB with browser + fm |
| 10 editable layer + base lock | release | 5,535,576 B | 332 ms restored 2-pane custom theme | 27.8 MB (2-pane custom theme) |
| 12 snapshots/self-heal + onboarding + source + trimmed rootfs | release | 5,490,544 B | 355 ms fresh | 28.6 MB terminal prompt |

Note: cold-start and PSS values depend on restored layout (WebView panes
add large memory/startup cost). Always compare like-for-like layouts.

### 9.2 Release APK breakdown (Phase 8)

| Component | Size | Notes |
|---|---|---|
| Alpine minirootfs asset | 3,949,657 B raw / 3,929,153 B compressed | ~71.6% of APK; fixed base cost |
| 10 native libs | 2,817,024 B raw / 1,442,829 B compressed | x5sh, x5core, x5fm, x5backup, x5agent, x5linux, proot, loader, talloc, android-shmem |
| DEX | 174,296 B raw / 86,321 B compressed | R8-shrunk |
| Resources + manifest + arsc | ~28.7 KB icons + ~3.2 KB arsc | WebP converted |
| APK total | **5,512,440 B** (5.26 MiB) | SHA-256 in Section 8/16; +245,197 B vs Phase 7 |

The Phase 8 increase over Phase 7 is essentially `libx5agent.so`
(240,036 B deflated); the Alpine asset remains the dominant fixed cost
(~3.95 MB) and all app/native/resource code outside it is ~1.56 MB.

### 9.3 Storage and guest footprint

- Alpine base rootfs ~8.8 MB extracted; tools-only rootfs with git, nano,
  Python ~70.7 MB on disk (44 packages).
- Phase 8 device `du -sh` with both harnesses installed under
  `linux-home`: OpenCode harness 209.0 MB, OpenCode config 14.3 MB,
  Freebuff harness 133.9 MB, Freebuff/manicode config 7.5 KB, agent
  metadata/logs 14 KB; guest `/root` total 354.8 MB. The APK/rootfs gains no
  harness bytes (only `libx5agent.so`, 240,036 B compressed).
- A legacy Phase 6 OpenCode copy in the rootfs (~219 MB binary) can remain
  alongside a harness install; uninstall removes only harness files/config
  and never touches rootfs automatically.

### 9.4 What the numbers mean

- The Alpine asset is the dominant fixed APK cost; further APK reduction
  without changing the runtime model has limited headroom (~1.56 MB for all
  app code/libs/resources in Phase 8 including the new agent manager).
- WebView panes are the dominant memory cost; the terminal-only baseline is
  light (~26.2 MB PSS, ~392 ms cold start in Phase 8).
- Proot guest processes add small incremental memory per command (python
  ~7 MB, git/nano minimal), while optional agent harnesses dominate runtime
  RAM (OpenCode ~0.6–0.7 GB TUI after reply measured in Phase 8, Freebuff
  ~107–155 MB for version/doctor; actual model work adds more and is bounded
  by RSS limits: 1536/2304 MB on the 8 GB test device). The base app cost is
  unchanged until a harness is installed/run.
- Backup/agent task tracking has no background service or startup cost:
  `libx5agent.so` runs only for `x5agent` commands/supervisors; on app
  startup a single `resume all --quiet` check runs, and the top bar polls
  status only while the UI is active. Harness binaries and configs live in
  `linux-home` and are excluded from the Alpine rootfs asset.
- Performance work should preserve terminal-only lightness and explicitly
  measure WebView-heavy layouts and low-end device behavior. Low-end results
  (2026-12-31, release `0.12.0-phase12`): API 26/28/29/30 emulators PSS
  18.8–35.3 MB, cold start 431–1124 ms, onboarding 886–1922 ms; real Redmi
  Note 8 Pro PSS 50,089 kB / RSS 176,339 kB, cold start median 251 ms
  (296/224/251), first fresh launch 2,177 ms; 0 crashes on all. Details in
  `docs/test-matrix.md`.

---

## 10. Bugs, limits, risks, and technical debt

### 10.1 Bugs found and fixed on real devices (summary)

| Phase | Bug | Fix |
|---|---|---|
| 1 | Prototype line feed without CR caused prompt drift | Write CRLF |
| 2 | Touch jitter truncated word selection | Track `selectDragging` + touch slop; clear selection on input |
| 2 | Background job exit 148 after `fg`→Ctrl+Z→`bg` | Use `WUNTRACED` only in interactive shells |
| 2 | Incremental APK packaging kept stale bytes | Clean Gradle build in build script |
| 3 | Default Android focus highlight greyed focused terminal/browser | `defaultFocusHighlightEnabled=false`, border-only focus |
| 4 | Arbitrary `file://` access possible | Canonical path confinement in `resolveUrl` and `shouldOverrideUrlLoading` |
| 4 | URL bar overwritten by attachment downloads | Update `tab.url` only on navigation starts/finishes |
| 4 | Back/Forward persistence skipped | Emit `onStateChanged` in `onPageStarted` on URL/home change |
| 4 | `data:` downloads fell back to `download.bin` | `MimeTypeMap`/MIME header extension fallback |
| 4 | Unwanted IME popup when splitting browser with URL | Suppress IME when URL nonblank |
| 5 | Stale top status after fm navigation | Call status update on `onStateChanged` |
| 5 | Operation message overwritten by listing refresh | 2.5 s status hold |
| 5 | `focus fm:0` label | Display names for shared root/X5 home |
| 6 | proot `execve` denied on Android 10+ (W^X) | nativeLibraryDir proot + `PROOT_LOADER` + libtalloc NEEDED rename |
| 6 | `apk` hardlink failure under SELinux | proot link2symlink `-l` + `PROOT_L2S_DIR` |
| 6 | Wrong guest cwd (`/data/user/0` vs `/data/data`) | Canonical comparison + bound path return |
| 6 | Interactive tools `SIGTTOU` race | Parent sets foreground pgrp; removed child `tcsetpgrp` |
| 6 | Linux tools not found by `x5sh` | Dispatch table + forward unknown commands to x5linux |
| 6.1 | White/barely visible UI on some devices/ROMs | Explicit dark theme/styles + forced night mode + disabled OEM force-dark + WebView dark mode |
| 6.1 | Layout save blocked UI thread | `apply()` instead of `commit()` |
| 6.1 | Per-run draw allocations in terminal | Reusable `CharArray` |
| 7 | Proot Alpine git rejected `/sdcard` bare remote as dubious ownership | Auto-add store/remote paths to global git `safe.directory` during sync |
| 7 | `x5backup list | head` exited 141 under `pipefail` | Restore default `SIGPIPE` in CLI |
| 7 | `restore latest` picked stale local ref after pulling remote snapshots | Pick newest sorted snapshot id, fall back to `refs/latest` |
| 7 | Restoring task state killed shell before restore output/status finalized | Write files/`refs/latest`/status and notify before `state-restore` |
| 7 | Per-pane history not persistent across panes/restores | `X5_HISTORY_FILE` per-pane history files captured and seeded |
| 7 | Restore path validation gaps (unsafe manifest, rootfs, outside selection) | Pre-validate all paths, refuse `/`/rootfs/symlink escapes/outside selection |
| 8 | `x5agent status | head` panicked on SIGPIPE | Restore default SIGPIPE in CLI |
| 8 | Monitor alive check treated SELinux `EACCES` as dead | Treat `EPERM`/`EACCES` as alive |
| 8 | Duplicate default-limit branch in `parse_run_args` | Removed; consistent limit resolution |
| 8 | `AG`/`BK` notice reverted early | Sticky `noticeUntil` timer holds notice for full 3 s |
| 8 | Wrapper rewrite cleanup could overwrite user-edited wrappers; `.local/state` missing | Preserve edited wrappers; create full agent/XDG layout |
| 8 | Concurrent resume/run could start two supervisors | Per-task `flock` lock around supervisor |
| 8 | Freebuff failed under Alpine gcompat (Phase 6) | Private glibc `2.44` loader/libc under harness dir; explicit `--library-path` wrapper |
| 8 | OpenCode rootfs vs harness path mismatch | Wrapper prefers harness binary and falls back to legacy `/root/.local/bin`/`/usr/local/bin` |
| 8 | OpenCode TUI colors/box/input broken | Bracketed paste, colon-form SGR, DCS/APC skip in `TerminalView` |
| 8 | `x5 agent`/`x5agent` missing in `x5sh`; env not shared | Dispatch forwarding + default status; centralized env via `ShellProcess.applyNativeEnv` and guest env |
| 8 | State dump/restore lacked real agent metadata/logs | Copy agent JSON + capped 512 KiB log tails |
| 8 | CPU% scaled with integer truncation, showing 0% under spin | Correct `(dticks * 100_000) / (hz * dt_ms)` scaling; verified host/device nice +19 at 30 s |

### 10.2 Current known limits / technical debt

**Shell/terminal:**

- Shell has a small line editor (Phase 9) and per-pane history; it lacks
  functions, `case`, heredocs, wrapped-line editing/Tab completion;
  arithmetic is simple; interactive stop notice is hardcoded
  `[1]+ Stopped`.
- Terminal lacks cursor blinking; OSC mostly ignored; only implemented VT
  sequences handled; selection disabled on alternate screen; scrollback
  1000 lines; IME composition/paste not separately tested.

**Browser:**

- WebView memory dominates; PDF from `file://` unsupported; old WebView on
  Android 8 untested; file chooser wired but not exercised end-to-end;
  no download manager/cancel/progress UI; external `file://` intentionally
  blocked except X5/granted shared storage.

**File managers:**

- No multi-select; copy/move one entry at a time; no progress/cancel for
  large recursive copies; copy doesn't preserve ownership/hardlinks/xattrs/
  exact permissions; no SAF for non-storage providers; GUI tree is fixed
  bookmarks + child dirs, not expandable; `x5fm --op list` loads full listing
  in memory.

**Storage/runtime:**

- Full real low-end matrix open: Redmi Note 8 Pro (Android 11 arm64, 6 GB)
  and API 26/28/29/30 x86_64 emulators tested; other real T1–T4 devices and
  physical battery measurement are not. WebView compatibility risk remains
  on old WebView versions.
- Proot depends on ptrace/W^X loader behavior that future Android policy
  could change.
- Guest hardlinks emulated via `.l2s`, not real links; fake uid 0 only in
  guest; shared storage bind only added when root exists; write access
  depends on All Files Access; DNS fallback if network lookup unavailable.
- Guest `/root` is `files/linux-home`, not host `/root`.
- Optional harnesses are installed on demand under `linux-home` and are
  large: OpenCode ~209 MB, Freebuff ~134 MB (plus configs); OpenCode TUI
  measured ~610–724 MB RSS after a reply, headless run ~557–564 MB,
  Freebuff `doctor` ~155 MB. A legacy Phase 6 OpenCode copy in the rootfs can
  coexist with a harness install; uninstall does not delete rootfs files.
- OpenCode updates use pinned hashes or `X5_OPENCODE_SHA256`; Freebuff
  versions other than `0.2.39`/glibc `2.44` need `X5_FREEBUFF_SHA256`.

**Agent tasks/harness:**

- Resume restarts the tracked command via saved argv/`resume_argv`; it does
  not checkpoint a harness's internal conversation. `--session` and
  `resume-argv` are hooks for harnesses that support conversation resume.
- Limits are per-process-tree RSS sampled from `/proc` once per second, not
  cgroup/PSS enforcement; short spikes can overshoot before the next sample.
  The hard-limit kill has a 5 s SIGSTOP grace by design (`X5_AGENT_GRACE_SEC`).
- Agent UI is top-bar `ag`/`AG` summary/detail plus CLI (`x5agent
  list/status/log`), not a graphical task manager. There is no built-in
  model/provider auth; users configure login inside each harness, and no
  credentials are bundled.
- Luna is an adapter/stub until its binary/package/manifest is supplied; no
  Luna-specific protocol is assumed. Custom harnesses rely on
  `harness.json` fields.
- Guest `/root` is `files/linux-home`; agent tasks run through `x5-linux`
  when the command is not a host/absolute executable.

**Editable layer (Phase 10):**

- Coverage is config/theme/layout/scripts/tools; compiled Kotlin UI and
  Rust shell/native code cannot be edited or rebuilt on-device in this pass
  (optional source-build toolchain flow deferred).
- Layout reload recreates the pane tree and closes old pane processes;
  theme/config/shell reload keeps shells running. `files.json` start_path
  applies to new panes; show_hidden applies live.
- Base-lock manifest is app-private and acts as integrity/path guard while
  Android enforces the read-only APK; it is not a boundary against a
  compromised app sandbox.
- Built-in browser home HTML keeps its own dark styling; WebView page content
  follows WebView dark mode rather than the layer palette.

**Backup and sync:**

- Chunk objects are separate files with no garbage collection/pruning or
  snapshot retention limit yet; very large histories/chunk counts create
  many filesystem entries.
- Non-`config` git merge conflicts are detected/reported for manual
  resolution; git auth/credentials and remote setup stay user-managed in
  the Alpine runtime (no credential UI).
- Backup UI is top-bar status + `BK` notice and shell commands; no
  graphical snapshot browser/restore picker yet. `X5_BACKUP_DIR` alternate
  stores are for profiles/tests but top-bar status reads the default store.
- `x5sh` lacks arrow-key history editing; task state captures cwd/history
  metadata and agent task metadata/log tails for resume/backup.

**UI/dark mode:**

- Forced dark fix tested under simulated light mode on TB330FU, not yet on
  the actual reported second device/ROM. System taskbar remains OS-owned
  (light in light mode) as expected.
- Some styling still uses hardcoded colors in Kotlin (consistent with
  current palette but not centralized into one theme object yet).

**Release/process:**

- Release APK is signed with the local Android debug key (sideload only,
  not store-suitable).
- No CI/test automation; verification is mostly manual real-device testing
  + scripts.
- Versioning/tagging scheme (`v0.x.y-phaseN`) and distribution/monetization
  decisions are deferred.
- Licensing for commercial distribution needs review (see Section 13).

---

## 11. User decisions captured on 2026-12-28

These come directly from the user in this pass, so the report does not have
to guess.

| Topic | User answer |
|---|---|
| Origin/purpose | Started as a personal tool; now considering professional public release, possibly making money, and using it in portfolio. |
| Locked rules | **Relax dependencies only**: keep own shell, arm64-v8a only, minSdk 26, standard permissions/no root/ADB/Shizuku; allow AndroidX/small third-party libraries if clearly justified and within size/RAM goals. |
| Phase 7 backup scope | **Selectable folders/files + workspace state** (layout, open tabs/workspaces, terminal cwd/history, agent session metadata; excludes rootfs by default). |
| Phase 7 sync transport | **User-chosen git remote** (GitHub/private or self-hosted) plus local/LAN bare repos. |
| Phase 8 harness | **Lightweight as possible**: keep OpenCode functional and optional; include/support **Freebuff** as an optional harness; integrate a version of own harness **Luna** in future. |
| Phase 9 device targets | **Current TB330FU + low-end Android 8+ arm64 devices (2–4 GB RAM)**; track size, cold start, PSS. |
| Phase 10 customization | **Small immutable core + huge editable layer** with extreme customization for user configs and GUI; optional (not default) full-source open/edit/rebuild on device, even if user's device gets bloated by optional toolchains. |
| Phase 11 snapshots | **Auto-snapshot code/config before changes + manual; boot check, offer rollback prompt** on failed startup; user files handled via Phase 7 backup. |
| Phase 12 release/signing/versioning | **Decide in future** (keep current GitHub release/sideload state for now). |
| Freebuff clarification | **Optional supported harness**: keep APK/rootfs small, add on-demand installer/support path rather than bundling by default. |
| Report location/update scope | **`docs/project-report.md`** plus update every existing `.md` file for consistency/links/status where applicable. |

---

## 12. Phase plans and remaining work (9–12)

This section combines the original `plan.md` sequence with the user's
2026-12-28 decisions. Phases 7 and 8 are implemented (complete 2026-12-29
and 2026-12-30; see Sections 7.3–7.4, 8 and `docs/phase7-report.md` /
`docs/phase8-report.md`) and are retained below as completed scope. Details
marked **proposed** for Phases 9–12 are design directions to validate in
that phase, not already-built facts.

### Phase 7 — Local backup and device sync (complete 2026-12-29)

**Goal:** safe local versioned backup of X5 state/files and git-based
sharing between devices.

**Status:** complete on TB330FU as release `0.7.0-phase7`; verified by host
integration tests and device checks (see `docs/phase7-report.md`).

**Decided scope:**

- Default backup content: selectable files/folders plus **workspace/task
  state** — layout, open tabs/URLs, workspaces, terminal cwd/history where
  available, and agent session metadata (agent session conventions land in
  Phase 8). The Alpine rootfs is **not** included by default.
- Sync transport: **git-based to a user-chosen git remote** (GitHub private/
  public or self-hosted) plus local/LAN bare repos. No bundled credentials;
  authentication stays user-managed (git config/tokens/SSH keys inside X5).

**Approach (implemented in Phase 7):**

1. Add a Rust backup crate (e.g. `x5-backup`) using a content-addressed or
   chunked delta store for file snapshots/dedup, plus a small manifest for
   each snapshot (timestamp, selected paths, deleted/changed files, task
   state JSON reference).
2. Store workspace/task state from the same `layout_v1`/runtime metadata that
   the app already owns; expose a clean app↔shell bridge so shell commands
   can request a state capture and restore.
3. Restore any saved snapshot; show backup status in top bar; add
   `x5 backup ...`/`x5 sync ...` style commands (naming to be designed).
4. Sync: commit snapshot store into a git repository/worktree (or a
   dedicated sync branch) and push/pull/fetch via the installed git in the
   Alpine runtime; handle offline/retry and conflicts explicitly, with
   user-visible status and conflict info. Because git handles text merges
   well but not binary/conflict-free sync, test scenarios and define a safe
   conflict policy during Phase 7.
5. Test: restore file + task state; two devices sharing one directory see
   merged changes; many small changes use less storage than full copies;
   offline changes reconcile.

**Deliverables:** local versioned backup store + task state; git-based
sync across devices; shell commands + top-bar status; tests/measurements on
storage savings and restore correctness. **All delivered.**

**Exit criteria (all verified):** restore file/task state from saved point;
two devices share a directory and see merged changes; backup history smaller
than full copies; works offline and with user-chosen remote.

**Open risks remaining:** non-config merge conflict handling for
binaries/deletes (reported for manual resolution), git credentials/auth UX
inside X5 (user-managed config), large file handling/chunk file count,
snapshot retention policy/garbage collection.

### Phase 8 — AI harness and agent optimizations (complete 2026-12-30)

**Goal:** make agent CLI work fast, light, resumable, and easy to add/remove.

**Status:** complete on TB330FU as release `0.8.0-phase8`; host and device
verification in `docs/phase8-report.md`.

**Decided direction:**

- Keep X5 lightweight; harnesses are **optional/on-demand**, not bundled in
  APK/rootfs by default.
- Keep **OpenCode** functional and optional.
- Support **Freebuff** as an optional harness (investigate/fix compatibility
  — Phase 6's glibc/Bun build failed under Alpine gcompat; maybe musl build,
  alternate compatibility layer, or install path that works; must not bloat
  the base).
- Prepare for a future version of the user's own agent **Luna** to plug in.
- Keep resource limits/resume/task-state goals from the original plan.

**Approach (implemented in Phase 8):**

1. Define a lightweight harness registry/config layer:
   - list available/installed harnesses;
   - on-demand install/update/uninstall helpers/scripts;
   - per-harness env/config directories (inside `linux-home`);
   - compatibility check/preflight diagnostics;
   - no bundled binaries, no credentials.
2. OpenCode path: keep current standalone musl install working; provide a
   clean installer/update command that avoids leaving node/npm/caches behind
   (or documents the temporary bootstrap and cleans up).
3. Freebuff path: research the lightest compatible way to run it inside
   Alpine (musl/glibc/gcompat alternatives), test size/RAM, and make it an
   optional installable harness with clear compatibility status.
4. Luna integration point: design harness abstraction/shared task metadata
   so Luna can be added later without rewriting X5 core; details of Luna
   packaging/interface are future/open.
5. Agent-ready shell env: PATH/config dirs/env vars, consistent terminal
   setup for TUIs.
6. Task state capture for backup/resume (feeds Phase 7): record agent task
   metadata/log status; background task run + resume after app restart
   (where harness supports it); log/status view for running tasks.
7. Resource limits: implement Phase 1 provisional controls: sample process
   tree RSS every 1–2 s; soft limit warn + lower priority (nice +19); hard
   limit SIGSTOP then SIGKILL after grace; don't apply `RLIMIT_AS` to
   V8/Bun-based harnesses; CPU nice +10→+19 when over 90% one core for 30 s;
   tune limits after measuring real harnesses on low-end devices.
8. Test full flow on TB330FU: start agent, work, close/reopen X5, resume
   task; verify memory stays inside caps; verify terminal output for agent
   TUIs; measure OpenCode/Freebuff/Luna footprints.

**Deliverables:** agent-ready environment; optional harness registry/install
flow (OpenCode + Freebuff support; Luna-ready interface); resume/task state;
resource limit controls/status; memory/CPU measurements. **All delivered.**

**Exit criteria (all verified):** OpenCode works optionally; Freebuff supported
as optional harness; agent task survives app restart and resumes; memory
stays within configured limits; base APK/rootfs remains lightweight
(only `libx5agent.so` added, ~240 KB compressed, no harness/credentials).

### Phase 9 — Performance and testing

**Goal:** harden and measure the full build before customization/snapshots.

**Decided targets:**

- Maintain current Lenovo TB330FU Android 14 baseline.
- Add real testing on **low-end Android 8+ arm64 devices with 2–4 GB RAM**
  (classes T1–T3 in `docs/test-matrix.md`).
- Track APK size, cold start, PSS/RSS, battery use.

**Planned tasks:**

- Measure and trim app size, RAM, startup, battery across layouts (terminal-
  only, file manager, WebView-heavy, agent running).
- Run full device matrix T1–T5 (need access to low-end hardware; not yet
  available in earlier sessions — user/owner needs to provide/acquire test
  device(s)).
- Fix terminal escape-code gaps and input bugs across keyboard/touchpad/touch.
- Tune WebView/memory behavior on low-RAM devices.
- Finalize explicit size/RAM/startup budgets with user (Phase 1 had
  provisional target: idle app+terminal under 64 MB PSS; current release
  27.1 MB terminal-only; exact low-end budgets still open).
- Write user help: shortcuts, commands, sync setup, harness setup.

**Deliverables:** test report with size/speed/battery numbers across device
matrix; user help documentation.

**Exit criteria:** build passes the whole device matrix; agreed size/RAM
budgets met; known critical bugs fixed/documented.

**Status (2026-12-30):** TB330FU (T5) work done as `0.9.0-phase9`; low-end
T1–T4 hardware still unavailable. See `docs/phase9-report.md` and
`docs/user-help.md`. Delivered: shell line editor (`lineedit.rs`) with
history/editing keys and host tests; terminal reverse video, saved cursor
attributes, real tab stops, CSI/ESC gaps, Alt/Ctrl/Delete key mappings and
touch scroll direction fix; `scripts/verify-release.sh` (APK budget/entry
audit/version, optional `cargo test` and device smoke, PASS); complete user
help. Measurements (release, `0.9.0-phase9`): APK 5,518,772 B (SHA-256
`d0449ffb64883b48b84f4b1a862d3051c086666df38134cba308aca1479c34c7`),
`classes.dex` 175,668 B raw / 87,057 B deflated, 10 native libs; cold start
421/454/419 ms (median 421 ms, terminal-only); PSS/RSS 25,627 kB /
135,492 kB (3 processes) terminal-only; 70,820 kB PSS terminal + browser
home; 73,983 kB PSS with file manager; restored 3-pane launch 1,256 ms;
battery not measured. Provisional budgets: APK ≤ 6,000,000 B, idle terminal
PSS ≤ 64 MB (stretch ≤ 32 MB), cold start ≤ 1,000 ms. Open: low-end
T1–T4 devices, battery profiling, agreed low-end budgets, wrapped long-line
editing/Tab completion.

### Phase 10 — Full customization

**Goal:** users can customize X5 extensively while using X5.

**Decided direction (user clarification 2026-12-28):**

- A **small immutable core** (boot, process start, runtime host, snapshot/
  health hooks) stays fixed.
- The **rest is a huge editable layer** with extreme customizability for
  user configs and GUI: theme/colors/fonts, keybindings, top bar, pane
  defaults/behavior, shell commands/tools/scripts, etc.
- Also provide an **option (not default)** to open and edit the full X5
  source and rebuild on device, even if the user's device becomes bloated
  by optional toolchains — the user explicitly accepts that tradeoff for
  that optional path.

**Proposed implementation approach (to be designed/proven in Phase 10):**

1. **Architecture decision/design spike first.** Current app is compiled
   Kotlin + Rust with no editable layer; introducing one is a significant
   architectural change. Evaluate practical options for the editable layer
   (e.g., declarative config/theme + script/plugin layer for GUI/pane
   behavior/commands, with hot reload; or a dynamic UI layer) against the
   lightweight core rule. This is the main risk of Phase 10 and should be
   designed before large rewrites.
2. Define core boundary: base holds only boot/process start/runtime/
   snapshot/health; editable layer holds GUI definitions, themes, terminal/
   browser/file-manager configuration/behavior, shell/tools/scripts.
3. Build in-app editing/editing tools (terminal pane with editor, settings
   UI, config validation) and reload path: reload changed parts without
   closing app where possible; full rebuild/restart when needed.
4. Make parts editable in turn: theme, tiling layout/behavior, terminal
   view config, file manager, browser, shell commands/tools.
5. **Optional full-source editing flow:** in-app source editor + on-demand
   Android SDK/Rust/JDK toolchain download/build in X5; clearly opt-in and
   separated from base; can be large/slow; warn about storage/RAM; user
   accepts bloat on that device path. (Toolchain contents/size/implementation
   details to design in Phase 10; not bundled in base.)
6. Lock the base against edits from editable layer; document edit/reload
   flow and help.

**Deliverables:** working editable customization layer + optional full
source edit/rebuild flow; edit-and-reload for each part; help page.

**Exit criteria:** theme, shell command, and pane layout changes made inside
X5 and shown after reload; X5 keeps running during editable-layer edits; base
cannot be changed from editable layer; optional source-edit path demonstrably
builds/installs a modified build on device.

**Status (2026-12-31):** editable-layer implementation and base lock done
and verified on TB330FU (`0.10.0-phase10`, versionCode 11) + host tests;
screenshots `phase10-*.png`; details `docs/phase10-report.md` and
`docs/user-help.md`. In-X5 theme edit, shell rc alias + layer `bin` script
and 2-pane `layout.json` edit all applied live via `x5 layer reload` with
the same app PID; `x5 layout save/load` worked; force-stop/relaunch restored
them; `x5 layer verify` showed `base: locked and verified (11 immutable
entries)` and `x5 layer edit ../escape` was rejected. Release APK
5,535,576 B (SHA-256
`de398df1d12cd38fea24b7e0855e059c267c9b77b1650586ae274df29c563031`),
cold start 320/332/340 ms (median 332 ms), PSS 27,811 kB / RSS 133,908 kB
on restored 2-pane custom layout. The optional on-device full-source
edit/rebuild toolchain flow is **not implemented** and remains deferred;
compiled Kotlin/Rust source is part of the host-built APK base. Layout
reload rebuilds panes; theme/config/shell reloads keep shells running.

### Phase 11 — Snapshots and self-heal

**Goal:** if a change breaks X5, restore to the last good state safely.

**Decided direction (user clarification 2026-12-28):**

- **Scope default:** app code/config auto-snapshotted before changes, plus
  manual snapshots; user files are backed up via Phase 7 store; rootfs is
  not included by default (unchanged from earlier unless revisited later).
- **Behavior:** boot health check marks snapshots good only after clean boot;
  on failed boot/reload, **offer rollback prompt** to the last good snapshot
  (rather than silently auto-restoring), show what changed/will be restored.

**Proposed implementation approach:**

1. Reuse Phase 7 delta/content store if suitable so many code/config
   snapshots stay small.
2. Hook "before code change" into the Phase 10 edit/reload flow and any
   source rebuild flow; add manual snapshot command/button.
3. Boot/reload health check: verify base, editable layer, config, required
   files load; mark snapshot good after clean boot; stop self-heal loops
   after one restore attempt per boot (keep multiple good snapshots if
   feasible).
4. On failed boot/reload, show a clear prompt: restore last good snapshot
   (or continue/debug if user chooses); display changed/restored summary.
5. Add snapshot commands/status to shell and top bar.
6. Test deliberately broken cases: bad theme, bad shell command, broken
   reload, broken config; verify prompt/restore and storage growth over many
   changes.
7. Retention count of old snapshots is still an open user decision; propose
   a default in Phase 11.

**Deliverables:** snapshot store for code/config; boot health check with
prompted rollback; snapshot commands/status.

**Exit criteria:** break editable layer inside X5 -> restart and boot at
last good snapshot via rollback prompt; manual snapshot/restore work;
storage stays small over many changes.

### Phase 12 — Final integration and release

**Goal:** complete release build with all features.

**Planned tasks:**

- Full device matrix run with customization and snapshots enabled.
- Recheck size, RAM, startup, battery; final user help for shortcuts,
  commands, sync, harness setup, customization, snapshots.
- Prepare release APK for arm64-v8a, minSdk 26.

**Release/signing/versioning direction:** **deferred by user** — to be
decided in future. Current state remains GitHub Releases with debug-key
signed APK and `v0.x.y-phaseN` tags until a decision is made. If commercial/
store distribution is chosen, private release signing, store requirements,
privacy/data policies, and third-party license compliance must be handled
before publishing (see Section 13).

**Exit criteria (to refine):** all phases pass on release build; size/RAM
targets met; help complete; all release compliance/signing decisions made.

### Why this phase order

- Phase 7 establishes storage/task-state primitives that Phase 8 (agent
  resume) and Phase 11 (snapshots) can reuse.
- Phase 8 adds the harness layer before Phase 9 performance testing so real
  agent memory/CPU can be measured on the final runtime strategy (including
  optional Freebuff/Luna readiness).
- Phase 9 stabilizes performance/input on low-end devices before making the
  app self-modifiable (Phase 10) and snapshot-protected (Phase 11), because
  self-modification increases complexity and needs a reliable base/test
  matrix.
- Phase 10/11 are paired: editable layer needs snapshot health/rollback.
- Phase 12 is final integration/release after everything is stable.

---

## 13. Release, licensing, and commercial considerations

Facts currently in the repo:

- Project license: Apache-2.0 (`LICENSE`).
- Vendored third-party binaries:
  - `vendor/proot-arm64`: Termux proot 5.1.107.106, GPL-2.0-or-later
    (`vendor/proot-COPYING`).
  - `vendor/proot-loader-arm64`: matching static loader from same package.
  - `vendor/libtalloc.so`: LGPL-3.0-or-later (`vendor/libtalloc-COPYING`).
  - `vendor/libandroid-shmem.so`: BSD-2-Clause
    (`vendor/libandroid-shmem-COPYING`).
  - Alpine minirootfs asset and any `apk`-installed packages are under
    their own package licenses.
- README code origins notes that `opencode`, `freebuff`, `antigravity`, and
  an unreleased version of `luna` were used to write significant portions
  of the codebase; initial commit message also credits Codebuff. The report
  author/provenance for individual phases is noted in Section 7.
- Current GitHub release APK is signed with the local Android debug key and
  intended for sideloading.

Implications for the user's professional/monetization direction (not legal
advice; review with qualified counsel if needed):

- Before selling or store-distributing, choose a private release signing key
  and secure it outside the repo; rotate away from the debug keystore.
- Review GPL/LGPL/BSD obligations for bundled proot/talloc/libandroid-shmem
  and Alpine/base rootfs; keep license texts/notices available with releases
  and understand source/relinking/redistribution requirements.
- Review licenses of tools users install on demand (not bundled, but
  installers/docs should be clear).
- Decide privacy/data policy if adding cloud workspaces, model providers,
  or telemetry; current app has no analytics/telemetry and no bundled
  credentials.
- Decide monetization model without compromising open-source license terms
  (e.g., paid app/store distribution vs donations/support/services—open
  decision; do not assume one).

---

## 14. Testing and quality gates going forward

### 14.1 Device matrix

From `docs/test-matrix.md`:

- T1: Android 8.0/8.1 Go (API 26–27), 1–2 GB RAM, low-end 4 cores, 720p,
  16 GB eMMC — lowest supported target / pressure test.
- T2: Android 9 (API 28), 2 GB RAM, old WebView/kernel.
- T3: Android 10 (API 29), 2–3 GB, scoped storage/exec rules.
- T4: Android 11 (API 30), 3 GB, baseline emulator.
- T5: Android 12–15 (API 31–35), 3–4+ GB, newest restrictions.
- At least one device per class/vendor where possible; current tested
  devices: Lenovo TB330FU (Android 14, 8 GB, T5), Redmi Note 8 Pro
  (Android 11, arm64, 6 GB, soft keyboard only), and API 26/28/29/30
  x86_64 emulators (temporary x86_64 test build; not real arm64 hardware).

### 14.2 Per-change verification checklist (current practice)

1. Build native binaries and clean APK (`build-apk.sh` / `build-release.sh`).
2. Install on TB330FU (or target device), launch, check crash/logcat.
3. Verify affected exit criteria manually with keyboard/touch/shell commands
   and screenshots.
4. Test dark readability if UI changed (including system night mode off).
5. Measure affected metrics: APK size, cold start (3 runs), PSS/RSS, guest
   storage/RAM if runtime changed.
6. Check layout persistence/lifecycle (force-stop/restart) and storage
   permission flows if touched.
7. Update docs/PROGRESS/plan/report; commit & push; publish release when
   asked.

### 14.3 Needed improvements for Phase 9

- Add repeatable scripts/CI-ish regression checks where possible (build
  size check, APK content audit, basic smoke test) while keeping manual
  real-device validation.
- Track performance budgets per layout (terminal-only vs WebView vs agent).
- Run the remaining real low-end T1–T4 matrix; emulator + Redmi checks are
  complete (see `docs/test-matrix.md`).
- Fix fatal/crash paths under memory pressure and old Android APIs.

---

## 15. Open questions and decisions still needed

These are genuinely undecided or need future work/data:

1. **Backup follow-ups after Phase 7:** snapshot retention/garbage
   collection policy (how many snapshots to keep, chunk GC), graphical
   snapshot browser/restore picker, conflict-resolution UX beyond automatic
   `config` union and manual non-config conflict reporting, and git
   authentication/credential helper UX inside X5. (Store format, delta
   algorithm, git-store sync layout and Phase 7 scope/transport are
   implemented and verified.)
2. **Agent/harness follow-ups after Phase 8:** Luna binary/package and
   manifest details (adapter is ready); harness conversation checkpoint
   beyond saved `resume_argv`/`--session`; graphical task manager; whether
   limits should use cgroups/PSS or finer sampling on low-RAM devices.
3. **Phase 9 budgets and hardware:** exact APK/RAM/startup/battery budgets
   beyond provisional Phase 1 limits; remaining real low-end Android 8+
   arm64 test devices (Redmi Note 8 Pro tested; other T1–T4 devices open).
4. **Phase 10 editable-layer architecture:** the config/theme/layout/
   script/tool layer (JSON files, shell rc, `bin/`) and live reload are
   implemented and device-verified (`docs/phase10-report.md`). Remaining
   open piece: whether/how to build the optional on-device full-source
   edit + Android SDK/Rust/JDK rebuild/install flow, and what size/RAM it
   needs.
5. **Phase 11 snapshot retention:** how many snapshots to keep; whether
   rootfs is ever included beyond the default code/config scope (currently
   excluded by default).
6. **Phase 12 release decisions:** private signing key/keystore setup,
   distribution channel(s) (GitHub only, F-Droid, Play, etc.),
   versioning scheme after phases, monetization model, privacy policy,
   licensing/redistribution review for commercial distribution.
7. **Cloud workspace integration:** plan says custom in-app terminal later;
   protocol/services are still not chosen.
8. **Reported second Android device:** which device/ROM showed the white UI
   and whether it can be tested after the Phase 6.1 fix.

---

## 16. Reference appendices

### 16.1 Documentation index

| Document | Contents |
|---|---|
| `docs/project-report.md` | This full project report |
| `docs/phase1-report.md` | Foundations, prototype, exit criteria |
| `docs/research-report.md` | Runtime option measurements and decision, agent limits |
| `docs/phase2-report.md` | Rust shell, coreutils, terminal, tests, bugs |
| `docs/phase3-report.md` | Tiling GUI, workspaces, launcher, browser shell |
| `docs/phase4-report.md` | Browser pane features/security/memory |
| `docs/phase5-report.md` | GUI/TUI file managers and device storage |
| `docs/phase6-report.md` | proot Alpine runtime, git/nano/Python/OpenCode |
| `docs/phase6-1-report.md` | R8 release optimization, WebP, dark mode, release |
| `docs/phase7-report.md` | Versioned backup store, task state, git sync, measurements |
| `docs/phase8-report.md` | Optional harness registry, agent tasks, resume, RSS/CPU limits, measurements |
| `docs/phase9-report.md` | Performance, terminal/input fixes, release verification, measurements, device matrix |
| `docs/phase10-report.md` | Editable layer, base lock, edit/reload flow, device verification, measurements |
| `docs/user-help.md` | User help: shortcuts, terminal editing, commands, sync, harnesses, troubleshooting |
| `docs/test-matrix.md` | Device classes and checks |
| `docs/commands-minimal.md` | Shell built-ins, `x5` commands, core commands, runtime tools |
| `vendor/README.md` | Vendored binaries, licenses, SHA-256 |
| `rust/x5-proto/README.md` | Historical Phase 1 prototype note |
| `README.md` | Public overview/build/usage/measurements |
| `PROGRESS.md` | Checklist/session log |
| `plan.md` | Original/completed plan, decisions, risks |

### 16.2 Screenshots

In `docs/screenshots/`:

- Prototype: `terminal-prototype.png`, `terminal-prototype-tablet.png`
- Phase 2: shell/script, TUI, resize, tabs, copy/paste, soft keyboard
- Phase 3: panes, resize, workspaces, launcher, browser, restore
- Phase 4: split sites, local tabs, downloads/cookies, tab limit, restore
- Phase 5: GUI files/move/copy/open browser/terminal, TUI, grant storage,
  restore
- Phase 6: nano, git clone/commit, git push/pull, Python, OpenCode
- Phase 6.1: `phase6-1-forced-dark-lightmode.png`,
  `phase6-1-release-tools.png`
- Phase 7: `phase7-backup-status.png`, `phase7-restore.png`,
  `phase7-state-restore.png`, `phase7-sync.png`
- Phase 8: `phase8-status.png`, `phase8-tools.png`, `phase8-harnesses.png`,
  `phase8-freebuff.png`, `phase8-opencode-tui.png`, `phase8-resume.png`,
  `phase8-limits.png`, `phase8-cpu.png`, `phase8-storage.png`
- Phase 9: `phase9-lineedit.png`, `phase9-history.png`, `phase9-reverse.png`
- Phase 10: `phase10-theme-reload.png`, `phase10-shell-reload.png`,
  `phase10-layout-reload.png`, `phase10-base-lock.png`, `phase10-restart.png`
- Phase 11–12: `phase12-lowend-api26/28/29/30-*.png` (x86_64 emulator
  onboarding/self-heal) and `phase12-redmi-{onboarding,terminal,softkeyboard,
  snapshots,alpine,source}.png` (real Redmi Note 8 Pro, soft keyboard only)

### 16.3 Latest release details

| Field | Value |
|---|---|
| Tag / release | `v0.12.0-phase12` |
| Release URL | https://github.com/PX-VOID/X5-workstation/releases/tag/v0.12.0-phase12 |
| Asset | `x5-v0.12.0-phase12-arm64.apk` |
| Size | 5,490,544 bytes (5.24 MiB) |
| SHA-256 | `e639b172bbad630e4326303ba018edeedaeae048ac3a01327292ec00ef7ba08b` |
| Version | versionCode 12, versionName `0.12.0-phase12` |
| Requirements | Android 8.0+ (API 26), arm64-v8a only |
| Signing | Local Android debug key (sideloading; private release key pending decision) |

### 16.4 Key environment/commands

```sh
# Environment (host toolchain in project + SDK in /var/tmp)
. scripts/env.sh

# Build native Rust + debug APK
./scripts/build-apk.sh

# Build optimized release APK
./scripts/build-release.sh

# Install/run on connected device
adb install -r app/build/outputs/apk/release/app-release.apk
adb shell am start -W -n dev.x5.app/.MainActivity

# Guest tools (inside X5 terminal)
apk add --no-cache git nano python3
linux -c 'git --version; python3 --version'

# Backup/sync (inside X5 terminal)
backup add /sdcard/Work
backup snapshot "label"
backup list
backup restore latest
backup remote set /sdcard/x5remote.git main   # or any git URL
backup sync "note"

# Editable layer (inside X5 terminal)
x5 layer status
x5 layer reload
x5 layout list

# Optional harnesses and agent tasks (inside X5 terminal)
x5agent harness list
x5agent harness install opencode
x5agent harness install freebuff
x5agent run --title task -- opencode run "check the tests"
x5agent list
x5agent log <id> --follow
```

---

*End of report. Last updated: 2026-12-31.*
