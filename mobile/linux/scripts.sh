#!/usr/bin/env bash
# Runs test scripts one after the other and shows only what failed. usage: scripts.sh NAME...   (none: all)   KEEP_GOING=1
set -uo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; T=$H/../core/tests/scripts; O=$S/tmp/scripts; mkdir -p "$O"
# every script starts from a copy of a data folder with all printers of the tests, as golden.sh does; one that says
# "# starts without any printer" starts with nothing, like a first start
B=$S/build/engine-linux/mobile-core/liborcacore.so; D=$S/build/golden-start-engine-linux
if [ ! -e "$D/ready" ] || [ "$B" -nt "$D/ready" ]; then rm -rf "$D"; "$H/light.sh" 1.5 start "$H/core.sh" -q --data /w/build/golden-start-engine-linux "$T/../start.steps" && touch "$D/ready"; fi
[ $# -gt 0 ] || set -- $(cd "$T" && ls ./*.steps | sed 's|./||; s|.steps$||'); bad=0
for s; do rm -rf "$O/$s"; mkdir -p "$O/$s"; grep -q "^# starts without any printer" "$T/$s.steps" || cp -a --reflink=auto "$D" "$O/$s/data"
  if "$H/light.sh" ${MEM:-1.5} script "$H/core.sh" ${KEEP_GOING:+--keep-going} --data "/w/tmp/scripts/$s/data" --out "/w/tmp/scripts/$s" --set models=/w/build/models "$T/$s.steps" > "$O/$s/log" 2>&1; then echo "ok      $s: $(tail -1 "$O/$s/log")"
  else bad=$((bad+1)); echo "FAILED  $s: $(grep -A3 '^FAILED' "$O/$s/log" | cut -c1-300)"; [ -s "$O/$s/log" ] && ! grep -q '^FAILED' "$O/$s/log" && tail -3 "$O/$s/log"; fi; rm -rf "$O/$s/data"; done
echo "$bad of $# failed"
