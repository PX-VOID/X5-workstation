# X5 Phase 3 report

Goal: i3-like tiling layout inside one app window, with keyboard + touchpad
as the main input path.

Status: **complete** on the real arm64 tablet (Lenovo TB330FU, Android 14,
API 34, arm64-v8a, 8 GB RAM) in freeform desktop mode. The Phase 3 APK is
`0.3.0-phase3` (versionCode 3), `arm64-v8a` only, `minSdk 26`.
Details and screenshots: `docs/screenshots/phase3-*.png`.

## Deliverables

| Deliverable | Status |
|---|---|
| Tiling pane manager | Done: split tree per workspace (`Layout.kt`, `PaneContainer.kt`), directional split/focus/resize/move/close, multiple workspaces. |
| Keyboard and touchpad control set | Done: full keyboard shortcut set; touch tap focus, divider drag, top-bar chips/buttons; terminal wheel/touch scroll retained. |
| Saved layout restore | Done: layout JSON in SharedPreferences, restored across force-stop/restart (workspaces, split tree/ratios, pane kinds, browser URL, active workspace, focus). |
| Command launcher | Done: in-app launcher (`Alt+P`, `Ctrl+Shift+P`, top bar `:`) and shell builtin `x5` over a loopback control channel. |
| Top bar / status area | Done: compact workspace chips, touch buttons (`+`, `T+`, `B+`, `×`, `:`), and a 1-line status row. |

## Layout manager

- Model: binary split tree. `LayoutNode.Leaf(pane)` is a pane;
  `LayoutNode.Split(orientation, ratio, first, second)` splits left/right
  (`HORIZONTAL`) or top/bottom (`VERTICAL`) with a ratio clamped to
  0.08-0.92.
- `PaneContainer` is a custom `ViewGroup` that owns all leaf views of one
  workspace directly. It computes pane rectangles and divider rectangles
  from the tree; no nested Android view groups per split.
- Panes:
  - `TerminalPane`: `TerminalView` + `ShellProcess` (existing shell stack).
  - `BrowserPane`: minimal platform `WebView` plus URL bar and dark home
    page; `Ctrl+L` focuses the address bar, Enter/Go navigates, URLs without
    a scheme get `https://`. This is the Phase 3 browser pane shell; Phase 4
    adds the full browser (back/forward, tabs, downloads, file access,
    limits).
- Operations:
  - Split focused pane in a direction (left/right/up/down), new terminal or
    browser placed on that side at 50/50.
  - Spatial focus: picks the nearest pane in that direction, preferring
    panes that overlap on the perpendicular axis.
  - Resize: adjusts the nearest ancestor split matching the direction's
    axis by 5% per key press, or drag a split divider by touch/mouse.
  - Move/swap: swap the focused pane with a neighbor in a direction, or
    `Alt+X` cycles it to the next layout slot.
  - Close: removes the pane and collapses its parent split; if the last pane
    of a workspace is closed and other workspaces exist, that workspace is
    removed; closing the only workspace pane replaces it with a fresh
    terminal.
  - Workspaces: dynamic list. Closing a workspace destroys its panes;
    hidden workspaces keep their layout and lazily start shell processes
    when first shown.
- Focus is shown with a blue border around the focused pane; dividers are
  `3dp` gaps with a `12dp` touch hit area that highlights while dragged.
- Android's default focus highlight is disabled on terminal/browser views so
  focus is shown only by the pane border (no grey tint).

## Keyboard and touch controls

Keyboard shortcuts (Activity-level, before the terminal/WebView sees keys):

| Shortcut | Action |
|---|---|
| `Alt+Arrow` or `Alt+H/J/K/L` | Focus pane in that direction |
| `Alt+Shift+Arrow` or `Alt+Shift+H/J/K/L` | Split focused pane and open a new terminal on that side |
| `Ctrl+Alt+Arrow` or `Ctrl+Alt+H/J/K/L` | Resize focused pane (move nearest matching split boundary by 5%) |
| `Ctrl+Alt+Shift+Arrow` or `Ctrl+Alt+Shift+H/J/K/L` | Swap/move focused pane with neighbor in that direction |
| `Alt+X` | Move/swap focused pane with the next pane in layout order |
| `Alt+W` or `Ctrl+Shift+W` | Close focused pane (or its workspace if single pane) |
| `Alt+1..9` | Switch to workspace 1..9 |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous workspace |
| `Ctrl+Shift+T` | New workspace with a terminal |
| `Alt+P` or `Ctrl+Shift+P` | Open command launcher |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copy selection / paste (still reaches terminal) |
| `Ctrl+L` on a focused browser pane | Focus browser URL bar; in a terminal `Ctrl+L` still reaches the shell |

Touch (secondary path):

- Tap a pane to focus it.
- Drag a split divider to resize both sides.
- Top bar: tap workspace chip to switch, long-press to close workspace;
  `+` new workspace; `T+` split terminal right; `B+` split browser right;
  `×` close pane; `:` open launcher with soft keyboard.
- Terminals keep scrollback wheel and touch-drag scrolling from Phase 2.

### Command launcher and shell control

