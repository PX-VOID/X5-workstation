# X5 Phase 4 report

Goal: A WebView browser pane that fits cleanly inside the i3-like tiling GUI,
with full navigation controls, tabs, cookies, downloads, X5-storage file
access, keyboard navigation, and low-memory limits.

Status: **complete** on the real arm64 tablet (Lenovo TB330FU, Android 14,
API 34, arm64-v8a, 8 GB RAM) in fullscreen mode. The Phase 4 APK is
`0.4.0-phase4` (versionCode 4), `arm64-v8a` only, `minSdk 26`.
Screenshots: `docs/screenshots/phase4-*.png`.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans.

## Deliverables

| Deliverable | Status |
|---|---|
| Browser pane with address bar & toolbar | Done: `BrowserPane.kt` with Back (`◀`), Forward (`▶`), Reload/Stop (`⟳`/`✕`), URL/search bar, thin 2dp loading progress bar, status bar, and dark home page. |
| Tab handling inside browser pane | Done: horizontal tab strip with close buttons and `+`, lazy WebView creation, `MAX_TABS = 6` hard cap, hidden tabs paused, immediate JSON persistence (`tabs` + active `tab` index). |
| Downloads & X5 storage file access | Done: HTTP/HTTPS and `data:` downloads into `files/Downloads/` with atomic `.part` rename, `Content-Disposition` filename parsing, `MimeTypeMap` fallback extension, `CookieManager` forwarding; `~/path`, `/path`, and `file://` strictly confined to `activity.filesDir`; WebView file chooser wired through `MainActivity`. |
| Cookies | Done: `CookieManager` enabled (first- and third-party), flushed on pane hide, `onPause`, `destroy`, and `TRIM_MEMORY_UI_HIDDEN`; persisted across `am force-stop`/relaunch. |
| Low-memory limits | Done: lazy WebViews, hidden tab pause, `MAX_TABS = 6`, `onTrimMemory` clears hidden tab caches at `RUNNING_LOW` (10) and destroys hidden tab WebViews at `RUNNING_CRITICAL` (15) / `>= MODERATE` (60) while keeping URLs for lazy reload. |
| Keyboard & launcher controls | Done: `Ctrl+L`, `Ctrl+T`, `Ctrl+W`, `Ctrl+R`/`F5`, `Ctrl+[`/`]`, `Ctrl+PageUp`/`PageDown`, `Esc` (blur URL bar or stop while loading); launcher/`x5` commands `tab`, `back`, `forward`, `reload`, `stop`, `home`, `close-tab`. |

## Architecture & changes

- **`BrowserPane.kt`**:
  - Toolbar (`Back`, `Forward`, `Reload/Stop`, `EditText` URL bar), 2dp
    `scaleX` progress bar, horizontal tab strip, transient status bar, and
    `FrameLayout` WebView host.
  - `resolveUrl` handles `http://`, `https://`, `about:`, `data:`,
    `content:`, `localhost`/IPv4 (`http://`), search fallback (DuckDuckGo),
    and X5-storage paths (`~/path`, `/path`, `file://`).
  - `isInsideX5Storage(uri)` canonicalizes paths against
    `activity.filesDir.canonicalFile` in both `resolveUrl` and
    `shouldOverrideUrlLoading`, blocking paths outside X5 storage (e.g.
    `file:///etc/hosts`).
  - `shouldOverrideUrlLoading` does not mutate `tab.url`/URL bar before a
    navigation commits, so `Content-Disposition: attachment` downloads keep
    the page URL intact.
  - `onPageStarted` and `onPageFinished` handle Back/Forward returning to
    the home page (`about:blank`) and emit `onStateChanged` immediately when
    the URL or home state changes.
  - `startDownload` streams HTTP/HTTPS (up to 5 manual redirects with
    `User-Agent` and `CookieManager` cookies) and decodes `data:` URLs
    (base64 or percent-encoded) on a single background executor into
    `files/Downloads/`. Infers file extension from `MimeTypeMap` (including
    `data:<mime>` headers) when no filename is provided.
  - `onTrimMemory(level)` clears hidden tab caches at `RUNNING_LOW`,
    destroys hidden tab WebViews (preserving URLs for lazy reload) at
    `RUNNING_CRITICAL` or `>= MODERATE`, and flushes cookies at
    `UI_HIDDEN`.
- **`Panes.kt`**: added `stateUrls()`, `stateActiveTab()`, `setActive()`,
  and `onTrimMemory()`.
- **`MainActivity.kt`**:
  - Persists browser `tabs` array and active `tab` index inside `layout_v1`
    and restores them on launch.
  - Wires `BrowserPane.onStateChanged = { saveLayout() }` so tab and
    navigation changes persist immediately (not only on `onPause`).
  - Adds browser shortcuts and launcher/`x5` commands (`tab`, `back`,
    `forward`, `reload`, `stop`, `home`, `close-tab`).
  - `splitFocused` suppresses IME auto-popup when opening a browser pane
    with an explicit URL (`showIme = !hasHardwareKeyboard() && url.isNullOrBlank()`).
  - Handles `onActivityResult` for WebView file chooser, `onTrimMemory`
    broadcast to panes, and `CookieManager.flush()` in `onPause`.

