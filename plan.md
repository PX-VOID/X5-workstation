# X5 Execution Plan

## 1. Product summary

X5 is an Android app that works as a partial OS. It is small and light on
resources, built for restricted devices like Android phones. It gives a full
local Linux-style dev environment: terminal, file manager, browser, and
tiling GUI. It runs AI harnesses and agent tasks, connects to cloud
workspaces later, and keeps a full local backup so tasks can continue.

See the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans (Phases 9–12).

## 2. Locked decisions

Main rules:

- Lightweight first. Use the device resources first.
- Optimized for a keyboard with touchpad. Touch controls second.
- Launching a GUI window from a command saves energy and resources.
- Tiling GUI like i3. Most time is spent in a terminal or file manager.
- Android application first.
- Arm64 only.

## 2. Locked decisions

| Area | Decision |
|---|---|
| Linux base | Own shell. No Linux distro. |
| Terminal | Build our own native terminal view. |
| Browser | Android WebView. |
| GUI shell | In-app tiling over terminal and browser panes. |
| Device control | Standard Android permissions only. No root, no ADB, no Shizuku. |
| Min Android | Android 8 (API 26). |
| First full version | All core parts: terminal, browser, tiling, local sync. |
| Tech stack | Kotlin for app, Rust for native shell and tools. |
| CPU target | ARM64 only (`arm64-v8a`). |
| Shell | POSIX sh-compatible: pipes, redirection, variables, and scripts. |
| Tools in first version | Core file and text commands, git, Python, minimal set. |
| AI harness | Terminal runs agent CLIs and scripts. X5 gives a good environment. |
| File manager | Built-in GUI panel and a terminal tool (TUI). |
| Local backup | Git-like lightweight store with all file changes and current task state, to use less storage. |
| Device sync | Git-based. |
| Cloud workspaces | Custom, in the app terminal. Leave as an open item. |
| Own code edit | Small unchangeable APK base. Everything above it (GUI, terminal, functions) is customizable in code. If that design fails, fall back to source + build on device. |
| Custom scope | Everything: shell, tools, terminal, tiling UI, browser, file manager, theme. |
| Snapshot timing | Before each code change, plus manual. |
| Snapshot scope | App code, config, and user files. |
| Broken state | Boot check, then restart X5 to the last snapshot. |
| Feature order | Full customization and snapshots come after the full build (after Phase 9). |

## 3. Open decisions

These stay open until Phase 1 research gives data. Do not pick early.

1. **Tool runtime. DECIDED in Phase 1.** X5's own shell and core commands
   are native Rust for Android arm64 (bionic). Third-party Linux tools
   (git, nano, Python) run in a proot-style Alpine
   Linux userland. Fallback if arm64 proot fails on a real device: bundle
   static ARM64 Linux binaries. Numbers: `docs/research-report.md`.
   Confirmed on a real arm64 device in Phase 6 (W^X loader + link2symlink).
2. **Cloud workspace integration.** The user will build it custom in the app
   terminal later. Protocol and services are not chosen.
3. **Exact resource limits. TUNED in Phase 8.** Per-agent RSS soft / hard
   caps by total RAM: 200/256 MB on 2 GB, 320/384 MB on 3 GB, 400/512 MB on
   4 GB, 768/1024 MB on 6 GB, 1536/2304 MB above 6 GB (overridable with
   `--soft`/`--hard` or `X5_AGENT_SOFT_MB`/`X5_AGENT_HARD_MB`). Max agents:
   2 on 2 GB, 3 on 3 GB, 4 above. Start at nice +10; soft limit or CPU
   >90% for 30 s → nice +19; hard limit SIGSTOP then SIGKILL after 5 s
   grace; no `RLIMIT_AS`. Details: `docs/research-report.md` Section 5 and
   `docs/phase8-report.md`.
4. **Customization design.** Test if a small unchangeable APK base can hold a
   fully editable layer above it. If not, use source + build on device.
   Prove this in Phase 10.

## 4. Architecture (known parts)

- **Android app (Kotlin).**
  - Main activity with one app window.
  - Tiling layout manager: terminal panes, browser panes, file manager panel.
  - Input layer: keyboard + touchpad first, touch second.
  - Standard Android permissions only.
- **Terminal view (custom native view).**
  - Draws character grid and cursor.
  - Sends key input to the shell process.
  - No external terminal emulator library.
- **Shell (Rust).**
  - POSIX sh-compatible interpreter.
  - Runs built-in commands and external tool binaries.
  - Runs as a native process on Android.
- **Core tools.**
  - File and text commands, minimal set first.
  - git, Python, nano, agent CLIs through the Phase 1 runtime choice.
- **Browser.**
  - Android WebView inside a tile pane.
- **File manager.**
  - GUI panel inside the app window.
  - Terminal tool (TUI) run inside a terminal pane.
- **Local backup.**
  - Git-like lightweight store.
  - Records all file changes and what work was going on.
  - Small storage use.
- **Sync.**
  - Git-based sync of shared directories between connected devices.
- **Immutable base and editable layer.**
  - Small APK base stays fixed: boot, process start, snapshot, health check.
  - Everything above it loads as editable code: GUI, terminal, shell, tools,
    browser, file manager, theme.
  - The user can edit that layer in X5 while using X5.
- **Snapshot store.**
  - Snapshot of app code, config, and user files.
  - Made before each code change and on manual command.
  - Boot health check. On failure, restart X5 at the last snapshot.

## 5. Phases

### Phase 1 — Foundations and research

Goal: Prove the hard parts on a real device before building the full app.

Tasks:

- Create the repository with Android (Kotlin) and Rust project structure.
- Set up the build for `arm64-v8a` only, min API 26.
- Build a test matrix of restricted Android 8+ devices.
- Measure baseline: install size, RAM use, startup time.
- Research task: test the three tool runtime options from Section 3.
  - Try bundled ARM64 binary.
  - Try small proot-style runtime.
  - Try native Android port.
  - Record size, RAM, and startup time for each.
- Prototype: one native Android process launched from Kotlin.
- Prototype: own terminal view drawing a small character grid.
- List the first set of commands for the minimal set.
- Decide the tool runtime from the research data.
- Define memory and CPU limits for agents.

Deliverables:

- Repo skeleton that builds for ARM64.
- Research report with numbers for each runtime option.
- Chosen runtime decision, written in this file.
- Running terminal prototype that shows a prompt.

Exit criteria:

- App builds and starts on a test device.
- Terminal prototype takes input and shows output.
- Runtime decision is recorded with measured numbers.

### Phase 2 — Shell and terminal core

Goal: A working shell in a working terminal.

Tasks:

- Build the Rust shell:
  - Lexer and parser for POSIX sh syntax.
  - Variables, pipes, redirection.
  - Script files and loops/conditionals.
  - Built-ins: `cd`, `export`, `exit`, `pwd`, etc.
  - Process start, job control, signals.
- Build the terminal view:
  - Character grid, cursor, scrollback.
  - ANSI escape codes needed by common CLIs.
  - Keyboard input, including control keys.
  - Copy and paste.
- Implement the minimal core commands in Rust:
  - `ls`, `cat`, `cp`, `mv`, `rm`, `mkdir`, `touch`, `echo`, `grep`,
    `find`, `head`, `tail`, `wc`, `chmod`.
