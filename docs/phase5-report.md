# X5 Phase 5 report

Goal: both forms of file manager working — a GUI panel inside the tiling
window and a Rust two-pane TUI tool inside a terminal pane — over one shared
file operations layer, with direct access to real Android device storage.

Status: **complete** on the real arm64 tablet (Lenovo TB330FU, Android 14,
API 34, arm64-v8a, 8 GB RAM) in fullscreen mode. The Phase 5 APK is
`0.5.0-phase5` (versionCode 5), `arm64-v8a` only, `minSdk 26`.
Screenshots: `docs/screenshots/phase5-*.png`.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans.

## Deliverables

| Deliverable | Status |
|---|---|
| Shared file operations layer | Done: new Rust crate `rust/x5-fs` (pure `std`, zero extra deps) with `list_dir`, `make_dir`, `copy_entry` (recursive, unique-name suffix), `move_entry` (rename fast path + copy/delete fallback), `rename_entry`, `remove_entry` (recursive delete), plus `format_size`, `format_mtime`, `tsv_escape`. |
| GUI file panel | Done: `FileManagerPane.kt` with toolbar, path bar, bookmark/child tree, file list (type, size, mtime), inline prompt bar (mkdir/rename/delete confirm), touch action row, and keyboard-first navigation. |
| TUI file manager | Done: `rust/x5-fm` two-pane TUI (`libx5fm.so`, 381,800 B) with Tab pane switch, `j/k`/arrows, `h/l`/Enter, hidden toggle, `c` copy, `m` move, `n` mkdir, `r` rename, `d` delete (y/n), `b` open in browser, `q` quit. |
| One shared implementation | Done: the GUI calls `libx5fm.so --op <list\|mkdir\|copy\|move\|rename\|delete>` (`FileOps.kt`) which runs the same `x5-fs` functions as the TUI. |
| Direct device storage | Done: `MANAGE_EXTERNAL_STORAGE` (All Files Access through the standard Settings intent) on Android 11+, legacy `READ/WRITE_EXTERNAL_STORAGE` on 8–10, `MediaStore.Downloads` fallback on API 29+, `filesDir` fallback. No root, ADB or Shizuku. |
| Open file in terminal or browser | Done: GUI `Enter`/`Web`/`Term` and TUI Enter/`b` open `file://` paths in a browser pane or a terminal at the selected directory; browser file access now allows granted shared storage as well as X5 storage. |

## Architecture & changes

- **`rust/x5-fs/src/lib.rs`** — shared semantics for both managers:
  - `list_dir` returns name, dir/symlink/file kind, size, mtime, sorted
    directories first then case-insensitive name.
  - `copy_entry`/`move_entry` validate names, choose a unique
    `name-1.ext` destination instead of overwriting, refuse copying a
    directory into itself, copy symlinks as links, and use `rename` for
    moves when possible.
  - `remove_entry` deletes files and recursively deletes directories.
- **`rust/x5-fm/src/main.rs`** — TUI plus the `--op` CLI used by Kotlin:
  - Raw mode + alternate screen, `SIGWINCH` redraw, help/status line.
  - `--op` prints TSV for `list` and the final path for `mkdir`/`copy`/
    `move`/`rename` (GUI uses it for keep-selection and status text).
- **`FileOps.kt`** — Kotlin bridge: spawns `libx5fm.so --op`, parses TSV,
  unescapes names, formats sizes. Operations run off the UI thread.
- **`FileManagerPane.kt`** — GUI panel:
  - Toolbar: parent, Storage, Download, X5 home, new folder, refresh,
    hidden toggle, `[Grant Storage]` badge when All Files Access is off.
  - Tree column: Storage/Download/Documents/X5 Home bookmarks, current
    directory, and child directories; tap to navigate.
  - Keys: `j/k`/arrows move, `h`/Left up, `l`/Right/Enter open, `Tab`
    tree/list focus, `g`/`G` top/bottom, `c`/`y` copy, `x`/`m` cut,
    `p`/`v` paste, `r`/`F2` rename, `n`/`F7` mkdir, `d`/Del delete,
    `.` hidden, `F5`/`Ctrl+R` refresh, `1..4` bookmarks, `b` browser,
    `t` terminal.
  - Touch: tap opens a file/directory, long-press selects, action row has
    Open/Web/Term/Copy/Move/Paste/Ren/Mkdir/Del.
  - Current directory is persisted through `onStateChanged`.
- **`StorageAccess.kt`** — permission checks/requests, allowed-path test,
  default browse root, writable Download directory.
- **`ShellProcess.kt`** — exports `X5_FM_BIN`, `X5_STORAGE`,
  `X5_DOWNLOADS`; `x5sh` runs `x5fm`/`fm` as built-in applets.
