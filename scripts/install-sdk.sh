#!/usr/bin/env bash
# Install the Android SDK + NDK stack under a space-free path.
# Usage: scripts/install-sdk.sh [SDK_DIR]
set -euo pipefail

SDK_DIR="${1:-/var/tmp/x5-android-sdk}"
DL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/.toolchain/dl"
mkdir -p "$SDK_DIR/cmdline-tools" "$DL_DIR"

if [ ! -d "$SDK_DIR/cmdline-tools/latest" ]; then
    (cd "$DL_DIR" && curl -fL --retry 3 -o cmdline-tools.zip \
        https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip)
    unzip -q -o "$DL_DIR/cmdline-tools.zip" -d "$SDK_DIR/cmdline-tools"
    rm -rf "$SDK_DIR/cmdline-tools/latest"
    mv "$SDK_DIR/cmdline-tools/cmdline-tools" "$SDK_DIR/cmdline-tools/latest"
fi

export ANDROID_HOME="$SDK_DIR"
export JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/openjdk17}"
SDKM="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"

yes | "$SDKM" --licenses >/dev/null 2>&1 || true
"$SDKM" --install "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018"
echo "Android SDK ready at $ANDROID_HOME"
