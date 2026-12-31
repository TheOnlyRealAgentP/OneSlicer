#!/usr/bin/env bash
# The printers made of code (src/printers), built in the Debian system: build/standins-linux/release/standins. usage: standins.sh build
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S DIR=/w/work/orca/src/printers
export CARGO_HOME=/w/build/cargo CARGO_TARGET_DIR=/w/build/standins-linux CARGO_BUILD_JOBS=2 KEEP="CARGO_HOME CARGO_TARGET_DIR CARGO_BUILD_JOBS CARGO_NET_OFFLINE"
"$H/root.sh" net cargo fetch --locked; export CARGO_NET_OFFLINE=true
exec "$H/light.sh" 1.5 standins "$H/root.sh" run cargo build --release --locked --bin standins --features standins "${@:2}"
