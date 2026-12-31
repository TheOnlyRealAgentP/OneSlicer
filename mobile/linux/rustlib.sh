#!/usr/bin/env bash
# The small Rust libraries of the screens (deskkit, lookkit), built in the Debian 12 system. usage: rustlib.sh deskkit|lookkit fetch | build | test | example
# The library is in build/<name>-linux/release
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S DIR=/w/app/$1
export CARGO_HOME=/w/build/cargo CARGO_TARGET_DIR=/w/build/$1-linux CARGO_BUILD_JOBS=${JOBS:-3} KEEP="CARGO_HOME CARGO_TARGET_DIR CARGO_BUILD_JOBS CARGO_NET_OFFLINE"
only=(); [ "$1" = lookkit ] && only=(--no-default-features)   # without the pretend 3D view
case ${2:-} in
fetch) exec "$H/root.sh" net cargo fetch --locked ;;
build) export CARGO_NET_OFFLINE=true; exec "$H/light.sh" 1.5 "$1-linux" "$H/root.sh" run cargo build --release --lib --locked "${only[@]}" "${@:3}" ;;
example) export CARGO_NET_OFFLINE=true; exec "$H/light.sh" 1.5 "$1-linux" "$H/root.sh" run cargo build --release --examples --locked ;;
test) export CARGO_NET_OFFLINE=true; exec "$H/light.sh" 1.5 "$1-linux" "$H/root.sh" run cargo test --release --lib --locked "${only[@]}" "${@:3}" ;;
*) sed -n '2,3p' "$0"; exit 2 ;;
esac
