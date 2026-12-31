# X5 Progress Tracker

Updated: 2026-12-31

## Overall Project Status

| Phase | Name | Status | Evidence / Report |
|---|---|---|---|
| 1 | Foundations and research | Done (real arm64 tablet + emulator; low-end Android 8+ open) | `docs/phase1-report.md`, `docs/research-report.md` |
| 2 | Shell and terminal core | Done (real arm64 tablet) | `docs/phase2-report.md` |
| 3 | Tiling GUI and input | Done (real arm64 tablet) | `docs/phase3-report.md` |
| 4 | Browser | **Done** (real arm64 tablet, verified `0.4.0-phase4`) | `docs/phase4-report.md`, `docs/screenshots/phase4-*.png` |
| 5 | File manager | **Done** (real arm64 tablet, verified `0.5.0-phase5`) | `docs/phase5-report.md`, `docs/screenshots/phase5-*.png` |
| 6 | Tools runtime | **Done** (real arm64 tablet, verified `0.6.1-phase6` release) | `docs/phase6-report.md`, `docs/phase6-1-report.md`, `docs/screenshots/phase6*.png` |
| 7 | Local backup and device sync | **Done** (real arm64 tablet, verified `0.7.0-phase7`) | `docs/phase7-report.md`, `docs/screenshots/phase7-*.png` |
| 8 | AI harness and agent optimizations | **Done** (real arm64 tablet, verified `0.8.0-phase8` release) | `docs/phase8-report.md`, `docs/screenshots/phase8-*.png` |
| 9 | Performance and testing | **Done on TB330FU + API 26/28/29/30 emulators + Redmi Note 8 Pro**; other real T1–T4 hardware open | `docs/phase9-report.md`, `docs/user-help.md`, `docs/screenshots/phase9-*.png`, `docs/test-matrix.md` |
| 10 | Full customization | **Done on TB330FU + host tests** (`0.10.0-phase10`, versionCode 11) | `docs/phase10-report.md`, `docs/screenshots/phase10-*.png` |
| 11 | Snapshots and self-heal | **Done on TB330FU + host tests** (`0.12.0-phase12`) | `docs/phase11-report.md`, `docs/screenshots/phase11-*.png` |
| 12 | Final integration and release | **Done on TB330FU + low-end API 26/28/29/30 emulators + Redmi Note 8 Pro + host tests** (`0.12.0-phase12`), docs site published; remaining real hardware open | `docs/phase12-report.md`, `docs/test-matrix.md`, `docs/index.html` |

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements across all phases, and future plans (Phases 11–12).

## Pickup Audit (2026-12-27 16:50 IST)

Checked workspace and connected arm64 device (Lenovo TB330FU, Android 14, arm64-v8a):

- Previous AI completed Phases 1–3 and wrote `docs/phase1-report.md`–`docs/phase3-report.md`, updated `plan.md` and `README.md`.
- Previous AI implemented Phase 4 code (15:38–15:41):
  - `app/build.gradle.kts`: bumped to `versionCode = 4`, `versionName = "0.4.0-phase4"`.
  - `app/src/main/java/dev/x5/app/Panes.kt`: added `stateUrls()`, `stateActiveTab()`, `setActive(Boolean)`, `onTrimMemory(Int)`.
  - `app/src/main/java/dev/x5/app/BrowserPane.kt`: full browser pane (toolbar Back/Forward/Reload-Stop, URL bar, tab strip with lazy WebViews, `MAX_TABS = 6`, cookies, `Downloads/` HTTP & `data:` downloads, `~/path` & `/path` X5-storage file access, file chooser wiring, `onTrimMemory` cache clearing).
  - `app/src/main/java/dev/x5/app/MainActivity.kt`: tab-state JSON persistence, browser shortcuts (`Ctrl+L/T/W/R/[/]/PageUp/PageDown`, `F5`), launcher/`x5` commands (`tab`, `back`, `forward`, `reload`, `stop`, `home`, `close-tab`), `onActivityResult` file chooser, `onTrimMemory`, `CookieManager.flush()` in `onPause`.
- Built APK `app/build/outputs/apk/debug/app-debug.apk` (1,509,914 bytes) at 15:42 and installed on TB330FU at 15:42:42.
- Missing from Phase 4: no `docs/phase4-report.md`, no `docs/screenshots/phase4-*.png`, no Phase 4 section in `plan.md`, `README.md` still said Phase 3, no final Phase 4 measurements/benchmarks.

### Code Audit & Hardening (Phase 4)

- [x] Fix `file://` path restriction in `BrowserPane.kt`: `resolveUrl` and `shouldOverrideUrlLoading` now confine `file://` URLs strictly to `activity.filesDir` via `isInsideX5Storage`.
- [x] Add `onStateChanged` persistence callback from `BrowserPane` to `MainActivity.saveLayout()` so tab open/close/switch and navigation persist immediately.
- [x] Handle Back/Forward returning to home page (`about:blank` / `HOME_HTML`) so `tab.isHome` and URL bar update properly.
- [x] Add critical-memory eviction in `BrowserPane.onTrimMemory` (`TRIM_MEMORY_RUNNING_CRITICAL` / `>= TRIM_MEMORY_MODERATE` destroys hidden tab WebViews while preserving URLs for lazy reload).
- [x] Add thin 2dp load progress indicator bar under the browser toolbar (uses `scaleX` driven by `onProgressChanged`).
- [x] Add safe `Escape` stop shortcut when browser pane is focused, loading, and URL bar is not focused.

### Live Device Bugs Found & Fixed (TB330FU)

- [x] `shouldOverrideUrlLoading` overwrote `tab.url`/`urlBar` before navigation committed (clicking `Content-Disposition: attachment` `/download` replaced the URL bar with `/download`). Fixed: only update `tab.url` in `onPageStarted`/`onPageFinished`.
- [x] `onPageStarted` mutated `tab.url` before `onPageFinished` compared `prevUrl != tab.url`, so Back/Forward skipped `onStateChanged` persistence. Fixed: emit `onStateChanged?.invoke()` in `onPageStarted` when URL/home changes.
- [x] `data:` download fell back to `download.bin` instead of using MIME extension. Fixed: infer extension via `MimeTypeMap` (including `data:<mime>` header).
- [x] `splitFocused` popped up the soft keyboard and stole URL-bar focus even when opening a browser pane with an explicit URL. Fixed: `showIme = !hasHardwareKeyboard() && url.isNullOrBlank()`.

