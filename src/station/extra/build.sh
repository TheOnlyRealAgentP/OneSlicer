#!/usr/bin/env bash
# print-station for Linux, x86_64 and arm64 (meant for a Raspberry Pi with a 64-bit system), for glibc 2.31 and newer.
# The arm64 program has NOT BEEN RUN YET on any machine; say so wherever it is offered.
# usage: build.sh "PAGE [PAGE...]" OUT      where the slicer's web page stands, the main address first; no other page may use it.
#        In one word, with spaces. Needs cargo-zigbuild.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd); export PRINT_STATION_PAGES=$1; OUT=$2; mkdir -p "$OUT"; cd "$H"
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_STRIP=symbols CARGO_PROFILE_RELEASE_PANIC=unwind RUSTFLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$H=station"
T=${CARGO_TARGET_DIR:-$H/target}
for a in x86_64 aarch64; do
  cargo zigbuild --locked --release --features program --bin print-station --target $a-unknown-linux-gnu.2.31
  cp "$T/$a-unknown-linux-gnu/release/print-station" "$OUT/print-station-$a"
  ! grep -aq "$(basename "$HOME")" "$OUT/print-station-$a" || { echo "a private path is left in $a"; exit 1; }
done
cp extra/print-station.service "$OUT/"; ls -l "$OUT"