- Connect terminal view to the shell process.
- Set tabs and panes for multiple terminals.

Deliverables:

- Shell that runs scripts and pipes.
- Terminal that runs the shell and shows output.
- Core command set installed.

Exit criteria:

- `ls | grep x > file` works.
- A POSIX sh script runs correct output.
- A TUI program shows on screen and reads keys.

### Phase 3 — Tiling GUI and input

Goal: i3-like layout inside one app window.

Tasks:

- Build the layout manager:
  - Split panes left/right and top/bottom.
  - Resize, move, close, focus panes.
  - Workspaces or tab groups.
- Build the command launcher: start a terminal or browser pane from a
  command.
- Build the input layer:
  - Keyboard + touchpad as the main path.
  - Shortcuts for focus, split, resize, workspace switch.
  - Touch controls second: tap focus, drag split handles.
- Build the top bar / status area (light).
- Save and restore layout across app restarts.

Deliverables:

- Tiling pane manager.
- Keyboard and touchpad control set.
- Saved layout restore.

Exit criteria:

- A user can open 3 panes, split, resize, close, and restore them.
- All core actions work from a keyboard without touch.

### Phase 4 — Browser

Goal: A WebView browser pane that fits the tiling GUI.

Tasks:

- Put Android WebView inside a browser pane.
- Address bar, back/forward, stop, reload.
- Tab handling inside a browser pane.
- Cookies, downloads, file access inside X5 storage.
- Share window controls with the layout manager.
- Limits for low memory devices.

Deliverables:

- Browser pane with address bar and tabs.
- Download and file access setup.

Exit criteria:

- Open two sites in split panes.
- Download a file and see it in the file manager.
- Browser pane works with keyboard navigation.

### Phase 5 — File manager

Goal: Both forms of file manager working.

Tasks:

- GUI panel:
  - Directory tree and list.
  - Open file in terminal or browser.
  - Copy, move, delete, rename, new folder.
  - Keyboard-first navigation.
- Terminal tool (TUI):
  - Text-based two-pane file manager in Rust.
  - Runs inside a terminal pane.
- Shared file operations layer used by both.

Deliverables:

- GUI file panel.
- TUI file manager.
- Shared file operation code.

Exit criteria:

- Move and copy files from both managers.
- Open a file from the manager in a terminal or browser pane.

### Phase 6 — Tools runtime

Goal: git, nano, Python, and agent CLIs run inside the terminal.

Tasks:

- Integrate the runtime chosen in Phase 1.
- Install and check:
  - `git` — clone, commit, pull, push, branches.
  - `nano` — edit a file in a terminal pane.
  - Core file and text commands as needed.
  - Python — run scripts.
- Test harness CLIs:
  - Start from the X5 shell.
  - Terminal input and screen output work.
  - Login and config inside X5.
- Check resource use for each tool. Trim or replace heavy parts.
- Write install and package rules for the runtime.

Deliverables:

- Tool runtime in the app.
- Working git, nano, Python.
- harness running in a pane.

Exit criteria:

- `git clone` and `git commit` work in X5.
- A Python script runs in X5.
- harness start and respond in a terminal pane.

### Phase 7 — Local backup and device sync

Goal: Safe local state and shared directories between devices.

Tasks:

- Build the git-like backup store:
  - Track all file changes with small snapshots/deltas.
  - Record current task state and what work was going on.
  - Restore to any saved point.
  - Small storage use; test with large change history.
- Build git-based sync:
  - Share directories between connected devices.
  - Pull, push, and merge changes.
  - Handle conflicts and offline changes.
  - Sync over local network and through a git remote.
- Add backup and sync commands to the shell.
- Add status UI in the top bar.

Deliverables:

- Local versioned backup with task state.
- Git-based sync across two devices.
- Shell commands and status display.

Exit criteria:

- Restore a file and task state from a backup point.
- Two devices share one directory and see merged changes.
- Backup of many changes uses less space than full copies.

### Phase 8 — AI harness and agent optimizations

Status: **complete** (2026-12-30, real TB330FU; `0.8.0-phase8`). Details:
`docs/phase8-report.md`.

Goal: Make agent CLI work fast, light, and resumable.

Tasks:

- Shell environment for agents: path, env vars, config dirs.
- Task state capture for backup and resume.
- Resource limits from Phase 1: memory and CPU caps per pane/agent.
- Background task run and resume after app restart.
- Log and status view for running agent tasks.
- Check that terminal screen output is correct for agent TUIs.
- Test full flow: start agent, work, close app, reopen, task continues.

Deliverables:

- Agent-ready shell setup.
- Resume and task state support.
- Resource limit controls.

Exit criteria:

- Agent task survives app restart and resumes.
- Memory stays inside the set limit.

### Phase 9 — Performance and testing

Status: **done on TB330FU (T5), API 26/28/29/30 emulators and Redmi Note 8 Pro; other real T1–T4 hardware open**
(2026-12-30, `0.9.0-phase9`). Details: `docs/phase9-report.md`,
`docs/user-help.md`.

Goal: Hardening and measuring the full build before the grand feature.

Tasks:

- Measure and trim: app size, RAM, startup time, battery.
- Test on the full device matrix from Phase 1.
- Fix terminal escape code gaps.
- Fix input bugs across keyboard, touchpad, and touch.
- Write user help: shortcuts, commands, sync setup.

Deliverables:

- Test report with size and speed numbers.
- User help documents.

Exit criteria:

- Build passes the whole device matrix.
- Size and RAM targets set in Phase 1 are met.

### Phase 10 — Full customization

Goal: The user can edit X5's own code and improve X5 while using X5.

Tasks:

- Test the design: small unchangeable APK base, all other parts as an
  editable layer.
  - The base holds only: boot, process start, snapshot, health check.
  - All other parts load from the editable layer: shell, tools, terminal,
    tiling UI, browser, file manager, theme.
- If the design fails, switch to: X5 source on device, build on device,
  install the new build.
- Build the edit-and-reload path:
  - Edit code in a terminal pane or with an editor tool.
  - Reload the changed part without closing the app where possible.
  - If a full rebuild is needed, build and restart from inside X5.
- Make each part editable in turn: theme, tiling layout, terminal view,
  file manager, browser pane, shell, tools.
- Lock the base against edits from the editable layer.
- Record the edit-reload flow in user help.

Deliverables:

- Immutable base with editable layer, or the build-on-device fallback.
- Edit and reload flow for every part.
- Help page on customizing X5.

Exit criteria:

- A change to a theme, a shell command, and a pane layout is made inside X5
  and shows after reload.
- X5 keeps running while a part is edited.
- The base cannot be changed from the editable layer.

### Phase 11 — Snapshots and self-heal

Goal: If a change breaks X5, it restarts at the last snapshot.

Tasks:

- Build the snapshot store:
  - Cover app code, config, and user files.
  - Take a snapshot before each code change.
  - Take a manual snapshot on command or button.
  - Keep storage small (reuse the delta store from Phase 7 where it fits).
- Build the boot health check:
  - Check that the base, editable layer, config, and required files load.
  - Mark a snapshot as good only after a clean boot.
- Build auto restore:
  - On a failed boot or a failed reload, restart X5.
  - Boot to the last good snapshot.
  - Show what changed and what was restored.
