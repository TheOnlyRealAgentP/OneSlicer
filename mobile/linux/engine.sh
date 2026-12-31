#!/usr/bin/env bash
# The slicing engine for Linux: the core of the app (liborcacore.so) and OrcaSlicer's own test programs, built in the
# Debian 12 system. usage: engine.sh fetch | configure | build [targets] | test [NAME...] | resources
# build without targets makes the core; "tests" makes all test programs. KIND=san: the same with the address and
# undefined behavior sanitizers, in a build folder of its own.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S
HEAVY=${HEAVY:-$HOME/tablet-ports/slicers/port/scripts/heavy.sh}; [ -x "$HEAVY" ] || HEAVY=$H/alone.sh; JOBS=${JOBS:-5}; MEM=${MEM:-5}; KIND=${KIND:-release}
P=/w/deps-linux/usr/local; TESTS=(libslic3r_tests fff_print_tests sla_print_tests libnest2d_tests filament_group_tests)
case $KIND in
release) N=engine-linux; F="-fuse-ld=lld-19"; X=() ;;
san) N=engine-linux-san; F="-fuse-ld=lld-19 -fsanitize=address,undefined"
  X=(-DCMAKE_C_FLAGS_RELEASE="-O1 -g1 -DNDEBUG" -DCMAKE_CXX_FLAGS_RELEASE="-O1 -g1 -DNDEBUG"
     -DCMAKE_C_FLAGS="-fsanitize=address,undefined -fno-omit-frame-pointer" -DCMAKE_CXX_FLAGS="-fsanitize=address,undefined -fno-omit-frame-pointer") ;;
*) echo "unknown KIND $KIND"; exit 2 ;;
esac
B=/w/build/$N; export CCACHE_NOHASHDIR=1 CARGO_HOME=/w/build/cargo KEEP="CCACHE_NOHASHDIR CARGO_HOME ASAN_OPTIONS UBSAN_OPTIONS CTEST_PARALLEL_LEVEL"
uv=(); [ -x "$S/dl-linux/uv/uv" ] && uv=(-DORCA_BUNDLED_UV_EXECUTABLE=/w/dl-linux/uv/uv)
case ${1:-} in
fetch) DIR=/w/work/orca/src/oneslicer-rs exec "$H/root.sh" net cargo fetch --locked ;;   # what the Rust parts need
configure) shift; "$H/root.sh" run cmake -S /w/work/orca -B "$B" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_C_COMPILER=clang-19 -DCMAKE_CXX_COMPILER=clang++-19 -DCMAKE_EXE_LINKER_FLAGS="$F" -DCMAKE_SHARED_LINKER_FLAGS="$F" -DCMAKE_MODULE_LINKER_FLAGS="$F" \
    -DCMAKE_C_COMPILER_LAUNCHER=ccache -DCMAKE_CXX_COMPILER_LAUNCHER=ccache -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
    -DCMAKE_PREFIX_PATH="$P" -DORCA_DEPS_PREFIX="$P" -DORCA_MOBILE_CORE=ON -DSLIC3R_GUI=OFF -DSLIC3R_STATIC=ON -DSLIC3R_PCH=OFF -DSLIC3R_CAD=ON \
    -DSLIC3R_ENC_CHECK=OFF -DBUILD_TESTS=ON -DORCA_TOOLS=OFF -DORCA_BUILD_PYTHON_STUBGEN_MODULE=OFF "${uv[@]}" "${X[@]}" "$@" ;;
build) shift; t=(); [ $# -gt 0 ] || t=(orcacore); for x; do if [ "$x" = tests ]; then t+=("${TESTS[@]}"); else t+=("$x"); fi; done
  exec "$HEAVY" "$MEM" "$N" "$H/root.sh" run ninja -C "$B" -j"$JOBS" -k 0 "${t[@]}" ;;
test) shift; DIR=$B exec "$HEAVY" "$MEM" "$N-test" "$H/root.sh" run ctest --test-dir "$B/tests" -LE "NotWorking|RequiresApp" --no-tests=error --output-on-failure -j"$JOBS" "$@" ;;
resources)   # what the core reads while it runs: OrcaSlicer's resources with the translations, and Python beside the library
  R=$S/build/resources-linux; O=$S/work/orca; mkdir -p "$R.new"; cp -a --reflink=auto "$O/resources/." "$R.new/"; cp -a "$S/app/branding/." "$R.new/"
  for d in "$O"/localization/i18n/*/; do l=$(basename "$d"); if [ -f "$d/OrcaSlicer_$l.po" ]; then mkdir -p "$R.new/i18n/$l"; cp "$d/OrcaSlicer_$l.po" "$R.new/i18n/$l/"; fi; done
  rm -rf "$R"; mv "$R.new" "$R"
  for k in engine-linux engine-linux-san; do if [ -d "$S/build/$k/mobile-core" ]; then ln -sfn ../../../deps-linux/usr/local/libpython "$S/build/$k/mobile-core/python"; fi; done
  mkdir -p "$S/build/assets-linux"; python3 "$S/app/tools/gen_settings_layout.py" "$O" "$S/build/assets-linux/settings_layout.json" "$S/app/layout/layout_overrides.json"   # how the settings pages are arranged
  echo "ready: $R" ;;
*) sed -n '2,6p' "$0"; exit 2 ;;
esac
