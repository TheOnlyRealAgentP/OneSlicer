#!/usr/bin/env bash
# The program for Linux (app/desk). usage: desk.sh build | jar
#   build   the libraries for it in the Debian system (lookkit, deskkit), then Gradle      jar: only Gradle
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S
HEAVY=${HEAVY:-$HOME/tablet-ports/slicers/port/scripts/heavy.sh}; [ -x "$HEAVY" ] || HEAVY=$H/alone.sh; A=$S/app/app
JAVA_HOME=${JAVA_HOME:-$(ls -d "$HOME"/.local/share/jdk/jdk-21* | head -1)}; export JAVA_HOME
jar() { cd "$A"; "$HEAVY" "${MEM:-3}" gradle-linux ./gradlew --no-daemon -q --console=plain :desk:program :desk:testClasses ${TESTS:+:desk:test} "${@}"; }
case ${1:-} in
jar) jar "${@:2}" ;;
build) "$H/rustlib.sh" deskkit build; "$H/rustlib.sh" lookkit build; jar "${@:2}" ;;
*) sed -n '2,3p' "$0"; exit 2 ;;
esac
