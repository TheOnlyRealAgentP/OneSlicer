#!/usr/bin/env bash
# Orca's own pinned libraries for Android 9 and up. usage: deps-orca.sh arm64-v8a|x86_64 configure | build [targets]
set -euo pipefail
S=$(cd "$(dirname "$0")/../.." && pwd); W=${WORK:-$S/../oneslicer-build}; ABI=$1; B=$W/deps-orca-$ABI; NDK=${NDK:-$HOME/Android/Sdk/ndk/28.2.13676358}; JOBS=${JOBS:-5}
case $ABI in arm64-v8a|x86_64) ;; *) echo "unknown processor type $ABI"; exit 2;; esac
export PATH=/usr/bin:/bin:$PATH CMAKE_BUILD_PARALLEL_LEVEL=$JOBS CMAKE_POLICY_VERSION_MINIMUM=3.5 ANDROID_NDK_HOME=$NDK; unset CONDA_PREFIX
case ${2:-} in
configure) cmake -S "$S/deps" -B "$B" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_TOOLCHAIN_FILE="$NDK/build/cmake/android.toolchain.cmake" -DANDROID_ABI=$ABI -DANDROID_PLATFORM=android-28 \
    -DANDROID_STL=c++_shared -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
    -DDESTDIR="$W/deps/$ABI" -DDEP_DOWNLOAD_DIR="$W/downloads/$ABI" ;;
build) shift 2; exec "$(command -v ninja)" -C "$B" -j1 -k 0 "${@:-deps}" ;;
*) echo "usage: $0 ABI configure | build [targets]"; exit 2 ;;
esac
