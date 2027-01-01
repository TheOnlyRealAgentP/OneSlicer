#!/usr/bin/env bash
# Builds the page's own part (Rust) and puts everything together. usage: page.sh OUT [options of make_page.py]     (engines first: engine.sh)
set -euo pipefail
W=$(cd "$(dirname "$0")" && pwd); S=${SLICERS:?set it to the project folder}; O=$1; shift; source "$W/rust_env.sh"; B=${KIT:-$S/build/pagekit}   # each working tree needs one of its own
# no paths of the machine it is built on inside the page, also none of Rust's own library
(cd "$W/pagekit" && RUSTFLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$S=." cargo build -q --release --locked --target wasm32-unknown-unknown --target-dir "$B")
"$S/env/rust/tools/bin/wasm-bindgen" --target web --no-typescript --out-name page --out-dir "$B/kit" "$B/wasm32-unknown-unknown/release/oneslicer_page.wasm"
"$S/env/emsdk/upstream/bin/wasm-opt" -Os --enable-bulk-memory --enable-sign-ext --enable-mutable-globals --enable-nontrapping-float-to-int --enable-reference-types --enable-multivalue --strip-debug --strip-producers "$B/kit/page_bg.wasm" -o "$B/kit/page_bg.wasm"
# the program that unpacks the large files in the browser (unpack/)
(cd "$W/unpack" && RUSTFLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$S=." cargo build -q --release --locked --target wasm32-unknown-unknown --target-dir "$B-unpack")
"$S/env/emsdk/upstream/bin/wasm-opt" -O3 --enable-bulk-memory --enable-sign-ext --enable-mutable-globals --enable-nontrapping-float-to-int --strip-debug --strip-producers "$B-unpack/wasm32-unknown-unknown/release/oneslicer_unpack.wasm" -o "$B/kit/unpack.wasm"
"${PY:-$S/env/py/bin/python}" "$W/make_page.py" "$O" --kit "$B/kit" --unpack "$B/kit/unpack.wasm" --packed "$B/packed" "$@"
