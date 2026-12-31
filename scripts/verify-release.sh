#!/usr/bin/env bash
# Repeatable release checks for X5.
#
# Usage:
#   scripts/verify-release.sh [path/to/app-release.apk] [--tests] [--device]
#
# Checks:
#   - APK exists, size is under budget, SHA-256 is printed
#   - package/version/minSdk and arm64-v8a only (aapt2)
#   - required assets and native libs are present; test/dev libs and harness
#     binaries are absent
#   - optional --tests: host Rust unit tests (cargo test --workspace)
#   - optional --device: install, launch and smoke-check on a connected device
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/env.sh"

APK=""
RUN_TESTS=0
RUN_DEVICE=0
for arg in "$@"; do
    case "$arg" in
        --tests) RUN_TESTS=1 ;;
        --device) RUN_DEVICE=1 ;;
        -h|--help) sed -n '2,14p' "$0"; exit 0 ;;
        *) APK="$arg" ;;
    esac
done
APK="${APK:-$X5_ROOT/app/build/outputs/apk/release/app-release.apk}"
MAX_APK_BYTES="${X5_MAX_APK_BYTES:-6000000}"

fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

[ -f "$APK" ] || fail "APK not found: $APK"

SIZE=$(stat -c %s "$APK")
SHA=$(sha256sum "$APK" | awk '{print $1}')
echo "APK: $APK"
echo "Size: $SIZE bytes"
echo "SHA-256: $SHA"
[ "$SIZE" -le "$MAX_APK_BYTES" ] || fail "APK size $SIZE exceeds budget $MAX_APK_BYTES"
ok "APK size under budget ($MAX_APK_BYTES bytes)"

LIST=$(unzip -Z1 "$APK")
have() { grep -qxF "$1" <<<"$LIST"; }

for req in \
    AndroidManifest.xml classes.dex resources.arsc \
    assets/alpine-minirootfs-arm64.tgz \
    lib/arm64-v8a/libx5sh.so \
    lib/arm64-v8a/libx5core.so \
    lib/arm64-v8a/libx5fm.so \
    lib/arm64-v8a/libx5linux.so \
    lib/arm64-v8a/libx5backup.so \
    lib/arm64-v8a/libx5agent.so \
    lib/arm64-v8a/libx5proot.so \
    lib/arm64-v8a/libx5proot-loader.so \
    lib/arm64-v8a/libtalloc.so \
    lib/arm64-v8a/libandroid-shmem.so
do
    have "$req" || fail "missing APK entry: $req"
done
ok "required entries present"

for bad in libx5tuitest.so libx5proto.so; do
    if grep -q "$bad" <<<"$LIST"; then fail "test/dev library packaged: $bad"; fi
done
if grep -E '(^|/)(node|npm|npx|opencode|freebuff|claude)(/|\b)' <<<"$LIST" | grep -v '^assets/alpine-minirootfs' | grep -q .; then
    fail "harness/runtime binary packaged in APK"
fi
if grep -E '^lib/' <<<"$LIST" | grep -v '^lib/arm64-v8a/' | grep -q .; then
    fail "non-arm64 native library packaged"
fi
ok "no test libs, harness binaries or non-arm64 libs"

if AAPT2=$(ls "$ANDROID_HOME"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1) && [ -n "$AAPT2" ]; then
    # Capture full output first: piping aapt2 to `head` under pipefail can
    # return 141 (SIGPIPE) depending on output size.
    BADGING=$("$AAPT2" dump badging "$APK")
    BADGING=$(sed -n '1,5p' <<<"$BADGING")
    echo "$BADGING"
    PKG=$(sed -n "s/^package: name='\([^']*\)'.*/\1/p" <<<"$BADGING")
    VCODE=$(sed -n "s/.*versionCode='\([^']*\)'.*/\1/p" <<<"$BADGING")
    VNAME=$(sed -n "s/.*versionName='\([^']*\)'.*/\1/p" <<<"$BADGING")
    MINSDK=$(sed -n "s/^minSdkVersion:'\([^']*\)'.*/\1/p" <<<"$BADGING")
    [ "$PKG" = "dev.x5.app" ] || fail "unexpected package: $PKG"
    [ "$MINSDK" = "26" ] || fail "unexpected minSdk: $MINSDK"
    ok "package=$PKG versionCode=$VCODE versionName=$VNAME minSdk=$MINSDK"
fi

echo "--- dex / native libs (raw bytes) ---"
unzip -l "$APK" | awk '/classes.*\.dex$|lib\/arm64-v8a\// {printf "%10d  %s\n", $1, $4}'

if [ "$RUN_TESTS" = 1 ]; then
    echo "--- host Rust tests ---"
    TARGET_DIR="${TMPDIR:-/tmp}/x5-host-test"
    (cd "$X5_ROOT/rust" && CARGO_TARGET_DIR="$TARGET_DIR" cargo test --workspace --quiet)
    ok "cargo test --workspace passed"
    echo "--- host layer integration tests ---"
    "$X5_ROOT/scripts/test-layer.sh"
    ok "layer host tests passed"
    echo "--- host snapshot integration tests ---"
    "$X5_ROOT/scripts/test-snapshots.sh"
    ok "snapshot host tests passed"
fi

if [ "$RUN_DEVICE" = 1 ]; then
    echo "--- device smoke ---"
    adb get-state >/dev/null 2>&1 || fail "no adb device connected"
    adb install -r "$APK" >/dev/null
    adb shell am force-stop dev.x5.app
    adb shell am start -W -n dev.x5.app/.MainActivity | grep -E "TotalTime|WaitTime" || true
    sleep 2
    PID=$(adb shell pidof dev.x5.app | tr -d '\r')
    [ -n "$PID" ] || fail "app process is not running after launch"
    ok "app launched (pid $PID)"
    adb shell dumpsys meminfo dev.x5.app | grep -E "TOTAL PSS|TOTAL RSS"
    if adb logcat -d -t 300 | grep -E "FATAL EXCEPTION|AndroidRuntime.*dev\.x5\.app" | grep -q .; then
        fail "crash found in recent logcat"
    fi
    ok "no crash in recent logcat"
fi

echo "PASS"
