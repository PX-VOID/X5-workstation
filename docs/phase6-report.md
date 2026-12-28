# X5 Phase 6 report

Goal: `git`, `nano`, Python, and an agent CLI harness run inside X5
terminal panes over the proot Alpine userland chosen in Phase 1, with
resource numbers and install/package rules.

Status: **complete** on the real arm64 tablet (Lenovo TB330FU, Android 14,
API 34, arm64-v8a, 8 GB RAM) in fullscreen mode. The Phase 6 APK is
`0.6.0-phase6` (versionCode 6), `arm64-v8a` only, `minSdk 26`.
Screenshots: `docs/screenshots/phase6-*.png`.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans.

## Deliverables

| Deliverable | Status |
|---|---|
| Tool runtime in the app | Done: Alpine 3.20.9 minirootfs ships as an APK asset and is extracted once to `files/alpine`; `rust/x5-linux` launches Termux proot 5.1.107.106 with `-0 -l`, explicit binds, and an Android 10+ W^X-safe loader. |
| Working `git` | Done: `git 2.45.4`. HTTPS clone, commit, branch, local bare-remote push, clone/pull verified in a terminal pane. |
| Working `nano` | Done: `nano 8.0`. Interactive edit, save and exit verified in a terminal pane; file persisted in `files/linux-home`. |
| Working Python | Done: `Python 3.12.13` (aarch64). Script executed, printed output and wrote a file inside X5. |
| Harness in a pane | Done: OpenCode `1.19.6` (standalone musl binary) starts from the X5 shell, takes terminal input, renders the TUI and responds. Provider login stays user configuration inside X5 (`/connect`); the built-in free model answered `Hi! How can I help you today?` with no account. |
| Resource checks and trimming | Done: tool/rootfs sizes, startup, RAM and harness footprint measured; Claude Code, freebuff, duplicate glibc opencode, node/npm and caches removed. |
| Install/package rules | Documented below. |

## Architecture & changes

- **`app/src/main/assets/alpine-minirootfs-arm64.tgz`** — Alpine 3.20.9
  minirootfs for aarch64 (3,949,657 B, SHA-256
  `7e8b4adbf33b1363b90b50e614bbe7bf3d2c8863f9f1718cbc65a883b27c2f43`),
  bundled so the base runtime works offline. Tool packages (`git`, `nano`,
  `python3`, ...) are installed on demand with `apk`.
- **`LinuxRuntime.kt`** — extracts the tarball once into `files/alpine`
  (tar reader with symlink/hardlink handling, permission restore and path
  traversal guard), creates `files/linux-home` (guest `/root`) and
  `files/proot-tmp`, writes `etc/resolv.conf` from the active Android
  network's DNS servers (fallback `1.1.1.1`/`8.8.8.8`), and keeps
  `.x5-ready-v1` / `.x5-extracting` markers. Extraction starts in the
  background from `MainActivity`, and `x5-linux` waits briefly for it.
- **`vendor/`** — Termux proot 5.1.107.106 (`proot-arm64`), its matching
  static loader (`proot-loader-arm64`), `libtalloc.so` and
  `libandroid-shmem.so`, with licence files and SHA-256 hashes in
  `vendor/README.md`. `scripts/build-rust.sh` copies them into
  `jniLibs/arm64-v8a` as `libx5proot.so`, `libx5proot-loader.so`,
  `libtalloc.so` and `libandroid-shmem.so`.
- **`rust/x5-linux` (`libx5linux.so`)** — proot launcher:
  - `linux` / `alpine` → interactive Alpine `/bin/sh`; `linux -c SCRIPT`
    and `linux CMD` run commands; `--check` validates the extracted rootfs.
  - proot arguments: `-0 -l -r files/alpine -w <guest-cwd>`, binds
    `/dev /proc /sys`, `X5_HOME` at the same path, `linux-home:/root`,
    and `X5_STORAGE` at its host path plus `/sdcard`.
  - sets `LD_LIBRARY_PATH` to `nativeLibraryDir`, `PROOT_TMP_DIR`,
    `PROOT_LOADER` and `PROOT_L2S_DIR` (rootfs `.l2s`); guest environment
    is clean (`HOME=/root`, `USER=root`, `PATH=/usr/local/sbin:...`,
    `TERM`, `LANG=C.UTF-8`).
  - reproducible PATH decision: `x5sh` intercepts common Linux tools
    (`git nano vi vim python3 python pip3 pip node npm npx apk ssh scp
    curl wget tar gzip zip unzip make gcc g++ cc`) and forwards any other
    command not found on the Android PATH to `x5linux`, while X5 core
    commands and `x5` builtins still win.
