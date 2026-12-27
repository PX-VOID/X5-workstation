#!/usr/bin/env bash
# Build the arm64-v8a debug APK.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/env.sh"

"$X5_ROOT/scripts/build-rust.sh"
cd "$X5_ROOT"
# Clean build: incremental packaging can keep stale native-lib bytes in the
# APK after the Rust binaries change, making the APK larger than expected.
./gradlew --no-daemon clean assembleDebug
APK="$X5_ROOT/app/build/outputs/apk/debug/app-debug.apk"
ls -l "$APK"
if command -v unzip >/dev/null; then
    echo "--- native libs in APK ---"
    unzip -l "$APK" | grep "lib/" || true
fi
