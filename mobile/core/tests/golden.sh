#!/usr/bin/env bash
# Print files, layers, pictures and projects before and after a change, for the whole collection of test scripts.
# usage: golden.sh make DIR [OPTIONS]      keeps the results of the build that is there now
#        golden.sh compare DIR [OPTIONS]   runs everything again and reports every difference except the time of day
#        golden.sh diff OLD NEW            only compares two folders
# OPTIONS: --only TEXT  --jobs N  --limit SECONDS. DIR lies in the project folder. KIND=san: the build with sanitizers.
# Runs every script in core/tests/scripts and opens every file of the collection (models.py): good, odd, hostile, orca.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); L=$H/../../linux; S=${SLICERS:-$(cd "$H/../../.." && pwd)}; export SLICERS=$S
HEAVY=${HEAVY:-$HOME/tablet-ports/slicers/port/scripts/heavy.sh}; MEM=${MEM:-6}
case ${KIND:-release} in release) N=engine-linux; T=rust-linux ;; san) N=engine-linux-san; T=rust-linux-san ;; *) echo "unknown KIND"; exit 2 ;; esac
[ $# -ge 2 ] || { sed -n '2,7p' "$0"; exit 2; }
[ -e "$S/build/models/drawings/hole.svg" ] || python3 -I "$H/models.py" "$S/build/models" --orca "$S/work/orca"
export CORE_LIB=${CORE_LIB:-/w/build/$N/mobile-core/liborcacore.so} CORE_RESOURCES=${CORE_RESOURCES:-/w/build/resources-linux}   # another copy of the core can be named CORE_GL=software
export ASAN_OPTIONS=${ASAN_OPTIONS:-detect_leaks=0:exitcode=99} UBSAN_OPTIONS=${UBSAN_OPTIONS:-print_stacktrace=1}
export KEEP="CORE_LIB CORE_RESOURCES CORE_GL ASAN_OPTIONS UBSAN_OPTIONS"
what=$1; shift; n=1; [ "$what" != diff ] || n=2
a=(); while [ $n -gt 0 ] && [ $# -gt 0 ]; do x=$(readlink -m "$1"); case $x in "$S"/*) a+=("/w/${x#"$S"/}") ;; *) echo "$1 has to lie in $S"; exit 2 ;; esac; shift; n=$((n-1)); done
a+=("$@")
M=/w/build/models; o=(--scripts /w/app/core/tests/scripts --models "$M")
if [ "$what" != diff ]; then
  # a data folder with all printers of the tests, made with the build that is tested
  [ "$CORE_LIB" = "/w/build/$N/mobile-core/liborcacore.so" ] || N=$(basename "$(dirname "$CORE_LIB")")
  st=$S/build/golden-start-$N; if [ ! -e "$st/ready" ] || [ "$S/${CORE_LIB#/w/}" -nt "$st/ready" ]; then
    rm -rf "$st"; "$HEAVY" "$MEM" golden-start "$L/root.sh" run "/w/build/$T/release/core_cli" -q --data "/w/build/golden-start-$N" /w/app/core/tests/start.steps; touch "$st/ready"; fi
  o+=(--start "/w/build/golden-start-$N" --try "$M/good" --try "$M/odd" --try "$M/hostile" --try "$M/orca")
fi
exec "$HEAVY" "$MEM" golden "$L/root.sh" run "/w/build/$T/release/core_golden" "$what" "${a[@]}" "${o[@]}"
