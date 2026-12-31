# X5 Phase 12 report — Final integration, release and docs site

Goal: finish the remaining integration work, shrink the release, document
the full flow including first-run setup, snapshots/self-heal and optional
on-device source, and publish the release + GitHub Pages docs site.

Status: **done** on host tests, Lenovo TB330FU (Android 14, arm64, 8 GB
RAM), API 26/28/29/30 x86_64 emulators and Redmi Note 8 Pro (Android 11,
arm64, 6 GB). Build: `0.12.0-phase12` (versionCode 12), `arm64-v8a` only,
`minSdk 26`, `targetSdk 35`.

## Deliverables

| Deliverable | Status |
|---|---|
| First-run interactive setup and guide | Done: `Onboarding.kt` wizard (Midnight/Amber/Forest/Slate theme with terminal preview, Single/Dev split/Two terms layout, optional aliases, quick tips, Guide and Start buttons), in-app quick guide (`?`, `x5 guide`), `x5 setup` reopen/reset. |
| Docs/guide site on GitHub Pages | Done: `docs/index.html` + `docs/style.css` + `docs/.nojekyll`, published from `/docs` on `main`. |
| On-device source edit/build/install | Honest optional flow done: `x5 source status|fetch|edit|build|install|log`, `scripts/on-device-build.sh`; fetch/edit/status verified on device, build refuses clearly with missing optional tools and docs explain host build fallback. No JDK/SDK/NDK/Rust bundled (would add hundreds of MB). |
| Size/lightweight optimization | Done: Alpine rootfs trimmed (unused OpenSSL engine/module dirs + unused Alpine release keys) and recompressed; APK **5,490,544 B** (5.24 MiB), down 45,032 B from Phase 10 (5,535,576 B) despite new Phase 11/12 code. |
| Full device verification | Done: fresh-clear install onboarding, trimmed rootfs extraction, `apk add git` (22 MiB / 27 packages), `git --version`, `x5 source fetch` clone + status + clear missing-tool refusal, snapshot/self-heal and guide/theme flows from Phase 11, release smoke tests. |
| Low-end Android 8–11 checks + battery | Done within available scope: API 26/28/29/30 x86_64 emulators (onboarding/snapshots/self-heal, 0 crashes) and real Redmi Note 8 Pro soft-keyboard-only flow; battery modeled with `dumpsys batterystats`; other real T1–T4 hardware still open. Details in `docs/test-matrix.md`. |
| Release + docs updates | Done: version bump, report, README, user help, commands, test matrix, PROGRESS/plan, commit/tag/release. |

## On-device source flow

`SourceTools.kt` + `scripts/on-device-build.sh`:

- `x5 source status` prints source path/state and tool checks
  (`rootfs`, `git`, `java`, `gradle`, `rust`, `sdk`).
- `x5 source fetch` clones (or pulls) `https://github.com/PX-VOID/X5-workstation.git`
  into `files/x5-src` using the Alpine `git` runtime in the background;
  `x5 source log` shows background output.
- `x5 source edit` opens a terminal at the source directory for editing
  with `nano`/`vim`.
- `x5 source build` runs `scripts/on-device-build.sh` only when all
  optional tools are present (JDK 17, Rust/Cargo, Android SDK platform 35 +
  build-tools `aapt2`, NDK). Otherwise it returns a clear short message
  naming missing tools and points to `docs/on-device-source.md`.
- `x5 source install` copies the built APK to `Download/X5-dev-<stamp>.apk`
  for a user-confirmed install (no package-install permission requested).
- `scripts/on-device-build.sh --check` prints tool paths and missing items
  without building; with tools, it reuses `scripts/build-rust.sh` and
  `./gradlew assembleRelease`.
- Verified on TB330FU after fresh clear: `x5 source build` before fetch
  refused (`no source yet`), `x5 source fetch` cloned in ~8 s exit 0,
  `x5 source status` showed `src=cloned ... rootfs=ready git=yes java=no
  gradle=no rust=no sdk=missing`, and `x5 source build` refused with the
  exact missing-tool list (`docs/screenshots/phase12-source-status.png`,
  `phase12-source-build.png`). Full SDK/Rust build was not run on-device.

## Optimization details

- `assets/alpine-minirootfs-arm64.tgz` went from 3,949,657 B to 3,882,746 B
  (-66,911 B) by removing unused `usr/lib/engines-3`, `usr/lib/ossl-modules`
  and unused Alpine release keys, then recreating the tar
  deterministically with `--sort=name --owner=0 --group=0 --numeric-owner`
  and `gzip -9 -n`.
