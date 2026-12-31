#!/bin/sh
# Starts the program from wherever its folder is, with its own Java and libraries.
at=$(dirname "$(readlink -f "$0")")/..
at=$(cd "$at" && pwd)
# other programs it starts (the browser) get back what these were (deskkit/src/lib.rs)
for v in LD_LIBRARY_PATH LD_PRELOAD PYTHONHOME PYTHONPATH JAVA_HOME GIO_MODULE_DIR; do eval "[ -z \"\${$v+x}\" ] || export ONESLICER_OLD_$v=\"\$$v\""; done
unset PYTHONHOME PYTHONPATH
cache=${XDG_CACHE_HOME:-$HOME/.cache}/@FOLDER@; mkdir -p "$cache" 2>/dev/null || cache=/tmp
exec "$at/jre/bin/java" -Dapp.home="$at" -Dapp.start="$at/bin/@FOLDER@" -Djava.library.path="$at/lib" ${APP_OPTIONS:-} \
  -Xmx900m -Xss1m -XX:+UseSerialGC -XX:+AutoCreateSharedArchive -XX:SharedArchiveFile="$cache/start-@VERSION@.jsa" -Xlog:cds=off -Xlog:cds+dynamic=off -Xshare:auto \
  -XX:ErrorFile="$cache/crash-%p.log" -Dfile.encoding=UTF-8 -Dawt.useSystemAAFontSettings=on \
  --add-opens=java.base/java.io=ALL-UNNAMED --add-opens=java.desktop/sun.awt.X11=ALL-UNNAMED \
  -cp "$at/lib/app/*${CLASSPATH_MORE:+:$CLASSPATH_MORE}" desk.MainKt "$@"