- Launcher bar appears under the top bar with prompt `:` and hint:
  `term | browser URL | split dir [term|web] | focus/resize/move dir |
  close | ws N|new | save`.
- Supported commands: `term [dir]`, `terminal`, `browser [URL]`, `web`,
  `open terminal|browser [URL]`, `split left|right|up|down [term|web]
  [URL]`, `focus dir`, `resize dir`, `move [dir|next]`, `close`,
  `workspace N|new`, `new-ws`, `save`, `help`.
- Shell command channel: app runs a `ControlServer` on `127.0.0.1` with an
  ephemeral port and random token (`X5_CTL_PORT` / `X5_CTL_TOKEN` passed to
  shell processes). New Rust shell builtin `x5` in `rust/x5-shell` sends
  `x5 <command>` to the same parser and prints the result.
  - Device-tested: `x5 help` and `x5 workspace new` (created workspace 2 and
    switched to it). The `x5` builtin is listed by `type` and shell help.
  - App manifest adds the normal `INTERNET` permission for loopback
    sockets and WebView.

## Layout persistence

- JSON in SharedPreferences `x5_state` key `layout_v1`:
  active workspace index and, per workspace, root split tree
  (`orientation`, `ratio`, leaves `kind` + optional browser `url`) and
  focused leaf index.
- Saved on structural changes, focus/workspace changes, resize/drag end,
  `onPause` and `onDestroy`; restored on `onCreate` before panes first lay
  out. Browser panes reload their saved URL; terminal panes start fresh
  shells when first visible (hidden workspaces do not spawn processes until
  activated).

## Exit criteria check

| Criterion | Result | Evidence |
|---|---|---|
| A user can open 3 panes, split, resize, close, and restore them | Pass on TB330FU | Opened 3 panes with `Alt+Shift+Right` then `Alt+Left` + `Alt+Shift+Down`; resized with `Ctrl+Alt+Left` (right pane 39x21→55x21) and later 3-pane ratio 0.7255→0.5755 (focus term 57x10→45x10); closed a pane with `Alt+W` (3→2 panes, 7→5 processes); force-stopped and relaunched: 3-pane tree, ratios, browser URL and focus restored. Screenshots: `phase3-panes.png`, `phase3-resize.png`, `phase3-restore.png`. |
| All core actions work from a keyboard without touch | Pass on TB330FU | Split, focus, resize, move/swap, close, workspace new/switch, launcher open/execute, browser focus/navigate, and workspace switching were all driven with `adb shell input keycombination` / `input keyevent` / `input text` only. Touch was tested separately as a secondary path. |

## Device checks on Lenovo TB330FU (2026-12-27)

Tested in freeform desktop mode at bounds `573,15-1466,673`, 204 dpi,
1920x1200 display, after confirming focus was `dev.x5.app/.MainActivity`
before input.

- **Fresh start:** one workspace chip `1 sh`, status
  `ws 1/1 panes 1 focus term 79x21`, terminal fills window.
- **Split/focus/3 panes:** `Alt+Shift+Right` created a second terminal
  (`1 sh 2p`, both 39x21, right focused); `Alt+Left` focused left;
  `Alt+Shift+Down` split left pane top/bottom -> 3 panes (`1 sh 3p`),
  prompts in all panes; typed `echo` output in top/left/bottom panes to
  tell them apart. `Alt+Left/Up/Down` focus movement worked.
- **Resize:**
  - Keyboard: `Ctrl+Alt+Left` x4 moved the split boundary left; focused
    right pane grew from `39x21` to `55x21`.
  - Touch drag: focused left terminal at `39x21`, dragged divider from
    x=1018 to x=1220 (700 ms swipe); left pane grew to `57x21`, browser
    reflowed. Divider drag saves ratio on release.
  - Android task resize: `am task resize 664 573 15 1100 673` reflowed the
    3-pane layout (focus terminal `45x10`→`26x10`); restoring bounds back
    to `1466 673` restored `45x10`. Layout manager handles window resize.
- **Move/swap:** `Alt+X` swapped the focused bottom-left terminal with the
  right terminal (its content moved to the big right pane and stayed
  focused); `Ctrl+Alt+Shift+Up` swapped the focused pane with its top
  neighbor (focus border moved to top).
- **Close:** `Alt+W` closed the focused right pane (3→2 panes, 7→5
  processes); parent split collapsed. `Ctrl+Shift+W` closed a single-pane
  workspace and returned to the remaining workspace.
- **Workspaces:** `x5 workspace new` from a terminal created/chose
  workspace 2 (`2 sh`); `Ctrl+Shift+T` created workspace 2 from keyboard;
  `Alt+1`/`Alt+2` and `Ctrl+Tab` switched; `Ctrl+Shift+Tab` cycled back.
  Workspace 1 kept its 2 panes and content while workspace 2 was active.
  Long-press on chip 1 removed workspace 1, destroyed its terminals
  (7→3 processes), and renumbered remaining workspace to `1 mix 2p`.
- **Browser pane:** local dark home page displayed with URL bar; `Ctrl+L`
  focused/selected address bar; typed `example.com` + Enter navigated to
  `https://example.com` (`phase3-browser.png`). Browser URL saved in layout.
