# X5 Phase 6.1 report — optimization, forced dark mode, release

Goal: keep X5 lightweight on storage and RAM, improve UI responsiveness, fix
the white / barely-visible-text UI seen on another Android device, force dark
mode everywhere, and publish a signed release APK on GitHub.

Status: **complete** on the real arm64 tablet (Lenovo TB330FU, Android 14,
API 34, arm64-v8a, 8 GB RAM). Build: `0.6.1-phase6` (versionCode 7),
`arm64-v8a` only, `minSdk 26`, `targetSdk 35`.

Release: GitHub tag [`v0.6.1-phase6`](https://github.com/PX-VOID/X5-workstation/releases/tag/v0.6.1-phase6)
with asset `x5-v0.6.1-phase6-arm64.apk`.

## Deliverables

| Deliverable | Status |
|---|---|
| Smaller release APK | Done: **5,011,697 B** (4.78 MiB), SHA-256 `37a32e30aee6ba43988076d26c03eaa02d64dac93a5743951022fd59f8176a68`, down from 6,134,311 B Phase 6 debug (-1,122,614 B, -18.3%). |
| See also comprehensive report | The [X5 project report](docs/project-report.md) contains the full phase history, architecture rationale, measurements across all phases, and future plans (Phases 7–12).
| Performance / storage cleanup | Done: R8 minify + resource shrinking, PNG→WebP icons, `libx5tuitest.so` dropped from the APK, draw-path allocation removed in `TerminalView`, layout saves use `SharedPreferences.apply()`, guest caches cleaned. |
| Force dark mode / readability | Done: explicit platform dark theme + night-mode override in the Activity; tested with Android system night mode **off** — terminal, browser and file manager all stay dark and readable. |
| GitHub release | Done: tag `v0.6.1-phase6`, release APK attached and published. |

## Optimization changes

### APK and resources

- **Release build type** (`app/build.gradle.kts`, `app/proguard-rules.pro`):
  `isMinifyEnabled = true`, `isShrinkResources = true`, Android optimized
  ProGuard rules, and a local signing config using `~/.android/debug.keystore`
  when present (sideload key; replace with a private key for store builds).
  Debug builds remain unchanged via `scripts/build-apk.sh`.
- **New `scripts/build-release.sh`**: builds Rust, runs
  `./gradlew --no-daemon clean assembleRelease`, prints the APK path and
  packaged native libraries.
- **DEX**: R8 reduced `classes.dex` from ~2.37 MB raw in the Phase 6 debug
  APK to **156,784 B raw / 77,858 B compressed** (~93% smaller raw).
- **Resources**: launcher/top-bar PNGs converted to WebP (16 files,
  `28,744 B` raw total vs `90,913 B`; resource table `3,216 B`); the X5 logo
  artwork is unchanged.
- **Native libraries**: `x5-tui-test` is no longer built/copied or packaged,
  removing `libx5tuitest.so` (~278 KB raw / ~152 KB compressed).
  Remaining 8 libs: 1,884,720 B raw / 954,214 B compressed.
- **Dominant remaining cost**: Alpine minirootfs asset is 3,949,657 B raw and
  3,929,153 B compressed — 78.4% of the release APK.

### Runtime and UI

- **`TerminalView.onDraw`**: replaced per-run `StringBuilder` allocations
  with a reusable `CharArray` (`drawChars`) for run text and cursor erase.
- **`MainActivity.saveLayout`**: uses `SharedPreferences.Editor.apply()`
  instead of synchronous `commit()` to avoid blocking the UI thread.
- **Guest storage**: cleared `/var/cache/apk`, `/tmp`, `~/.cache`; kept the
  on-demand OpenCode 1.19.6 harness (`~277 MB` rootfs + `~17 MB` home with
  OpenCode installed; tools-only rootfs remains ~70.7 MB). Claude Code,
  freebuff, node/npm and duplicate/cached files remain removed.

## Forced dark mode and readability fix

The reported white/barely-visible-text UI came from relying on the platform
default theme/widget rendering on another device. X5 now sets its colors
explicitly and refuses night-mode drift:

- `res/values/colors.xml` + `res/values/styles.xml`: explicit dark palette
  (`#0B0F14` bg, `#161B22` panels, `#E6EDF3` text, `#8B949E` muted, `#58A6FF`
  accent, `#264F78` selection), dark system bars, `windowLightStatusBar=false`,
  dark platform control/text/highlight attributes, transparent list selector.
- `res/values-v27/styles.xml`: `windowLightNavigationBar=false`.
- `res/values-v29/styles.xml`: `forceDarkAllowed=false` (stop OEM force-dark
  from inverting colors), status/navigation bar contrast enforcement disabled.
- `MainActivity.attachBaseContext()`: overrides `uiMode` to
  `UI_MODE_NIGHT_YES` for the Activity configuration; API 31+ also calls
  `UiModeManager.setApplicationNightMode(MODE_NIGHT_YES)`.
- `MainActivity.forceDarkChrome()`: paints window/decor dark, clears
  `APPEARANCE_LIGHT_STATUS_BARS` / `APPEARANCE_LIGHT_NAVIGATION_BARS` (API 30+)
  or legacy light-bar flags, and disables system-bar contrast enforcement.
- Explicit dark selection/highlight colors on launcher, browser address and
  file-manager inputs.
- `BrowserPane`: WebView dark mode via `setAlgorithmicDarkeningAllowed(true)`
  (API 33+) or `forceDark = FORCE_DARK_ON` (API 29–32), plus
  `<meta name="color-scheme" content="dark">` in the home page.

### Device checks on Lenovo TB330FU (2026-12-28)

Tested with the optimized release APK installed over the Phase 6 build, and
with **Android night mode turned off** (`adb shell cmd uimode night no`) to
reproduce light-mode devices:

- Cold launch: terminal stays dark with readable light text; system taskbar
  remains the OS-owned light bar.
- Split browser (`x5 browser https://example.com`) and file manager
  (`x5 files`): both render dark surfaces, readable rows/controls, and the
  external page is algorithmically darkened (screenshot
  `docs/screenshots/phase6-1-forced-dark-lightmode.png`).
- Release tools runtime: `git --version` → `git version 2.45.4`,
  `python3 --version` → `Python 3.12.13`, echo test OK
  (`docs/screenshots/phase6-1-release-tools.png`).
- Layout persistence: 3-pane layout restored after force-stop/restart;
  closing panes persists the terminal-only layout.
- Guest cleanup verified: apk cache/tmp cleaned; OpenCode retained as the
  optional on-demand harness.

### Measurements (release build, TB330FU)

| Metric | Phase 6 (`0.6.0-phase6`, debug) | Phase 6.1 (`0.6.1-phase6`, release) |
|---|---|---|
| APK size | 6,134,311 B | **5,011,697 B** |
| `classes.dex` (raw / deflated) | ~2.37 MB / ~935 KB | **156,784 B / 77,858 B** |
| Resources raw | ~172 KB (PNG) | **~28.7 KB (WebP+XML)** |
| Cold start, terminal-only | 725 ms median | **347 ms median** (346/347/332) |
| Cold start, restored 3-pane WebView+FM | — | **704 ms median** (768/704/695) |
| PSS at terminal prompt | ~39.0 MB total (38,113 + 1,825 kB) | **~27.1 MB total** (26,198 kB main + 872 kB helper) |

PSS varies by ±2–4 MB between runs; the fresh terminal-only run is quoted.
The dominant fixed storage cost is the 3.95 MB Alpine asset; everything else
in the release APK is ~1.08 MB.

## Packaging rules and open items

- Sideload release uses the local debug keystore when available; a private
  release key should replace it for Play/store distribution.
- `x5-tui-test` source remains in the repo for TUI escape-code testing, but
  is no longer built or packaged into the APK.
- OpenCode remains large in RAM (~0.8–1.9 GB) and optional; install/run it
  only on demand.
- Low-end Android 8+ device verification is still open.
