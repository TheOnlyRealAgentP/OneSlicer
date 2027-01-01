#!/usr/bin/env bash
# Does the setup make the same of every printer with two engines? Every maker, model and nozzle: all presets, lists and values (step `setups` of core_cli).
# usage: setups.sh OLD.so NEW.so [MAKER]      both lie in the project folder. LANES=4: how many at once, each takes up to 2 GB
# The results stay in build/setups; printers that differ are named, and the end is 1 then.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../../.." && pwd)}; export SLICERS=$S; O=$S/build/setups; N=${LANES:-4}
[ $# -ge 2 ] || { sed -n '2,5p' "$0"; exit 2; }
rm -rf "$O"; mkdir -p "$O"; one=; [ -z "${3:-}" ] || { one=", \"maker\": \"$3\""; N=1; }
for e in old new; do
  lib=$(readlink -f "$1"); shift
  for i in $(seq 0 $((N-1))); do
    mkdir -p "$O/$e-$i"
    systemd-run --user --scope -q -p MemoryMax=2G -p MemorySwapMax=0 env CORE_LIB="$lib" "$H/../../linux/core.sh" -q --data "$O/$e-$i/data" --out "$O/$e-$i" --limit 7200 -e "setups {\"file\": \"all.txt\", \"part\": \"$i/$N\"$one}" > "$O/$e-$i.log" 2>&1 < /dev/null & l[$i]=$!
  done
  for i in "${!l[@]}"; do wait "${l[$i]}" || { echo "the $e engine ended early:"; tail -5 "$O/$e-$i.log"; exit 1; }; done
  cat "$O/$e"-*/all.txt | sort > "$O/$e.txt"
done
echo "$(wc -l < "$O/new.txt") printers with their nozzles"
if cmp -s "$O/old.txt" "$O/new.txt"; then echo "all the same"; else echo "these differ:"; diff "$O/old.txt" "$O/new.txt" | sed -n 's/^> \(.*\) [0-9a-f]*$/  \1/p'; exit 1; fi
