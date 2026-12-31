# On-device source edit, build and install

X5 stays tiny on purpose (~5.2 MB APK). A full Android build toolchain
(JDK 17 + Android SDK platform/build-tools + Rust + NDK) is hundreds of MB,
so it is **not bundled** in the APK or Alpine runtime.

What works on the device:

```sh
x5 source status      # source path + git/java/gradle/rust/sdk checks
x5 source fetch       # git clone (or git pull) the X5 repo with Alpine git
x5 source edit        # open a terminal in ~/x5-src (edit with nano/vim)
x5 source log         # background fetch/build output
x5 source build       # runs scripts/on-device-build.sh when tools exist
x5 source install     # copies the built APK to Downloads for installing
```

The source is cloned to `~/x5-src` (app files `files/x5-src`) using the
normal X5 Alpine `git`. Fetching and editing source work without any extra
tools; the source directory is the same repo as the host project.

## Building on the device (optional)

`x5 source build` checks for these tools and refuses with a clear message if
any are missing:

- `git`
- JDK 17 (`java` / `javac`)
- Rust (`rustc` + `cargo`)
- Gradle (or the repo `gradlew` plus `gradle`)
- Android SDK platform 35 + build-tools (`aapt2`) at `ANDROID_HOME`
- Android NDK under `ANDROID_HOME/ndk` (or `ANDROID_NDK_HOME`)

**Important arm64 limitation:** the official Android SDK build-tools and
NDK ship Linux **x86_64** host binaries (`aapt2`, `adb`, and the NDK
`toolchains/llvm/prebuilt/linux-x86_64` directory). They cannot run
natively on an arm64 Android phone/tablet. A full on-device build therefore
needs arm64-native replacements (or translation); the common, verified
path is still building on a host PC. `x5 source fetch`/`edit`/`status` and
the clear missing-tool refusal are verified on device; a complete on-device
SDK/Rust/JDK build is not supported or verified on this release.

Inside X5's Alpine runtime, some tools are available from Alpine packages:

```sh
apk add git openjdk17 gradle rust cargo
```

The Android SDK/NDK must be placed in shared storage or app files and
`ANDROID_HOME`/`ANDROID_NDK_HOME` set before running the build. For example,
copy an SDK to `/sdcard/Android/Sdk` (the status check looks there too).
Then:

```sh
export ANDROID_HOME=/sdcard/Android/Sdk
x5 source fetch
x5 source build
x5 source log
x5 source install
```

`x5 source install` copies the built
`app/build/outputs/apk/release/app-release.apk` to
`Download/X5-dev-<timestamp>.apk`. Open Files/Downloads and tap the APK to
install it (Android requires the user to confirm the install; X5 does not
request package-install permission).

## Limits and fallback

- Full on-device build is **not required** for using X5 and is not
  supported/verified on the release devices (Lenovo TB330FU and Redmi Note
  8 Pro). The official Android SDK/NDK tools are x86_64 host binaries and
  will not run natively on arm64 hardware. Fetch, edit, status and the
  missing-tool refusal were verified on device (`x5 source status`, `x5
  source fetch`, `x5 source build`); `scripts/on-device-build.sh --check`
  passes on the host toolchain.
- Low-RAM/low-storage devices may not fit a full SDK/NDK; use a host PC or
  keep building via the normal host flow:

```sh
source scripts/env.sh
scripts/build-release.sh
scripts/verify-release.sh --tests
```

- `scripts/on-device-build.sh --check` prints exactly what is missing and
  exits non-zero when the toolchain is incomplete. The script calls the same
  `scripts/build-rust.sh` and Gradle release task as the host build, so the
  produced APK is the same arm64 release APK.
