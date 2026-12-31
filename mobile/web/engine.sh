#!/usr/bin/env bash
# The engine for a web page. usage: engine.sh mt|st|mt64|host configure [cmake options] | build [targets]     (libraries first: deps.sh)
#   and the program for STEP files:   engine.sh step     (first: deps.sh st occt)
set -euo pipefail
[ "${1:-}" != step ] || set -- st step
H=$HOME/tablet-ports/slicers; S=${SLICERS:-$H}; V=$1; C=$2; shift 2; W=$(cd "$(dirname "$0")" && pwd); B=$S/build/web-engine-${NAME:-$V}
export PATH=/usr/bin:/bin:$HOME/tablet-ports/env/bin; unset CONDA_PREFIX; source "$W/where.sh"; source "$W/env.sh" "$V"; [ "$V" = host ] || source "$W/rust_env.sh"
L=(); [ "$V" = host ] && L=(-DCMAKE_C_COMPILER_LAUNCHER=ccache -DCMAKE_CXX_COMPILER_LAUNCHER=ccache)
# what is wrong in this version of Emscripten; its libraries are made again after that
for p in "$W"/patches/emscripten-*.patch; do [ "$V" != host ] || break
  (cd "$S/env/emsdk/upstream/emscripten" && { patch -p1 -R -s -f --dry-run < "$p" > /dev/null 2>&1 || { patch -p1 -s < "$p" && rm -rf "$S"/build/em-cache-*/sysroot/lib/wasm*-emscripten/*/libwasmfs* "$S"/build/em-cache-*/sysroot/lib/wasm*-emscripten/libwasmfs*; }; })
done
case $C in
step) B=$S/build/web-step; [ -f "$B/build.ninja" ] || $EMCMAKE cmake -S "$W/step" -B "$B" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_CXX_FLAGS="$FLAGS" -DDEPS="$S/build/web-deps-st/usr"; exec ninja -C "$B" step ;;
configure) $EMCMAKE cmake -S "$W" -B "$B" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_FLAGS="$FLAGS" -DCMAKE_CXX_FLAGS="$FLAGS" -DDEPS="$S/build/web-deps-$V/usr" -DORCA="$ORCA" "${L[@]}" "$@" ;;
build) HV=("$H/port/scripts/heavy.sh" "${MEM:-4}" "web-engine-$V"); [ -x "${HV[0]}" ] || HV=(env)   # ours: waits until there is memory for it
  exec "${HV[@]}" "$(command -v ninja)" -C "$B" -j"${JOBS:-4}" -k 0 "${@:-engine}" ;;
*) echo "usage: $0 mt|st|mt64|host configure | build"; exit 2 ;;
esac