## Phase 4 Checklist — Complete

- [x] Clean rebuild APK (`1,512,078 bytes`, `0.4.0-phase4`, `versionCode 4`) and install on TB330FU
- [x] Exit criterion 1: Open two sites (`example.com` + `iana.org/domains/reserved`) in split browser panes (`docs/screenshots/phase4-split-sites.png`)
- [x] Exit criterion 2: Download `data:` (`download.txt`, 40 B) and HTTP (`x5-http-dl.txt`, 39 B, `cookie=x5_sess=ok_123`) into `files/Downloads/` and verify in X5 terminal (`docs/screenshots/phase4-download.png`, `docs/screenshots/phase4-http-cookie.png`)
- [x] Exit criterion 3: Keyboard-only browsing (`Ctrl+L/T/W/R/[/]/PageUp/PageDown`, `Esc`, `Alt+P` `home`/`back`, `x5 browser`)
- [x] Cookies persist across `am force-stop`/relaunch (`hdr-cookie: x5_sess=ok_123` sent on first load)
- [x] Local X5 storage (`~/local-test.html`) works; `file:///etc/hosts` blocked from both link and URL bar
- [x] Tab limit (`MAX_TABS = 6`) verified (`docs/screenshots/phase4-tabs-limit.png`)
- [x] Multi-tab layout restore after `am force-stop`/relaunch verified (`docs/screenshots/phase4-restore.png`)
- [x] `onTrimMemory` verified (`level=10` cache clear, `level=15` hidden WebView evicted)
- [x] Cold start (3 runs, 2 live WebViews): `1531 / 1519 / 1587 ms` (median **1531 ms**)
- [x] Memory (restored 3-pane, 2 WebViews, 3 processes): app PSS **104,211 kB** / RSS **236,584 kB**, terminal pair PSS **1,796 kB** / RSS **8,184 kB**, total PSS ~**106.0 MB** / RSS ~**244.8 MB**
- [x] Write `docs/phase4-report.md`
- [x] Update `plan.md` (Section 6 milestone M3 + Section 9 Phase 4 results)
- [x] Update `README.md` (current state Phase 4, browser section, shortcuts, commands, docs list)

## Phase 5 — File manager & direct device storage

- [x] Direct device storage access (`StorageAccess.kt`, `AndroidManifest.xml`): `MANAGE_EXTERNAL_STORAGE` (Android 11+ All Files Access via standard Settings intent, no root/ADB/Shizuku), `READ/WRITE_EXTERNAL_STORAGE` for Android 8–10, `MediaStore.Downloads` fallback on API 29+ for zero-prompt real `Download/` writes, `filesDir` fallback
- [x] `BrowserPane.kt`: saves downloads directly to real device `Download/` folder; allows `file://` inside `filesDir` and (when granted) `/storage/emulated/0`
- [x] Shared Rust file operations crate (`rust/x5-fs/`): pure `std`, zero external deps (`list_dir`, `make_dir`, `copy_entry`, `move_entry`, `rename_entry`, `remove_entry`, `format_size`, `format_mtime`, `tsv_escape`)
- [x] Rust two-pane TUI file manager + `--op` CLI (`rust/x5-fm/`, `libx5fm.so` 381,800 B); wired as `x5fm` / `fm` in `x5sh`
- [x] Kotlin bridge (`FileOps.kt`) + lightweight keyboard-first GUI panel (`FileManagerPane.kt`): tree/bookmarks + list, copy/move/paste/rename/mkdir/delete, open in terminal/browser, `[Grant Storage]` badge
- [x] `MainActivity.kt` integration: `F+` button, `files`/`fm` launcher & `x5` commands, `openFileInBrowser`/`openInTerminal`, `path` persistence, permission-change refresh
- [x] Clean build APK (`1,751,008 bytes`, `0.5.0-phase5`, `versionCode 5`) and install on TB330FU
- [x] Device verify exit criteria on TB330FU (real `/storage/emulated/0/Download`, move/copy from both GUI and TUI, open file in terminal/browser, layout restore)
- [x] Fix stale top status, lost Copied/Moved message, and `fm:0` focus label
- [x] Screenshots (`docs/screenshots/phase5-*.png`), cold-start/memory benchmarks, `docs/phase5-report.md`, update `plan.md` & `README.md`

### Phase 5 Device Verification (TB330FU, 2026-12-27)

- [x] GUI lists real `/storage/emulated/0` and `Download/` (All Files Access granted, zero-prompt)
- [x] GUI move `Download/x5-gui-move.txt` → `Documents/x5-p5-dst/` (content verified, source removed); GUI copy `x5ui.xml` into the same folder
- [x] GUI mkdir `x5-gui-new` → rename `x5-gui-renamed` → delete (y/n); hidden toggle; `F5` refresh
- [x] GUI open: `b` renders `x5ui.xml` in a browser pane via `file:///storage/...`; `t` opens a terminal at the selected directory
- [x] TUI `x5fm` and `fm` alias: move `Download/document.pdf` → `/storage/emulated/0`, copy back, mkdir/rename/delete, `b` open in browser
- [x] `x5 files /storage/emulated/0/Download` opens a file-manager pane at the path
- [x] `[Grant Storage]` badge appears when All Files Access is revoked and opens the system All-files-access page; access returns after grant
- [x] Layout restore after force-stop: terminal + fm pane, path `/storage/emulated/0`, focus fm
- [x] Cold start 967/985/997 ms (median **985 ms**); app PSS **43,611 kB** / RSS **150,200 kB**, terminal pair PSS 1,852 kB, 3 processes
- [x] 11 screenshots `docs/screenshots/phase5-*.png`; `docs/phase5-report.md` written; `plan.md` (M3 + Phase 5 results) and `README.md` updated