- Add snapshot commands and status to the shell and top bar.
- Test broken cases on purpose: bad theme, bad command, broken reload,
  broken config file.

Deliverables:

- Snapshot store for code, config, and files.
- Boot health check with auto restart and restore.
- Snapshot commands and status display.

Exit criteria:

- Break the editable layer inside X5 on purpose. X5 restarts and boots at
  the last good snapshot.
- Manual snapshot and manual restore both work.
- Snapshot storage stays small over many changes.

### Phase 12 — Final integration and release

Goal: Release build with all features.

Tasks:

- Run the full device matrix with customization and snapshots on.
- Recheck app size, RAM, startup time, and battery.
- Write user help: shortcuts, commands, sync setup, customizing, snapshots.
- Prepare the release build for `arm64-v8a`, min API 26.

Deliverables:

- Release build.
- Final test report.
- Complete user help.

Exit criteria:

- All phases pass on the release build.
- Size and RAM targets set in Phase 1 are met.

## 6. Milestones

| Milestone | Phase | Result |
|---|---|---|
| M0 | 1 | Runtime chosen; terminal prototype runs (done on emulator; see Section 9) |
| M1 | 2 | Shell and terminal work (done on real arm64 tablet; see Section 9) |
| M2 | 3 | Tiling GUI and input work (done on real arm64 tablet; see Section 9) |
| M3 | 4–5 | Browser and file managers work (Phases 4 and 5 done on real arm64 tablet; see Section 9) |
| M4 | 6 | git, nano, Python, agent CLIs run (done on real arm64 tablet; see Section 9; release `0.6.1-phase6` published) |
| M5 | 7 | Backup and sync work (done on real arm64 tablet; see Section 9; `0.7.0-phase7`) |
| M6 | 8–9 | Agent harness/resume/limits done in Phase 8 (`0.8.0-phase8`); Phase 9 done on TB330FU (`0.9.0-phase9`, `docs/phase9-report.md`); low-end coverage added in Phase 12 (API 26/28/29/30 emulators + Redmi Note 8 Pro, see `docs/test-matrix.md`), other real T1–T4 hardware open |
| M7 | 10–11 | Own-code editing and snapshot self-heal work |
| M8 | 12 | Final release build with all features |

## 7. Risks

- **Tool runtime size.** Python and Node-based agent CLIs are large. Phase 1
  research decides what fits restricted devices.
- **Arm64 only tools.** Some tools need rebuilds for Android.
- **WebView versions.** Old Android 8 devices may have old WebView. Test
  early.
- **No root.** Some device control stays out of reach by design.
- **Backup store complexity.** Git-like delta storage needs careful design
  for small space use.
- **Open decision on cloud.** Cloud workspace work waits until the user
  defines it.
- **Immutable base design.** A fully editable layer over a fixed APK base is
  not proven yet. Phase 10 tests it; the fallback is build on device.
- **Snapshot storage growth.** Snapshots of code, config, and files can grow.
  Reuse the delta store so space stays small.
- **Self-heal loops.** If a snapshot itself is bad, auto restore can loop.
  Keep more than one good snapshot and stop after one restore per boot.

## 8. Open questions for the user

1. Which cloud workspace services and protocol, when this work starts?
2. Which test devices are available?
3. What RAM and size targets count as "lightweight" for the first release?
4. How many past snapshots should X5 keep at one time?

## 9. Phase 1 results (2026-12-27)

Status: complete on the Android 11 x86_64 emulator and on a real arm64 device
(Lenovo TB330FU, Android 14, 8 GB RAM). Details: `docs/phase1-report.md` and
`docs/research-report.md`. Low-end Android 8+ device checks stay open.

- Repo skeleton builds: Kotlin app + Rust workspace, `arm64-v8a` only,
  min API 26, target API 35. Debug APK 1,162,961 bytes; native prototype
  `libx5proto.so` 295,120 bytes.
- Terminal prototype runs: custom `TerminalView` shows the prompt, takes
  keyboard input and shows output. The native Rust process is a child of the
  Kotlin app. Screenshots: `docs/screenshots/terminal-prototype.png` and
  `terminal-prototype-tablet.png`.
- Baseline on real tablet (Lenovo TB330FU, Android 14): cold start 458-497 ms
  (median 466 ms), app PSS 34,588-35,974 kB, RSS 136,864-137,980 kB.
  Emulator baseline: cold start median 906 ms, PSS 42,796 kB.
- Runtime research on real arm64 tablet:
  - Static busybox: 1.12 MB, 1,604 us startup, 676 kB idle RSS; `sh` works.
  - proot + Alpine: 0.81 MB proot + 8.82 MB extracted rootfs (3.95 MB
    compressed), 9,893 us startup, 2,120 kB idle RSS; Alpine `sh`, `echo`,
    `ls`, `uname`, `apk --version` work. Needs `PROOT_TMP_DIR` and guest PATH.
  - Native bionic Rust binary: 0.30 MB, 9,790 us startup, 3,888 kB idle RSS.
  - Emulator comparison (x86_64 native builds): 652 us / 3,993 us / 3,188 us
    startup; 600 kB / 2,004 kB / 2,948 kB idle RSS. Arm64 proot and
    `busybox sh` abort under emulator ARM translation, but work on the real
    arm64 tablet.
- Runtime decision: native Rust (C) for X5's own shell and commands; proot
  Alpine userland (B) for third-party Linux tools; static bundle (A) as
  fallback. Confirmed on the real arm64 tablet.
- Agent limits set provisionally (Section 3, item 3).
- Device matrix: `docs/test-matrix.md`. First command set:
  `docs/commands-minimal.md`.
- Open: real arm64 device checks, real arm64 baseline measurements, user's
  test device list.

### Phase 2 results (2026-12-27)

Status: complete on the real arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM). Details and evidence: `docs/phase2-report.md`.

- Rust shell (`x5sh` / `libx5sh.so`) implements lexer, parser, expansion,
  pipelines, redirections, scripts (`for`, `while`, `if`, `{}`, `()`),
  command substitution, arithmetic, globbing, built-ins, background jobs and
  job control (`jobs/fg/bg/wait`, Ctrl+C/Ctrl+Z), plus PTY supervisor with
  resize `TIOCSWINSZ` + `SIGWINCH`.
- Rust core commands (`x5core` / `libx5core.so`): `ls cat cp mv rm mkdir
  touch echo grep find head tail wc chmod true false sleep env`.
- Custom terminal view: UTF-8, ANSI/CSI/OSC parser, scrollback, alternate
  screen, 16/256/truecolor SGR, keyboard + soft IME input, copy/paste,
  selection, scroll, resize.
- App: tabs (`sh N`, `+`, long-press close; `Ctrl+Shift+T/W`, `Ctrl+Tab`,
  `Alt+1..9`), one shell process per tab (3 processes at idle prompt).
- Phase 2 test tool `x5-tui-test` (`libx5tuitest.so`): raw mode, alternate
  screen, keys, color, size-aware box with `SIGWINCH` redraw.
- Bugs fixed on device: word-selection copy truncated by touch jitter;
  background job exit 148 after `fg`→Ctrl+Z→`bg` (non-interactive
  `WUNTRACED`); clean build required to avoid stale APK bytes.
