# X5 Phase 1 research report

Date: 2026-12-27

This report gives the Phase 1 measurements and the tool runtime decision.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history across all phases, measurements, and future plans (Phases 7–12).

## 1. Test environment

- Host: Void Linux, x86_64, 15 GB RAM, KVM available.
- Real device: Lenovo TB330FU tablet, Android 14 (API 34), `arm64-v8a`
  (bionic), 8 GB RAM, 1200x1920, density 240 (override 204), WebView
  159.0.8154.107. Connected by USB.
- Android emulator: Android 11 (API 30), `google_apis;x86_64`, Pixel 2 AVD,
  1080x1920, 2048 MB RAM, 4 cores.
- App: debug APK `dev.x5.app` version `0.1.0-phase1`, `arm64-v8a` only,
  `minSdk 26`, `targetSdk 35`.
- The emulator has the ARM translation layer, so the `arm64-v8a` app runs on
  it. The app process is `dev.x5.app`; the native child process runs
  `lib/arm64/libx5proto.so` under `ndk_translation`.
- The real arm64 tablet runs the app and Linux arm64 binaries natively. Use
  its numbers as the primary result. Emulator numbers are kept for
  comparison.

Important limits of the emulator environment:

- The Android emulator (37.3.10) refuses an arm64 system image on an x86_64
  host:
  `Avd's CPU Architecture 'arm64' is not supported by the QEMU2 emulator on
  x86_64 host.`
- Under ARM translation, some arm64 Linux programs fail with:
  `Unknown arm64 sa_restorer in guest sigaction!`
  This breaks `busybox sh`, `busybox sleep` and `proot` for the arm64 build.
  It is a translation limit, not proof that they fail on a real arm64 device.
- For that reason, runtime speed and memory were measured with native x86_64
  builds on the same Android 11 emulator. Size numbers use the real arm64
  payloads. All arm64 runtime results must be confirmed on a real arm64
  device before Phase 6.

## 2. Baseline: X5 prototype

| Metric | Real device (TB330FU, Android 14) | Emulator (API 30, ARM translation) |
|---|---|---|
| Debug APK size | 1,162,961 bytes (1.11 MiB) | same |
| Native binary size | 295,120 bytes | same |
| Installed payload | about 1.46 MB | about 1.46 MB |
| Cold start (`am start -W`) | 497, 466, 458 ms; median 466 ms, average 474 ms | 906, 880, 944 ms; median 906 ms |
| Memory at prompt | PSS 34,588-35,974 kB; RSS 136,864-137,980 kB | PSS 42,796 kB; RSS 148,628 kB |
| App process + native child | yes: `dev.x5.app` started `libx5proto.so` as child | yes, under `ndk_translation` |
| Terminal prompt, input, output | works: `help`, `echo`, `pwd`, `uname`; keyboard input OK | works |

APK has only `lib/arm64-v8a/libx5proto.so`; native lib extracted as
`lib/arm64/libx5proto.so` (295,120 bytes). Real-device screenshot:
`docs/screenshots/terminal-prototype-tablet.png`.

## 3. Tool runtime options

Three options were tested with the same "print hello" workload and an idle
shell workload.

### Option A: bundled ARM64 Linux binary, run directly

- Test payload: Alpine `busybox-static` 1.36.1-r31, arm64. Static musl binary.
  It contains `sh` and core commands.
- Size: arm64 binary 1,115,944 bytes (package 659,224 bytes).
- Startup (`busybox echo hello`): 652 us per run, 40 runs.
- Idle shell memory (`busybox sh`): 600 kB RSS, 1 process.
- What works: static Linux binaries run directly on Android. `echo`, `uname`
  and other applets worked under ARM translation.
- Limits: dynamic Linux tools need a loader, path layout, or a proot-style
  layer. Python, Node and agent CLIs are dynamic and large. Each tool would
  need a static build or a per-tool workaround.

### Option B: proot-style Linux userland

- Test payload: portable Android `proot` (arm64, static) plus Alpine
  `minirootfs` 3.20.9 (arm64).
- Size:
  - proot arm64: 806,464 bytes.
  - Alpine minirootfs: 3,949,657 bytes compressed, 8,824,338 bytes extracted.
  - Base total: about 4.76 MB compressed, about 9.63 MB extracted.
  - `git`, Python, Node and agent CLIs add their own package size later.
- Startup (`proot -r rootfs /bin/sh -c "echo hello"`): 3,993 us per run,
  40 runs.
- Idle shell memory: 2,004 kB RSS across 2 processes
  (proot 1,120 kB + Alpine `ash` 884 kB).
- Need `PROOT_TMP_DIR` set to a writable directory on Android.
- Arm64 status: the arm64 proot binary aborted under emulator ARM
  translation (`Unknown arm64 sa_restorer in guest sigaction!`). Native x86_64
  proot on the same emulator worked after setting `PROOT_TMP_DIR`. Arm64
  proot must be checked on a real arm64 device.
- Strength: Alpine packages give `git`, `nano`, `python3`, `nodejs`, shell
  tools and agent CLIs with no per-tool port.

### Option C: native Android (bionic) programs

- Test payload: `x5-proto` Rust binary built for `aarch64-linux-android`
  (bionic), linked to the system C library.
- Size: 295,120 bytes (arm64). No extra runtime layer.
- Startup (`x5-proto version`): 3,188 us per run, 40 runs (x86_64 build;
  x86_64 build size 323,992 bytes).