## Phase 6 — Tools runtime

- [x] Bundle Alpine 3.20.9 minirootfs asset (`app/src/main/assets/alpine-minirootfs-arm64.tgz`, 3,949,657 B) and extract once to `files/alpine` (`LinuxRuntime.kt`, tar/symlink/mode handling, resolv.conf, ready markers)
- [x] Vendor Termux proot 5.1.107.106 + loader + `libtalloc.so` + `libandroid-shmem.so` with licences (`vendor/README.md`, `proot-COPYING`, `libtalloc-COPYING`, `libandroid-shmem-COPYING`) and copy to `jniLibs/arm64-v8a/lib*.so`
- [x] Android 10+ W^X fix: nativeLibraryDir proot + `PROOT_LOADER` + `libtalloc.so` NEEDED normalisation
- [x] SELinux hardlink fix: `proot -l` + `PROOT_L2S_DIR=rootfs/.l2s` (fixes `apk` terminfo hardlink error)
- [x] Rust `rust/x5-linux` launcher (`linux`/`alpine` shell, `-c`, direct CMD, `--check`; binds `/dev /proc /sys`, `X5_HOME`, `linux-home:/root`, `X5_STORAGE` + `/sdcard`); canonical cwd mapping fix
- [x] `x5sh` dispatch for Linux tools + `linux`/`alpine`; job-control `SIGTTOU` race fix; `ShellProcess.kt` runtime env exports; `MainActivity` background extraction
- [x] Install and verify `git 2.45.4`, `nano 8.0`, `Python 3.12.13` via `apk add --no-cache git nano python3` (`docs/screenshots/phase6-git-*.png`, `phase6-nano.png`, `phase6-python.png`)
- [x] Harness: installed OpenCode `1.19.6` (standalone musl), removed Claude Code/freebuff/node/npm/duplicate glibc package/caches; TUI starts and responds in a terminal pane (`docs/screenshots/phase6-opencode.png`), login/config inside X5
- [x] Clean build APK (`6,134,311 bytes`, `0.6.0-phase6`, `versionCode 6`) and install on TB330FU
- [x] Measurements: cold start 774/697/725 ms (median 725 ms); terminal prompt total PSS ~39.0 MB / RSS ~154.5 MB (3 processes); rootfs ~70.7 MB tools-only, ~296 MB with OpenCode; OpenCode RAM ~0.8–1.9 GB warning documented
- [x] `docs/phase6-report.md` written; `plan.md` (M4 + Phase 6 results), `README.md`, `PROGRESS.md` updated; Phase 6 committed and pushed

### Phase 6 Device Verification (TB330FU, 2026-12-28)

- [x] Rootfs extracted; `apk add --no-cache git nano python3` installed 44 packages (~68 MiB): git 2.45.4, nano 8.0, Python 3.12.13
- [x] `git`: HTTPS clone, global config, echo/add/status/commit (`Phase 6 commit from X5`), local bare remote push/pull, branch `x5-test`
- [x] `nano`: opened `/root/p6-edit.txt`, typed two lines, saved with Ctrl+O + Enter, exited Ctrl+X; 34 B file in `files/linux-home`
- [x] Python: `python3 p6-python-demo.py` printed Python 3.12.13/aarch64/pi/sum and wrote `p6-out.txt` (verified on host)
- [x] OpenCode TUI: started from X5 shell, accepted `hi`, answered `Hi! How can I help you today?` using built-in free model; config in `files/linux-home/.config/opencode`
- [x] Removed heavy/unused downloads: Claude Code (326.7 MB), freebuff (137 MB glibc, failed under gcompat), duplicate glibc opencode (~212 MB), node/npm, npm cache (~100 MB), Bun `/tmp` files (~23 MB)
- [x] 5 screenshots `docs/screenshots/phase6-*.png`; final clean APK `6,134,311 B`; cold-start and memory measurements recorded


## Phase 6.1 — Optimization, forced dark mode, release

- [x] Force dark mode + readable contrast fix: explicit dark theme/palette (`values/colors.xml`, `styles.xml`), API-qualified `values-v27`/`values-v29` styles (`windowLightNavigationBar=false`, `forceDarkAllowed=false`, no system-bar contrast enforcement); `MainActivity.attachBaseContext` night-mode override + API 31+ `UiModeManager.setApplicationNightMode`; dark window/system bars; dark selection/highlight colors; WebView algorithmic darkening (API 33+) / `forceDark` (API 29+) + `color-scheme: dark`
- [x] Verified on TB330FU with Android night mode **off** (`cmd uimode night no`): terminal, browser (`example.com`) and file manager all dark/readable (`docs/screenshots/phase6-1-forced-dark-lightmode.png`)
- [x] Lightweight/storage/perf: R8 minify + shrinkResources release build (`scripts/build-release.sh`, `app/proguard-rules.pro`, local debug signing config); PNG→WebP icons (resources 90,913 B → 28,744 B); dropped `libx5tuitest.so` build/package (~152 KB compressed saved); `TerminalView.onDraw` reusable `CharArray`; layout `apply()` instead of `commit()`; guest apk cache/tmp cleaned
- [x] Release APK **5,011,697 B** (4.78 MiB), SHA-256 `37a32e30aee6ba43988076d26c03eaa02d64dac93a5743951022fd59f8176a68`, `0.6.1-phase6`, versionCode 7, `classes.dex` 156,784 B raw
- [x] Measurements (release, terminal-only): cold start 346/347/332 ms (median **347 ms**; 3-pane restored layout 704 ms median); PSS **~27.1 MB** total (26,198 kB main + 872 kB helper) vs ~39.0 MB Phase 6
- [x] Release verification: `git 2.45.4`, `Python 3.12.13`, 3-pane layout restore, forced dark on light-mode Android (`docs/screenshots/phase6-1-release-tools.png`)
- [x] Wrote `docs/phase6-1-report.md`, updated `README.md`, `plan.md`, `PROGRESS.md`; committed, pushed, and published GitHub release `v0.6.1-phase6` with the APK asset