- Exit criteria: `ls | grep x > result` + `cat result` OK; POSIX script
  (`for`/`if`/`while`/arithmetic) output correct; TUI demo shows and reads
  keys. Verified copy/paste, drag selection, double-tap clear, tabs/close,
  resize/SIGWINCH, Ctrl+C/Ctrl+Z/jobs/fg/bg/wait, soft keyboard typing/
  Backspace/Enter. Screenshots in `docs/screenshots/phase2-*.png`.
- Measurements (final clean build): APK 1,450,262 bytes; cold start 541,
  539, 532 ms (median 539 ms); at prompt app PSS 38,101 kB / RSS 138,016 kB,
  total with supervisor + shell PSS ~39.9 MB / RSS ~146.1 MB, 3 processes.
  Phase 1: APK 1,162,961 bytes, median 466 ms, PSS 34.6-36.0 MB.
- Open: low-end Android 8+ devices, full-screen rotation, IME compose/paste;
  remove `libx5tuitest.so` at release; `x5-proto` can be dropped from the
  workspace.
- Next: Phase 3 tiling GUI and input (layout manager with panes, splits,
  focus/resize/close, workspaces/tab groups, launcher, keyboard/touchpad
  shortcuts, top bar, layout save/restore).

### Phase 3 results (2026-12-27)

Status: complete on the real arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM). Details and evidence: `docs/phase3-report.md`.

- Tiling manager: binary split tree per workspace (`Layout.kt`), custom
  `PaneContainer` draws pane rectangles/dividers directly; split
  left/right/up/down, directional focus, 5%-step keyboard resize, divider
  drag, swap/move (`Ctrl+Alt+Shift+dir`, `Alt+X`), close pane/workspace;
  Android default focus highlight disabled so only the blue pane border shows
  focus.
- Workspaces replace Phase 2 tabs: top-bar chips (`N sh|web|mix [Np]`),
  `Ctrl+Shift+T`, `Alt+1..9`, `Ctrl+Tab`/`Ctrl+Shift+Tab`, chip long-press
  closes; hidden workspaces keep layout and start shells lazily.
- Panes: terminal (`TerminalView` + `ShellProcess`) and minimal browser
  (`WebView` + URL bar, `Ctrl+L`, home page); Phase 4 expands the browser.
- Launcher: in-app overlay (`Alt+P`, `Ctrl+Shift+P`, top-bar `:`) and Rust
  shell builtin `x5` over loopback `ControlServer` with per-shell token env
  (`X5_CTL_PORT`/`X5_CTL_TOKEN`); `x5 help` and `x5 workspace new` device
  tested. `INTERNET` permission added.
- Persistence: `layout_v1` JSON in SharedPreferences `x5_state` restores
  workspaces, split tree/ratios, pane kinds, browser URL, active workspace
  and focused leaf across force-stop/relaunch.
- Exit criteria: 3 panes split/resized/closed/restored and all core actions
  driven keyboard-only on TB330FU; touch tap focus, divider drag and task
  resize reflow also verified. Screenshots: `docs/screenshots/phase3-*.png`.
- Measurements (final clean build, restored 3-pane layout with WebView):
  APK 1,487,230 bytes; cold start 1062/1051/1060 ms (median 1060 ms, restored
  3 panes + WebView); app PSS 97,645 kB / RSS 225,232 kB, 5 processes
  (2 terminal pairs), total PSS ~99.8 MB (WebView dominant); single terminal
  workspace still 3 processes.
- Open: full-screen/rotation, low-end Android 8+ devices, physical touchpad;
  browser pane is minimal until Phase 4; no dedicated close-workspace
  shortcut (long-press chip or `Ctrl+Shift+W` panes); `libx5tuitest.so`
  still shipped in debug APK; `x5-proto` still in workspace.
- Next: Phase 4 browser (full navigation, address bar, tabs inside browser,
  cookies/downloads/storage, memory limits).

### Phase 4 results (2026-12-27)

Status: complete on the real arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM). Details and evidence: `docs/phase4-report.md`.

- `BrowserPane.kt`: Back/Forward/Reload-Stop toolbar, URL/search bar, 2dp
  loading progress bar, horizontal tab strip (lazy WebViews, `MAX_TABS = 6`,
  hidden tabs paused), dark home page, transient status bar.
- Storage & security: HTTP/HTTPS (up to 5 manual redirects with
  `CookieManager` cookies) and `data:` downloads into `files/Downloads/`
  with atomic `.part` rename, `Content-Disposition` filename parsing, and
  `MimeTypeMap` fallback extension. `~/path`, `/path`, and `file://` are
  strictly confined to `activity.filesDir` in both `resolveUrl` and
  `shouldOverrideUrlLoading`. File chooser wired via `MainActivity`.
- Cookies & memory: `CookieManager` flushed on pane hide, `onPause`,
  `destroy`, and `TRIM_MEMORY_UI_HIDDEN`; persisted across force-stop.
  `onTrimMemory` clears hidden-tab caches at `RUNNING_LOW` (10) and
  destroys hidden-tab WebViews (preserving URLs for lazy reload) at
  `RUNNING_CRITICAL` (15) / `>= MODERATE` (60).
- Controls & persistence: `Ctrl+L/T/W/R/[/]/PageUp/PageDown`, `F5`, `Esc`
  (blur URL bar or stop loading); launcher/`x5` commands `tab`, `back`,
  `forward`, `reload`, `stop`, `home`, `close-tab`. Immediate `onStateChanged`
  persistence of browser tabs/URLs/active tab into `layout_v1`.
- Bugs fixed on device: arbitrary `file://` access; URL bar overwritten by
  attachment downloads; Back/Forward skipping immediate persistence;
  `download.bin` fallback for `data:` downloads; unwanted IME popup on
  browser split with URL.
- Exit criteria: two sites (`example.com` + `iana.org/domains/reserved`) in
  split panes; `data:` (`download.txt`) and HTTP (`x5-http-dl.txt` with
  cookie forwarding) downloads verified in X5 terminal (`Downloads/`);
  keyboard-only browsing verified. Screenshots: `docs/screenshots/phase4-*.png`.
- Measurements (final clean build, restored 3-pane layout with 1 terminal +
  2 live WebViews): APK **1,512,078 bytes**; cold start 1531/1519/1587 ms
  (median **1531 ms**); app PSS **104,211 kB** / RSS **236,584 kB**,
  terminal pair PSS 1,796 kB / RSS 8,184 kB, **3 processes** total,
  total PSS ~**106.0 MB** / RSS ~**244.8 MB**.
- Open: GUI/TUI file manager (Phase 5), end-to-end system file picker
  test, download cancel UI, low-end Android 8+ WebView tuning, physical
  touchpad.
- Next: Phase 5 file manager (shared file operations layer, GUI panel, and
  Rust two-pane TUI file manager).

### Phase 5 results (2026-12-27)

Status: complete on the real arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM). Details and evidence: `docs/phase5-report.md`.

- Shared layer: new `rust/x5-fs` crate (pure `std`): `list_dir`, `make_dir`,
  recursive `copy_entry`/`move_entry` with unique-name suffixes and
  copy-into-self guard, `rename_entry`, recursive `remove_entry`, plus
  size/mtime/TSV helpers. The GUI and TUI use the same code.
