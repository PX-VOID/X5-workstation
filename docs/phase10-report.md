# X5 Phase 10 report — Full customization

Goal: let the user edit X5's own theme, layout, terminal/browser/file-manager
settings, shell and tools from inside X5 while using it, reload changes live
where possible, keep the compiled APK base immutable, and document the flow.

Status: **done** on the available arm64 tablet (Lenovo TB330FU, Android 14,
8 GB RAM) and host tests. Build: `0.10.0-phase10` (versionCode 11),
`arm64-v8a` only, `minSdk 26`, `targetSdk 35`.

Release APK: **5,535,576 B** (5.28 MiB), SHA-256
`de398df1d12cd38fea24b7e0855e059c267c9b77b1650586ae274df29c563031`.
Phase 9 APK was 5,518,772 B (+16,804 B). `classes.dex` 197,144 B raw /
96,471 B deflated.

## Deliverables

| Deliverable | Status |
|---|---|
| Immutable base with editable layer, or build-on-device fallback | **Editable layer + base lock done**; optional on-device full-source rebuild fallback not implemented (deferred follow-up). |
| Edit and reload flow for every part | Done for theme, terminal view config, tiling layout, browser pane, file manager, shell, and tools/scripts via the editable layer. Compiled Kotlin/Rust source is base and is not live-editable. |
| Help page on customizing X5 | Done: `docs/user-help.md` section 9 + troubleshooting; in-layer `README.md`; README usage section. |
| Lock base against edits from editable layer | Done: read-only installed APK + SHA-256 manifest verify + canonical path confinement + locked error responses. |
| Theme, shell command, layout made inside X5 and shown after reload | Done on TB330FU (`phase10-theme-reload.png`, `phase10-shell-reload.png`, `phase10-layout-reload.png`). |
| X5 keeps running while editing | Done: same app PID across live theme/shell/layout reloads; app stayed alive through file writes/reloads. |
| Base cannot be changed from editable layer | Done: `x5 layer edit ../escape` rejected; `x5 layer verify` reports 11 immutable entries locked/verified; host tests cover path guard. |

## Architecture

### Immutable base

The base is the compiled APK: Kotlin dex/resources, the 10 native `.so`
libraries, and the Alpine asset. Android installs it read-only under
`/data/app`. A base manifest is written to `files/x5-base.lock.json`
(app-private storage, outside the layer) with schema, package/version,
layer path, and SHA-256 + size for the APK and every native library
(11 immutable entries on arm64).

- On first run, or after an app version change, the manifest is regenerated.
  It is temporarily made owner-writable for upgrade replacement, then
  made read-only again (`setWritable(false)`).
- `x5 layer verify` recomputes SHA-256 of the current APK/native libs and
  compares paths/hashes; it reports changed/missing/extra entries.
- `x5 layer base` prints lock path, entry count, and verify result.
- Native and guest shells receive `X5_BASE_LOCKED=1` and `X5_LAYER_DIR`.
- Path edits through `x5 layer edit` / shell `layer edit` resolve inside
  `linux-home/.x5/layer` with canonical paths; `..`, absolute escapes and
  symlink escapes are rejected with `path escapes editable layer; base is
  locked` / `base is locked`.
- Limitation: the manifest is readable/writable by the same app UID, so it
  is an integrity/tamper check and guard rail rather than protection against
  a fully compromised app sandbox; Android itself enforces APK immutability.

### Editable layer

Host path: `files/linux-home/.x5/layer` (guest `/root/.x5/layer`,
`$X5_LAYER_DIR`). Defaults are seeded once (only if missing/empty, so user
edits survive upgrades):