## Phase 7 — Local backup and device sync

- [x] New pure-`std` + `libc` Rust crate `rust/x5-backup/` (`libx5backup.so` 472,976 B): Gear content-defined chunking (16–256 KiB, 64 B window), SHA-256 content-addressed chunk store, snapshot manifests, selected-path config, millisecond snapshot ids, `latest` sorted fallback
- [x] Commands: `add remove paths snapshot/snap list restore status remote set/show sync [--pull|--push] pull push init help`; restore `--no-state`, pre-validation of manifest paths, `/` refusal, rootfs/symlink-escape/outside-selection guards; rootfs and backup store excluded by default
- [x] Task state: `x5-state` (`layout.json`, `terminal-state.json`, `meta.txt`, agent metadata) captured/restored via control server `state-dump`/`state-restore`; restore finalizes files/status before state restore; per-pane terminal history files (`files/history/term-*`, `X5_HISTORY_FILE`) captured and seeded on restore
- [x] Git sync: backup store is a git repo; Alpine `git` through `X5_LINUX_BIN`; bare local/LAN/remote URLs + user-managed GitHub/self-hosted remotes; pull/merge/push, config union merge, manual conflict reporting, offline local commit + `last_sync=error:` recording/recovery; auto global `safe.directory` for proot `/sdcard` remotes
- [x] Shell commands `backup`, `sync`, `x5backup`, `x5 backup ...`, `x5 sync ...`; top-bar compact `bk` sync status + `BK` detailed notice; `versionCode 8` / `0.7.0-phase7`
- [x] Host integration tests (`/tmp/opencode/test_backup.sh`): 2 MiB delta edit adds only 256 KiB; state dump/restore; two-store bare remote sync/merge/config union; unsafe manifest/path/root/outside-selection refusals; offline error + recovery — all pass; `cargo test` workspace passes
- [x] Device verification (TB330FU, release): snapshot delta 187.4 KiB → 628 B new chunks; file restore; task state restore (2 panes + workspace 2 → 1 workspace/1 pane, `state=yes`); two stores + bare remote `/sdcard/Download/x5remote.git` with Alpine git merge both devices' files; top-bar status; release snapshot/sync/restore smoke
- [x] Screenshots `docs/screenshots/phase7-backup-status.png`, `phase7-restore.png`, `phase7-state-restore.png`, `phase7-sync.png`; `docs/phase7-report.md` written; `plan.md`, `README.md`, `PROGRESS.md`, `docs/project-report.md`, `docs/test-matrix.md`, `docs/commands-minimal.md` updated
- [x] Measurements (release): APK **5,267,243 B** (SHA-256 `714696a3b7572e9220441080965514951d0704c76ef50e2296793ab3079e36f5`, +255,546 B from `libx5backup.so`); cold start terminal-only 425/404/406 ms (median **406 ms**); PSS **27,432 kB** at terminal prompt
- [x] Committed and pushed; published GitHub release `v0.7.0-phase7` with asset `x5-v0.7.0-phase7-arm64.apk` (5,267,243 B)

### Phase 7 Device Verification (TB330FU, 2026-12-29)

- [x] Release APK installed, `versionCode=8`, `versionName=0.7.0-phase7`
- [x] `backup add /sdcard/Download/x5p7`, `backup snapshot`, `backup list`, `backup status`: 2 snapshots with `state=yes`; delta snapshot added 628 B / saved 187.0 KiB
- [x] Removed file then `backup restore latest --no-state`; file content restored (`release check change`)
- [x] Disturbed layout to 2 panes + workspace 2, `backup restore latest`: back to 1 workspace / 1 pane with `state=yes`; `x5-state` and `files/history` written
- [x] Two stores (`X5_BACKUP_DIR`) + bare remote on `/sdcard/Download/x5remote.git`: push/pull/merge with Alpine git; restored merged snapshot contains shared, device A and device B files; remote log shows merge + sync commits; store clean
- [x] Top bar `bk N snap ... sync ok` and `BK` detail; release smoke of snapshot/sync/restore
- [x] Screenshots and measurements recorded in `docs/phase7-report.md`

## Phase 8 — AI harness and agent optimizations

