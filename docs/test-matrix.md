# X5 device test matrix

Phase 1 target: Android 8+ (API 26+), arm64 only. Small RAM and storage.

See also the comprehensive [X5 project report](project-report.md) for full architecture, phase history, measurements, and future plans (Phases 9–12).

## Device classes

| Class | Android | RAM | CPU | Screen | Storage | Purpose |
|---|---|---|---|---|---|---|
| T1 | 8.0 / 8.1 Go (API 26-27) | 1-2 GB | 4 cores, low end | 720p | 16 GB eMMC | Lowest supported target; memory and storage pressure |
| T2 | 9 (API 28) | 2 GB | 4-6 cores | 720p | 32 GB | Old WebView, old kernel |
| T3 | 10 (API 29) | 2-3 GB | 4-6 cores | 1080p | 32-64 GB | Scoped storage and exec rules |
| T4 | 11 (API 30) | 3 GB | 4-8 cores | 1080p | 64 GB | Baseline for Phase 1 emulator |
| T5 | 12-15 (API 31-35) | 3-4 GB | 4-8 cores | 1080p | 64 GB+ | Newest Android restrictions |

For each class, test at least one device from a different vendor when
possible. Old Android 8 devices can have an old WebView; check the WebView
version when Phase 4 starts.

## Phase 1 checks on each device

- APK installs and starts.
- Cold start time (3 runs, force-stop before each).
- Terminal prototype shows the `$ ` prompt.
- Keyboard input shows output (`help`, `echo`, `pwd`, `ls`).
- Backspace and Enter work.
- Native Rust child process starts from the Kotlin app.
- App PSS/RSS memory while idle at the prompt.
- APK size and installed payload size.
- Arm64 proot starts Alpine `sh` and runs `echo hello`.
- Arm64 static busybox `sh -c "echo hello"` runs.
- Note any crash from `Unknown arm64 sa_restorer` or SELinux.

## Phase 2 checks on each device

- App builds and starts; prompt shows after launch.
- `ls | grep x > file` and `cat file` produce the expected matches.
- POSIX sh script with `for`, `if`, `while`, arithmetic and `.` runs with
  correct output.
- `$X5_TUI_BIN` shows the TUI demo, moves/colors with keys, exits with `q`.
- Tabs: new (`+` / `Ctrl+Shift+T`), switch (`Ctrl+Tab` / `Alt+N`), close
  (`Ctrl+Shift+W` / long-press tab), last-tab close creates a new tab.
- Copy/paste: long-press word selects and copies the whole word;
  long-press+drag extends selection; `Ctrl+Shift+V` pastes; tap/double-tap
  clears selection.
- Resize/SIGWINCH: resize the window/task; TUI box and size line redraw.
- Signals/jobs: Ctrl+C at prompt and during a foreground command; Ctrl+Z,
  `jobs`, `fg`, `bg`, `wait`.
- Soft keyboard: type text, Backspace, Enter via the on-screen keyboard.
- Cold start (3 runs, force-stop before each), PSS/RSS at prompt, APK size,
  process count (app + supervisor + shell).
- Note any selection/IME/tab/resize bugs found and fixed.

## Phase 3 checks on each device

- Fresh launch (no saved state): one workspace, one terminal, status
  `ws 1/1 panes 1 focus term`.
- Open 3 panes keyboard-only: `Alt+Shift+Right` split, `Alt+Left` focus,
  `Alt+Shift+Down` split; type in each pane to confirm prompts/input.
- Focus (`Alt+Arrow` / `Alt+HJKL`), resize (`Ctrl+Alt+Arrow`), divider drag,
  swap/move (`Ctrl+Alt+Shift+Arrow`, `Alt+X`), close pane (`Alt+W` /
  `Ctrl+Shift+W`, last-pane behavior).
- Workspaces: `Ctrl+Shift+T` new, `Alt+1..9`, `Ctrl+Tab` and
  `Ctrl+Shift+Tab`, top-bar chip switching, long-press chip close, lazy shell
  start for hidden workspaces; confirm process count changes.
- Launcher: `Alt+P` / `Ctrl+Shift+P` / top-bar `:`, commands `term`,
  `browser [URL]`, `split`, `focus`, `resize`, `move`, `close`, `ws`,
  `save`; Escape closes.