- **`MainActivity.kt`** — `F+` top-bar button, `files`/`fm` launcher and
  `x5` commands, `openFileInBrowser`/`openInTerminal`, storage-permission
  refresh on resume, `path` persistence in `layout_v1`, file-manager
  `onStateChanged` also refreshes the top status line.
- **`BrowserPane.kt`** — downloads now save into the real device
  `Download/` when All Files Access is granted (X5 `Downloads/` fallback);
  `file://` navigation allows granted shared storage in addition to
  `filesDir`.
- **`AndroidManifest.xml`** — `MANAGE_EXTERNAL_STORAGE`,
  `READ_EXTERNAL_STORAGE` (maxSdk 32), `WRITE_EXTERNAL_STORAGE`
  (maxSdk 29), `requestLegacyExternalStorage`.

## Exit criteria check

| Criterion | Result | Evidence |
|---|---|---|
| Move and copy files from both managers | Pass on TB330FU | GUI: `Download/x5-gui-move.txt` moved to `Documents/x5-p5-dst/` (source gone, content `phase5-gui-move` read back), then `x5ui.xml` copied into the same folder (3,644 B, status `Copied -> x5ui.xml`). TUI: `Download/document.pdf` moved to `/storage/emulated/0` (`Moved -> ...`), then copied back to `Download/document.pdf` (`Copied -> ...`); mkdir `tui-new` → rename `tui-ren` → delete verified. | `phase5-gui-move.png`, `phase5-gui-copy.png`, `phase5-tui-move.png`, `phase5-tui-copy.png` |
| Open a file from a manager in a terminal or browser pane | Pass on TB330FU | GUI `Web` on `x5ui.xml` opened a browser pane at `file:///storage/emulated/0/Documents/x5-p5-dst/x5ui.xml` and rendered its contents; GUI `Term` on a directory opened a terminal pane with status `Opened terminal in /storage/emulated/0/...`; TUI Enter/`b` opened `file:///storage/emulated/0/Download/document.pdf` in a browser pane. | `phase5-open-browser.png`, `phase5-open-terminal.png` |
| Real device storage (not only app storage) | Pass on TB330FU | GUI and TUI list and modify `/storage/emulated/0` (Alarms … Ringtones, `Documents/`, `Download/`), with All Files Access granted through the standard Settings page. `adb shell ls` confirmed every change. | `phase5-gui-files.png` |

## Device checks on Lenovo TB330FU (2026-12-27)

Tested in fullscreen mode on `dev.x5.app/.MainActivity`
(`0.5.0-phase5`, versionCode 5).

- **GUI listing & navigation:** `F+` opened the panel at
  `/storage/emulated/0` (All Files Access already granted). Bookmarks and
  keys `1..4` jumped to Storage/Download/Documents/X5 Home; `j/k`,
  `g/G`, `h/l` and Enter navigated; `.` toggled hidden files (dot-files in
  `Download/` appeared); `F5` refreshed.
- **GUI move:** selected `Download/x5-gui-move.txt`, pressed `m`, went to
  `Documents`, entered `x5-p5-dst`, pressed `p`. The file arrived with its
  exact content and the source was removed.
- **GUI copy:** `x5ui.xml` copied into `Documents/x5-p5-dst/`; the status
  line held `Copied -> x5ui.xml` for 2.5 s and the 3.6 K file appeared.
- **GUI mkdir/rename/delete:** created `x5-gui-new`, renamed it to
  `x5-gui-renamed`, then deleted it with the `(y/n)` prompt; each change
  was confirmed with `adb shell ls`.
- **GUI open:** `b` opened `x5ui.xml` in a browser pane (XML document tree
  rendered); `t` on a directory opened a terminal pane at that directory.
- **TUI:** `x5fm` and the `fm` alias both started the two-pane manager in a
  terminal pane. Move (`m`), copy (`c`), mkdir (`n`), rename (`r`),
  delete (`d` + `y`), hidden toggle, refresh (`R`) and `b` (open in
  browser) all worked; status line showed the full destination path.
- **Shell command:** `x5 files /storage/emulated/0/Download` from a
  terminal opened a file-manager pane at that path.
- **Grant Storage:** with `MANAGE_EXTERNAL_STORAGE` set back to `default`,
  the panel showed `[Grant Storage]` and `Storage*`. Tapping it opened the
  system `AppManageExternalStorageActivity` page; after granting, the
  badge disappeared and shared storage worked again.
- **Persistence:** `layout_v1` stored
  `kind:"files", path:"/storage/emulated/0"`. After `am force-stop` and
  relaunch, the terminal + file-manager layout, path and focus restored
  (`phase5-restore.png`).

## Bugs found and fixed during Phase 5 verification