- TUI: `rust/x5-fm` (`libx5fm.so`, 381,800 B) two-pane manager with Tab
  pane switch, `j/k`/arrows, `h/l`/Enter, hidden toggle, `c` copy, `m`
  move, `n` mkdir, `r` rename, `d` delete, `b` open in browser, `q` quit;
  wired as `x5fm`/`fm` in `x5sh`. Same binary serves the GUI through
  `--op <list|mkdir|copy|move|rename|delete>`.
- GUI: `FileManagerPane.kt` (toolbar, path bar, bookmark/child tree, file
  list, inline mkdir/rename/delete prompts, touch action row) plus
  `FileOps.kt` bridge and `StorageAccess.kt`. Top-bar `F+`, launcher and
  `x5` commands `files`/`fm [path]`, open selected file in browser or a
  terminal at the selected directory; current path persists in
  `layout_v1`.
- Direct device storage: `MANAGE_EXTERNAL_STORAGE` (standard All Files
  Access Settings intent) on Android 11+, legacy storage permissions on
  8–10, `MediaStore.Downloads` fallback on API 29+, `filesDir` fallback;
  browser downloads save to the real device `Download/` when granted and
  `file://` access allows granted shared storage. No root, ADB or
  Shizuku.
- Bugs fixed on device: stale top status after fm navigation; operation
  message replaced by the listing refresh; `focus fm:0` label for
  `/storage/emulated/0`.
- Exit criteria: GUI and TUI both move and copy real files under
  `/storage/emulated/0` (verified with `adb shell`), both open files in a
  browser pane and terminals at the selected directory, and layout/path
  restore after force-stop. Screenshots: `docs/screenshots/phase5-*.png`.
- Measurements (final clean build, restored 2-pane terminal + GUI file
  manager layout): APK **1,751,008 bytes**; cold start 967/985/997 ms
  (median **985 ms**); app PSS **43,611 kB** / RSS **150,200 kB**,
  terminal pair PSS **1,852 kB** / RSS **8,012 kB**, **3 processes**,
  total PSS ~**45.5 MB** / RSS ~**158.2 MB**.
- Open: PDF rendering from `file://` (WebView limitation), multi-select,
  copy progress/cancel, SAF for non-storage providers, expandable tree,
  low-end Android 8+ device checks.
- Next: Phase 6 tools runtime (proot Alpine userland, `git`, `nano`,
  Python, CLIs).

### Phase 6 results (2026-12-28)

Status: complete on the real arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM). Details and evidence: `docs/phase6-report.md`.

- Runtime: Alpine 3.20.9 minirootfs (3,949,657 B asset) extracted once to
  `files/alpine` by `LinuxRuntime.kt`; `rust/x5-linux` (`libx5linux.so`)
  launches Termux proot 5.1.107.106 with `-0 -l`, binds `/dev /proc /sys`,
  `X5_HOME`, `linux-home:/root`, `X5_STORAGE`/`/sdcard`; `x5sh` dispatches
  Linux tools (`git`, `nano`, `python3`, `apk`, ...) and `linux`/`alpine`.
- Android 10+ fixes: proot dynamic loader from `nativeLibraryDir` via
  `PROOT_LOADER`, `libtalloc.so` NEEDED normalisation, link2symlink
  (`PROOT_L2S_DIR=rootfs/.l2s`) for SELinux, canonical cwd mapping
  (`/data/user/0` vs `/data/data`), and parent-side foreground pgrp to
  stop the `SIGTTOU` race in interactive tools.
- Tools: `apk add --no-cache git nano python3` installed 44 packages
  (~68 MiB, ~70.7 MB on disk): `git 2.45.4`, `nano 8.0`, Python
  `3.12.13`. Verified HTTPS clone, commit, branch, bare-remote push/pull;
  interactive nano edit/save in `/root/p6-edit.txt`; Python script output
  and file write.
- Harness: OpenCode `1.19.6` standalone musl binary (installed via npm,
  then node/npm, duplicate glibc variant and caches removed) starts in a
  terminal pane, takes input and answered `Hi! How can I help you today?`
  with its built-in free model. Provider login/config is user-managed
  inside X5. Claude Code (326.7 MB) and freebuff (137 MB glibc binary
  failed under gcompat) were removed during trimming.
- Exit criteria: `git clone`/`git commit` work in X5; Python script runs
  in X5; harness starts and responds in a terminal pane. Screenshots:
  `docs/screenshots/phase6-*.png`.
- Measurements (final clean build, terminal layout): APK **6,134,311
  bytes** (+4,383,303 B vs Phase 5, mostly the rootfs asset); cold start
  774/697/725 ms (median **725 ms**); terminal-prompt app PSS **38,113
  kB**, terminal pair PSS 1,825 kB, total PSS ~**39.0 MB** / RSS ~**154.5
  MB**, 3 processes. Guest startup: git ~0.01 s, nano ~0.00 s, python3
  ~0.07 s, opencode --version 1.64 s; python3 process PSS ~7.0 MB.
  On-device rootfs + home with OpenCode kept ~296 MB (~70.7 MB without
  OpenCode; OpenCode binary 208.8 MiB); OpenCode is heavy in RAM (~0.8 GB
  starting, ~1.86 GB after one response) and optional/on-demand.
- Open: OpenCode RAM/size on low-RAM devices, provider login in X5,
  W^X loader dependency on future Android policy, low-end Android 8+
  device checks.
- Next: Phase 7 local backup and device sync.

### Phase 6.1 results (2026-12-28)

Status: complete on the real arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM). Details and evidence: `docs/phase6-1-report.md`.

- Release `0.6.1-phase6` (versionCode 7): R8 minify + `shrinkResources`,
  ProGuard rules, local debug-key signing for sideload; `scripts/build-release.sh`
  produces `app-release.apk` **5,011,697 B** (4.78 MiB, SHA-256
  `37a32e30aee6ba43988076d26c03eaa02d64dac93a5743951022fd59f8176a68`),
  down from 6,134,311 B Phase 6 debug (-18.3%). `classes.dex` 156,784 B raw
  / 77,858 B compressed; 16 PNG icons → WebP (resources 90,913 → 28,744 B);
  `libx5tuitest.so` no longer built/packaged; Alpine asset remains 3.95 MB
  (78.4% of APK).
- UI/perf: `TerminalView.onDraw` reuses a `CharArray` (no per-run
  `StringBuilder`); layout saves use `SharedPreferences.apply()`.
- Forced dark mode/readability: explicit dark theme palette and platform
  control/text colors in `styles.xml`; `values-v27`/`values-v29` variants
  disable light nav bar, OEM `forceDarkAllowed`, and system-bar contrast
  enforcement; `MainActivity` forces `UI_MODE_NIGHT_YES` in
  `attachBaseContext` and API 31+ `UiModeManager.setApplicationNightMode`;
  window/status/nav colors and dark selection highlights set explicitly;
  WebView uses algorithmic darkening (API 33+) / `forceDark` (API 29+) and
  `color-scheme: dark`. Verified with Android `cmd uimode night no`:
  terminal, browser and file manager remain dark/readable
  (`docs/screenshots/phase6-1-forced-dark-lightmode.png`).
