#!/usr/bin/env bash
# Builds and runs files.cpp with the settings of the threaded engine, in Node.
set -euo pipefail
T=$(cd "$(dirname "$0")" && pwd); S=${SLICERS:?}; B=$S/build/files-test; mkdir -p "$B"; export PATH=$PATH:$HOME/tablet-ports/env/bin; source "$T/../env.sh" mt
em++ $FLAGS -std=c++20 "$T/files.cpp" -o "$B/files.mjs" -sWASMFS=1 -sFORCE_FILESYSTEM=1 -sALLOW_MEMORY_GROWTH=1 -sMALLOC=mimalloc -sPTHREAD_POOL_SIZE=10 -sPROXY_TO_PTHREAD=1 -sENVIRONMENT=node,worker -sEXPORT_ES6=1 -sMODULARIZE=1 2>&1 | grep -v "warning" || true
echo 'import f from "./files.mjs"; await f({ print: t => { console.log(t); process.exit(/, 0 wrong$/.test(t) ? 0 : 1); } });' > "$B/run.mjs"; timeout 60 "$(ls -d "$S"/env/emsdk/node/*/bin/node | tail -1)" "$B/run.mjs"
