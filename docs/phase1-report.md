# X5 Phase 1 report

Goal: prove the hard parts on a real device before building the full app.

Status: complete. Verified on the Android 11 x86_64 emulator and on a real
arm64 device (Lenovo TB330FU, Android 14, 8 GB RAM). Low-end Android 8+ device
checks stay open.

## Deliverables

| Deliverable | Status |
|---|---|
| Repo skeleton that builds for ARM64 | Done: Kotlin app + Rust workspace; debug APK is `arm64-v8a` only, `minSdk 26`, `targetSdk 35`. |
| Research report with numbers for each runtime option | Done: `docs/research-report.md`. |
| Chosen runtime decision, written in `plan.md` | Done: proot Alpine for third-party tools; native Rust for X5's own shell and commands; static bundle as fallback. |
| Running terminal prototype that shows a prompt | Done: custom `TerminalView` draws a character grid, cursor and input; it runs the Rust `x5-proto` process. Screenshot: `docs/screenshots/terminal-prototype.png`. |
| Test matrix of restricted Android 8+ devices | Done: `docs/test-matrix.md`. Physical devices still needed.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans. |
| First command set | Done: `docs/commands-minimal.md`. |
| Memory and CPU limits for agents | Done (provisional): recorded in `plan.md` and `docs/research-report.md`. |

## Exit criteria check

| Criterion | Result | Evidence |
|---|---|---|
| App builds and starts on a test device | Pass on emulator and real arm64 tablet | `./scripts/build-apk.sh` -> `BUILD SUCCESSFUL`; APK installed and started on API 30 emulator and Lenovo TB330FU (Android 14, arm64). Cold start on tablet: 458-497 ms. |
| Terminal prototype takes input and shows output | Pass on emulator and real arm64 tablet | Sent `help`, `echo`, `pwd`, `uname`, Backspace, Enter; output showed on screen. Screenshots: `docs/screenshots/terminal-prototype.png` and `terminal-prototype-tablet.png`. |
| Runtime decision is recorded with measured numbers | Pass | Section 4 of `docs/research-report.md`; updated `plan.md` Section 3 and Section 9. |

## How it was checked

- Built the Rust native binary for `aarch64-linux-android` with NDK r27c.
- Built the APK with Gradle 8.13, AGP 8.9.1, Kotlin 2.1.20, Java 17.
- Confirmed the APK contains only `lib/arm64-v8a/libx5proto.so`.
- Installed the APK on an API 30 emulator with ARM translation.
- Confirmed the native process is a child of `dev.x5.app` with PPID equal to
  the app process, on the emulator and on the real tablet (`libx5proto.so`,
  native arm64).
- Sent keyboard input with `adb shell input`; checked output with screenshots.
- On the real tablet, tested arm64 busybox `sh` (works, `aarch64`), native
  `x5-proto` (works), and arm64 proot + Alpine rootfs (works: `sh`, `echo`,
  `ls`, `uname`, `apk --version`).
- On the real tablet, measured baselines: cold start median 466 ms; memory
  PSS 34.6-36.0 MB; runtime startup 1,604 us (busybox), 9,893 us (proot+sh),
  9,790 us (native proto); idle RSS 676 kB (busybox), 2,120 kB (proot+sh),
  3,888 kB (native proto). Method: `scripts/device-bench.sh arm64`.
- Measured cold start with `am start -W`, memory with `dumpsys meminfo`, and
  runtime size, startup and idle RSS with `scripts/device-bench.sh`.
- Found and fixed a prototype output bug: lines used LF without CR, so the
  prompt drifted to the right. The Rust prototype now writes CRLF.

## Not checked

- Low-end Android 8+ (API 26-28) device. Only Android 14 arm64 tablet and the
  emulator were available.
- Soft keyboard path through `InputConnection.commitText`: code is present,
  but tests used hardware key events from `adb shell input`.
- Rotation, process death/restart, and multi-window behavior. The tablet ran
  X5 in a floating window (desktop mode) during the test.
- A release build and its size.

## Next step

Phase 2: build the real Rust shell (lexer, parser, pipes, redirection,
variables, scripts, built-ins) and the full terminal view (scrollback, ANSI
escape codes, copy/paste), then connect them. Arm64 proot is confirmed on the
Android 14 tablet; still check a low-end Android 8+ device before Phase 6.