## Exit criteria check

| Criterion | Result | Evidence |
|---|---|---|
| Open two sites in split panes | Pass on TB330FU | Terminal on left, `https://example.com/` top-right, `https://www.iana.org/domains/reserved` bottom-right (`phase4-split-sites.png`). No unwanted soft keyboard popup. |
| Download a file and see it in the file manager | Pass (files dir verified in terminal; GUI/TUI file manager is Phase 5) | Downloaded both `data:text/plain;base64,...` (`download.txt`, 40 bytes) and HTTP `Content-Disposition: attachment; filename="x5-http-dl.txt"` (`x5-http-dl.txt`, 39 bytes, containing `cookie=x5_sess=ok_123`) into `files/Downloads/`. Listed and printed via X5 shell (`phase4-download.png`, `phase4-http-cookie.png`). |
| Browser pane works with keyboard navigation | Pass on TB330FU | Drove `Ctrl+L`, URL entry + Enter, `Tab` + Enter on links, `Ctrl+T` new tab, `Ctrl+PageUp`/`PageDown` tab switching, `Ctrl+[` back, `Ctrl+]` forward, `Ctrl+R` reload, `Ctrl+W` close tab, `Esc` blur, `Alt+P` `home`/`back`, and `x5 browser ...` from shell. |

## Device checks on Lenovo TB330FU (2026-12-27)

Tested in fullscreen mode on `dev.x5.app/.MainActivity` (`0.4.0-phase4`,
versionCode 4) after verifying window focus:

- **Split browser panes:** opened `https://example.com` via `x5 browser`,
  then `split down browser https://www.iana.org/domains/reserved` via
  launcher (`Alt+P`). Both rendered simultaneously beside the terminal;
  no soft keyboard popup; progress bar and Stop (`✕`) icon appeared while
  loading and cleared when finished (`phase4-split-sites.png`).
- **Tabs & `MAX_TABS`:** `Ctrl+T` opened tabs up to 6; the 7th showed
  `Tab limit reached (6)` in the browser status bar and `tab limit (6)` in
  the top status line (`phase4-tabs-limit.png`). `Ctrl+PageUp`/`PageDown`
  switched tabs; `Ctrl+W` closed tabs down to 2.
- **X5 storage & security:** `~/local-test.html` loaded via
  `file:///data/data/dev.x5.app/files/local-test.html` (`phase4-local-tabs.png`).
  Clicking `file:///etc/hosts` link showed `Blocked file outside X5 storage`
  and stayed on `local-test.html`. Typing `file:///etc/hosts` in the URL bar
  showed `Path outside X5 storage` and refused navigation.
- **Downloads & cookies:** tested against a local Python HTTP server via
  `adb reverse tcp:18080 tcp:18080` and a `data:text/plain;base64,...` link:
  - `data:` download saved `Downloads/download.txt` (40 bytes, exact content).
  - HTTP `/download` sent `Cookie: x5_sess=ok_123` from `CookieManager`,
    parsed `Content-Disposition: attachment; filename="x5-http-dl.txt"`,
    saved `Downloads/x5-http-dl.txt` (39 bytes, `cookie=x5_sess=ok_123`),
    and kept the URL bar at `http://127.0.0.1:18080/` (`phase4-http-cookie.png`).
  - After `am force-stop` and relaunch, opening `http://127.0.0.1:18080/`
    immediately sent `hdr-cookie: x5_sess=ok_123` on the first request.
- **Immediate persistence & restore:** Back (`Ctrl+[`) immediately updated
  `layout_v1` in `shared_prefs/x5_state.xml` from `http://127.0.0.1:18080/`
  to `file:///data/data/dev.x5.app/files/local-test.html`. Force-stop +
  relaunch restored all 3 panes, both browser tabs in the bottom-right pane
  (`www.iana.org` lazy/unloaded + `Local X5` active), and focus on the
  bottom-right browser pane (`phase4-restore.png`).
- **Memory trim:** `am send-trim-memory dev.x5.app RUNNING_LOW` (level 10)
  logged `browser trim level=10 tabs=2 hiddenWebViews=1 evicted=0` (cache
  cleared). `RUNNING_CRITICAL` (level 15) logged
  `browser trim level=15 tabs=2 hiddenWebViews=1 evicted=1` (hidden tab
  WebView destroyed while keeping its URL).

## Bugs found and fixed during Phase 4 verification

1. **Arbitrary `file://` access:** `resolveUrl` and
   `shouldOverrideUrlLoading` previously allowed `file:///etc/...`. Fixed
   with `isInsideX5Storage()` canonical path checks in both places.