1. **Stale top status line:** the fm pane kept saving its layout but the
   top status still showed the previous directory (`focus fm:Movies` after
   moving to `/storage/emulated/0`). Fixed: file-manager `onStateChanged`
   now also calls `postStatusUpdate()`.
2. **Operation message lost:** `Copied/Moved/Error` text was replaced at
   once by the listing status when the async refresh finished. Fixed with
   a 2.5 s status hold in `FileManagerPane` (listing updates still pause
   only while the message is shown).
3. **Unfriendly focus label:** `/storage/emulated/0` displayed as
   `focus fm:0`. Fixed: `displayName()` maps the shared root to `storage`
   and X5 home to `x5home`.

## Measurements (TB330FU, final clean build)

Measured on the restored 2-pane layout: 1 terminal + 1 GUI file manager at
`/storage/emulated/0`, focus on the file manager.

- **Cold start** (`am force-stop`, `am start -W`, 3 runs):
  TotalTime **967, 985, 997 ms** (median **985 ms**); WaitTime 973, 991,
  1003 ms. (Phase 4 with 2 WebViews: median 1531 ms; Phase 3 with 1
  WebView: 1060 ms.)
- **Memory at restored layout** (`dumpsys meminfo`, ~2 s after launch):
  - app `dev.x5.app`: PSS **43,611 kB** (~42.6 MB), RSS **150,200 kB**,
    Java Heap 10,484 kB, Native Heap 9,516 kB;
  - terminal pair (`libx5sh.so` PIDs): PSS 876 + 976 = **1,852 kB**,
    RSS 3,968 + 4,044 = **8,012 kB**;
  - **3 processes** total (app + supervisor + shell);
  - total PSS ~**45.5 MB**, RSS ~**158.2 MB**.
  (Phase 4 with 2 WebViews was PSS ~106.0 MB / RSS ~244.8 MB.)
- **APK size:** **1,751,008 bytes** clean debug build (`arm64-v8a` only,
  +239 kB vs Phase 4's 1,512,078 bytes, mostly `libx5fm.so` 381,800 B).
  Native libs: `libx5sh.so` 421,352 B, `libx5core.so` 379,736 B,
  `libx5fm.so` 381,800 B, `libx5tuitest.so` 278,344 B.

## Known limits / open items

- WebView cannot render PDF from `file://` ("Download not supported");
  text, XML, HTML and images render. A PDF viewer is not part of X5 yet.
- Touch on a file row opens it immediately; long-press selects. Selection
  plus action (Copy/Move/Ren/…) is a keyboard flow by design.
- No multi-select in either manager; copy/move work on one entry.
- Large recursive copies have no progress dialog or cancel. Work runs on
  a background executor and the UI stays responsive.
- Copy recreates contents and symlinks but does not preserve ownership,
  hardlinks, extended attributes or exact permissions.
- Storage is limited to X5 app storage plus device storage with All Files
  Access; there is no SAF picker for other providers.
- The GUI tree is a fixed bookmark list plus child directories of the
  current directory, not a fully expandable tree.
- `x5fm --op list` builds the full listing in memory before printing.
- `libx5tuitest.so` is still shipped in the debug APK; `rust/x5-proto`
  remains unused.

## Screenshots

- `docs/screenshots/phase5-gui-files.png` — GUI file manager on
  `/storage/emulated/0` beside a terminal, focus border and status line.
- `docs/screenshots/phase5-gui-move.png` — moved file inside
  `Documents/x5-p5-dst/`.
- `docs/screenshots/phase5-gui-copy.png` — `Copied -> x5ui.xml` status
  after a copy.
- `docs/screenshots/phase5-open-browser.png` — GUI opened `x5ui.xml` in a
  browser pane (`file:///storage/...`).
- `docs/screenshots/phase5-open-terminal.png` — GUI opened a terminal at
  the selected directory.
- `docs/screenshots/phase5-tui.png` — two-pane TUI file manager.
- `docs/screenshots/phase5-tui-move.png` — TUI `Moved ->` with source path
  shown in the status/help line.
- `docs/screenshots/phase5-tui-copy.png` — TUI `Copied ->` back into
  `Download/`.
- `docs/screenshots/phase5-grant-storage.png` — `[Grant Storage]` badge
  after All Files Access is revoked.
- `docs/screenshots/phase5-grant-settings.png` — the standard Android
  All-files-access page the badge opens.
- `docs/screenshots/phase5-restore.png` — terminal + file-manager layout,
  path and focus restored after `am force-stop` and relaunch.

## Next step

Phase 6 from `plan.md`: the tools runtime — integrate the proot Alpine
userland chosen in Phase 1 and check `git`, `nano`, Python, then the
agent CLIs inside terminal panes, with size, RAM and
startup numbers.