- **Android 10+ W^X work**: Android refuses `execve` of binaries inside
  app data for `untrusted_app`. proot is shipped as a `lib*.so` in
  `nativeLibraryDir`; its ELF `NEEDED` entry `libtalloc.so.2` was
  normalised to `libtalloc.so`, and the static proot loader is passed via
  `PROOT_LOADER` so guest ELFs are mapped by the loader instead of
  `execve`'d from `files/alpine`.
- **SELinux hardlinks**: `link()` is blocked inside app data, which
  broke `apk` (`Failed to create etc/terminfo/v/vt220: Permission denied`).
  proot now runs with link2symlink (`-l`, `PROOT_L2S_DIR=rootfs/.l2s`).
- **`ShellProcess.kt` / `exec.rs`** — export `X5_LINUX_BIN`,
  `X5_PROOT_BIN`, `X5_PROOT_LOADER`, `X5_ROOTFS`, `X5_LINUX_HOME`,
  `X5_PROOT_TMP`, `X5_HOME`; added the Linux-tool dispatch and the
  `linux`/`alpine` shell alias. Also fixed a job-control race: the child
  no longer calls `tcsetpgrp(0, ...)` before the parent makes its process
  group the terminal foreground group (that race stopped interactive
  programs with `SIGTTOU`).

### Device checks on Lenovo TB330FU (2026-12-28)

Tested in fullscreen mode on `dev.x5.app/.MainActivity`
(`0.6.0-phase6`, versionCode 6).

- **Runtime bootstrap:** `apk add --no-cache git nano python3` installed
  44 packages (~68 MiB): `git 2.45.4`, `nano 8.0`, `Python 3.12.13`.
  `apk fix ncurses-terminfo-base` repaired `vt220` after enabling
  link2symlink; `etc/terminfo/x/xterm-256color` is present.
- **git:** `git config --global user.name/email` works. HTTPS clone of
  `https://github.com/octocat/Hello-World.git` succeeded (full clone 13
  objects); committed `x5-test.txt` (`17f4b6d Phase 6 commit from X5`);
  created a local bare remote `../x5-remote.git`, pushed `master` and
  branch `x5-test`; cloned the bare remote, made `Pull Test Commit`,
  pushed `master`, and pulled it back into `x5-demo`. `git log --oneline`
  showed the local, remote and branch refs.
- **nano:** opened `/root/p6-edit.txt`, typed two lines, saved with
  `Ctrl+O` + Enter and exited with `Ctrl+X`. Host file
  `files/linux-home/p6-edit.txt` was 34 bytes; `linux cat
  /root/p6-edit.txt` printed both lines.
- **Python:** `python3 p6-python-demo.py` printed `Python 3.12.13 on
  aarch64`, cwd `/data/user/0/dev.x5.app/files`, `pi`, `sum 1..10 = 55`
  and wrote `p6-out.txt` (verified on the host as `written by Python in
  X5`).
- **OpenCode harness:** installed `opencode-ai 1.19.6` with npm, then
  removed node/npm, the duplicate glibc package and caches. In the
  terminal pane `opencode` started its TUI, accepted `hi`, and answered
  `Hi! How can I help you today?` (free built-in model, 7,603 context
  tokens, `$0.00 spent`). Config lives in
  `files/linux-home/.config/opencode` (visible as `~/.config/opencode`
  in X5). Provider login/config is done inside X5 with `/connect`; no
  credentials are bundled.
- **Trimming done during verification:** removed `@anthropic-ai/claude-code`
  (326.7 MB installed) and its caches rather than keeping it; tried
  `freebuff` (137 MB glibc Bun binary) but its loader failed under
  Alpine's gcompat stub, then removed it and gcompat; removed the
  duplicate non-musl opencode package (another ~212 MB), nodejs/npm,
  `~/.npm` (~100 MB) and Bun `/tmp/.bun-*` files (~23 MB) after testing.

## Exit criteria check

