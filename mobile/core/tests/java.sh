#!/usr/bin/env bash
# The core inside a Java program, as the desktop app has it (tests/jvm/CoreTest.java). usage: java.sh
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); L=$H/../../linux; S=${SLICERS:-$(cd "$H/../../.." && pwd)}; export SLICERS=$S
[ -e "$S/build/models/good/cube.stl" ] || python3 -I "$H/models.py" "$S/build/models"
export CORE_GL=${CORE_GL:-software} KEEP=CORE_GL
exec "$L/light.sh" 2.5 java-test "$L/root.sh" run sh -ec '
  o=/w/build/java-test; rm -rf $o; mkdir -p $o/classes $o/data
  $JAVA_HOME/bin/javac -encoding UTF-8 -d $o/classes $(find /w/app/core/tests/jvm -name "*.java")
  exec timeout 600 $JAVA_HOME/bin/java -Xss1m -Dfile.encoding=UTF-8 -Dsun.jnu.encoding=UTF-8 -Xcheck:jni -cp $o/classes CoreTest /w/build/engine-linux/mobile-core/liborcacore.so /w/build/resources-linux $o/data /w/build/models/good/cube.stl'