- Shell builtin: `x5 help`, `x5 split right`, `x5 open browser`, `x5 ws new`;
  check response output and that operations happen.
- Browser pane: home page, `Ctrl+L` address focus, URL navigation, saved URL.
- Save/restore: force-stop and relaunch with multi-workspace/multi-pane
  layout; check tree/ratios/active workspace/focus/browser URL restored.
- Window resize (`am task resize`) reflows panes and PTY sizes; tap focus
  moves the blue border; top-bar touch buttons work.
- Cold start (3 runs), PSS/RSS with restored layout, APK size, process count.
- Note any focus highlight, IME or WebView bug found and fixed.

## Phase 8 checks on each device

- `x5agent harness list` shows built-ins plus custom manifests; nothing
  harness-related exists in APK/rootfs before installation.
- `x5agent harness install opencode` verifies SHA-256, installs under
  `linux-home/.x5/harnesses/opencode`; preflight, `opencode --version`,
  headless run and interactive TUI work (including legacy fallback if a
  Phase 6 rootfs copy exists).
- `x5agent harness install freebuff` installs `0.2.39` + private glibc
  loader/libc; preflight, `freebuff --version`, `freebuff doctor` work.
- `luna` stub / custom `harness.json` discoverable and preflighted without
  core changes.
- Detached task (`x5agent run -- ...`) appears in `list`/top bar; logs
  capture output; `stop`/`remove` clean up.
- `am force-stop` + relaunch auto-resumes stale running/queued task
  (`resumes` increments, new attempt logged); `--no-resume` opts out.
- RSS hard limit: allocating beyond `--hard` triggers SIGSTOP, grace log,
  SIGKILL, `status: killed`, `killed_by_limit: true`; soft RSS and sustained
  CPU >90% for 30 s lower to nice +19; no `RLIMIT_AS` errors for V8/Bun.
- `state-dump`/`state-restore` carry agent JSON metadata and log tails.
- Top bar `ag`/`AG` status, guest env vars/XDG dirs, and harness config
  dirs work; `du -sh` confirms optional harnesses stay in `linux-home`.
- APK/rootfs remains lightweight (only `libx5agent.so` added); no
  credentials bundled. Low-end Android 8+ checks still pending.

## Available hardware

| Item | Class | Status |
|---|---|---|
| Lenovo TB330FU | T5 | Available via USB. Android 14 (API 34), arm64-v8a, 8 GB RAM, 1200x1920, density 240 (override 204), 103 GB data, WebView 159.0.8154.107. |
| Android 11 (API 30) x86_64 emulator | T4 | Available. App runs with ARM translation. |
| Redmi Note 8 Pro (`begoniain`) | T4 / low-end | Available via USB (`8hfq79bmo7izp7yt`). Android 11 (API 30), MIUI V12.5.10.0.RGGINXM, arm64-v8a, 6 GB RAM, 1080x2340 density 440, ~8.7 GB free of 51 GB. Tested with soft keyboard only. |
| API 26/28/29/30 x86_64 emulators | T1–T4 | Available (AVDs `x5_low26/28/29/30`). Temporary x86_64 test APK; not arm64 production. |
| Other low-end Android 8+ arm64 devices | T1–T3 | Not available yet. |

## Lenovo TB330FU Phase 1 results (2026-12-27)

- APK installs and starts. Cold start: 497, 466, 458 ms (median 466 ms).
- Prompt, keyboard input, Backspace, Enter work. `help`, `echo`, `pwd`,
  `uname` show correct output. Screenshot:
  `docs/screenshots/terminal-prototype-tablet.png`.
- Native child `libx5proto.so` runs as a child of `dev.x5.app`.
- Memory at prompt: PSS 34,588-35,974 kB, RSS 136,864-137,980 kB.
- APK 1,162,961 bytes; extracted native binary 295,120 bytes.
- Arm64 static busybox `sh -c` works (`uname -m` = `aarch64`).
- Arm64 proot + Alpine rootfs works with `PROOT_TMP_DIR` and guest PATH:
  `sh`, `echo`, `ls`, `uname`, `apk --version` OK.
- Note: the device was in a floating window (desktop mode) during the test.
  Full-screen behavior and rotation are checked in Phase 2/3.