- Idle memory (`x5-proto --sleep 5`): 2,948 kB RSS, 1 process.
- Strength: smallest payload, no extra runtime, full control.
- Limit: every third-party tool (git, Python, Node, nano) would need a port
  or rebuild for Android. That is a large amount of work and still needs
  updates when tools change.

### Real arm64 device results

Measured on the Lenovo TB330FU (Android 14) with the arm64 payloads. Method:
`scripts/device-bench.sh arm64`, 40 runs for startup, RSS from
`/proc/<pid>/smaps_rollup` for idle shells.

| Metric | A: static busybox arm64 | B: proot + Alpine arm64 | C: native bionic arm64 |
|---|---|---|---|
| Base payload | 1,115,944 bytes | proot 806,464 bytes + rootfs 8,824,338 bytes extracted (3,949,657 bytes compressed) | 295,120 bytes |
| Startup (`echo`/`version`) | 1,604 us | 9,893 us | 9,790 us |
| Idle shell RSS | 676 kB (1 process) | 2,120 kB (2 processes: proot + Alpine ash) | 3,888 kB (1 process) |
| Result | `busybox sh -c` works; `uname -m` = `aarch64` | proot runs Alpine `sh`, `echo`, `ls`, `uname`, `apk --version`; needs `PROOT_TMP_DIR` and guest PATH via `env -i PATH=...` | `x5-proto` runs and prints prompt/output |

Note: B guest commands such as `ls`, `uname`, `head` need a guest PATH.
Inside proot use:
`proot -r rootfs -w / /usr/bin/env -i HOME=/root PATH=/usr/bin:/bin:/usr/sbin:/sbin /bin/sh`.

### Emulator comparison (x86_64 native builds)

| Metric | A: static Linux binary | B: proot + Alpine | C: native bionic |
|---|---|---|---|
| Startup (`echo`/`version`) | 652 us | 3,993 us | 3,188 us |
| Idle shell RSS | 600 kB (1 process) | 2,004 kB (2 processes) | 2,948 kB (1 process) |
| Arm64 emulator status | `echo` works; `sh` aborts | arm64 proot aborts | works as child process, app runs |

Payload sizes are the same arm64 sizes shown above.

## 4. Runtime decision

**Decision: Option B for third-party Linux tools, plus Option C for X5's own
shell and core commands.** Verified on the real arm64 device (Lenovo TB330FU,
Android 14): arm64 proot runs Alpine `sh` and `apk-tools`.

- Own shell, core file/text commands, and later X5 tools: native Rust for
  `aarch64-linux-android` (Option C). This is already the X5 architecture. It
  gives the smallest payload and no runtime layer.
- `git`, `nano`, Python, and agent CLIs: the
  proot-style Alpine userland (Option B).
- Option A is kept as a fallback: if proot fails on a real arm64 device,
  bundle static musl tools (or static builds of each needed tool) instead.

Why Option B: it is the only option that runs the full required tool set
without porting each tool. Its base cost is small (about 9.63 MB extracted,
about 4.76 MB compressed, 3,993 us startup, 2,004 kB idle RSS). Option A is
faster and lighter, but it has no practical path to dynamic Python and Node
agent CLIs without extra work. Option C is best for X5's own code, but a full
native port of every third-party tool is too large for Phase 6.

Arm64 proot is confirmed on one real device (Android 14). Still check a low-RAM
Android 8+ device (API 26-28) before Phase 6: run arm64 proot with the Alpine
rootfs, then `sh`, `git`, `python3`, `node`. If
proot fails there, switch to Option A.

## 5. Agent memory and CPU limits (provisional)

These limits are set from Phase 1 data and stay open for tuning after Phase 6
and Phase 8 measurements of real agent CLIs.

| Device RAM | Per-agent RSS soft / hard limit | Max concurrent agents | Agent CPU policy |
|---|---|---|---|
| 2 GB or less | 200 MB / 256 MB | 2 | nice +10; at most 1 heavy agent at a time |
| 3 GB | 320 MB / 384 MB | 3 | nice +10 |
| 4 GB or more | 400 MB / 512 MB | 4 | nice +10 |

Enforcement plan:

- Sample the RSS of each agent process tree every 1-2 s from the X5 process.
  At the soft limit: warn and lower priority (`renice` to +19). At the hard
  limit: send `SIGSTOP`, wait 5 s, then `SIGKILL` if still over.
- Do not use `RLIMIT_AS` for Node-based agents. V8 reserves large virtual
  address space, so an address-space limit can break a healthy agent.
- CPU: start each agent with nice +10 and sample CPU time from
  `/proc/<pid>/stat`. Target is 1 core per agent. If an agent uses more than
  90% of one core for 30 s, lower it to nice +19. No root means no cgroup
  control; this is best-effort.
- Idle budget: app and terminal should stay under 64 MB PSS (Phase 1 app
  measured 34.6-36.0 MB PSS on the real tablet and 42.8 MB PSS on the
  emulator with translation). Keep at least 300 MB free RAM for Android on
  2 GB devices.

## 6. Open items found in Phase 1

1. Done on Android 14 tablet: arm64 proot and static busybox `sh` work.
   Still test a low-RAM Android 8/9 device (API 26-28) before Phase 6.
2. Done on one real arm64 device (TB330FU). Still measure low-end devices
   from the test matrix when available.
3. Test device list: Lenovo TB330FU (Android 14, 8 GB) is available. Low-end
   Android 8+ devices are still open (see `docs/test-matrix.md`).
4. Measure real agent CLI memory and CPU in Phase 6/8, then tune the limits in
   Section 5.
