#!/usr/bin/env bash
# Two threads ask the slicer for the same new plate at the same moment, 100,000 times: both have to get the same entry.
# (Before 30 Dec both made one, and the slicing thread went on with the one that was thrown away: a crash at the first slicing.)
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S; mkdir -p "$S/tmp/races"
L=build/engine-linux/mobile-core/liborcacore.so; at() { nm "$S/$L" | awk -v n="$1" '$3==n{print $1; exit}'; }
cp "$H/../core/tests/races/slices.cpp" "$S/tmp/races/"
"$H/light.sh" 1 races "$H/root.sh" run g++ -O2 -std=c++17 -pthread -o /w/tmp/races/slices /w/tmp/races/slices.cpp -ldl
"$H/light.sh" 1 races "$H/root.sh" run /w/tmp/races/slices "/w/$L" "$(at _ZN4orca6Slicer3getEv)" "$(at _ZN4orca6Slicer5sliceEi)" "$(at core_view_open)" "${1:-100000}"