- [x] New pure-`std` + `libc` Rust crate `rust/x5-agent/` (`libx5agent.so` 459,328 B raw / 240,036 B deflated) wired into build, APK, `x5sh` (`x5agent`, `agent`, `x5 agent`, `x5 agents`), `x5-linux` env, `ShellProcess.applyNativeEnv`, `LinuxRuntime` layout/wrappers
- [x] Optional harness registry: built-in `opencode`, `freebuff`, `luna` stub + custom `harness.json` discovery; install/update/uninstall/preflight/list/info/env; pinned SHA-256 verification (OpenCode 1.19.6 & 2.6.7, Freebuff 0.2.39, glibc 2.44); nothing bundled in APK/rootfs, no credentials
- [x] OpenCode: standalone musl install under `linux-home/.x5/harnesses/opencode`, wrapper prefers harness copy with legacy `/root/.local/bin` + `/usr/local/bin` fallback; `--version`, headless `run`, interactive TUI reply on TB330FU
- [x] Freebuff: glibc/Bun binary + private glibc 2.44 loader/libc under harness dir (fixes Phase 6 Alpine gcompat failure); `preflight`, `--version 0.2.39`, `doctor` 7 checks passed
- [x] Luna-ready adapter: config `/root/.config/luna`, wrapper/config stub, accepts binary or `harness.json` without core changes
- [x] Agent-ready guest env: PATH `/root/.x5/bin:/root/.local/bin`, `X5_AGENT_HOME`, `X5_HARNESS_HOME`, `X5_HARNESS`, XDG vars, per-harness config vars
- [x] Detached task runner: JSON metadata `.x5/agents/*.json`, logs `.x5/agents/logs/*.log`; `run/list/status/log [--follow]/stop/kill/resume/resume-argv/remove`; per-task `flock`; top-bar `ag` summary and `AG` notice; `x5 agent` default status
- [x] Resume + backup state: `MainActivity` runs `x5agent resume all --quiet` on startup; stale running/queued tasks resume (`resumes: 1`, `attempt=2`); `state-dump`/`state-restore` copy agent metadata + capped log tails (512 KiB)
- [x] Resource limits: RAM-tuned RSS soft/hard defaults (2 GB 200/256, 3 GB 320/384, 4 GB 400/512, 6 GB 768/1024, >6 GB 1536/2304; max agents 2/3/4), overrides `--soft/--hard` / `X5_AGENT_SOFT_MB` / `X5_AGENT_HARD_MB`; nice +10 start, soft limit nice +19, hard limit SIGSTOP + 5 s grace (`X5_AGENT_GRACE_SEC`) then SIGKILL, CPU >90% for 30 s → nice +19; no `RLIMIT_AS`; fixed CPU percent scaling bug verified host + device
- [x] Terminal support for harness TUIs: bracketed paste (DECSET 2004), colon-form SGR colors, DCS/APC/PM/SOS skipping in `TerminalView`
- [x] Host checks: `cargo test --workspace` passes; host limit-kill, resume, SIGPIPE, `--no-resume`, CPU-spin nice +19 verified
- [x] Device verification on TB330FU with release `0.8.0-phase8` (versionCode 9): harness install/preflight/update/uninstall/purge; OpenCode TUI/headless; Freebuff doctor; detached task force-stop/relaunch resume; hard-limit 310 MB kill under 100 MB cap; soft limit nice +19; CPU spin nice +19; state-dump/restore; app status/AG; legacy fallback
- [x] Screenshots `docs/screenshots/phase8-{status,tools,harnesses,freebuff,opencode-tui,resume,limits,cpu,storage}.png`; `docs/phase8-report.md` written; `plan.md`, `README.md`, `PROGRESS.md`, `docs/project-report.md`, `docs/test-matrix.md`, `docs/commands-minimal.md` updated
- [x] Release measurements: APK **5,512,440 B** (SHA-256 `ebe8b279fef01e522e344c7d2b2f8e66b17c6db26d3a72e5e42e68ea5e043643`, +245,197 B mostly `libx5agent.so` 240,036 B deflated); `classes.dex` 174,296 B raw / 86,321 B deflated; 10 native libs; cold start 393/389/392 ms (median **392 ms**); PSS **26,122–26,266 kB** (~26.2 MB, 3 processes) at terminal prompt
- [x] Committed/pushed; published GitHub release `v0.8.0-phase8` with asset `x5-v0.8.0-phase8-arm64.apk` (5,512,440 B)

### Phase 8 Device Verification (TB330FU, 2026-12-30)

- [x] `x5agent harness install opencode` → 1.19.6 (~209 MB, checksum verified); preflight ok; TUI replied to `hi`; headless `opencode run` completed; `--version` 1.19.6
- [x] `x5agent harness install freebuff` → 0.2.39 + private glibc 2.44 (~134 MB); preflight loader/libc/binary ok; `freebuff --version` 0.2.39; `freebuff doctor` 7 checks passed
- [x] OpenCode legacy fallback from rootfs `/usr/local/bin/opencode` verified after temporarily moving harness binary
- [x] Detached `x5agent run --title release-resume -- sleep 120`; `am force-stop` + relaunch → `resumes: 1`, `attempt=2`, running/alive, top bar `ag 1 run 4M`
- [x] Hard-limit `--soft 60 --hard 100` 300 MB allocation → `SIGSTOP`/5 s grace/`SIGKILL`, `status: killed`, `peak: 310 MB`, `killed_by_limit: true`
- [x] CPU spin task → 98–99% for 30 s → log `lowering priority to nice +19`, status `cpu_niced: true`; soft-limit nice +19 confirmed in debug run
- [x] `state-dump`/`state-restore` agent metadata/logs verified via control channel; top bar `ag none`/running; `x5 agent`/`x5 agents`
- [x] Storage (both installed): OpenCode 209.0 MB + config 14.3 MB, Freebuff 133.9 MB + config 7.5 KB, agents 14 KB; `/root` 354.8 MB
- [x] Release cold start 393/389/392 ms (median 392 ms); PSS 26,122–26,266 kB at terminal prompt; 3 processes

## Phase 9 — Performance and testing

- [x] Shell line editor (`rust/x5-shell/src/lineedit.rs` + `main.rs`): PTY edit/cooked mode switching, Emacs-style cursor/word editing, kill operations (`Ctrl+W/U/K`, `Alt+D/Backspace`), history recall with draft, 200-entry cap, per-pane history file, `Esc` timeout, UTF-8 input; 5 unit tests pass
- [x] Terminal escape codes (`TerminalView.kt`): reverse video (`SGR 7/27`), save/restore cursor attributes, real tab stops (`ESC H`, `CSI g`, `CSI I/Z`), `CSI a/e/``/I/Z`, `ESC Z` reply, ignore private SGR, cursor clamp
- [x] Input fixes: `Ctrl+Left/Right` word movement, `Ctrl+Del`, `Alt+Backspace/Del/Enter/letter`, vertical touch scroll direction
- [x] Device verification on TB330FU release `0.9.0-phase9` (versionCode 10): line editing cursor, history recall/append, `Ctrl+C`, `Ctrl+L`, reverse video (`docs/screenshots/phase9-lineedit.png`, `phase9-history.png`, `phase9-reverse.png`); 3-pane restore and browser/file-manager panes smoke-tested
- [x] Release verification script `scripts/verify-release.sh`: APK size budget, entry audit, version check, optional `--tests` and `--device`; PASS
- [x] User help `docs/user-help.md`: shortcuts, line editing, commands, browser, file manager, Alpine tools, backup/sync, harnesses/agents, storage paths, troubleshooting
- [x] Measurements (release `0.9.0-phase9`): APK **5,518,772 B** (SHA-256 `d0449ffb64883b48b84f4b1a862d3051c086666df38134cba308aca1479c34c7`, +6,332 B); `classes.dex` 175,668 B raw / 87,057 B deflated; cold start 421/454/419 ms (median **421 ms**); terminal-only PSS **25,627 kB** / RSS **135,492 kB** (3 processes); terminal+browser home PSS 70,820 kB; +file manager PSS 73,983 kB; restored 3-pane launch 1,256 ms
- [x] Low-end Android 8–11 coverage: API 26/28/29/30 x86_64 emulators (onboarding, snapshots/self-heal, status layout, 0 crashes) and real Redmi Note 8 Pro (Android 11 arm64, 6 GB; soft keyboard only)
- [ ] Other real T1–T4 arm64 devices: unavailable; full real-hardware matrix stays open
- [x] `docs/phase9-report.md` written; `plan.md`, `README.md`, `PROGRESS.md`, `docs/project-report.md` updated
- Open: battery profiling pending; exact size/RAM/startup budgets for low-end devices need user agreement; wrapped long-line editing and `Tab` completion not implemented

