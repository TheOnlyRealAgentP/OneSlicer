#!/usr/bin/env bash
# The plugin pages on the test device, on a phone, a tablet and in a Chromebook window: made by touch, with the real engine.
# Pictures: $SLICERS/shots/dev-*.png. usage: SLICERS=root screens.sh
set -u; H=$HOME/tablet-ports/slicers/port/scripts; D=$(dirname "$0"); E=$H/e.sh
B() { python3 - "$@" <<'P'
import sys, json; sys.path.insert(0, sys.argv[1]); import bridge
a = bridge.connect(60)
for c in sys.argv[2:]:
    op, _, rest = c.partition(" "); print(json.dumps(a.ask(op, timeout=120, **json.loads(rest or "{}")))[:200])
P
}
for s in phone:1080x2340:420 tablet:2960x1848:280 chromebook:1366x768:160; do IFS=: read -r n wh dpi <<<"$s"
  "$H/emu.sh" size "$wh" "$dpi"; sleep 4
  B "$D" 'call {"cmd":"objects.delete_all"}' 'call {"cmd":"object.add_shape","args":{"shape":"Cube"}}' 'plugins {"args":{"open":true}}' >/dev/null
  sleep 1; $E dev-$n-1-list; if [ $n = phone ]; then $E dev-$n-2-choose "tap:Make a plugin"; else $E dev-$n-2-choose "tap:Make a plugin"; fi
  $E dev-$n-3-values "tap:Pause at a height" s2
  $E dev-$n-4-try "tap:Try" s25
  [ $n = phone ] && $E dev-$n-5-code "tap:Code" s1 || $E dev-$n-5-code 500,500 text:import s2
  $E dev-$n-6-help "tap:Help" s1
  $E dev-$n-7-back "k:BACK" "k:BACK" s2
done
"$H/emu.sh" size reset reset
