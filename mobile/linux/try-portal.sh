#!/usr/bin/env bash
# deskkit against the real file dialogs of a desktop (GTK portal), on a display in memory with a session bus of its own.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S
exec "$H/light.sh" 1.5 portal-try "$H/root.sh" plain bash -c '
  export HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/run XDG_CURRENT_DESKTOP=GNOME DISPLAY=:7 GTK_USE_PORTAL=0; mkdir -p $HOME/models /tmp/.X11-unix /w/tmp/desk/fb; mkdir -m 700 $XDG_RUNTIME_DIR; echo solid > "$HOME/models/My part Ä.STL"; echo x > $HOME/models/notes.txt
  mkdir -p $HOME/.config/xdg-desktop-portal; printf "[preferred]\ndefault=gtk\n" > $HOME/.config/xdg-desktop-portal/portals.conf
  Xvfb :7 -screen 0 1200x800x24 -nolisten tcp -fbdir /w/tmp/desk/fb >/dev/null 2>&1 &
  for i in $(seq 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done; openbox >/dev/null 2>&1 &
  export ASK=/w/build/deskkit-linux/release/examples/ask
  echo "no session bus: $($ASK "{\"op\":\"look\"}" | cut -c1-70)"
  dbus-run-session -- bash -c '"'"'
    dbus-update-activation-environment --all; for g in /usr/share/xdg-desktop-portal/portals/gtk.portal; do ls $g; done
    echo "look: $($ASK "{\"op\":\"look\"}")"
    dialog() { $ASK "$1" > /tmp/answer & for i in $(seq 100); do w=$(xdotool search --onlyvisible --name "$2" 2>/dev/null | tail -1); [ -n "$w" ] && break; sleep 0.1; done; sleep 1; cp /w/tmp/desk/fb/Xvfb_screen0 "/w/tmp/desk/portal-$2.xwd"; xdotool windowfocus --sync "$w" || true; }
    K="[{\"name\":\"Models\",\"globs\":[\"*.stl\"]}]"
    dialog "{\"op\":\"open\",\"title\":\"OpenIt\",\"several\":true,\"dir\":\"$HOME/models\",\"kinds\":$K}" OpenIt; xdotool key ctrl+l; sleep 0.3; xdotool type "/tmp/home/models/My part"; sleep 1; xdotool key End; xdotool key Return; wait %1; echo "open: $(cat /tmp/answer)"
    dialog "{\"op\":\"save\",\"title\":\"SaveIt\",\"name\":\"box.gcode\",\"dir\":\"$HOME/models\"}" SaveIt; xdotool key Return; wait; echo "save: $(cat /tmp/answer)"
    dialog "{\"op\":\"folder\",\"title\":\"FolderIt\",\"dir\":\"$HOME/models\"}" FolderIt; xdotool key Escape; wait; echo "folder, cancelled: $(cat /tmp/answer)"
  '"'"' 2>&1 | grep -E "^(look|open|save|folder)"'