- Verified fresh extraction on device using the trimmed asset (`busybox
  1.36.1` and `/lib/ld-musl-aarch64.so.1` present) and package installs
  (`apk add --no-cache git` → git 2.45.4, 27 packages/22 MiB).
- APK contents: `classes.dex` 235,740 B (grew for onboarding/self-heal/source
  code), 10 native libs unchanged except `libx5backup.so` 478,232 B with
  `prune`.
- `scripts/env.sh` now prefers existing `X5_ANDROID_SDK`/`ANDROID_HOME`/
  `ANDROID_NDK_HOME`/`JAVA_HOME`/`CARGO_HOME`/`RUSTUP_HOME` so the optional
  on-device/host script can reuse installed tools.

## Docs site

- Source in `docs/`: `index.html`, `style.css`, `assets/x5-logo.png`,
  `.nojekyll`, and screenshots reused from phase reports.
- Simple single-page landing: features, quick guide, customize, snapshots +
  self-heal, command cheat sheet, download, links to full docs.
- Published via GitHub Pages from `main` `/docs` (see release notes /
  repository Pages settings for the live URL:
  https://px-void.github.io/X5-workstation/).

## Release measurements (TB330FU, fresh-cleared app + setup complete)

- APK: **5,490,544 bytes** (5.24 MiB; 5.49 MB decimal), SHA-256
  `e639b172bbad630e4326303ba018edeedaeae048ac3a01327292ec00ef7ba08b`.
- Version: versionCode 12, versionName `0.12.0-phase12`, package
  `dev.x5.app`, minSdk 26, targetSdk 35, arm64-v8a only.
- Cold start (3 launches, restored single terminal): **355 / 347 / 360 ms**
  (median **355 ms**); first launch with onboarding dialog 1,044 ms.
- Memory at terminal prompt: **PSS 28,625 kB**, RSS 134,888 kB,
  3 processes (no WebViews).
- Snapshot store after fresh setup: 2 snapshots (boot + reload), 8.7 KB.
- Host tests: `cargo test --workspace`, `scripts/test-layer.sh`,
  `scripts/test-snapshots.sh`, `scripts/verify-release.sh --tests` PASS.

## Low-end verification summary (release `0.12.0-phase12`)

- API 26/28/29/30 x86_64 emulators (1.5–2 GB RAM; temporary x86_64 Rust
  test build, Alpine/proot runtime not exercised): onboarding, snapshots,
  broken-theme self-heal, 0 crashes. Onboarding 886–1922 ms, cold start
  431–1124 ms, PSS 18.8–35.3 MB. Emulator is not a substitute for arm64
  real hardware.
- Real Redmi Note 8 Pro (`begoniain`, Android 11 API 30, MIUI
  V12.5.10.0.RGGINXM, arm64-v8a, 6 GB RAM, 1080x2340): tested with the
  on-screen keyboard only (no physical keyboard). Onboarding completed in
  landscape; terminal input/backspace/Enter; `x5 snapshot status/take`,
  broken-theme reload self-heal, boot self-heal; fresh rootfs extraction +
  `apk add --no-cache git` (git 2.45.4, 22 MiB/27 packages); `x5 source
  status/fetch` cloned and `x5 source build` refused naming missing tools;
  0 crashes. First cold launch 2,177 ms; force-stop cold starts
  296/224/251 ms (median 251 ms); terminal prompt PSS 50,089 kB / RSS
  176,339 kB; snapshot store 3 snapshots/11 KB. Landscape with IME open
  leaves 3 terminal rows (`89x3` statically); portrait is `41x41` without
  IME and `41x25` with IME — usable, no crash.
- Battery: controlled `dumpsys batterystats` run on Redmi (USB power
  override off, foreground idle and background screen-off; result and
  method in `docs/test-matrix.md`). It is an Android modeled estimate, not
  a physical power-meter discharge test.

## Known open items

- Full real T1–T4 hardware matrix: only Redmi Note 8 Pro and TB330FU real
  devices tested; other low-end phones/tablets unavailable. Emulator
  coverage (x86_64) is reported separately.
- Full on-device Android SDK/Rust/JDK build: blocked on arm64 because
  official SDK build-tools (`aapt2`) and NDK prebuilts are Linux x86_64
  host binaries (`toolchains/llvm/prebuilt/linux-x86_64`); optional tool
  flow + host fallback documented in `docs/on-device-source.md`.
- Battery profiling is a controlled Android `batterystats` estimate only;
  no physical power-meter discharge test.
- GitHub release APK remains signed with the local debug key for sideloading.
- Pages URL activation requires repo Pages settings (enabled during release).