| Criterion | Result | Evidence |
|---|---|---|
| `git clone` and `git commit` work in X5 | Pass on TB330FU | Cloned GitHub HTTPS repo and local bare remote, committed `Phase 6 commit from X5` in a terminal pane; push/pull/branch also verified. | `phase6-git-clone-commit.png`, `phase6-git-push-pull.png` |
| A Python script runs in X5 | Pass on TB330FU | `python3 p6-python-demo.py` printed results and wrote `p6-out.txt` in `/data/user/0/dev.x5.app/files`. | `phase6-python.png` |
| Harness starts and responds in a terminal pane | Pass on TB330FU | OpenCode TUI started from `x5sh`, accepted input and returned a greeting from the built-in free model. | `phase6-opencode.png` |

## Bugs found and fixed during Phase 6 verification

1. **proot `execve` denied on Android 10+:** guest binary execution from
   app data failed under W^X. Fixed by running proot from
   `nativeLibraryDir`, normalising its `libtalloc` NEEDED name to
   `libtalloc.so`, and passing the matching static loader as
   `PROOT_LOADER`.
2. **`apk` hardlink failure (`Failed to create etc/terminfo/v/vt220`):**
   SELinux blocks real hardlinks in app data. Fixed with proot
   link2symlink (`-l`) and `PROOT_L2S_DIR`.
3. **Wrong guest cwd:** Android returns `/data/data/dev.x5.app/files`
   from `getcwd()` while the bind is `/data/user/0/dev.x5.app/files`.
   Fixed by canonicalising paths only for comparison and returning the
   bound path to the guest.
4. **Interactive tools stopped with `SIGTTOU`:** the child shell called
   `tcsetpgrp(0, ...)` before the parent had transferred foreground
   ownership, racing with job control. Removed the child call; the parent
   sets the foreground process group.
5. **Linux tools not found by `x5sh`:** Android PATH has no Alpine
   binaries. Added the `LINUX_TOOLS` dispatch table and a fallback that
   forwards unknown commands to `x5linux`.

## Install and package rules

1. **Base runtime stays small and offline.** The APK contains the Alpine
   minirootfs tarball (~3.95 MB compressed), proot/loader libraries and
   X5 native binaries. No Python, git, nano or harness is bundled.
2. **Tools are installed on demand inside the rootfs.**
   `apk add --no-cache git nano python3` updates only `files/alpine`;
   package lists/caches are not kept. Guest `/root` is the separate
   persistent `files/linux-home`, so rootfs replacement does not delete
   user config.
3. **Native binaries use Android's `lib*.so` extraction rule.**
   proot and its loader must live in `nativeLibraryDir` (as `lib*.so`
   jniLibs) and be reached via `PROOT_LOADER`; do not put executable
   binaries in `files/alpine` for direct bionic `execve`.
4. **Keep link2symlink on.** Run proot with `-l` and a rootfs-local
   `PROOT_L2S_DIR`; without it `apk` fails on hardlinks under SELinux.
5. **Bind user data explicitly.** `X5_HOME` and device storage are bound
   at their host paths; shared storage is also `/sdcard`; guest `/root`
   is `linux-home`. Recheck storage access (All Files Access) before
   expecting host paths under `/storage/emulated/0`.
6. **Harness is optional and kept out of the APK.** Prefer a standalone
   musl binary; install with npm only as a temporary bootstrap, remove
   node/npm, duplicate platform packages and caches afterwards. OpenCode
   is the tested harness; it needs network and provider login (or its
   free model) configured by the user inside X5.

## Measurements (TB330FU, final clean build)

- **APK size:** **6,134,311 bytes** clean debug build (`arm64-v8a` only,
  `minSdk 26`, `versionCode 6`), +4,383,303 bytes vs Phase 5's
  1,751,008 bytes, mostly the 3,949,657 B Alpine minirootfs asset.
  Native libs: `libx5sh.so` 424,168 B, `libx5core.so` 379,736 B,
  `libx5fm.so` 381,800 B, `libx5linux.so` 316,536 B,
  `libx5proot.so` 315,792 B, `libx5proot-loader.so` 18,160 B,
  `libtalloc.so` 34,096 B, `libandroid-shmem.so` 14,432 B,
  `libx5tuitest.so` 278,344 B.
- **Cold start** (`am force-stop`, `am start -W`, 3 runs, terminal
  layout): TotalTime **774, 697, 725 ms** (median **725 ms**); WaitTime
  780, 703, 733 ms. First launch after fresh install took 1238 ms while
  the extraction check ran.
