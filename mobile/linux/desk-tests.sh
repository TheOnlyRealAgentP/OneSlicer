#!/usr/bin/env bash
# Plays the scripts of app/desk/src/test/scripts in the program for Linux (try-desk.sh) and tells which of them failed.
# usage: desk-tests.sh [NAME...]   (none: all)   LANES=3: so many at once, each in a folder of its own (tmp/desk-1 ...)   every script begins with a Creality K1C that is set up and an empty plate
set -uo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S
D=$H/../app/desk/src/test/scripts; T=$S/tmp/desk${LANE:+-$LANE}; O=$S/tmp/desk-tests; mkdir -p "$O" "$T"; J=$H/../app/desk/build/program
cp "$H"/../core/tests/files/{bracket.stl,hanger.stl,tall_bar.stl,lamp_two_parts.3mf,painted_tee.3mf,gasket.svg,slot_no_unit.dxf,garage_a1.orca_printer,cura_cube.gcode,cura_cold.gcode} "$T/"; [ -e "$T/vase.stl" ] || python3 "$H/../core/tests/vase.py" "$T/vase.stl" >/dev/null
[ -n "${LANE:-}" ] || [ -e "$T/waves.stl" ] || python3 "$H/../core/tests/waves.py" "$T/waves.stl"
# Benchy as people download it, from the model that OrcaSlicer brings along (11 MB, so it is not kept here)
[ -z "${LANE:-}" ] || cp -a --reflink=auto "$S"/tmp/desk/{benchy,waves}.stl "$T/"   # made once, in the shared folder, before the lanes begin
[ -e "$T/benchy.stl" ] || { mkdir -p "$T/benchy-data"; printf '%s\n' 'printer {"name": "Creality K1C 0.4 nozzle"}' 'project.load {"paths": ["/w/build/resources-linux/handy_models/3DBenchy.drc"]}' 'export.stl {"path": "/w/tmp/desk/benchy.stl", "obj": 0}' > "$T/benchy.steps"
  "$H/light.sh" 1.5 benchy "$H/core.sh" -q --data /w/tmp/desk/benchy-data /w/tmp/desk/benchy.steps > "$T/benchy.log" 2>&1; }
# "# window 1056x1690" in a script: another size than that of a small laptop
# "# printer creality-k1c": one made of code is beside it (standins.sh build), at 127.0.0.1#ws=47000,http=47001,https=47001,mjpeg=47002
play() { local w; w=$(sed -n 's/^# window \([0-9x]*\).*/\1/p' "$1" | head -1); export PRINTER; PRINTER=$(sed -n 's/^# printer \([a-z0-9-]*\).*/\1/p' "$1" | head -1)
  [ -z "$PRINTER" ] || [ -x "$S/build/standins-linux/release/standins" ] || "$H/standins.sh" build > "$O/standins.log" 2>&1; grep -v '^#' "$1" | timeout -k 5 "${LIMIT:-400}" "$H/try-desk.sh" ${3:-} -s "${w:-1480x924}" > "$2" 2>&1; }
if [ ! -e "$O/start/ready" ] || [ "$J/desk.jar" -nt "$O/start/ready" ] || [ "$D/setup" -nt "$O/start/ready" ]; then
  rm -rf "$O/start"; play "$D/setup" "$O/setup.log" -n; grep -aqE 'not there|never came' "$O/setup.log" && { echo "FAILED  setup"; grep -aE 'not there|never came' "$O/setup.log"; exit 1; }
  cp -a --reflink=auto "$T/data" "$O/start" && touch "$O/start/ready"
fi
[ $# -gt 0 ] || set -- $(cd "$D" && ls ./*.txt | sed 's|./||; s|.txt$||'); bad=0
if [ -z "${LANE:-}" ] && [ $# -gt 3 ] && [ "${LANES:-3}" -gt 1 ]; then n=${LANES:-3}; rm -f "$O"/lane-*   # (those of a round with more lanes would be counted too)
  for k in $(seq "$n"); do p=(); i=0; for s; do i=$((i+1)); [ $((i % n + 1)) = "$k" ] && p+=("$s"); done; LANE=$k "$0" "${p[@]}" > "$O/lane-$k" 2>&1 & done; wait
  cat "$O"/lane-* | grep -v ' failed$' | sort; bad=$(cat "$O"/lane-* | grep -c '^FAILED'); ran=$(cat "$O"/lane-* | grep -cE '^(ok|FAILED) '); echo "$bad of $# failed"; [ "$ran" = $# ] || { echo "only $ran of $# ran"; exit 1; }; exit $((bad > 0))
fi
for s; do rm -rf "$T/data"; cp -a --reflink=auto "$O/start" "$T/data"; t=$SECONDS; play "$D/$s.txt" "$O/$s.log"
  if ! grep -aq '^ended: 0' "$O/$s.log" || grep -aqE '^> .*(not there|never came|not seen|unknown|xception)' "$O/$s.log"; then bad=$((bad+1)); echo "FAILED  $s ($((SECONDS-t)) s)"; grep -aE '^> .*(not there|never came|not seen|unknown|xception)' "$O/$s.log" | cut -c1-200 | head -6; grep -aq '^ended' "$O/$s.log" || echo "it did not end"
  else echo "ok      $s ($((SECONDS-t)) s)"; fi; done
echo "$bad of $# failed"; exit $((bad > 0))
