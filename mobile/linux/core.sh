#!/usr/bin/env bash
# core_cli with the right library and resources, in the Debian 12 system without network (core/tools/core_cli.md).
# usage: core.sh [OPTIONS of core_cli] SCRIPT...     KIND=san: the build with sanitizers
#        ON=host core.sh ...    directly on this computer, with its graphics card      ON=plain: in the small system
# In the system the project folder is /w; paths into it are translated, others are not visible there.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S
case ${KIND:-release} in release) N=engine-linux; T=rust-linux ;; san) N=engine-linux-san; T=rust-linux-san ;; *) echo "unknown KIND"; exit 2 ;; esac
if [ "${ON:-}" = host ]; then
  export CORE_LIB=${CORE_LIB:-$S/build/$N/mobile-core/liborcacore.so} CORE_RESOURCES=${CORE_RESOURCES:-$S/build/resources-linux}
  exec "$S/build/$T/release/core_cli" "$@"
fi
export CORE_LIB=${CORE_LIB:-/w/build/$N/mobile-core/liborcacore.so} CORE_RESOURCES=${CORE_RESOURCES:-/w/build/resources-linux} CORE_GL=${CORE_GL:-software}
export CORE_LIB=${CORE_LIB/#$S\//\/w/} CORE_RESOURCES=${CORE_RESOURCES/#$S\//\/w/}
export ASAN_OPTIONS=${ASAN_OPTIONS:-detect_leaks=0:abort_on_error=0:exitcode=99} UBSAN_OPTIONS=${UBSAN_OPTIONS:-print_stacktrace=1}
export KEEP="CORE_LIB CORE_RESOURCES CORE_GL ASAN_OPTIONS UBSAN_OPTIONS ${KEEP:-}"
here=$(pwd -P); case $here/ in "$S"/*) DIR=/w${here#"$S"} ;; *) DIR=/w ;; esac; export DIR
a=(); for x; do a+=("${x//"$S"\//\/w/}"); done
exec "$H/root.sh" "$([ "${ON:-}" = plain ] && echo plain || echo run)" "/w/build/$T/release/core_cli" "${a[@]}"