| File | Contents / control |
|---|---|
| `README.md` | In-layer quick reference |
| `theme.json` | `bg`, `fg`, `cursor`, `selection`, `top_bar`, `panel`, `panel_alt`, `raised`, `border`, `muted`, `accent`, `warn` (`#RRGGBB`) |
| `terminal.json` | `font_size` 8–32 (default 15), `scrollback` 100–10000 (default 1000), optional 16-entry `palette` |
| `layout.json` | Live tiling layout JSON (`version`, `active`, `workspaces[].root/focus`, pane/split nodes) |
| `layouts/single.json`, `layouts/dev.json` | Seeded layout presets; more via `x5 layout save NAME` |
| `browser.json` | `search` URL template requiring `{q}`, `home` URL (empty = built-in home), `user_agent` (empty = WebView default) |
| `files.json` | `show_hidden` (bool), `start_path` (`~/...` or absolute; new panes) |
| `shell/rc.sh` | `x5sh` rc: env vars, `alias`/`unalias`, commands; sourced at start, auto-reloads on change before prompt, or via `layer reload` |
| `shell/guest-rc.sh` | Optional `ENV` file for interactive Alpine `/bin/sh` |
| `bin/` | Executable POSIX-sh scripts (run with `/system/bin/sh`) or ELF binaries; prepended to native and guest PATH and override tool dispatch |

JSON parse/validation errors are collected and returned by reload/status;
bad colors, palette lengths, browser search without `{q}`, out-of-range
font/scrollback and bad JSON are reported without crashing X5 (defaults or
previously loaded values remain usable).

## Code changes

### Kotlin app

- **`Layer.kt` (new)**:
  - `Theme`: mutable `@Volatile` palette + terminal font/scrollback/ANSI
    palette; `Theme.load(layerDir)` parses `theme.json`/`terminal.json`
    with validation and defaults; `LayerConfig.load` parses
    `browser.json`/`files.json`.
  - `EditableLayer`: `ensure` seeds defaults and base lock; `reload` loads
    configs, increments revision, writes `.revision`; `resolveEditable`
    canonical path confinement; `editableParts`/`statusLine`; base manifest
    generation, upgrade rewrite, SHA-256 verify.
- **`MainActivity.kt`**:
  - `onCreate` seeds layer, loads configs before UI creation, applies
    theme; `x5 layer ...` and `x5 layout ...` control commands; top-bar
    `LY` reload button; `applyThemeToChrome()` updates root/top bar/status/
    content host/launcher/chips/buttons; `reloadLayerInternal()` reloads
    configs, applies changed `layout.json`, reports revision/errors/layout
    state; `applyLayoutRaw` parses and replaces workspace tree live.
  - Layout persistence now writes `layer/layout.json` plus existing
    SharedPreferences; startup loads layer layout first and migrates an
    old prefs-only layout into the layer file.
  - Preset management `x5 layout list|save [NAME]|load NAME|reload` with
    name validation `[A-Za-z0-9_-]{1,40}`.
- **`TerminalView.kt`**:
  - `FG_COLOR`/`BG_COLOR`/`CURSOR_COLOR`/`SELECTION_BG` are dynamic
    `Theme` getters; first 16 ANSI colors use `Theme.ansi`; metrics
    (`cellW/cellH/baseline`) became mutable; `recomputeMetrics()` uses
    `Theme.terminalFontSize`.
  - `applyTheme()` recolors background, recomputes metrics, trims
    scrollback to `Theme.scrollback`, resizes channel grid and notifies
    PTY resize, invalidates; scrollback cap writes use `Theme.scrollback`.
- **`Panes.kt` / `PaneContainer.kt`**: `Pane.applyLayerConfig()` hook;
  `TerminalPane` calls `terminalView.applyTheme()`; `PaneContainer`
  chrome paints use `Theme` and `applyTheme()` propagates to all panes.
- **`BrowserPane.kt`**: replaced hardcoded palette with `Theme`; search
  uses `LayerConfig.browserSearch` with `{q}`; home loading respects
  `browserHome` (http/https/file/about/data/content or empty built-in
  home); WebView user agent follows `browserUserAgent`; `applyLayerConfig()`
  refreshes toolbar/tab/status/url chrome, WebView UA and home tabs.
- **`FileManagerPane.kt`**: replaced hardcoded colors with `Theme`;
  initial directory honors `filesStartPath` (falling back to default root);
  `showHidden` seeded from `filesShowHidden`; `applyLayerConfig()` updates
  chrome, hidden flag and refreshes list.
