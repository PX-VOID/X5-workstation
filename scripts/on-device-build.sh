#!/usr/bin/env bash
# Optional on-device release build for X5.
#
# The APK does not bundle a JDK, Android SDK/NDK or Rust toolchain (that would
# add hundreds of MB). Official SDK/NDK tools are Linux x86_64 binaries and do
# not run natively on arm64 Android devices; an on-device full build needs
# arm64-native replacements. If supplied (with ANDROID_HOME/ANDROID_NDK_HOME/
# JAVA_HOME set), this script builds the same arm64 release APK as the host
# flow. The verified path is building on a host PC.
#
# Usage:
#   sh scripts/on-device-build.sh --check   # only print tool availability
#   sh scripts/on-device-build.sh           # build + report APK path
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-${X5_ANDROID_SDK:-}}}"
NDK="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$NDK" ] && [ -n "$SDK" ] && [ -d "$SDK/ndk" ]; then
    NDK="$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -1 || true)"
fi
JAVA="${JAVA_HOME:-}"
missing=()

have_cmd() { command -v "$1" >/dev/null 2>&1; }
have_cmd java || have_cmd javac || missing+=("java/javac (JDK 17)")
have_cmd cargo || missing+=("cargo/rustc")
have_cmd rustc || missing+=("rustc")
[ -n "$SDK" ] && [ -d "$SDK" ] || missing+=("Android SDK (ANDROID_HOME)")
[ -n "$NDK" ] && [ -d "$NDK" ] || missing+=("Android NDK (ANDROID_NDK_HOME)")
if [ -n "$SDK" ] && [ -d "$SDK" ]; then
    ls "$SDK"/build-tools/*/aapt2 >/dev/null 2>&1 || missing+=("Android build-tools (aapt2)")
    ls "$SDK"/platforms/android-*/android.jar >/dev/null 2>&1 || missing+=("Android platform 35")
fi

echo "X5 on-device build check"
echo "  repo:  $ROOT"
echo "  java:  ${JAVA:-$(command -v java 2>/dev/null || echo missing)}"
echo "  rust:  $(command -v rustc 2>/dev/null || echo missing)"
echo "  sdk:   ${SDK:-missing}"
echo "  ndk:   ${NDK:-missing}"

if [ "${1:-}" = "--check" ]; then
    if [ "${#missing[@]}" -gt 0 ]; then
        echo "missing: ${missing[*]}"
        echo "See docs/on-device-source.md. Build on a host PC if tools are not installed."
        exit 3
    fi
    echo "ok: all checks passed"
    exit 0
fi
if [ "${#missing[@]}" -gt 0 ]; then
    echo "missing: ${missing[*]}" >&2
    echo "Install the optional toolchain or build on a host PC; see docs/on-device-source.md" >&2
    exit 3
fi

export X5_ANDROID_SDK="${X5_ANDROID_SDK:-$SDK}"
export ANDROID_HOME="$SDK"
export ANDROID_SDK_ROOT="$SDK"
export ANDROID_NDK_HOME="$NDK"
export ANDROID_NDK_ROOT="$NDK"
if [ -n "$JAVA" ]; then export JAVA_HOME="$JAVA"; fi
# Reuse the normal release scripts with the installed toolchain.
"$ROOT/scripts/build-rust.sh"
./gradlew --no-daemon assembleRelease
APK="$ROOT/app/build/outputs/apk/release/app-release.apk"
ls -l "$APK"
echo "ok: $APK"