## Phase 10 — Full customization

- [x] Design implemented: immutable read-only APK/native-lib base + editable layer under `files/linux-home/.x5/layer` (guest `/root/.x5/layer`, `$X5_LAYER_DIR`); defaults seeded safely, no AndroidX/third-party deps
- [x] `Theme` + `LayerConfig` (`Layer.kt`): palette (`bg/fg/cursor/selection/top_bar/panel/panel_alt/raised/border/muted/accent/warn`), terminal `font_size`/`scrollback`/16-color `palette`, browser `search`/`home`/`user_agent`, files `show_hidden`/`start_path`; JSON validation with error reporting and safe defaults
- [x] Live theme/config application: `TerminalView` dynamic colors/font metrics/scrollback (`applyTheme`), `MainActivity` chrome/chips/launcher, `PaneContainer` chrome, `BrowserPane` toolbar/tabs/home/search/UA, `FileManagerPane` palette/hidden/start path (`applyLayerConfig` hooks)
- [x] Layout in editable layer: `layout.json` primary persisted layout (with pre-Phase-10 SharedPreferences migration), `layouts/single.json` + `layouts/dev.json`, live apply on reload, `x5 layout list|save [NAME]|load NAME|reload`
- [x] Shell customization: `x5sh` sources `$X5_LAYER_DIR/shell/rc.sh` at start and auto-reloads on mtime change before prompts; `alias`/`unalias` builtins with expansion; `layer` builtin (`status|reload|edit|path|list|base|verify`) forwarding via control server and reloading rc; layer `bin/` first on PATH and overrides applets/tools (POSIX scripts via `/system/bin/sh`, ELF direct)
- [x] Guest integration: `x5-linux` exports `X5_LAYER_DIR=/root/.x5/layer`, `X5_BASE_LOCKED=1`, adds `/root/.x5/layer/bin` to guest PATH, and uses `shell/guest-rc.sh` as interactive `ENV` when present; native `ShellProcess.applyNativeEnv` sets `X5_LAYER_DIR`/`X5_BASE_LOCKED` and prepends layer `bin` to PATH
- [x] Base lock: `files/x5-base.lock.json` SHA-256 manifest of APK + 10 native libs (rewrite on app upgrade, read-only after write); `x5 layer base/verify`; `resolveEditable` canonical path confinement; `layer edit` rejects absolute/`..` escapes; `base is locked` errors; fixed `verify-release.sh` aapt2 `head` SIGPIPE under pipefail
- [x] Help/docs: `docs/user-help.md` customization section + commands/paths/troubleshooting; `docs/phase10-report.md`; README/PROGRESS/plan/project-report/commands-minimal/test-matrix updated
- [x] Host tests: `scripts/test-layer.sh` (default JSON templates, rc env+aliases, layer bin scripts/tool override, runtime alias builtin, edit path confinement, interactive live rc auto-reload) PASS; wired into `scripts/verify-release.sh --tests`; `cargo test --workspace` PASS; `verify-release.sh --tests` PASS
- [x] Device verification on TB330FU release `0.10.0-phase10` (versionCode 11): upgraded from Phase 9, no crash; `x5 layer status/verify/base` (`base: locked and verified (11 immutable entries)`); `x5 layer edit ../escape` rejected `path escapes editable layer; base is locked`; wrote `theme.json` in X5 terminal and `x5 layer reload` applied blue/orange theme live; wrote rc alias in X5 and `layer reload`/auto-reload applied `p10` alias + default `x5-example` layer bin tool; edited `layout.json` to 2 horizontal terminal panes and `x5 layer reload` applied live (pid unchanged 29375); `x5 layout save p10split`/`load single`/`load p10split`; force-stop/relaunch restored theme + 2-pane layout + alias + verified base
- [x] Screenshots `docs/screenshots/phase10-{theme-reload,shell-reload,layout-reload,base-lock,restart}.png`
- [x] Release measurements: APK **5,535,576 B** (SHA-256 `de398df1d12cd38fea24b7e0855e059c267c9b77b1650586ae274df29c563031`, +16,804 B over Phase 9); `classes.dex` 197,144 B raw / 96,471 B deflated; cold start 320/332/340 ms (median **332 ms**, restored 2-pane custom-theme layout); PSS **27,811 kB** / RSS **133,908 kB**
- [x] `docs/phase10-report.md` written; README/PROGRESS/plan/project-report/commands-minimal/test-matrix updated; committed/pushed and GitHub release `v0.10.0-phase10` published
- [ ] Open/deferred: full on-device Android SDK/Rust/JDK build blocked by x86_64-only official SDK/NDK host tools (Phase 12 added fetch/edit/status + clear refusal; host build remains verified path). Low-end coverage added in Phase 12; other real T1–T4 hardware and physical battery measurement remain open

## Session Log