- **`ShellProcess.kt`**: native env exports `X5_LAYER_DIR`,
  `X5_BASE_LOCKED=1`, and prepends `layer/bin` to `PATH` (overriding the
  `applyNativeEnv` env used by shell/agent/native children).

### Rust shell and runtime

- **`rust/x5-shell/src/exec.rs`**:
  - New builtins `alias`, `unalias`, `layer`; `alias`/`unalias` manage a
    `HashMap<String, String>` on `Shell`; simple-command alias expansion
    (recursive up to 16, cycle-guarded, args appended) runs after word
    expansion.
  - `find_layer_bin`/`is_layer_bin_path`/`wrap_layer_script` resolve
    executable `$X5_LAYER_DIR/bin/NAME` before applets/x5fm/backup/agent/
    linux dispatch; scripts run via `/system/bin/sh` (or `/bin/sh`), ELF
    binaries run directly; layer bin path overrides are also wrapped when
    invoked by explicit path or PATH.
  - `reload_layer_rc()` sources `$X5_LAYER_DIR/shell/rc.sh` with mtime+size
    signature tracking; preserves positional args/script name; errors go to
    stderr.
  - `builtin_layer`: `status|list|base|verify` forwarded over the app
    control channel (`x5 ...`); `reload` forwards and reloads rc
    immediately; `edit|path|dir REL` prints layer path and rejects absolute/
    `..` escapes; `help` usage.
  - `builtin_x5` refactored to shared `send_control`.
- **`rust/x5-shell/src/main.rs`**: interactive loop sources rc at startup
  and checks `reload_layer_rc()` before prompts (prints
  `x5: layer rc reloaded` when changed); non-interactive `-c`/script modes
  also source rc at startup.
- **`rust/x5-linux/src/main.rs`**: guest `PATH` starts with
  `/root/.x5/layer/bin`; exports `X5_LAYER_DIR=/root/.x5/layer` and
  `X5_BASE_LOCKED=1`; sets `ENV=/root/.x5/layer/shell/guest-rc.sh` when
  that file exists (host path checked under linux home).

### Scripts

- **`scripts/test-layer.sh` (new)**: builds host `x5sh` in a temp target,
  validates all default JSON templates in `Layer.kt`, checks rc env/aliases,
  layer bin script + tool override, runtime `alias` builtin, `layer edit`
  path confinement, and interactive PTY auto-reload of rc on change.
- **`scripts/verify-release.sh`**: `--tests` now also runs
  `scripts/test-layer.sh`; fixed `aapt2 dump badging | head` SIGPIPE under
  `pipefail` by capturing full output before taking the first 5 lines.
- **`scripts/build-release.sh`**: unchanged build flow; release built with
  R8/shrink and no new dependencies.

## Verification

### Host checks (PASS)

```sh
scripts/test-layer.sh                         # PASS: JSON templates, rc/alias/bin, path guard, live rc auto-reload
cd rust && cargo test --workspace             # PASS (existing lineedit unit tests)
scripts/verify-release.sh --tests             # PASS (size, entries, version/minSdk, cargo tests, layer tests)
```

Release audit: APK 5,535,576 B under 6,000,000 B budget; required entries
present (manifest, dex, Alpine asset, 10 arm64 libs); no test libs, harness
binaries, or non-arm64 libs; package `dev.x5.app`, versionCode 11,
versionName `0.10.0-phase10`, minSdk 26, targetSdk 35.

### Device verification (Lenovo TB330FU, Android 14, release)

Installed over Phase 9 (`versionCode 10` → `11`), launched cleanly (no
fatal logcat entries). Test steps were performed inside the X5 terminal on
the device (keystrokes via ADB input injection into the focused terminal):

1. **Layer status/base lock**: `x5 layer status` printed revision 1,
   `config=ok`, and all layer paths. `x5 layer verify` printed `base: locked
   and verified (11 immutable entries)`. `x5 layer base` printed the
   read-only APK summary, manifest path and verification result. `x5 layer
   edit ../escape` returned `path escapes editable layer; base is locked`.
   Screenshot: `docs/screenshots/phase10-base-lock.png`.
