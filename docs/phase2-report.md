# X5 Phase 2 report

Goal: a working shell in a working terminal.

Status: **complete** on the real arm64 tablet (Lenovo TB330FU, Android 14,
API 34, arm64-v8a, 8 GB RAM) in desktop/freeform mode. The Phase 2 APK is
`0.2.0-phase2` (versionCode 2), `arm64-v8a` only, `minSdk 26`.

## Deliverables

| Deliverable | Status |
|---|---|
| Rust shell that runs scripts and pipes | Done: `rust/x5-shell` (binary `x5sh`, shipped as `libx5sh.so`). Lexer, parser, expansion, execution, PTY supervisor. |
| Core command set in Rust | Done: `rust/x5-coreutils` (binary `x5core`, shipped as `libx5core.so`): `ls cat cp mv rm mkdir touch echo grep find head tail wc chmod true false sleep env`. |
| Terminal that runs the shell and shows output | Done: custom `TerminalView` connected to the shell through `ShellProcess`. Character grid, scrollback, ANSI/CSI parser, alternate screen, colors, keyboard, IME, copy/paste. |
| Tabs and panes for multiple terminals | Tabs done in `MainActivity` (not panes yet; panes are Phase 3). |
| TUI program shows on screen and reads keys | Done: `rust/x5-tui-test` (shipped as `libx5tuitest.so` for Phase 2 testing). |

### Shell (`x5sh`)

- Lexer: words, quotes, backslash, `$()`/`$(( ))` kept in a word, operators
  `| && || ; & ( )`, redirections `< > >> 2> 2>&1`, comments, line
  continuation. `<<` heredocs give an explicit "not supported" error.
- Parser: simple commands, assignments, pipelines, lists, `&&`/`||`,
  `if/elif/else/fi`, `while/until/do/done`, `for ... in ...`, `{ }`, `( )`,
  trailing redirects, `!`. No functions, `case`, or heredocs.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans.
- Expansion: variables, `$? $# $0..$9 $$ $* $@`, `${VAR}`,
  `${VAR:-w}`, `${VAR:+w}`, `:=`/`?` treated like `:-`, single/double
  quotes, backslash, tilde, field splitting, `$(...)`, backticks, simple
  `$(( ))` arithmetic, globbing.
- Execution: fork/exec external commands, built-ins (`cd pwd export unset
  exit echo test [ true false . source set shift read jobs fg bg wait : type`),
  redirections with save/restore for built-ins, pipelines, subshells, command
  substitution, background jobs, job control (process groups, `tcsetpgrp`
  when interactive, Ctrl+C/Ctrl+Z via PTY, `jobs/fg/bg/wait`), `$?`, `set -e`.
- Core commands are executed by running the sibling `libx5core.so` with the
  applet name as the first argument (`X5_CORE_BIN` or sibling lookup).
- PTY supervisor (default mode): opens a PTY, runs self with `--shell` on the
  slave, bridges stdin/stdout, handles resize sequence
  `ESC ] 9002 ; cols ; rows BEL` → `TIOCSWINSZ` + `SIGWINCH`, kills child on
  SIGTERM/SIGHUP/SIGINT.
- Interactive mode: `$ ` and continuation `> ` prompts; line editing is PTY
  canonical mode (Backspace/Ctrl+U/Ctrl+C work); no readline history.

### Terminal (`TerminalView`) and app

- UTF-8 incremental decoder, CSI/OSC/ESC parser, cursor moves, erase,
  insert/delete, scrolling/regions, SGR colors (16/256/truecolor),
  save/restore cursor, DSR/DA replies, DEC modes `?1 ?7 ?25 ?1047 ?1049
  ?1048`, REP.
- Main screen + alternate screen, 1000-line scrollback, deferred wrap, tab
  stops, dark palette, cursor block (blinking not implemented).
- Keyboard: hardware key mapping (arrows respecting app cursor mode,
  Home/End, PgUp/PgDn, Ins/Del, F1-F12, Shift+Tab, Ctrl+letter control
  bytes), `Ctrl+Shift+C` copy, `Ctrl+Shift+V` paste, Shift+PgUp/PgDn history
  scroll, mouse wheel/touch drag scroll.
- Soft keyboard through `BaseInputConnection`: `commitText`,
  `deleteSurroundingText`, `performEditorAction`, `sendKeyEvent`.
- Selection: long-press selects a word and copies on release; long-press +
  drag extends; double-tap clears; new input clears the selection.
- Resize: `onSizeChanged` → `onResize(cols, rows)` → `ShellProcess.resize` →
  PTY supervisor resize protocol.