- **Memory at a terminal prompt** (`dumpsys meminfo` + smaps_rollup):
  - app `dev.x5.app`: PSS **38,113 kB** (~37.2 MB), RSS **146,424 kB**;
  - terminal pair (`libx5sh.so`): PSS 834 + 991 = **1,825 kB**, RSS
    3,964 + 4,072 = **8,036 kB**;
  - **3 processes** total, combined PSS ~**39,938 kB** (~39.0 MB), RSS
    ~**154.5 MB**.
- **Guest tool processes:** proot parent PSS ~1.2 MB / RSS ~4.3 MB;
  `sleep` PSS ~0.9 MB; `python3` PSS ~**7.0 MB** / RSS ~7.0 MB.
  Startup inside the guest: `git --version` ~0.01 s, `nano --version`
  ~0.00 s, `python3 -c pass` ~0.07 s, `opencode --version` **1.64 s**.
- **Storage on device (after cleanup, OpenCode kept):**
  - fresh Alpine rootfs: 3.95 MB compressed asset, ~8.8 MB extracted;
  - `apk add git nano python3`: **~70.7 MB** on disk (44 packages,
    68 MiB package accounting);
  - OpenCode `1.19.6`: standalone musl binary **208.8 MiB**, plus
    ~13.5 MB config/plugin deps in `~/.config/opencode/node_modules`;
    rootfs + `linux-home` total **~296 MB** on disk (~282 MiB);
  - opencode temporarily creates ~23 MB of Bun files in `/tmp` and can
    regenerate ~100 MB of npm-compatible cache in `~/.npm`; both were
    cleaned after testing and may return on fresh interactive runs.
- **Harness RAM:** OpenCode is the heaviest part of Phase 6 — ~0.8 GB
  RSS while its TUI was starting, and **~1.86 GB PSS/RSS** after one
  short model response (Bun/JSC runtime on arm64). It is optional and
  installed on demand, not part of the APK; close it when not in use on
  low-RAM devices.

## Known limits / open items

- OpenCode is large and RAM-hungry (see measurements). Freebuff was not
  usable on Alpine musl through gcompat in this test; keep OpenCode as
  the supported harness unless a lighter musl CLI is tested.
- OpenCode provider login/config is inside X5 (`/connect` or env keys);
  no account, API key or cloud credentials are bundled. The free model
  answered without login; paid/custom providers need user config.
- Node/npm are removed after installing OpenCode. To install or update
  the harness later, run `apk add --no-cache nodejs npm` first, then
  `npm install -g opencode-ai`, and remove them again.
- W^X handling depends on Termux proot's `PROOT_LOADER` and
  `nativeLibraryDir` libraries; a future Android policy change could
  require a rebuild or another loader path.
- proot is ptrace-based; fake uid 0 exists only inside the guest (the
  app remains `untrusted_app` with no root/ADB/Shizuku). Hardlinks are
  emulated via `.l2s`, not real links.
- Guest `/root` is `files/linux-home`, not the host `/root`; host
  `x5core cat /root/...` cannot see it. Use `linux cat /root/...` or
  `files/linux-home/...`.
- Shared storage bind is only added when the storage root exists; write
  access still depends on All Files Access. DNS is written from the
  active network at runtime (fallback public resolvers).
- `libx5tuitest.so` and `rust/x5-proto` remain in the debug build for
  earlier-phase tests.
- Low-end Android 8+ device checks and Phase 8 agent memory/CPU caps are
  still open.

## Screenshots

- `docs/screenshots/phase6-nano.png` — GNU nano 8.0 editing
  `/root/p6-edit.txt` with the write-file prompt.
- `docs/screenshots/phase6-git-clone-commit.png` — HTTPS `git clone`,
  `git add`, status and `git commit` from an X5 terminal pane.
- `docs/screenshots/phase6-git-push-pull.png` — local remote push/pull,
  branch and commit log in X5.
- `docs/screenshots/phase6-python.png` — Python 3.12.13 script output and
  file write inside X5.
- `docs/screenshots/phase6-opencode.png` — OpenCode 1.19.6 TUI running in
  an X5 terminal pane and answering a prompt.

## Next step

Phase 7 from `plan.md`: local backup and device sync — a small git-like
backup store for files and task state, git-based sync between devices,
and shell/status integration.