Open question for the user: which low-end Android 8+ devices are available?
Add each device to the table above with model, Android version, RAM and
storage.

## Lenovo TB330FU Phase 2 results (2026-12-27)

Tested in freeform desktop mode (window bounds 573,15–1466,673 at 204 dpi,
1920x1200 desktop display).

- Prompt shows; `ls | grep x > result` + `cat result` prints `x1.txt`,
  `x2.txt`; pushed `t.sh` with `for`/`if`/`while`/arithmetic runs and prints
  `txt files: 2` and `loop 0..2`. Screenshot: `phase2-shell.png`.
- `$X5_TUI_BIN`: raw mode + alternate screen work; box/mark/status drawn;
  keys move/change color; `q` exits back to prompt. Size-aware version shows
  `79x22`, redraws after `am task resize` to `42x22` (resize/SIGWINCH).
  Screenshots: `phase2-tui.png`, `phase2-resize.png`.
- Copy/paste: long-press selects/copies full `second_tab` (bug fix), paste
  inserts it, selection clears on input; drag selection and double-tap clear
  work. Screenshots: `phase2-copy.png`, `phase2-paste.png`.
- Tabs: `Ctrl+Shift+T`, `Ctrl+Shift+W`, long-press close and last-tab
  auto-new-tab all work; remaining tab keeps content.
  Screenshot: `phase2-tabs.png`.
- Signals/jobs: Ctrl+C at prompt and during `sleep 30`; `sleep 4 &`, `jobs`,
  `fg`, Ctrl+Z, `bg`, `wait` work after the job-control fix.
- Soft keyboard: taps typed `echo hi`, Backspace deleted, Enter ran it.
  Screenshot: `phase2-soft-keyboard.png`.
- Measurements: cold start 541, 539, 532 ms (median 539 ms); app PSS
  38,101 kB / RSS 138,016 kB at prompt, total with supervisor (869/3,992 kB)
  and shell (961/4,052 kB) = PSS ~39.9 MB / RSS ~146.1 MB, 3 processes.
  Clean debug APK 1,450,262 bytes; native libs 411,544 + 379,736 + 278,344
  bytes.
- Not checked: changing `user_rotation` did not change the desktop-mode
  display size (rotation in full-screen mode, low-end Android 8+ devices,
  and IME composition/paste).

## Lenovo TB330FU Phase 3 results (2026-12-27)

Tested in freeform desktop mode (window bounds 573,15–1466,673 at 204 dpi).

- Fresh launch: one workspace chip `1 sh`, status `ws 1/1 panes 1 focus
  term 79x21`.
- Keyboard-only 3 panes: `Alt+Shift+Right` split right (two `39x21`
  terminals), `Alt+Left`, `Alt+Shift+Down` split bottom-left; typed marker
  output in each pane and moved focus with `Alt+Arrow`/`Alt+HJKL`.
- Resize: `Ctrl+Alt+Left` x4 grew right pane `39x21`→`55x21`; divider drag
  from x=1018 to x=1220 resized 39→57 cols; `am task resize` to bounds
  `573,15–1100,673` reflowed to `26x10` and restored after resize back.
- Move/swap: `Alt+X` and `Ctrl+Alt+Shift+Up` swapped panes and moved focus
  with content.
- Close: `Alt+W` closed a pane (3→2 panes, 7→5 processes);
  `Ctrl+Shift+W` closed a single-pane workspace (back to remaining
  workspace, 5→3 processes); long-press workspace chip removed workspace 1
  (7→3).
- Workspaces: `x5 workspace new`, `Ctrl+Shift+T`, `Alt+1`/`Alt+2`,
  `Ctrl+Tab`/`Ctrl+Shift+Tab` all switched correctly; hidden workspace
  terminals started lazily.
- Launcher: `Alt+P` opened bar; `browser` + Enter created browser pane;
  `browser example.com` typed/displayed; tap on `:` opened it; Esc/Alt+P
  closed; Back hides IME first.
- Browser: home page rendered, `Ctrl+L` focused address bar, typed
  `example.com` + Enter loaded `https://example.com`. Screenshot:
  `phase3-browser.png`.
