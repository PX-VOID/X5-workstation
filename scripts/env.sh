#!/usr/bin/env bash
# Source this file: . scripts/env.sh
#
# Toolchain layout on this machine:
#   .toolchain/cargo, .toolchain/rustup  -> Rust toolchain (in project)
#   /var/tmp/x5-android-sdk                  -> Android SDK + NDK
#
# The project path contains a space ("X5 workstation"). Android SDK tools
# (sdkmanager, aapt2, ndk) break on spaces in ANDROID_HOME, so the Android SDK
# lives under a space-free path. scripts/install-sdk.sh installs it there.

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

export X5_ROOT="$ROOT"
export X5_ANDROID_SDK="${X5_ANDROID_SDK:-${ANDROID_HOME:-/var/tmp/x5-android-sdk}}"
export ANDROID_HOME="$X5_ANDROID_SDK"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.2.12479018}"
export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"
export JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/openjdk17}"
export CARGO_HOME="${CARGO_HOME:-$ROOT/.toolchain/cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$ROOT/.toolchain/rustup}"
export PATH="$CARGO_HOME/bin:$JAVA_HOME/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