- **Launcher:** `Alt+P` opened launcher bar, typed `browser` + Enter created
  the browser pane (split right, `2 mix 2p`); `Alt+P` typed
  `browser example.com` screenshot (`phase3-launcher.png`); Escape/Alt+P
  closes it. Tapping top bar `:` also opened the launcher (hint visible);
  with soft keyboard open, Back hides IME first.
- **Restore:** force-stop (`am force-stop dev.x5.app`) then launch restored
  active workspace 1 with 3 panes: top/bottom terminal ratio 0.5, vertical
  split ratio 0.5755, browser on right reloaded `https://example.com`,
  focus on bottom-left terminal; workspace 2 (`2 sh`) still present as a
  chip. Restored active terminal panes started 2 shell pairs (5 processes
  total, hidden workspace 2 not yet started); switching to workspace 2
  earlier started its terminal lazily (3→7 processes in that round).
  Screenshot: `phase3-restore.png`.
- **Touch focus:** tap on terminal pane moved blue focus border and status
  from `focus web` to `focus term 39x21`.
- **Top bar:** workspace chips show `N <sh|web|mix>` and `N ... <count>p`
  when a workspace has multiple panes; active chip highlighted. Buttons
  wired to same actions as shortcuts.

## Measurements (TB330FU, final clean build)

Measured on the restored Phase 3 layout: active workspace 1 with 2
terminals + WebView browser at `https://example.com`, hidden workspace 2
present with its terminal not yet started.

- **Cold start** (`am force-stop`, `am start -W`, 3 runs):
  TotalTime **1062, 1051, 1060 ms** (median **1060 ms**); WaitTime 1067,
  1056, 1065 ms. (Phase 2 single-terminal prompt was 539 ms; this run
  restores 3 panes and creates a WebView.)
- **Memory at restored layout** (`dumpsys meminfo`, ~2.2 s after launch):
  - app `dev.x5.app` (includes WebView browser): PSS **97,645 kB**,
    RSS **225,232 kB**;
  - two terminal pairs: PSS 781-868 kB and 869 kB, RSS 3,972-4,184 kB each;
  - **5 processes**: app + 2 terminal supervisors + 2 shells;
  - total PSS ~**99.8 MB**, RSS ~**237.3 MB** (WebView is the dominant
    cost; Phase 2 terminal-only prompt was app PSS 38,101 kB / RSS
    138,016 kB, 3 processes).
- **APK size:** **1,487,230 bytes** clean debug build (`arm64-v8a` only).
  Native libs: `libx5sh.so` 420,600 bytes (adds `x5` builtin),
  `libx5core.so` 379,736 bytes, `libx5tuitest.so` 278,344 bytes.
- **Process count:** 5 restored active workspace (2 terminals + in-process
  WebView); 3 for a single terminal workspace; 7 when both test workspaces
  (3 terminals) were active in the same session.

## Known limits / open items

- Browser pane is Phase 3 minimal: platform WebView, URL bar, home page,
  basic `Ctrl+L`/Enter navigation; Phase 4 adds full browser controls,
  tabs, downloads, scoped file access and low-memory tuning. WebView memory
  is the main cost measured above.
- Restore saves layout, pane types/ratios, active/focused pane and browser
  URL; terminal processes and scrollback/session content restart fresh
  (session resume belongs to Phase 7/8).
- Touchpad hardware was not physically available; keyboard shortcuts were
  verified with injected key events and touch controls with `adb input
  tap/swipe`. Terminal mouse-wheel/touch scroll remains wired. Panes move
  by swap (keyboard) or swap with neighbor; drag-reordering panes is not
  implemented yet.
- Closing a workspace currently uses chip long-press or closing its panes;
  there is no dedicated close-workspace keyboard shortcut yet. Clearing app
  data/prefs resets layout; there is no reset-layout command yet.
- Freeform window resize was tested via `am task resize`; full-screen
  rotation and low-end Android 8+ devices still need testing.
- `libx5tuitest.so` is still included in the debug APK; `rust/x5-proto`
  remains unused in the workspace.

## Screenshots

- `docs/screenshots/phase3-panes.png` — 3 panes (two terminals + browser)
  in one workspace.
- `docs/screenshots/phase3-resize.png` — same layout after keyboard resize
  (terminal 57x10→45x10, browser wider).
- `docs/screenshots/phase3-workspaces.png` — workspace 2 active, workspace
  1 chip shows `mix 3p`.
- `docs/screenshots/phase3-launcher.png` — launcher bar open with
  `browser example.com`.
- `docs/screenshots/phase3-browser.png` — browser pane at
  `https://example.com` beside a terminal.
- `docs/screenshots/phase3-restore.png` — 3-pane layout + browser URL
  restored after `am force-stop` and relaunch.

## Next step

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans.

Phase 4 from `plan.md`: turn `BrowserPane` into the full browser pane inside
the tiling manager — address bar with back/forward/stop/reload, tabs,
cookies, downloads and file access in X5 storage, keyboard navigation, and
low-memory limits; verify with two sites in split panes, download visible
from the file manager (or files dir until Phase 5), and keyboard-only
browsing.