- `MainActivity`: vertical layout with 36dp tab bar (`sh N` buttons, `+`)
  and terminal container. Long-press closes a tab; closing the last tab
  creates a fresh one. Shortcuts: `Ctrl+Shift+T` new tab, `Ctrl+Shift+W`
  close tab, `Ctrl+Tab`/`Ctrl+Shift+Tab` next/prev, `Alt+1..9` select.
  Activity handles rotation/resize via `configChanges` without recreating.
- `x5-tui-test`: raw-mode alternate-screen demo; draws a box that follows the
  terminal size, shows `key/keys/pos/size`, redraws on `SIGWINCH`, moves the
  mark with `h j k l`/arrows, changes color with `a/z`, quits with `q` or
  Ctrl+C.

### Bugs found and fixed during Phase 2 device testing

1. **Copy selection only copied part of a word.** After a long-press selected
   a word, the small finger movement before release triggered `ACTION_MOVE`
   with `selecting == true`, which called `updateSelectionEnd()` and replaced
   the word end with `touchCol + 1` (`seco` instead of `second_tab`). Fix in
   `TerminalView.kt`: track `selectDragging` and only extend the selection
   after movement passes `touchSlop`. Also clear any selection when new input
   is sent.
2. **Background job reported `Done(148)` after `fg` → Ctrl+Z → `bg`.**
   A background subshell waited on its child with `WUNTRACED` even when
   non-interactive, so after SIGCONT it saw its child's stop event, printed a
   spurious `[1]+ Stopped`, and exited with 148. Fix in `rust/x5-shell/src/
   exec.rs`: only use `WUNTRACED` in an interactive shell. Verified on device:
   `sleep 4 &` → `jobs` Running → `fg` → Ctrl+Z → `jobs` Stopped → `bg` →
   `jobs` Running → `wait` returns cleanly.
3. **Incremental APK packaging kept stale bytes** after native libs changed
   (APK grew from 1.45 MB to 1.74 MB with unused gaps). `scripts/build-apk.sh`
   now runs a clean Gradle build; clean APK is 1,450,262 bytes.

## Exit criteria check

| Criterion | Result | Evidence |
|---|---|---|
| `ls \| grep x > file` works | Pass on TB330FU | Created `x1.txt x2.txt y1.log`, ran `ls \| grep x > result`, then `cat result` printed `x1.txt`, `x2.txt`. Screenshot: `docs/screenshots/phase2-shell.png`. |
| A POSIX sh script runs correct output | Pass on TB330FU | Pushed `t.sh` with `for`, `$(( ))`, `if [ ... ]`, `while`, `echo`; `. ./t.sh` printed `file: x1.txt`, `file: x2.txt`, `txt files: 2`, `loop 0/1/2`. Screenshot: `docs/screenshots/phase2-shell.png`. |
| A TUI program shows on screen and reads keys | Pass on TB330FU | `$X5_TUI_BIN` entered raw mode + alternate screen, drew box/mark/status; `h j k l`/arrows, `a/z` color, `q` exit all worked in earlier testing; size-aware version shows `size: 79x22`, redraws after task resize to `42x22`. Screenshots: `docs/screenshots/phase2-tui.png`, `docs/screenshots/phase2-resize.png`. |

## Device checks on Lenovo TB330FU (2026-12-27)

All checks were done with `adb` input against the built APK in the tablet's
freeform desktop window, after confirming `mCurrentFocus` was
`dev.x5.app/.MainActivity`.

- **Copy/paste after fix:** long-press on `second_tab` highlights and copies
  the full word; `Ctrl+Shift+V` pastes `second_tab` at the prompt. Selection
  is cleared when input is sent. Long-press + motion (`input motionevent`)
  extended selection from `one` through `two` cells; double-tap cleared the
  highlight. Screenshots: `docs/screenshots/phase2-copy.png`,
  `docs/screenshots/phase2-paste.png`.
- **Tabs:** `Ctrl+Shift+T` created `sh 2`/`sh 3`, each kept its own content;
  `Ctrl+Shift+W` closed the active tab and selected the remaining tab with
  its content intact; long-press on a tab closed it; closing the last tab
  created a fresh `sh 1` prompt. Screenshot:
  `docs/screenshots/phase2-tabs.png`.
