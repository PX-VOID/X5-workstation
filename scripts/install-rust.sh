#!/usr/bin/env bash
# Install a project-local Rust toolchain with the Android arm64 targets.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DL_DIR="$ROOT/.toolchain/dl"
mkdir -p "$DL_DIR"

if [ ! -x "$ROOT/.toolchain/cargo/bin/rustc" ]; then
    (cd "$DL_DIR" && curl -fL --retry 3 -o rustup-init \
        https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init)
    chmod +x "$DL_DIR/rustup-init"
fi

export CARGO_HOME="$ROOT/.toolchain/cargo"
export RUSTUP_HOME="$ROOT/.toolchain/rustup"
if [ ! -x "$CARGO_HOME/bin/rustc" ]; then
    "$DL_DIR/rustup-init" -y --no-modify-path --profile minimal \
        --default-toolchain stable \
        --target aarch64-linux-android \
        --target aarch64-unknown-linux-musl
fi
"$CARGO_HOME/bin/rustc" --version
"$CARGO_HOME/bin/rustup" target list --installed