2. **URL bar overwritten by download links:** `shouldOverrideUrlLoading`
   mutated `tab.url`/`urlBar` before navigation committed, replacing the
   page URL with `/download` on attachment responses. Fixed by updating
   `tab.url` only in `onPageStarted`/`onPageFinished`.
3. **Back/Forward persistence skipped:** `onPageStarted` mutated `tab.url`
   before `onPageFinished` compared `prevUrl != tab.url`, suppressing
   `onStateChanged`. Fixed by emitting `onStateChanged` in `onPageStarted`
   when URL/home state changes.
4. **Generic `download.bin` extension:** `data:` downloads without a
   filename fell back to `download.bin`. Fixed with `MimeTypeMap` fallback
   (including `data:<mime>` parsing), yielding `download.txt`.
5. **Unwanted IME popup on browser split with URL:** `splitFocused` always
   passed `showIme = !hasHardwareKeyboard()`. Fixed to
   `showIme = !hasHardwareKeyboard() && url.isNullOrBlank()`.
6. **Home history & critical trim:** added `doUpdateVisitedHistory` home
   handling (`about:blank`), 2dp load progress bar, `Escape` stop while
   loading, and hidden-tab WebView eviction on critical memory pressure.

## Measurements (TB330FU, final clean build)

Measured on the restored 3-pane layout: 1 terminal + 2 browser panes
(`https://example.com/` active top-right, `www.iana.org` lazy +
`local-test.html` active bottom-right; **2 live WebViews**).

- **Cold start** (`am force-stop`, `am start -W`, 3 runs):
  TotalTime **1531, 1519, 1587 ms** (median **1531 ms**); WaitTime 1543,
  1532, 1597 ms. (Phase 3 with 1 WebView was median 1060 ms; Phase 2
  terminal-only was median 539 ms.)
- **Memory at restored layout** (`dumpsys meminfo`, ~2.2 s after launch):
  - app `dev.x5.app` (includes 2 WebViews): PSS **104,211 kB** (~101.8 MB),
    RSS **236,584 kB**, Java Heap 12,960 kB, Native Heap 16,116 kB;
  - terminal pair (`libx5sh.so` PIDs 1035/1043): PSS 842 kB + 954 kB
    (**1,796 kB**), RSS 4,080 kB + 4,104 kB (**8,184 kB**);
  - **3 processes** total (app + 1 supervisor + 1 shell);
  - total PSS ~**106.0 MB**, RSS ~**244.8 MB**.
  (Phase 3 with 2 terminals + 1 WebView was total PSS ~99.8 MB / RSS ~237.3 MB.)
- **APK size:** **1,512,078 bytes** clean debug build (`arm64-v8a` only,
  +24.8 kB vs Phase 3's 1,487,230 bytes).
  Native libs unchanged: `libx5sh.so` 420,600 bytes, `libx5core.so`
  379,736 bytes, `libx5tuitest.so` 278,344 bytes.

## Known limits / open items

- Downloads can be viewed in the terminal pane (`Downloads/`); Phase 5 adds
  the GUI and TUI file managers.
- File chooser (`<input type="file">`) is wired via `MainActivity`
  (`onActivityResult`) but was not exercised end-to-end with a system
  picker dialog in this pass.
- No download manager UI / cancel button for very large in-flight downloads.
- WebView memory dominates RAM (~102 MB PSS with 2 WebViews); Phase 9 tunes
  and measures low-end Android 8+ (2 GB) devices.
- Physical touchpad and low-end Android 8+ WebView compatibility remain
  open.
- `libx5tuitest.so` is still shipped in debug APK; `rust/x5-proto` remains
  unused in the workspace.

## Screenshots

- `docs/screenshots/phase4-split-sites.png` — `example.com` and
  `iana.org/domains/reserved` in split browser panes beside terminal.
- `docs/screenshots/phase4-local-tabs.png` — local X5 storage HTML page and
  multi-tab strip.
- `docs/screenshots/phase4-download.png` — X5 terminal listing and reading
  `Downloads/x5-http-dl.txt` (`cookie=x5_sess=ok_123`).
- `docs/screenshots/phase4-http-cookie.png` — HTTP page showing cookie
  header, download status message, and preserved URL bar.
- `docs/screenshots/phase4-tabs-limit.png` — 6-tab limit message and dark
  X5 Browser home page.
- `docs/screenshots/phase4-restore.png` — 3-pane multi-tab layout restored
  after `am force-stop` and relaunch.

## Next step

Phase 5 from `plan.md`: build the shared file operations layer plus both
forms of file manager — the GUI panel inside the app window (directory tree
and list, open file in terminal or browser, copy/move/delete/rename/mkdir,
keyboard-first navigation) and the Rust two-pane TUI file manager running
inside a terminal pane.
