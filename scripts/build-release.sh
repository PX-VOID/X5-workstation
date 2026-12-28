#!/usr/bin/env bash
# Build the optimized, R8-minified arm64-v8a release APK.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/env.sh"

"$X5_ROOT/scripts/build-rust.sh"
cd "$X5_ROOT"
./gradlew --no-daemon clean assembleRelease
APK="$X5_ROOT/app/build/outputs/apk/release/app-release.apk"
ls -l "$APK"
if command -v unzip >/dev/null; then
    echo "--- native libs in release APK ---"
    unzip -l "$APK" | grep "lib/" || true
fi
