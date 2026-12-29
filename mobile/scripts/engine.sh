#!/usr/bin/env bash
# The slicing engine with its Android interface (liborcacore.so). usage: engine.sh arm64-v8a|x86_64 configure | build
set -euo pipefail
S=$(cd "$(dirname "$0")/../.." && pwd); W=${WORK:-$S/../oneslicer-build}; ABI=$1; B=$W/engine-$ABI; P=$W/deps/$ABI/usr/local; NDK=${NDK:-$HOME/Android/Sdk/ndk/28.2.13676358}; JOBS=${JOBS:-5}
export PATH=/usr/bin:/bin:$PATH CCACHE_BASEDIR=$S CCACHE_NOHASHDIR=1; unset CONDA_PREFIX
case ${2:-} in
configure) shift 2; cmake -S "$S" -B "$B" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_TOOLCHAIN_FILE="$NDK/build/cmake/android.toolchain.cmake" -DANDROID_ABI=$ABI -DANDROID_PLATFORM=android-28 -DANDROID_STL=c++_shared \
    -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DCMAKE_C_COMPILER_LAUNCHER=ccache -DCMAKE_CXX_COMPILER_LAUNCHER=ccache \
    -DCMAKE_PREFIX_PATH="$P" -DCMAKE_FIND_ROOT_PATH="$P" -DOpenCV_DIR="$P/sdk/native/jni/abi-$ABI" -DORCA_DEPS_PREFIX="$P" -DORCA_MOBILE_CORE=ON \
    -DSLIC3R_GUI=OFF -DSLIC3R_STATIC=ON -DSLIC3R_PCH=OFF -DSLIC3R_CAD=ON -DSLIC3R_ENC_CHECK=OFF -DBUILD_TESTS=OFF -DORCA_TOOLS=OFF \
    -DORCA_BUILD_PYTHON_STUBGEN_MODULE=OFF "$@" ;;
build) shift 2; [ -z "${DIRECT:-}" ] || exec "$(command -v ninja)" -C "$B" -j"$JOBS" -k 0 "${@:-orcacore}"   # the caller limits the memory
  exec "$(command -v ninja)" -C "$B" -j"$JOBS" -k 0 "${@:-orcacore}" ;;
*) echo "usage: $0 ABI configure | build"; exit 2 ;;
esac