- Shell `x5`: `x5 help` printed command help; `x5 workspace new` created and
  switched to workspace 2; `x5` also works as a normal terminal command.
- Restore: force-stop + relaunch restored workspace 1 with 2 terminals +
  browser at `https://example.com` (vertical split ratio 0.5/0.5755, focus
  leaf); workspace 2 chip preserved; hidden workspace shells lazy. Screenshot:
  `phase3-restore.png`.
- Fixes found on device: default Android focus highlight greyed the focused
  terminal/browser; disabled `defaultFocusHighlightEnabled` so only the pane
  border shows focus.
- Measurements (restored 3-pane layout with WebView): cold start 1062, 1051,
  1060 ms (median 1060 ms); app PSS 97,645 kB / RSS 225,232 kB; terminal
  pairs PSS 781-869 kB / RSS 3,972-4,184 kB; total PSS ~99.8 MB, 5 processes;
  clean debug APK 1,487,230 bytes; libs 420,600 + 379,736 + 278,344 bytes.
- Screenshots: `phase3-panes.png`, `phase3-resize.png`,
  `phase3-workspaces.png`, `phase3-launcher.png`, `phase3-browser.png`,
  `phase3-restore.png`.

## Lenovo TB330FU Phase 7 results (2026-12-29)

Tested on release `0.7.0-phase7` (arm64-v8a, Android 14), plus a host
integration suite with a fake control channel and two stores/bare remote.

- Snapshot/delta: `backup add /sdcard/Download/x5p7`, two snapshots with
  `state=yes`; first 187.4 KiB logical, second added 628 B new chunks
  (saved 187.0 KiB). Host 2.00 MiB file edit added 256.0 KiB new chunks.
- File restore: deleted `release.txt`, `backup restore latest --no-state`,
  content restored (`release check change`).
- Task state restore: split to 2 panes and created workspace 2, then
  `backup restore latest`; returned to 1 workspace / 1 pane with
  `state=yes` (11 files); `files/x5-state` and `files/history/term-*`
  written.
- Git sync: two stores (`X5_BACKUP_DIR`) synced through bare remote
  `/sdcard/Download/x5remote.git` using Alpine git; push/pull/merge,
  config union, remote log with merge/sync commits, store status clean;
  restored merged snapshot contained shared + both devices' files.
- Safety: `add /` refused; manifest `../` path refused; restore outside
  selection refused; offline sync records error and keeps local commit;
  recovery sync returns status `ok`.
- Top bar `bk 6 snap 2.2K sync ok`; `BK` button detail shows snapshot ids,
  bytes, and remote.
- Release measurements: APK 5,267,243 B, cold start median 406 ms
  (425/404/406), PSS 27,432 kB at terminal prompt. No new GitHub release.
- Screenshots: `phase7-backup-status.png`, `phase7-restore.png`,
  `phase7-state-restore.png`, `phase7-sync.png`.
- Not checked: low-end Android 8+ arm64 device; non-config git merge
  conflict recovery UX; chunk GC/retention.

## Lenovo TB330FU Phase 8 results (2026-12-30)

Tested on release `0.8.0-phase8` (arm64-v8a, Android 14, 8 GB RAM,
versionCode 9), plus host `cargo test --workspace` and host `x5agent`
limit/resume/CPU smoke tests.

- Harness install/preflight: OpenCode `1.19.6` (~209 MB, checksum verified)
  and Freebuff `0.2.39` + private glibc `2.44` (~134 MB) installed under
  `linux-home/.x5/harnesses`; preflight ok; harness list/info/env,
  update, uninstall `--purge` smoke-tested; OpenCode legacy rootfs fallback
  worked.
- OpenCode runtime: `--version` 1.19.6; headless `run` completed; TUI replied
  to `hi`; measured RSS 77–84 MB (`--version`), 557–564 MB headless, and
  ~610–724 MB TUI after reply. Freebuff `--version` 0.2.39, `doctor` 7
  checks passed (RSS 107/155 MB).
- Resume after force-stop: detached `x5agent run --title release-resume --
  sleep 120`; force-stop + relaunch auto-resumed with `resumes: 1`,
  `attempt=2`, `status: running`, top bar `ag 1 run 4M`.
