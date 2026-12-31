#!/usr/bin/env bash
# Starts the program for Linux on a display in memory, in the small Debian system without network, and gives it commands
# (app/desk/src/test/desk/Remote.kt). Nothing appears on this computer's own screen.
# usage: try-desk.sh [-n] [-s 1600x1000] < commands      -n: with an empty data folder      APP=folder: a packed program instead
#        PRINTER=creality-k2: a printer made of code beside it (standins.sh build), its orders in tmp/desk/printer.log
# Pictures and files: tmp/desk, which is /w/tmp/desk inside; with LANE=2: tmp/desk-2, also /w/tmp/desk inside, so several can run at once. APP=... starts that AppImage's or folder's AppRun.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S
size=1600x1000; T=$S/tmp/desk${LANE:+-$LANE}; mkdir -p "$T"; [ -z "${LANE:-}" ] || export DESK_DIR=$T
while getopts ns: o; do case $o in n) rm -rf "$T/data" ;; s) size=$OPTARG ;; *) exit 2 ;; esac; done
export SCREEN=$size APP=${APP:-} SCALE=${SCALE:-1} JAVA_MORE=${JAVA_MORE:-} PRINTER=${PRINTER:-} KEEP="PRINTER CORE_DIR SCREEN APP SCALE JAVA_MORE CORE_GL ${KEEP:-}" CORE_GL=${CORE_GL:-software}
exec "$H/light.sh" "${MEM:-3}" desk-try "$H/root.sh" plain bash -c '
  mkdir -p /tmp/.X11-unix /w/tmp/desk/home /w/tmp/desk/fb; export HOME=/w/tmp/desk/home XDG_RUNTIME_DIR=/tmp/run; mkdir -m 700 $XDG_RUNTIME_DIR
  Xvfb :7 -screen 0 ${SCREEN}x24 -nolisten tcp -fbdir /w/tmp/desk/fb >/tmp/xvfb.log 2>&1 & export DISPLAY=:7
  for i in $(seq 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done
  openbox >/dev/null 2>&1 &
  [ -z "$PRINTER" ] || { /w/build/standins-linux/release/standins $PRINTER 47000 > /w/tmp/desk/printer.log 2>&1 & sleep 1; head -1 /w/tmp/desk/printer.log; }
  O="-Dapp.test=1 -Dapp.quiet=1 -Dapp.data=/w/tmp/desk/data -Dsun.java2d.uiScale=$SCALE $JAVA_MORE"
  if [ -n "$APP" ]; then export APPIMAGE_EXTRACT_AND_RUN=1; JAVA_TOOL_OPTIONS="$O" CLASSPATH_MORE=/w/app/app/desk/build/classes/kotlin/test "$APP"; else
  E=${CORE_DIR:-/w/build/engine-linux/mobile-core}
  LD_LIBRARY_PATH= /opt/jdk/bin/java $O -Xmx900m -Dapp.home=/w -Dapp.resources=/w/build/resources-linux -Dapp.assets=/w/build/assets-linux -Djava.library.path=$E:/w/build/deskkit-linux/release:/w/build/lookkit-linux/release \
    -Dskiko.renderApi=${RENDER:-SOFTWARE} --add-opens=java.base/java.io=ALL-UNNAMED --add-opens=java.desktop/sun.awt.X11=ALL-UNNAMED -cp "/w/app/app/desk/build/program/*:/w/app/app/desk/build/classes/kotlin/test" desk.MainKt; fi
  echo "ended: $?"'
