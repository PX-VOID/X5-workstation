# X5 Phase 9 report — Performance and testing

Goal: harden and measure the full build before customization and snapshots:
fix terminal escape-code gaps, fix input behavior, add repeatable release
checks, write user help, and record size, speed, and memory numbers.

Status: **done on the available device (Lenovo TB330FU, Android 14, T5)",
with the low-end Android 8+ part of the device matrix still open (no such
device is available). Build: `0.9.0-phase9` (versionCode 10),
`arm64-v8a` only, `minSdk 26`, `targetSdk 35`.

Release APK: **5,518,772 B** (5.26 MiB), SHA-256
`d0449ffb64883b48b84f4b1a862d3051c086666df38134cba308aca1479c34c7`.
Phase 8 APK was 5,512,440 B (+6,332 B).

## Deliverables

| Deliverable | Status |
|---|---|
| Measure and trim app size, RAM, startup, battery | APK size kept flat (+6.3 KB); cold start, PSS/RSS measured on TB330FU for terminal-only and mixed layouts; battery profiling not done. |
| Full device matrix T1–T5 | **Open:** only T5 (TB330FU) is available; T1–T4 (Android 8–11 low-end arm64) need real hardware. The x86_64 emulator is not an arm64 substitute. |
| Fix terminal escape-code gaps | Done: reverse video (`SGR 7/27`), save/restore cursor attributes, tab stops (`CHT`, `CBT`, `TBC`, `ESC H`, resize keep/reset), `CSI a/e/``/I/Z`, ignore private `SGR` forms, `ESC Z` device attributes reply, cursor clamp at right margin. |
| Fix input bugs (keyboard/touchpad/touch) | Done: shell line editor with history, cursor and word editing; `Ctrl+Left/Right`, `Ctrl+Del`, `Alt+Backspace`, `Alt+Del`, `Alt+Enter`, `Alt+letter`; touch scroll direction fixed. |
| Write user help (shortcuts, commands, sync, harness) | Done: `docs/user-help.md`. |
| Test report with size and speed numbers | This report. |
| Repeatable regression checks | Done: `scripts/verify-release.sh` (APK size budget, entry audit, version check, optional host tests and device smoke). |

## Changes in this phase

### Shell line editor (`rust/x5-shell/src/lineedit.rs`, `main.rs`)

- The interactive shell now switches its PTY to non-canonical/no-echo mode
  only while reading a command line, and back to cooked mode while child
  commands run.
- `Editor` supports cursor movement (`Left/Right`, `Home/End`, `Ctrl+A/E/B/F`,
  `Alt+B/F`, `Ctrl+Left/Right`), delete/backspace by character and word
  (`Ctrl+W`, `Ctrl+U`, `Ctrl+K`, `Alt+D`, `Alt+Backspace`), and UTF-8 input.
- `History` loads the per-pane history file (`X5_HISTORY_FILE`), caps at 200
  entries, skips blank lines and duplicates, and restores the current draft
  after navigating Up/Down (`Ctrl+P`/`Ctrl+N`).
- Escape sequences use a short poll timeout so a lone `Esc` never hangs.
- `Ctrl+C` cancels the current line; `Ctrl+L` / `Alt+L` clears the screen and
  redraws the line; multi-line continuations keep the `> ` prompt.
- Five unit tests cover editing, kill operations, word movement, history
  recall/draft, and history cap/deduplication. All pass.

### Terminal view (`app/src/main/java/dev/x5/app/TerminalView.kt`)

- `SGR 7` (reverse video) and `SGR 27` are supported; saved cursor state
  (`ESC 7`/`ESC 8`, `CSI s/u`) now includes colors, bold, and reverse.
- Tab stops are real state: default every 8 columns, `ESC H` sets, `TBC`
  (`CSI g 0/3`) clears, `CHT`/`CBT` move forward/back, and resize preserves
  existing stops and fills new columns.
- `CSI a` (right), `CSI e` (down), `CSI `` ` `` (column), `CSI I`, `CSI Z`,
  and `ESC Z` (device attributes reply) added.
- Private `SGR` sequences (`>`, `?`, `!` prefixes) are ignored instead of
  being parsed as colors.
- Cursor drawing clamps the column at the right margin.
- Key handling maps `Ctrl+Left/Right` to word movement, `Ctrl+Del` to
  `Ctrl+W`, `Alt`+keys to meta sequences, and fixes vertical touch scroll
  direction.
- Verified on TB330FU: line editing with arrow keys, history recall and
  append, `Ctrl+C`, `Ctrl+L`, and reverse video output. Screenshots:
  `phase9-lineedit.png`, `phase9-history.png`, `phase9-reverse.png`.