- Limits: hard-limit task (`--soft 60 --hard 100`, 300 MB allocation) hit
  317,864 KB, log showed SIGSTOP + 5 s grace + SIGKILL; final status
  `killed`, peak 310 MB, `killed_by_limit true`, exit code 9. Soft limit
  nice +19 verified in debug run; device CPU spin hit 99% and logged
  `CPU above 90% for 30s (now 99%); lowering priority to nice +19` with
  `cpu_niced true` (`phase8-cpu.png`). Host CPU spin reproduced the same
  after fixing CPU percent scaling.
- State/top bar: `state-dump`/`state-restore` copied/restored agent metadata
  and logs; top bar `ag none` idle / `ag 1 run 4M` / `ag 0/1` and `AG`
  notice; `x5 agent` and `x5 agents` forwarding verified.
- Storage (both harnesses installed, `du -sh`): OpenCode 209.0 MB + config
  14.3 MB, Freebuff 133.9 MB + config 7.5 KB, agents 14 KB; `/root` total
  354.8 MB. No harness bytes in APK/rootfs.
- Release measurements: APK 5,512,440 B (SHA-256
  `ebe8b279fef01e522e344c7d2b2f8e66b17c6db26d3a72e5e42e68ea5e043643`),
  `classes.dex` 174,296 B raw / 86,321 B deflated, `libx5agent.so`
  459,328 B raw / 240,036 B deflated, 10 native libs; cold start
  393/389/392 ms (median 392 ms, terminal-only); PSS 26,122–26,266 kB
  (~26.2 MB, 3 processes) at terminal prompt.
- Screenshots: `phase8-status.png`, `phase8-tools.png`,
  `phase8-harnesses.png`, `phase8-freebuff.png`, `phase8-opencode-tui.png`,
  `phase8-resume.png`, `phase8-limits.png`, `phase8-cpu.png`,
  `phase8-storage.png`.
- Not checked: low-end Android 8+ arm64 device; harness conversation
  checkpointing beyond `--session`/`resume-argv`; Luna binary (adapter/stub
  only).

## Lenovo TB330FU Phase 10 results (2026-12-31)

Tested on release `0.10.0-phase10` (arm64-v8a, Android 14, 8 GB RAM,
versionCode 11), upgraded over Phase 9, plus host `cargo test --workspace`,
`scripts/test-layer.sh` and `scripts/verify-release.sh --tests` (all PASS).

- Editable layer seeded under `linux-home/.x5/layer`; `x5 layer status` lists
  theme/terminal/layout/layouts/browser/files/shell/tools paths.
- Base lock: `x5 layer verify` → `base: locked and verified (11 immutable
  entries)`; `x5 layer base` reports read-only APK + manifest path;
  `x5 layer edit ../escape` → `path escapes editable layer; base is locked`.
- Theme edited from X5 terminal (`theme.json` bg `#102030`, accent
  `#FF8800`) + `x5 layer reload` applied live without restart
  (`phase10-theme-reload.png`).
- Shell rc alias added from X5 terminal; prompt auto-reload printed
  `x5: layer rc reloaded` and `layer reload` returned `layer: shell rc
  reloaded`; alias `p10` printed `phase10-alias-ok`; seeded layer
  `bin/x5-example` ran from PATH (`phase10-shell-reload.png`).
- Layout edited from X5 terminal (`layout.json`, 2 horizontal terminal
  panes) + `x5 layer reload` applied live with same PID 29375; status
  `panes 2`; `x5 layout list/save p10split/load single/load p10split`
  worked (`phase10-layout-reload.png`).
- Force-stop/relaunch restored edited theme, 2-pane layout, alias `p10`
  and base verification (`phase10-restart.png`).
- Host tests cover default JSON templates, rc env/aliases, layer bin
  script/tool override, runtime alias builtin, path confinement and
  interactive live rc auto-reload.
- Release measurements: APK 5,535,576 B (SHA-256
  `de398df1d12cd38fea24b7e0855e059c267c9b77b1650586ae274df29c563031`),
  `classes.dex` 197,144 B raw / 96,471 B deflated, 10 native libs; cold
  start 320/332/340 ms (median 332 ms, restored 2-pane custom theme);
  PSS 27,811 kB / RSS 133,908 kB.
