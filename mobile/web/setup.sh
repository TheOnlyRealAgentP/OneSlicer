#!/usr/bin/env bash
# Gets the tools the web build needs into $SLICERS/env, nothing goes into the system. usage: SLICERS=folder setup.sh [tests]
# Needed from the system: bash, git, curl, tar, unzip, patch, make, gcc, python 3 with venv, cmake, ninja, ccache, rustup.
# "tests" also gets Chrome for Testing (155 MB), if there is none to name in CHROME: the fast preset files are made by the engine in a browser.
set -euo pipefail
W=$(cd "$(dirname "$0")" && pwd); E=${SLICERS:?set it to a folder for tools and results}/env; mkdir -p "$E"
em=7.0.5 bindgen=0.2.131
[ -d "$E/emsdk" ] || git clone -q --depth 1 --branch "$em" https://github.com/emscripten-core/emsdk.git "$E/emsdk"
[ -f "$E/emsdk/.emscripten" ] || { "$E/emsdk/emsdk" install "$em"; "$E/emsdk/emsdk" activate "$em"; }
[ -x "$E/py/bin/python" ] || { python3 -m venv "$E/py"; "$E/py/bin/pip" install -q brotli==1.2.1 fonttools==4.69.1; }
GET_RUST=1 source "$W/rust_env.sh"
[ -x "$E/rust/tools/bin/wasm-bindgen" ] || cargo install -q --locked --root "$E/rust/tools" "wasm-bindgen-cli@$bindgen"
# the engine's Rust parts are built without a network: their crates, as the lock file names them
source "$W/where.sh"; (cd "$ORCA/src/oneslicer-rs" && cargo fetch -q --locked)
if [ "${1:-}" = tests ]; then
  N=$(dirname "$(ls -d "$E"/emsdk/node/*/bin/node | tail -1)")
  [ -d "$E/node/node_modules" ] || { mkdir -p "$E/node"; cp "$W"/test/package*.json "$E/node/"; PATH=$N:$PATH npm ci --silent --prefix "$E/node"; }
  [ -e "$W/test/node_modules" ] || ln -s "$E/node/node_modules" "$W/test/node_modules"
  [ -n "${CHROME:-}" ] || [ -x "$E/chrome/chrome-linux64/chrome" ] || { mkdir -p "$E/chrome"; curl -sSL --fail -o "$E/chrome/chrome.zip" https://storage.googleapis.com/chrome-for-testing-public/159.0.8154.112/linux64/chrome-linux64.zip; (cd "$E/chrome" && unzip -q chrome.zip && rm chrome.zip); }
fi
echo "tools are in $E"