### Release verification script (`scripts/verify-release.sh`)

Usage: `scripts/verify-release.sh [APK] [--tests] [--device]`.

- Checks the APK exists and is under the size budget
  (`X5_MAX_APK_BYTES`, default 6,000,000 B), prints size and SHA-256.
- Verifies required entries: manifest, `classes.dex`, Alpine asset, and the
  10 native libs; rejects test/dev libs, harness binaries, and non-arm64 libs.
- Reads package, versionCode/versionName, and minSdk with `aapt2` and
  requires `dev.x5.app`, minSdk 26.
- `--tests` runs `cargo test --workspace` with a host target directory.
- `--device` installs, force-stops, launches, checks the process is alive,
  prints PSS/RSS, and fails on a recent fatal crash in logcat.
- Run against the final APK with `--tests --device`: **PASS**.

### User help (`docs/user-help.md`)

Covers first start and storage permission, panes/workspaces shortcuts,
terminal line editing and shell reference, `x5` control commands, browser,
GUI and TUI file manager, Alpine tools, backup and git sync, harness setup
and agent tasks/limits, storage layout, and troubleshooting.

## Measurements (release `0.9.0-phase9`, TB330FU)

| Metric | Phase 8 (`0.8.0-phase8`) | Phase 9 (`0.9.0-phase9`) |
|---|---|---|
| APK size | 5,512,440 B | **5,518,772 B** (+6,332 B) |
| `classes.dex` raw / deflated | 174,296 B / 86,321 B | 175,668 B / 87,057 B |
| `libx5sh.so` raw / deflated | — | 439,896 B / 229,115 B |
| Native libs in APK | 10 | 10 |
| Cold start, terminal-only (3 runs) | 392 ms median | **421 ms median** (421/454/419) |
| PSS / RSS at terminal prompt (3 processes) | ~26.2 MB PSS | **25,627 kB / 135,492 kB** |
| Terminal + browser home (2 panes) | — | **70,820 kB PSS / 229,900 kB RSS** |
| Terminal + browser home + file manager (3 panes) | — | **73,983 kB PSS / 234,020 kB RSS** |
| Restored 3-pane cold launch (`am start -W`) | — | 1,256 ms |
| Battery | not measured | **not measured** |

- The +6.3 KB APK change is the shell line editor and terminal parser
  updates; the Alpine asset, dex, and other libs are unchanged in size class.
- Cold start was 29 ms slower than Phase 8 in this sample; with three runs
  and a device in active use this is within run-to-run variance and still far
  under the 1 s provisional target. It should be re-checked on a quiet
  device before release.
- Memory for mixed layouts is dominated by WebView, as in Phases 3–4.
- Battery was not profiled: no isolated screen-off test was run. The app
  holds no wake locks and starts no background polling loop; agent tasks
  are detached processes only while tasks exist.

### Provisional budgets

| Budget | Value | Current |
|---|---|---|
| Release APK | ≤ 6,000,000 B (enforced by `verify-release.sh`) | 5,518,772 B |
| Idle terminal PSS | ≤ 64 MB (Phase 1 target), stretch ≤ 32 MB | 25.6 MB |
| Cold start (terminal-only) | ≤ 1,000 ms | 421 ms median |

Exact budgets for low-end devices still need user agreement (open item).

## Device matrix

| Class | Device | Status |
|---|---|---|
| T5 (Android 12–15, 3–4+ GB) | Lenovo TB330FU, Android 14, 8 GB | Verified (this phase and Phases 1–8) |
| T4 (Android 11, 3 GB) | x86_64 emulator only | Not arm64; cannot verify arm64 proot/tools |
| T3 (Android 10, 2–3 GB) | none | **Open** |
| T2 (Android 9, 2 GB) | none | **Open** |
| T1 (Android 8 Go, 1–2 GB) | none | **Open** |

The full-matrix exit criterion stays open until real low-end arm64 devices
are available. `verify-release.sh --device` gives a one-command smoke test
for each device once connected.

## Known limits and open items

- Shell line editing is single-line only: a very long line that wraps has no
  horizontal scrolling or cursor movement across wrapped rows, and there is
  no `Tab` completion. Functions, `case`, and heredocs are still not in the
  shell.
- Low-end Android 8–11 devices are untested; WebView memory and old WebView
  versions on those devices remain the main risk.
- Battery drain is not measured.
- Exact size/RAM/startup budgets for low-end hardware need user agreement.
- No graphical task manager or snapshot browser yet (later phases).

## Verification commands

```sh
# host unit tests + APK audit + device smoke
scripts/verify-release.sh --tests --device

# build release from source
scripts/build-release.sh
```

Phase 9 leaves the tree ready for Phase 10 (editable layer and
customization).