- Release verification on TB330FU: git 2.45.4 and Python 3.12.13 run in the
  release build (`docs/screenshots/phase6-1-release-tools.png`); 3-pane
  layout restore works; guest caches cleaned (rootfs 277 MB + home 17 MB
  with optional OpenCode retained; tools-only ~70.7 MB).
- Measurements (release): cold start terminal-only 346/347/332 ms (median
  **347 ms**; restored 3-pane WebView+FM layout median **704 ms**);
  terminal-prompt PSS **~27.1 MB** total (26,198 kB main + 872 kB helper),
  vs ~39.0 MB in Phase 6.
- Release published: GitHub `v0.6.1-phase6` with
  `x5-v0.6.1-phase6-arm64.apk`.
- Open: private release key for store distribution, OpenCode RAM/size on
  low-RAM devices, provider login in X5, W^X loader dependency on future
  Android policy, low-end Android 8+ device checks.
- Next: Phase 7 local backup and device sync.

### Phase 7 results (2026-12-29)

Status: complete on the real arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM). Details and evidence: `docs/phase7-report.md`.

- New pure-`std` + `libc` Rust crate `rust/x5-backup/` (`libx5backup.so`
  472,976 B) with Gear content-defined chunking (16–256 KiB chunks,
  64-byte window), SHA-256 content-addressed object store under
  `$X5_HOME/x5-backup` (`X5_BACKUP_DIR` override), snapshot manifests,
  selectable paths config and millisecond snapshot ids.
- Commands: `add remove paths snapshot/snap list restore status remote
  set/show sync [--pull|--push] pull push init help`. Snapshots capture
  selected files plus `x5-state` (layout/workspaces/tabs, terminal
  cwd/history, agent metadata) and exclude Linux rootfs + backup store by
  default. Restore validates manifest paths first, refuses `/`, rootfs and
  paths outside selection/symlink escapes, restores files atomically, and
  finalizes local state before asking the app to restore task state.
- Task state: app control commands `state-dump`/`state-restore`/
  `backup`/`backup-refresh`; `MainActivity` writes/restores `x5-state` and
  per-pane terminal history files (`files/history/term-*`,
  `X5_HISTORY_FILE`), seeds histories on restore; top bar shows compact
  `bk` status and `BK` detailed notice.
- Git sync: backup store is a git repo; sync uses Alpine `git` via
  `X5_LINUX_BIN` to pull/merge/push user-chosen remotes (local/LAN bare
  repos, GitHub/self-hosted URLs). Immutable chunks + unique snapshot ids
  merge concurrent devices cleanly; `config` conflicts resolve by path
  union; other conflicts abort and report files. Local commits occur before
  network access; failures record `last_sync=error:` while offline changes
  stay committed, and later successful sync clears it. Local `/sdcard` bare
  remotes work via automatic global git `safe.directory`.
- Bugs fixed: proot `/sdcard` dubious ownership; SIGPIPE handling;
  `latest` sorted fallback after remote pulls; state-restore ordering that
  killed the restore shell before output/status.
- Exit criteria verified: host integration test (2 MiB file edit adds only
  256 KiB; state dump/restore; two-store bare-remote merge/config union;
  safety refusals; offline error/recovery) and real device release
  (`0.7.0-phase7`, versionCode 8): delta snapshot 187.4 KiB → 628 B new
  chunks; file restore; state restore 2 panes + workspace 2 → 1 workspace /
  1 pane (`state=yes`); two stores synced through bare remote on
  `/sdcard/Download/x5remote.git` with merged restore containing both
  devices' files. Screenshots: `docs/screenshots/phase7-*.png`.
- Measurements (release, terminal-only): APK **5,267,243 B** (SHA-256
  `714696a3b7572e9220441080965514951d0704c76ef50e2296793ab3079e36f5`,
  +255,546 B mostly `libx5backup.so`); `classes.dex` 165,876 B raw /
  82,309 B deflated; cold start 425/404/406 ms (median **406 ms**); PSS
  **27,432 kB** at terminal prompt. Published GitHub release
  `v0.7.0-phase7` with asset `x5-v0.7.0-phase7-arm64.apk`.
- Open: `x5sh` arrow-key history line editing (history is captured/seeded),
  chunk garbage collection/retention policy, manual resolution for non-config
  merge conflicts, graphical snapshot picker, `X5_BACKUP_DIR` alternate
  stores not reflected in default top-bar status, low-end Android 8+
  device checks.
- Next: Phase 8 AI harness and agent optimizations.

### Phase 8 results (2026-12-30)

Status: complete on the real arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM). Details and evidence: `docs/phase8-report.md`.

- New pure-`std` + `libc` Rust crate `rust/x5-agent/` (`libx5agent.so`
  459,328 B raw / 240,036 B deflated): on-demand harness registry and
  background agent task runner. No harness binary or credential is bundled
  in the APK/rootfs.
- Harnesses: optional pinned installers `opencode` (standalone musl
  `1.19.6`; `2.6.7` pin also recorded) and `freebuff` (`0.2.39` glibc/Bun
  with private glibc `2.44` loader under its harness dir, avoiding Alpine
  `gcompat`). All install under `linux-home/.x5/harnesses` with checksum
  verification; config under `linux-home/.config`. `luna` adapter/stub plus
  custom `harness.json` discovery support future Luna/custom harnesses.
  Commands: `x5agent harness list|info|env|preflight|install|update|uninstall`.
- Agent-ready env: guest PATH starts with `/root/.x5/bin:/root/.local/bin`;
  exports `X5_AGENT_HOME`, `X5_HARNESS_HOME`, `X5_HARNESS`, XDG config/
  cache/data/state dirs and per-harness config env; managed wrappers and
  OpenCode legacy `/root/.local/bin` + `/usr/local/bin` fallback.
- Task runner: `x5agent run/list/status/log/stop/kill/resume/resume-argv/
  remove`; JSON task metadata in `linux-home/.x5/agents/*.json`, logs in
  `.x5/agents/logs/*.log`; `x5 agent`/`x5 agents` and `x5agent`/`agent`
  forwarding in `x5sh`; top-bar `ag` summary and `AG` detailed notice.
  Per-task `flock` prevents duplicate supervisors.
- Resume and backup state: `MainActivity` calls `x5agent resume all --quiet`
  at startup; stale running/queued tasks resume (`resumes` incremented,
  `attempt=2`). `state-dump`/`state-restore` now copy agent JSON metadata and
  capped log tails.
- Resource limits: RAM-tuned soft/hard RSS defaults (8 GB: 1536/2304 MB,
  max 4 agents), nice +10 start, soft limit nice +19, hard limit SIGSTOP
  + 5 s grace then SIGKILL, CPU >90% for 30 s → nice +19; no `RLIMIT_AS`.
  `--soft`/`--hard` and `X5_AGENT_SOFT_MB`/`X5_AGENT_HARD_MB` overrides.
- Terminal/harness support: bracketed paste, colon-form SGR colors and
  DCS/APC/PM/SOS skip in `TerminalView`; `ShellProcess.applyNativeEnv`
  shares app/native env; `LinuxRuntime` creates agent/harness layout and
  wrappers.
