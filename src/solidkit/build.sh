#!/usr/bin/env bash
# Builds the C library. usage: build.sh linux | arm64-v8a | x86_64 | wasm | smoke
# Android: static library for the NDK in ANDROID_NDK_HOME (or the newest in ~/Android/Sdk/ndk). Output: $CARGO_TARGET_DIR/<target>/release
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
android() {
  local ndk=${ANDROID_NDK_HOME:-$(ls -d "$HOME"/Android/Sdk/ndk/* | sort -V | tail -1)} t=$1
  local v; v=$(echo "$t" | tr 'a-z-' 'A-Z_')
  export "CARGO_TARGET_${v}_LINKER=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/${t}28-clang"
  # 16 KB pages, as Android 15 and Google Play ask for.
  export "CARGO_TARGET_${v}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384"
  cargo build --offline --release -p solidkit-ffi --target "$t"
}
case ${1:-linux} in
  linux) cargo build --offline --release -p solidkit-ffi ;;
  arm64-v8a) android aarch64-linux-android ;;
  x86_64) android x86_64-linux-android ;;
  wasm) cargo build --offline --release -p solidkit-ffi --target wasm32-unknown-unknown ;;
  smoke) cargo build --offline --release -p solidkit-ffi
    /usr/bin/g++ -std=c++17 -O1 -Wall -Wextra -Iffi/include ffi/smoke.cpp "$CARGO_TARGET_DIR/release/libsolidkit_c.a" -o "$CARGO_TARGET_DIR/smoke" -lpthread -ldl -lm
    "$CARGO_TARGET_DIR/smoke" ;;
esac