2. **Theme edit + live reload**: wrote
   `{"bg":"#102030","fg":"#E6EDF3","accent":"#FF8800"}` to `theme.json`
   from the terminal, then `x5 layer reload`. Output: `layer r2 config=ok
   layout=unchanged (theme, terminal, browser, files, shell rc)`; the
   background, pane border/cursor and chrome changed to the new colors
   live without restarting. Screenshot:
   `docs/screenshots/phase10-theme-reload.png`.
3. **Shell rc/alias + layer bin + auto-reload**: default `hello-layer`
   printed `hello from X5 editable layer`; default `x5-example hi` ran from
   layer `bin/`; appended `alias p10='echo phase10-alias-ok'` to
   `shell/rc.sh` via `echo ... >> shell/rc.sh`. The next prompt printed
   `x5: layer rc reloaded` automatically; `layer reload` also returned
   `layer r3 config=ok layout=unchanged ...` and `layer: shell rc reloaded`;
   `p10` printed `phase10-alias-ok`. Screenshot:
   `docs/screenshots/phase10-shell-reload.png`.
4. **Layout edit + live reload**: wrote a 2-pane horizontal split
   `layout.json` (`terminal` + `terminal`, ratio 0.5, focus 1) from the
   terminal, then `x5 layer reload` applied it live: status showed
   `ws 1/1 panes 2 focus term 39x21`, two side-by-side terminal panes, and
   the app PID stayed **29375** before and after. `x5 layout list` showed
   `dev single` presets and the live path. `x5 layout save p10split`,
   `x5 layout load single` and `x5 layout load p10split` worked. Screenshot:
   `docs/screenshots/phase10-layout-reload.png`.
5. **Restart persistence**: force-stopped and relaunched the app; restored
   the edited theme, 2-pane layout and shell rc alias (`p10` printed
   `phase10-alias-ok`); `x5 layer verify` still reported `base: locked and
   verified (11 immutable entries)`. Screenshot:
   `docs/screenshots/phase10-restart.png`.
6. **Crash check**: no `FATAL EXCEPTION`/`AndroidRuntime` crash entries for
   `dev.x5.app` in recent logcat after installation, edits and restart.

The test device retains the test theme/alias/layout layer files from this
verification; defaults can be restored by deleting the layer files or
editing them back.

### Measurements (release, TB330FU)

| Metric | Value |
|---|---|
| APK size | 5,535,576 B (5.28 MiB), +16,804 B over Phase 9 |
| APK SHA-256 | `de398df1d12cd38fea24b7e0855e059c267c9b77b1650586ae274df29c563031` |
| `classes.dex` | 197,144 B raw / 96,471 B deflated |
| Cold start (3 runs, restored 2-pane + edited theme) | 320 / 332 / 340 ms; median **332 ms** |
| Memory at restored 2-pane custom layout | PSS **27,811 kB** / RSS **133,908 kB** |

## Limitations and follow-ups

- The editable layer intentionally stays small: it covers configuration,
  theme, layout, shell rc/aliases and script/binary tool overrides. Live
  editing of compiled Kotlin UI code or Rust shell/native code is not
  implemented; those remain part of the host-built APK base. The optional
  on-device source edit + Android SDK/Rust/JDK rebuild/install flow from the
  Phase 10 direction remains deferred (not included in this pass).
- Layout reload rebuilds the pane tree, closing old pane processes and
  starting new ones; theme/config/shell reloads keep open shells and X5
  running.
- `files.json` `start_path` is used for new file-manager panes; existing
  panes refresh without changing their current directory. `show_hidden`
  applies live.
- Theme reload applies across native chrome (terminal, top bar, chips,
  launcher, pane borders, browser/file-manager controls); WebView page
  content appearance still follows the browser's own dark mode/WebView
  styling, and the built-in home page HTML keeps its fixed dark styling.
- The base lock manifest lives in app-private storage and is an integrity
  check/path guard; Android's read-only installed APK is the hard boundary.
- Low-end Android 8–11 real arm64 devices and battery profiling remain open
  from Phase 9. No new HTTP/cloud behavior was added.
