#!/usr/bin/env bash
# Makes the fast preset files for the page with the engine it will run on. usage: caches.sh ENGINE_DIR OUT   (again after every change of presets or engine)
set -euo pipefail
W=$(cd "$(dirname "$0")/.." && pwd); S=${SLICERS:?}; T=$S/build/all; "${PY:-$S/env/py/bin/python}" "$W/make_page.py" "$T" --mt "$1" --trial --vendors all | tail -1
rm -rf "$2"; "$(ls -d "$S"/env/emsdk/node/*/bin/node | tail -1)" "$W/test/caches.mjs" "${CHROME:-$S/env/chrome/chrome-linux64/chrome}" "$T" "$2"; test -f "$2/stamp"