- Exit criteria verified on TB330FU release: OpenCode `1.19.6` TUI answered
  in a terminal pane (`phase8-opencode-tui.png`), headless `run` and
  `--version` measured; Freebuff `0.2.39` `doctor` passed 7 checks
  (`phase8-freebuff.png`, `phase8-harnesses.png`); task survived
  `am force-stop` + relaunch and resumed (`phase8-resume.png`); 310 MB task
  killed under 100 MB hard cap after SIGSTOP grace
  (`phase8-limits.png`); soft limit nice +19 and CPU >90% → nice +19
  verified (`phase8-cpu.png`); harness list/preflight/update/uninstall and
  state-dump/restore verified; legacy fallback smoke-tested.
- Measurements (release, terminal-only): APK **5,512,440 B** (SHA-256
  `ebe8b279fef01e522e344c7d2b2f8e66b17c6db26d3a72e5e42e68ea5e043643`,
  +245,197 B mostly `libx5agent.so`); `classes.dex` 174,296 B raw /
  86,321 B deflated; 10 native libs; cold start 393/389/392 ms (median
  **392 ms**); PSS **26,122–26,266 kB** (~26.2 MB, 3 processes) at terminal
  prompt.
  On-device harness storage with both installed: OpenCode 209 MB + config
  14.3 MB, Freebuff 134 MB + config 7.5 KB; `/root` total 354.8 MB.
- Published GitHub release `v0.8.0-phase8` with asset
  `x5-v0.8.0-phase8-arm64.apk`; screenshots `docs/screenshots/phase8-*.png`
  (tools, harnesses, OpenCode TUI, resume, limits, CPU throttle, storage,
  status/freebuff).
- Open: resume restarts saved argv/`resume_argv` (harness conversation
  checkpoint depends on `--session`/harness support); limits are `/proc`
  RSS sampling not cgroups; harnesses remain large optional downloads;
  Luna adapter awaits Luna binary/package; agent UI is top-bar status + CLI;
  low-end Android 8+ device checks remain for Phase 9.
- Next: Phase 9 performance and testing.

### Phase 9 results (2026-12-30, TB330FU part)

Status: done on the real arm64 tablet (Lenovo TB330FU, Android 14, 8 GB
RAM); low-end Android 8–11 first-test hardware remains unavailable. Details:
`docs/phase9-report.md` and `docs/user-help.md`.

- Shell line editor (`rust/x5-shell/src/lineedit.rs`): shell switches its PTY
  between edit (raw/no-echo) and cooked mode around each prompt; arrow keys,
  `Home/End`, `Ctrl+A/E/B/F/K/U/W`, `Alt+B/F/D/Backspace`, `Delete`, UTF-8,
  history Up/Down with draft restore, 200-entry cap, per-pane history file;
  5 unit tests pass.
- Terminal view: reverse video (`SGR 7/27`) and saved cursor attributes, real
  tab stops (`ESC H`, `TBC`, `CHT`, `CBT`), `CSI a/e/``/I/Z`, `ESC Z` reply,
  ignore private SGR forms, right-margin cursor clamp; key mapping for
  `Ctrl+Left/Right`, `Ctrl+Del`, `Alt+*`, and vertical touch scroll direction
  fix.
- Device verified on release `0.9.0-phase9` (versionCode 10): line editing,
  history recall/append, `Ctrl+C`, `Ctrl+L`, reverse video; screenshots
  `docs/screenshots/phase9-{lineedit,history,reverse}.png`.
- Repeatable checks: `scripts/verify-release.sh` (APK size budget, required/
  forbidden entry audit, version/minSdk via `aapt2`, optional host `cargo
  test --workspace` and device launch/smoke). PASS with `--tests --device`.
- User help `docs/user-help.md` covers first start, panes/workspaces,
  terminal line editing, shell and `x5` commands, browser, file managers,
  Alpine tools, backup/sync, harnesses and agent tasks/limits, storage
  paths, troubleshooting.
- Measurements (release): APK **5,518,772 B** (SHA-256
  `d0449ffb64883b48b84f4b1a862d3051c086666df38134cba308aca1479c34c7`,
  +6,332 B over Phase 8); `classes.dex` 175,668 B raw / 87,057 B deflated;
  cold start 421/454/419 ms (median **421 ms**); terminal-only PSS
  **25,627 kB** / RSS **135,492 kB** (3 processes); terminal+browser home
  70,820 kB PSS; +file manager 73,983 kB PSS; restored 3-pane launch
  1,256 ms.
- Open at Phase 9: low-end T1–T4 real hardware, battery profiling, agreed
  low-end budgets, wrapped-long-line editing/Tab completion, shell
  functions/case/heredocs. Phase 12 later added API 26/28/29/30 emulator
  and Redmi Note 8 Pro checks plus a modeled batterystats result; other real
  T1–T4 hardware and physical battery measurement remain open.
- Next: Phase 10 full customization.

### Phase 10 results (2026-12-31, host + TB330FU)

Status: **done** on the available arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM) and host tests. Build: `0.10.0-phase10` (versionCode 11),
`arm64-v8a` only, `minSdk 26`, `targetSdk 35`. Details:
`docs/phase10-report.md`, `docs/user-help.md`; screenshots
`docs/screenshots/phase10-*.png`.

- Architecture: immutable read-only APK/native libraries as base plus an
  editable layer at `files/linux-home/.x5/layer` (guest `/root/.x5/layer`,
  `$X5_LAYER_DIR`). Defaults are seeded on first launch; no AndroidX or
  third-party dependencies were added. Base manifest
  `files/x5-base.lock.json` records SHA-256 for the APK and 10 native
  libraries (11 entries), is rewritten with owner write on app upgrade
  then made read-only, and is checked by `x5 layer verify`/`base`.
  `X5_BASE_LOCKED=1` is exported to native and guest shells.
- Editable layer files:
  - `theme.json` — 12 `#RRGGBB` colors (`bg`, `fg`, `cursor`, `selection`,
    `top_bar`, `panel`, `panel_alt`, `raised`, `border`, `muted`, `accent`,
    `warn`) applied live to terminal, top bar, workspace chips, launcher,
    pane borders, browser chrome and file manager chrome.
  - `terminal.json` — `font_size` (8–32), `scrollback` (100–10000) and
    optional 16-color `palette`; `TerminalView.applyTheme()` recomputes cell
    metrics, resizes live channels, trims scrollback and repaints.
  - `layout.json` + `layouts/*.json` — live tiling layout is primary
    persisted layout (migrating pre-Phase-10 SharedPreferences layout);
    presets `single`, `dev`; `x5 layout list|save [NAME]|load NAME|reload`.
    Layout reload applies the new workspace tree live.
  - `browser.json` — search template (`{q}`), home URL, user agent;
    applied to live WebViews/tabs.
  - `files.json` — `show_hidden`, `start_path`.
  - `shell/rc.sh` — sourced by `x5sh` at start, auto-reloaded when mtime/
    size changes before prompts, or immediately by `layer reload`;
    `shell/guest-rc.sh` used as interactive Alpine `ENV`.
  - `bin/` — executable POSIX-sh scripts (run via `/system/bin/sh`) or
    native ELF binaries, first on native PATH and guest
    `/root/.x5/layer/bin`; overrides core/applet/backup/fm/linux dispatch.
- Shell additions: `alias`/`unalias` builtins with word expansion,
  `layer` builtin (`status|reload|edit REL|path|list|base|verify|help`)
  using the existing loopback control channel, and layer-bin resolution.