- **2026-12-27 16:50** — Audited repo, timestamps, code, and TB330FU device state. Found Phase 4 code already implemented and installed (`0.4.0-phase4`), pending hardening, complete device verification, screenshots, measurements, and documentation. Created `PROGRESS.md`.
- **2026-12-27 16:54** — Hardened `BrowserPane.kt` and `MainActivity.kt` (`file://` confinement, `onStateChanged`, home history, critical `onTrimMemory` eviction, 2dp progress bar, `Esc` stop).
- **2026-12-27 16:59** — Live device testing on TB330FU caught 4 bugs (`shouldOverrideUrlLoading` URL mutation, `onPageStarted` persistence skip, `data:` `download.bin` extension, unwanted IME popup on URL split). Fixed all 4, rebuilt cleanly (`1,512,078 bytes`), re-verified all fixes, ran cold-start/memory benchmarks, captured 6 screenshots in `docs/screenshots/phase4-*.png`.
- **2026-12-27 17:05** — Completed `docs/phase4-report.md`, updated `plan.md`, `README.md`, and `PROGRESS.md`. Phase 4 done; ready for Phase 5.
- **2026-12-27 17:33** — Picked up Phase 5 (code from the previous session). Rebuilt clean (`1,750,720 bytes`), installed on TB330FU, and verified the GUI panel on real `/storage/emulated/0` (All Files Access).
- **2026-12-27 17:48** — Device-tested GUI copy/move/mkdir/rename/delete, TUI move/copy/mkdir/rename/delete, `b`/`t` open, `x5 files`, and the `[Grant Storage]` flow; confirmed shared storage changes with `adb shell`.
- **2026-12-27 18:05** — Fixed stale top status after fm navigation, lost Copied/Moved status text (2.5 s hold), and `focus fm:0` label; clean build `1,751,008 bytes` + reinstall.
- **2026-12-27 18:10** — Ran cold-start (median 985 ms) and memory (app PSS 43.6 MB, total PSS ~45.5 MB, 3 processes) benchmarks on a restored 2-pane terminal + fm layout; captured 11 screenshots.
- **2026-12-27 18:20** — Wrote `docs/phase5-report.md`, updated `plan.md`, `README.md`, and `PROGRESS.md`. Phase 5 done; ready for Phase 6.
- **2026-12-28 19:35** — Plugged the X5 logo into the APK: generated legacy/round/adaptive launcher icons (mipmap-mdpi..xxxhdpi + anydpi-v26) from `X5 logo.png`, added `android:icon`/`roundIcon` in the manifest, and added the small logo to the in-app top bar. Rebuilt (`1,846,446 B`) and verified on TB330FU.
- **2026-12-28 19:45** — Implemented Phase 6 runtime: Alpine 3.20.9 asset extraction (`LinuxRuntime.kt`), vendored Termux proot/loader/talloc/libandroid-shmem, `rust/x5-linux` launcher, `x5sh` Linux-tool dispatch. Fixed Android 10+ W^X exec denial with `PROOT_LOADER` + nativeLibraryDir libs, `apk` hardlink failure with link2symlink, cwd alias mismatch, and interactive `SIGTTOU` job-control race.
- **2026-12-28 20:20** — Installed and verified git 2.45.4 (HTTPS clone/commit/branch/local bare-remote push/pull), nano 8.0 (interactive edit/save), Python 3.12.13 (script output + file write) in X5 terminal panes. Removed Claude Code/freebuff per lightweight requirement; installed OpenCode 1.19.6 standalone musl and removed node/npm/duplicate glibc package/caches; OpenCode TUI answered a prompt using its built-in free model.
- **2026-12-28 20:55** — Final clean build (`6,134,311 B`, `0.6.0-phase6`); measured cold start (median 725 ms), terminal-prompt memory (~39.0 MB PSS, 3 processes), guest startup and storage; copied 5 screenshots; wrote `docs/phase6-report.md` and updated `plan.md`, `README.md`, `PROGRESS.md`. Phase 6 committed and pushed.
- **2026-12-28 21:25** — Phase 6.1: forced dark theme + WebView dark mode + readable colors verified with Android night mode off; release R8/shrink build with WebP icons and dropped test lib (`5,011,697 B`, `0.6.1-phase6`, versionCode 7); terminal draw buffer + `apply()` layout saves; release benchmark (cold start median 347 ms terminal-only, PSS ~27.1 MB); cleaned guest caches; wrote `docs/phase6-1-report.md`, updated docs, and published GitHub release `v0.6.1-phase6`.
- **2026-12-29 11:55** — Phase 7 complete: implemented `rust/x5-backup` (CDC chunk store, snapshots, state capture/restore, git sync, safety guards), wired shell commands, per-pane history, and top-bar status; fixed proot `/sdcard` git safe.directory, SIGPIPE, latest-snapshot sorting, and state-restore ordering bugs. Verified host integration suite and real TB330FU release build (`0.7.0-phase7`, versionCode 8): delta savings, file/state restore, two-store git sync via bare remote on `/sdcard`, top bar status. Release APK 5,267,243 B, cold start median 406 ms, PSS ~27.4 MB; wrote `docs/phase7-report.md`, 4 screenshots, updated docs; committed, pushed, and published GitHub release `v0.7.0-phase7`.
- **2026-12-30 13:20** — Phase 9 (TB330FU part): completed shell line editor and terminal escape/input fixes from the previous session, verified them on TB330FU release `0.9.0-phase9` (line editing, history, `Ctrl+C/L`, reverse video, 3-pane restore), measured cold start (median 421 ms) and PSS (25.6 MB terminal-only; 73.98 MB with browser + file manager), wrote `scripts/verify-release.sh` (PASS with `--tests --device`), `docs/user-help.md`, `docs/phase9-report.md`, and updated `plan.md`, `README.md`, `PROGRESS.md`, `docs/project-report.md`. Low-end Android 8+ device matrix and battery profiling remain open.
- **2026-12-30 09:35** — Phase 8 complete: implemented `rust/x5-agent` (optional harness registry/installers for OpenCode, Freebuff via private glibc, Luna stub/custom manifests; detached task runner with JSON metadata/logs, auto-resume, RAM-tuned RSS soft/hard limits, CPU nice throttle, per-task flock), wired app/shell/terminal env and state capture/restore, and fixed SIGPIPE, SELinux alive check, notice timing, wrapper preservation, and CPU% scaling. Verified host workspace tests and TB330FU release `0.8.0-phase8` (versionCode 9): OpenCode TUI/headless, Freebuff doctor 7/7, force-stop resume, 310 MB hard-limit kill, CPU/soft nice +19, state dump/restore, harness storage. Final release APK 5,512,440 B (SHA-256 `ebe8b279fef01e522e344c7d2b2f8e66b17c6db26d3a72e5e42e68ea5e043643`), cold start median 392 ms, PSS 26,122–26,266 kB; wrote `docs/phase8-report.md`, 9 screenshots, updated all docs; committed, pushed, published GitHub release `v0.8.0-phase8`.
- **2026-12-31 15:10** — Phase 10 complete: implemented immutable APK base + editable layer (`Layer.kt`: theme/terminal/browser/files configs, live layout.json, base manifest/hash lock, safe path resolver), live theme/config apply across terminal/top bar/chips/panes/browser/file manager, shell rc/alias/`layer` builtin/layer-bin override/auto-reload, guest `ENV`/PATH wiring, `x5 layer ...`/`x5 layout ...` controls and `LY` button, help/docs. Host `scripts/test-layer.sh` + `cargo test --workspace` + `verify-release.sh --tests` PASS; fixed `verify-release.sh` aapt2 SIGPIPE and base-manifest read-only rewrite on upgrade. Device-verified on TB330FU release `0.10.0-phase10` (versionCode 11) with inside-X5 theme, shell alias/bin, layout edits live via reload (same pid), base verify/escape rejection, and restart persistence; screenshots `phase10-*.png`. Release APK 5,535,576 B (SHA-256 `de398df1d12cd38fea24b7e0855e059c267c9b77b1650586ae274df29c563031`), cold start median 332 ms, PSS 27,811 kB; optional on-device full-source rebuild flow remains deferred.