- **Resize/SIGWINCH:** resized the freeform task with
  `am task resize <id> 573 15 1050 673` then back to `1466 673`; the TUI box
  redrew and its size line changed `79x22` → `42x22`. Higher-level path
  `TerminalView.onSizeChanged` → `ShellProcess.resize` → supervisor
  `TIOCSWINSZ` + `SIGWINCH` confirmed. Note: changing `user_rotation` did not
  resize the desktop-mode display (it stayed 1920x1200), so the resize check
  used task bounds instead of rotation.
- **Signals/jobs:** Ctrl+C at prompt printed `^C` and a new prompt; Ctrl+C
  during `sleep 30` stopped the foreground command and returned the prompt;
  `sleep 4 &`, `jobs`, `fg`, Ctrl+Z, `jobs` (Stopped), `bg`, `jobs` (Running),
  `wait` all behaved correctly after the job-control fix.
- **Soft keyboard:** tapping the on-screen keyboard keys typed `echo hi` at
  the prompt (commitText path), tapping Backspace removed the last character
  (`deleteSurroundingText`), and tapping Enter executed it
  (`performEditorAction`) printing `hi`. Screenshot:
  `docs/screenshots/phase2-soft-keyboard.png`.
- **Core TUI keys test:** earlier device run verified `h j k l`/arrows, `a/z`
  color change, status `key/keys/pos`, and `q` exit back to the prompt.
- **Cleanup:** test files (`t.sh`, `result`, `x1.txt`, `x2.txt`, `y1.log`)
  were removed from the app files dir; `run-as dev.x5.app ls files` is empty.

## Measurements (final clean build, TB330FU)

- **Cold start** (`am force-stop`, then `am start -W`, 3 runs):
  541, 539, 532 ms; median **539 ms** (`WaitTime` 549, 544, 538 ms).
  Phase 1 prototype median was 466 ms (+73 ms / +16% for the full shell +
  terminal stack).
- **Memory at prompt** (`dumpsys meminfo`, fresh launch):
  - app `dev.x5.app`: PSS **38,101 kB**, RSS **138,016 kB**
    (PSS ranged 37.1-40.7 MB across samples during other tests);
  - supervisor `libx5sh.so`: PSS 869 kB, RSS 3,992 kB;
  - shell `libx5sh.so --shell`: PSS 961 kB, RSS 4,052 kB;
  - total at prompt: PSS ~**39.9 MB**, RSS ~**146.1 MB**, 3 processes
    (`dev.x5.app` + supervisor + shell). Running TUI/core commands adds
    child processes while active.
- **APK size:** **1,450,262 bytes** clean debug build (`arm64-v8a` only).
  Native libs: `libx5sh.so` 411,544 bytes, `libx5core.so` 379,736 bytes,
  `libx5tuitest.so` 278,344 bytes.
- **Process count at prompt:** 3.

## Known limits / open items

- Shell: no functions, `case`, or heredocs; arithmetic is simple; no
  readline history (PTY canonical line editing only). Interactive job-stop
  notice is hardcoded to `[1]+ Stopped` (cosmetic).
- Terminal: cursor blinking not implemented; OSC sequences ignored; only the
  listed VT sequences are handled; selection is disabled on the alternate
  screen; scrollback capped at 1000 lines.
- `libx5tuitest.so` is included in the debug APK as a Phase 2 test tool;
  remove it at release if not wanted. `rust/x5-proto` is still in the
  workspace but unused/unshipped and can be dropped later (optional Rust
  warnings/unused Kotlin imports also remain).
- Rotation was not verified in freeform desktop mode (the display stayed
  landscape); window resize was verified via `am task resize`. Full-screen
  rotation and low-end Android 8+ devices remain to be tested in Phase 3+.
- IME test covered Gboard-like key taps, backspace and Enter; IME clipboard
  paste and composition candidates were not separately checked.

## Screenshots

- `docs/screenshots/phase2-shell.png` — pipe/redirect and script output.
- `docs/screenshots/phase2-tui.png` — TUI demo at `79x22`.
- `docs/screenshots/phase2-resize.png` — TUI after resize to `42x22`.
- `docs/screenshots/phase2-tabs.png` — three tabs with separate content.
- `docs/screenshots/phase2-copy.png` — full-word selection highlight.
- `docs/screenshots/phase2-paste.png` — pasted `second_tab`.
- `docs/screenshots/phase2-soft-keyboard.png` — soft keyboard with terminal.

## Next step

Phase 3 from `plan.md`: tiling GUI and input. Build the in-app layout manager
(panes split left/right and top/bottom, resize/move/close/focus, workspaces
or tab groups), command launcher for terminal/browser panes, keyboard +
touchpad shortcut set, light top bar/status area, and save/restore layout,
keeping the existing tabs/shortcuts working.