- App controls/UI: `x5 layer [status|reload|base|verify|list|edit REL]`
  and `x5 layout [list|save [NAME]|load NAME|reload]`; top-bar `LY` button
  reloads the layer; `x5 layer edit` and `layer edit` enforce canonical
  path confinement and reject `..`/absolute escapes with
  `path escapes editable layer; base is locked`; reload reports config
  errors without stopping X5.
- Tests: `scripts/test-layer.sh` checks default JSON templates, rc env +
  aliases, layer bin scripts and tool override, runtime alias builtin,
  path confinement/base-lock guard, and interactive live rc auto-reload;
  wired into `scripts/verify-release.sh --tests` alongside `cargo test
  --workspace`; PASS. Fixed `verify-release.sh` aapt2 `head` SIGPIPE under
  `pipefail`.
- Device verification (TB330FU, release, upgraded from Phase 9): `x5 layer
  status` shows paths, `x5 layer verify` reports `base: locked and verified
  (11 immutable entries)`; `x5 layer edit ../escape` rejected; wrote
  `theme.json` from the X5 terminal and `x5 layer reload` changed the
  live theme (same app pid); added alias to `shell/rc.sh` and
  `layer reload`/auto-reload applied it (`p10` printed `phase10-alias-ok`)
  and seeded `x5-example` ran from layer `bin/`; wrote a 2-pane horizontal
  `layout.json` and `x5 layer reload` applied it live (same pid 29375);
  `x5 layout save p10split`/`load single`/`load p10split` worked;
  force-stop/relaunch restored custom theme + 2-pane layout + alias and
  base still verified.
- Exit criteria: theme, shell command and pane layout changes made inside
  X5 showed after reload; X5 stayed running during edits (pid unchanged for
  theme/shell/layout reloads); base cannot be changed from the editable
  layer (OS read-only APK + manifest verify + path confinement).
- Measurements (release): APK **5,535,576 B** (SHA-256
  `de398df1d12cd38fea24b7e0855e059c267c9b77b1650586ae274df29c563031`,
  +16,804 B over Phase 9); `classes.dex` 197,144 B raw / 96,471 B deflated;
  cold start 320/332/340 ms (median **332 ms**, restored 2-pane custom
  layout); PSS **27,811 kB** / RSS **133,908 kB**.
- Open/deferred: optional on-device full-source editing and on-device
  Android SDK/Rust/JDK rebuild/install flow is not implemented; compiled
  Kotlin/Rust source remains part of the host-built APK base (Phase 12
  added fetch/edit/status and clear missing-tool refusal; full on-device
  build is blocked by x86_64-only official SDK/NDK host tools). Phase 12
  added low-end emulator + Redmi verification; other real T1–T4 hardware
  and physical battery measurement remain open. Layout reload rebuilds panes
  (old pane processes close); theme/config/shell reloads keep shells
  running.
- Next: Phase 11 snapshots and self-heal.


### Phase 11 results (2026-12-31, host + TB330FU)

Status: **done**; shipped in `0.12.0-phase12` (versionCode 12). Report:
`docs/phase11-report.md`.

- Dedicated self-heal store `files/x5-selfheal` reuses the Phase 7 Rust
  delta engine via `x5backup --store`; snapshots cover only the editable
  layer and omit app task state (`X5_HOME` unset in child env). Retention
  default 5 via `files/x5-selfheal/keep`; `x5backup prune` added.
- `Snapshots.kt`, `Layer.kt` health checks and defaults repair, boot/reload
  self-heal in `MainActivity.kt`; clean boot/reload snapshots when changed;
  boot restores last good or defaults, records heal and shows a notice.
- `x5 snapshot status|take|list|restore|keep|prune|health`; top-bar `SN`
  (tap take, long-press status) and `?` guide; status line snapshot summary.
- First-run onboarding wizard writes theme/layout/aliases and reloads live;
  `x5 setup [reset|guide]`. Fixed a `FrameLayout.LayoutParams` crash found
  during device verification.
- Device verified: manual snapshot + broken theme reload auto-restore,
  broken JSON boot auto-restore, `SN` tap/long-press, `?` guide, fresh
  onboarding complete; screenshots `docs/screenshots/phase11-*.png`.
- Host `scripts/test-snapshots.sh` PASS (delta objects <100 KB for repeat
  snapshot, restore changed/missing files, prune keep/dry-run, state
  untouched); wired into `verify-release.sh --tests`.

### Phase 12 results (2026-12-31, host + TB330FU)

Status: **done**; release `0.12.0-phase12` (versionCode 12),
`arm64-v8a`, minSdk 26, targetSdk 35. Report: `docs/phase12-report.md`.

- On-device source: `SourceTools.kt`, `x5 source
  status|fetch|edit|build|install|log`, `scripts/on-device-build.sh`
  (`--check`), `docs/on-device-source.md`. Fresh device verification:
  build before fetch refused, fetch cloned in ~8 s, status showed
  `rootfs=ready git=yes java=no gradle=no rust=no sdk=missing`, build
  refused naming missing optional tools. No JDK/SDK/NDK/Rust bundled.
- Rootfs trimmed (unused OpenSSL engine/module dirs + unused Alpine keys)
  and recompressed: asset 3,949,657 → 3,882,746 B; APK 5,535,576 →
  **5,490,544 B** (5.24 MiB, SHA-256
  `e639b172bbad630e4326303ba018edeedaeae048ac3a01327292ec00ef7ba08b`).
  Fresh extraction + `apk add --no-cache git` (22 MiB, 27 packages) verified.
- Docs/guide site in `docs/` (`index.html`, `style.css`, `.nojekyll`) with
  features, guide, customization, snapshots/self-heal, commands, download
  and links; published with GitHub Pages from `main` `/docs`
  (https://px-void.github.io/X5-workstation/).
- Fresh-clear measurements: cold start 355/347/360 ms (median 355 ms;
  first launch with onboarding 1,044 ms); PSS 28,625 kB / RSS 134,888 kB,
  terminal only; snapshot store 2 snapshots/8.7 KB after setup.
- `verify-release.sh --tests` PASS; docs and release published.
- Low-end verification (2026-12-31, release `0.12.0-phase12`): API
  26/28/29/30 x86_64 emulators (temporary test build; Alpine/proot not
  exercised) onboarding/snapshots/self-heal, 0 crashes, onboarding
  886–1922 ms, cold start 431–1124 ms, PSS 18.8–35.3 MB; real Redmi Note 8
  Pro (Android 11 arm64, 6 GB, soft keyboard only) onboarding, terminal
  input, Alpine git 2.45.4, snapshots/self-heal, source fetch/refusal,
  0 crashes, first launch 2,177 ms, cold starts 296/224/251 ms (median
  251 ms), PSS 50,089 kB / RSS 176,339 kB. Battery: controlled
  `dumpsys batterystats` estimate (details in `docs/test-matrix.md`).
- Open: other real T1–T4 arm64 hardware (only TB330FU + Redmi tested);
  physical power-meter battery measurement; full on-device
  SDK/Rust/JDK build blocked by x86_64-only official SDK/NDK host tools
  (optional flow + host fallback documented in `docs/on-device-source.md`).
