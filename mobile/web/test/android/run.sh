#!/usr/bin/env bash
# The normal Android engine in the test device (emulator-5590, see port/scripts/emu.sh), with the same cases as the page. usage: run.sh OUT CASE...
set -euo pipefail
S=$HOME/tablet-ports/slicers; W=$(cd "$(dirname "$0")/../.." && pwd); R=$(realpath "$W/../.."); O=$1; shift; mkdir -p "$O"; T=$R/tmp/android; mkdir -p "$T/lib"
A="$HOME/Android/Sdk/platform-tools/adb -s emulator-5590"; L=$HOME/Android/Sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64; D=/data/local/tmp/web
B=${ENGINE:-$S/build/engine-x86_64/mobile-core/liborcacore.so}; Y=$S/deps-orca/x86_64/usr/local/libpython/lib
[ "$T/lib/liborcacore.so" -nt "$B" ] || "$L/bin/llvm-strip" --strip-unneeded -o "$T/lib/liborcacore.so" "$B"
cp -u "$Y"/{libpython3.14,libcrypto_python,libssl_python,libsqlite3_python}.so "$L/sysroot/usr/lib/x86_64-linux-android/libc++_shared.so" "$T/lib/"
"$L/bin/x86_64-linux-android28-clang++" -std=c++17 -O2 -static-libstdc++ "$W/test/android/runner.cpp" -o "$T/runner"
if [ ! -f "$T/res.tar" ]; then (cd "$R/work/orca/resources" && { find info flush filament_mixing shaders/ES -type f; for v in BBL OrcaFilamentLibrary; do echo "profiles/$v.json"; find "profiles/$v" -name '*.json'; done; } | tar -cf "$T/res.tar" -T -); fi
$A shell "rm -rf $D; mkdir -p $D/lib $D/res $D/in $D/out $D/data"; $A push -q "$T"/lib/*.so $D/lib/ ; $A push -q "$T/runner" "$T/res.tar" $D/; $A shell "cd $D/res && tar -xf ../res.tar && chmod 755 ../runner"
{ cat "$W/test/cases/setup.txt"; for c; do cat "$W/test/cases/$c.txt"; done; } | sed -e "s#@RES@#$D/res#g; s#@DATA@#$D/data#g; s#@IN@#$D/in#g; s#@OUT@#$D/out#g" > "$T/script.txt"
for f in $(grep -o "$D/in/[^\"]*" "$T/script.txt" | sort -u | xargs -n1 basename); do $A push -q "$R/tmp/models/$f" $D/in/; done
$A push -q "$T/script.txt" $D/; $A shell "cd $D && LD_LIBRARY_PATH=$D/lib HOME=$D/data ./runner $D/lib/liborcacore.so $D/res $D/data $D/script.txt" | tee "$O/log.txt" | cut -c1-400
$A pull -q $D/out/. "$O/" >/dev/null; ls -la "$O"
