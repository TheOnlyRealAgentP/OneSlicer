#!/usr/bin/env bash
# The Rust programs on top of the core (core/rust), built in the Debian 12 system. usage: rust.sh fetch | build | test | cargo ARGS...
# The programs are in build/rust-linux/release: core_cli, core_golden
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S DIR=/w/app/core/rust
HEAVY=${HEAVY:-$H/light.sh}   # small: at most 1.5 GB
export CARGO_HOME=/w/build/cargo CARGO_TARGET_DIR=/w/build/rust-linux CARGO_BUILD_JOBS=${JOBS:-3} KEEP="CARGO_HOME CARGO_TARGET_DIR CARGO_BUILD_JOBS CARGO_NET_OFFLINE"
case ${1:-} in
fetch) exec "$H/root.sh" net cargo fetch ;;
build) export CARGO_NET_OFFLINE=true; exec "$HEAVY" 1.5 rust-linux "$H/root.sh" run cargo build --release --locked "${@:2}" ;;
test) export CARGO_NET_OFFLINE=true; exec "$HEAVY" 1.5 rust-linux "$H/root.sh" run cargo test --release --locked "${@:2}" ;;
cargo) shift; export CARGO_NET_OFFLINE=true; exec "$HEAVY" 1.5 rust-linux "$H/root.sh" run cargo "$@" ;;
*) sed -n '2,3p' "$0"; exit 2 ;;
esac