## Phase 11 — Snapshots and self-heal (2026-12-31)

Status: **done** on TB330FU + host tests; included in `0.12.0-phase12`
(versionCode 12). Report: `docs/phase11-report.md`.

- [x] `Snapshots.kt`: dedicated `files/x5-selfheal` store via
  `libx5backup.so --store`, layer-only selection, no `X5_HOME` in child env,
  keep count file (default 5), fingerprint excluding `.revision`, status,
  list, detail, take/takeIfChanged, prune, restore (`--no-state`), last-good
  snapshot and heal record.
- [x] Rust `x5backup prune [--keep N] [--dry-run]` removes old manifests and
  unreferenced chunks; host `cargo test --workspace` PASS.
- [x] `Layer.kt`: health checks for base verify, required layer files,
  config errors, layout JSON (incl. splits), defaults repair.
- [x] Boot/reload self-heal in `MainActivity.kt`: boot restores last good or
  repairs defaults and records heal; clean boot/reload takes snapshot if
  changed; base errors are warnings/errors and not hidden by layer restore.
- [x] Top-bar `SN` (tap take, long-press status) and `?` guide buttons;
  status line shows snapshot summary; `x5 snapshot ...` commands.
- [x] Onboarding first-run wizard (`Onboarding.kt`): theme preview, layout
  preset, aliases, quick tips, Guide/Start; writes layer files and reloads
  live; `setup_done_v1` prefs; `x5 setup [reset|guide]`.
- [x] Device verify: manual snapshot + broken theme reload auto-restore,
  broken JSON boot auto-restore, `SN` tap/long-press, `?` guide, onboarding
  fresh choose/complete; screenshots `docs/screenshots/phase11-*.png`.
- [x] Host test `scripts/test-snapshots.sh` wired into
  `scripts/verify-release.sh --tests`; PASS.

## Phase 12 — Final integration and release (2026-12-31)

Status: **done** on TB330FU + API 26/28/29/30 emulators + Redmi Note 8 Pro + host tests. Report:
`docs/phase12-report.md`, matrix in `docs/test-matrix.md`. Release: `0.12.0-phase12` (versionCode 12).

- [x] On-device source flow: `SourceTools.kt`, `x5 source
  status|fetch|edit|build|install|log`, `scripts/on-device-build.sh`;
  fetch/status/build-refusal verified on fresh-cleared device.
- [x] Size pass: trimmed unused OpenSSL engine/module dirs and Alpine keys
  from rootfs, deterministic recompress; asset 3,949,657 → 3,882,746 B;
  APK 5,535,576 → 5,490,544 B. Fresh extraction + `apk add git` verified.
- [x] Docs site in `docs/` (`index.html`, `style.css`, `.nojekyll`, logo)
  published via GitHub Pages from `main` `/docs`.
- [x] Docs: `docs/on-device-source.md`, `docs/user-help.md`,
  `docs/commands-minimal.md`, `docs/test-matrix.md`,
  `docs/project-report.md`, `docs/phase11-report.md`,
  `docs/phase12-report.md`, README, PROGRESS, plan.
- [x] Version bump to 12 / `0.12.0-phase12`; release build verified with
  `scripts/verify-release.sh --tests` PASS.
- [x] Fresh-clear device verification: onboarding, trimmed rootfs, `git`,
  snapshots/self-heal, source status/fetch/refusal, cold start median
  355 ms, PSS 28,625 kB, release smoke PASS.
- [x] Commit, push, tag `v0.12.0-phase12`, publish GitHub release with APK.
- [x] Low-end verification (details in `docs/test-matrix.md`): API 26/28/29/30
  emulators (onboarding 886–1922 ms, cold 431–1124 ms, PSS
  18.8–35.3 MB, 0 crashes, onboarding/snapshots/self-heal OK); real Redmi
  Note 8 Pro (Android 11 arm64, 6 GB, soft keyboard only): onboarding,
  terminal input, Alpine git 2.45.4, snapshots/self-heal, source
  fetch/refusal, cold start 296/224/251 ms median 251 ms, PSS 50,089 kB /
  RSS 176,339 kB, 0 crashes.
- [ ] Other real T1–T4 arm64 hardware: unavailable; emulator coverage and
  Redmi are not the full real-hardware matrix. Battery result below.