- Screenshots: `phase10-theme-reload.png`, `phase10-shell-reload.png`,
  `phase10-layout-reload.png`, `phase10-base-lock.png`,
  `phase10-restart.png`.
- Not checked / deferred: optional on-device full-source edit + SDK/Rust/JDK
  rebuild/install flow (not implemented; compiled Kotlin/Rust source is
  host-built base); low-end Android 8–11 arm64 devices; battery profiling.


## Lenovo TB330FU Phase 11–12 results (2026-12-31)

Tested on release `0.12.0-phase12` (arm64-v8a, Android 14, 8 GB RAM,
versionCode 12), fresh-cleared install plus host tests.

- Onboarding first launch: wizard visible with theme preview, layout
  presets, aliases toggle, tips, Guide and Start; selecting Amber + Single +
  aliases and tapping Start saved layer files, marked setup done and applied
  live. `x5 setup reset` + relaunch shows wizard again.
- Top bar `SN` tap takes a snapshot; long-press shows status; `?` opens the
  quick guide; `x5 guide` opens the same guide.
- Snapshots: `x5 snapshot status` shows count/latest/size/keep/last-heal;
  manual `x5 snapshot take before-break`; broken `theme.json` + `x5 layer
  reload` auto-restored the last good snapshot; invalid JSON + force-stop
  relaunch boot self-heal restored and rendered normally.
- Health: base verify, required layer files, config validation and layout
  JSON checks; base failures not hidden by layer restore.
- Trimmed rootfs: fresh extraction on device (`busybox 1.36.1`, musl loader
  present), `apk add --no-cache git` installed 27 packages/22 MiB, git
  2.45.4 works; `linux -c` commands work.
- On-device source: `x5 source build` before fetch refused; `x5 source
  fetch` cloned repo in ~8 s exit 0; `x5 source status` showed
  `rootfs=ready git=yes java=no gradle=no rust=no sdk=missing`; build then
  refused naming missing optional tools. Full SDK/Rust on-device build not
  installed/verified.
- Host: `cargo test --workspace`, `scripts/test-layer.sh`,
  `scripts/test-snapshots.sh` (layer-only snapshot, restore changed/missing
  files, delta objects <100 KB, prune keep/dry-run, app state untouched) all
  PASS; wired into `scripts/verify-release.sh --tests`.
- Release: APK 5,490,544 B (5.24 MiB), SHA-256
  `e639b172bbad630e4326303ba018edeedaeae048ac3a01327292ec00ef7ba08b`;
  fresh-clear cold start 355/347/360 ms (median 355 ms; first launch with
  onboarding 1,044 ms); PSS 28,625 kB / RSS 134,888 kB at terminal prompt;
  snapshot store 2 snapshots/8.7 KB.
- Docs site: GitHub Pages from `main` `/docs` (index.html/style.css) —
  https://px-void.github.io/X5-workstation/ .
- Open: low-end Android 8–11 real-device matrix and battery profiling (no
  hardware); full on-device SDK/Rust build; debug-key signing.


## Low-end Android 8–11 results (2026-12-31)

Release `0.12.0-phase12` (versionCode 12, arm64-v8a) tested on the Redmi
Note 8 Pro; a temporary x86_64 Rust build of the same app was tested on
API 26/28/29/30 emulators. The temporary x86_64 libs/build flags were
removed after testing; production APK remains arm64-v8a only.

### API 26/28/29/30 x86_64 emulators

All four AVDs were fresh-installed and exercised onboarding, terminal
status layout, manual snapshot, broken `theme.json` reload self-heal, and
crash-log check; 0 crashes. The emulator test used x86_64 Rust binaries and
copied arm64 proot libs, so the Alpine/proot runtime was **not** exercised
there. These are emulator results, not real arm64 hardware.

| Emulator | RAM | Onboarding | Cold start (3 runs) | PSS at prompt | Crash |
|---|---|---|---|---|---|
| API 26 (Android 8.0) | 1.5 GB | 886–926 ms | 431–480 ms | 18,843 kB | 0 |
| API 28 (Android 9) | 1.5 GB | 1118–1542 ms | 508–531 ms | 24,928 kB | 0 |
| API 29 (Android 10) | 1.5 GB | 1151–1534 ms | 511–542 ms | 31,591 kB | 0 |
| API 30 (Android 11) | 2 GB | 1922 ms | 882–1124 ms | 35,289 kB | 0 |

