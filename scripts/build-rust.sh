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
cargo build --release --target aarch64-linux-android --bin x5sh --bin x5core --bin x5fm --bin x5linux --bin x5backup --bin x5agent

mkdir -p "$X5_ROOT/app/src/main/jniLibs/arm64-v8a"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5sh" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5sh.so"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5core" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5core.so"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5fm" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5fm.so"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5linux" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5linux.so"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5backup" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5backup.so"
cp "$X5_ROOT/rust/target/aarch64-linux-android/release/x5agent" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5agent.so"
cp "$X5_ROOT/vendor/proot-arm64" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5proot.so"
cp "$X5_ROOT/vendor/proot-loader-arm64" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5proot-loader.so"
cp "$X5_ROOT/vendor/libtalloc.so" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libtalloc.so"
cp "$X5_ROOT/vendor/libandroid-shmem.so" \
   "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libandroid-shmem.so"
rm -f "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5proto.so" \
      "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/libx5tuitest.so"

for f in libx5sh.so libx5core.so libx5fm.so libx5linux.so libx5backup.so libx5agent.so libx5proot.so libx5proot-loader.so libtalloc.so libandroid-shmem.so; do
    "$TOOLCHAIN/bin/llvm-readelf" -h "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/$f" \
        | grep -E "Machine|Type"
    ls -l "$X5_ROOT/app/src/main/jniLibs/arm64-v8a/$f"
done
