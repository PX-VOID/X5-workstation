#!/usr/bin/env bash
# Build the Rust shell and core commands for Android arm64 and put them in
# jniLibs. The files are named lib*.so so that Android extracts them and the
# app can execute them from nativeLibraryDir.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/env.sh"

TOOLCHAIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TOOLCHAIN/bin/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$TOOLCHAIN/bin/aarch64-linux-android26-clang"
export AR_aarch64_linux_android="$TOOLCHAIN/bin/llvm-ar"

cd "$X5_ROOT/rust"
cargo build --release --target aarch64-linux-android --bin x5sh --bin x5core --bin x5-tui-test --bin x5fm

mkdir -p "$X5_ROOT/app/src/main/jniLibs/arm64-v8a"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5sh" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5sh.so"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5core" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5core.so"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5-tui-test" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5tuitest.so"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5fm" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5fm.so"
rm -f "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5proto.so"

for f in libx5sh.so libx5core.so libx5tuitest.so libx5fm.so; do
    "$TOOLCHAIN/bin/llvm-readelf" -h "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/$f" \
        | grep -E "Machine|Type"
    ls -l "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/$f"
done
