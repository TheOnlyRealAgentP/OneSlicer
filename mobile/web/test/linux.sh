#!/usr/bin/env bash
# The normal engine for Linux with the same cases as the page, to compare print files (compare.py). usage: linux.sh ROOT OUT CASE...
# ROOT: a project folder with build/engine-linux and build/rust-linux (see linux/core.sh there)
set -euo pipefail
L=$(realpath "$1"); mkdir -p "$2"; O=$(realpath "$2"); shift 2; T=$(cd "$(dirname "$0")" && pwd); R=${SLICERS:?}; F=$O/cases.steps
{ cat "$T/cases/setup.txt"; for c; do cat "$T/cases/$c.txt"; done; } | sed -e '/^init /d' -e 's/^slice.start.*/slice/' -e "s#@IN@#$R/tmp/models#g; s#@OUT@#$O#g" > "$F"
SLICERS=$L ON=host "$L/app/linux/core.sh" --out "$O" --record "$O/record.json" "$F"