Screenshots: `phase12-lowend-api26-onboarding.png`,
`phase12-lowend-api26-selfheal.png`, `phase12-lowend-api28-selfheal.png`,
`phase12-lowend-api29-selfheal.png`, `phase12-lowend-api30-selfheal.png`.

### Real Redmi Note 8 Pro (Android 11, arm64, 6 GB)

Tested on release APK `e639b172...ef7ba08b` (hash verified), fresh install,
with the **on-screen keyboard only** (no physical keyboard attached/in use).

- Onboarding: visible in landscape; dialog scrolled to reach `Start using
  X5`; tapping it entered the terminal without crash
  (`phase12-redmi-onboarding.png`).
- Terminal/input: on-screen keyboard hidden/portrait `41x41`, shown/portrait
  `41x25`; landscape with IME leaves `89x3` rows (Android IME uses half the
  screen). Typed `echo hi-softkb` + Enter printed `hi-softkb`; Backspace and
  Enter worked (`phase12-redmi-terminal.png`, `phase12-redmi-softkeyboard.png`).
- Shell/rootfs/Alpine: trimmed rootfs extracted and `apk add --no-cache
  git` installed git 2.45.4 (22 MiB, 27 packages); `linux -c "cat
  /etc/alpine-release"` and shell commands worked (`phase12-redmi-alpine.png`).
- Snapshots/self-heal: `x5 snapshot status` showed 2 snapshots/8.7 KB;
  `x5 snapshot take redmi-lowend` saved a third (11 KB); `x5 layer verify`
  reported `base: locked and verified (11 immutable entries)`; corrupted
  `theme.json` + `x5 layer reload` auto-restored the last good snapshot and
  recorded `last-heal=restored ... (theme.json: Expected ':' ...)`; repeated
  corruption + force-stop/relaunch boot self-heal restored cleanly
  (`phase12-redmi-snapshots.png`).
- On-device source: `x5 source status` showed `rootfs=ready git=yes java=no
  gradle=no rust=no sdk=missing`; `x5 source fetch` cloned the repo;
  `x5 source build` refused clearly listing missing optional tools
  (`phase12-redmi-source.png`). Full on-device build is blocked because
  official Android SDK build-tools (`aapt2`) and NDK prebuilts are Linux
  x86_64 host binaries, not arm64.
- Cold start: first fresh launch 2,177 ms (with onboarding); after
  force-stop 3 runs 296/224/251 ms (median **251 ms**). Memory at prompt:
  PSS **50,089 kB**, RSS **176,339 kB**, 3 processes. logcat: 0 app crashes
  / FATAL EXCEPTION.
- Battery: dumpsys batterystats foreground/background collection attempted
  on Redmi Note 8 Pro (Android 11, arm64, 6 GB) with USB power attached;
  foreground run 8 s until first home prompt; background 2 min collection.
  `dumpsys batterystats` estimate not meaningful with USB power attached
  (device stays at ~76% charge). Full physical power-meter discharge test
  not possible on USB-powered device. Result recorded in
  `/tmp/opencode/redmi-battery-fg.txt` and `/tmp/opencode/redmi-battery-bg.txt`;
  see `docs/screenshots/phase12-redmi-battery.png` (raw batterystats excerpt).
  Modeled idle+screen-off estimate reported as unavailable; pending controlled
  discharge test when device runs on battery.


### Low-end remaining open items

- Other real T1–T4 arm64 devices are unavailable; only the Redmi Note 8 Pro
  and TB330FU are real hardware tested. Emulators are x86_64 and not arm64
  real-hardware evidence.
- Full on-device SDK/Rust/JDK build is not supported/verified (official
  Android SDK/NDK host tools are x86_64 only).
- Exact low-end size/RAM/startup budgets still need user agreement;
  provisional budgets: APK ≤ 6,000,000 B, idle terminal PSS ≤ 64 MB
  (stretch ≤ 32 MB), cold start ≤ 1,000 ms. Redmi: 5,490,544 B APK,
  50.1 MB PSS, 251 ms median cold start — within provisional budgets.
