#!/usr/bin/env bash
# OrcaSlicer's own pinned libraries for Linux, built in the Debian 12 system (root.sh): only what the engine and the
# core need, no wxWidgets, no WebKit. usage: deps.sh configure | fetch | build [targets]
# The result is in deps-linux/usr/local, the archives stay in dl-linux.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; JOBS=${JOBS:-5}; MEM=${MEM:-5}; export SLICERS=$S
HEAVY=${HEAVY:-$HOME/tablet-ports/slicers/port/scripts/heavy.sh}; [ -x "$HEAVY" ] || HEAVY=$H/alone.sh; B=/w/build/deps-linux${PART:-}   # PART=2: a second build folder, to build two libraries at once
# a small build (LIGHT=1: two jobs, 1.5 GB at most) need not wait for its turn
[ -z "${LIGHT:-}" ] || { JOBS=2; HEAVY="$H/light.sh"; MEM=1.5; }
# In this order: a library that looks for another one must find ours, not Debian's
STEPS=("ZLIB" "EXPAT PNG JPEG OpenSSL" "CURL Boost TBB" "Cereal Qhull Eigen GMP Blosc OpenEXR NLopt libnoise Draco SLVS Assimp"
  "MPFR OpenVDB CGAL" "OCCT OpenCV python3")
export CMAKE_BUILD_PARALLEL_LEVEL=$JOBS CMAKE_POLICY_VERSION_MINIMUM=3.5 KEEP="CMAKE_BUILD_PARALLEL_LEVEL CMAKE_POLICY_VERSION_MINIMUM"
# OpenVDB brings Blosc and OpenEXR, CGAL brings GMP, MPFR and Boost
case ${1:-} in
configure) shift; "$H/root.sh" run cmake -S /w/work/orca/deps -B "$B" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_C_COMPILER=clang-19 -DCMAKE_CXX_COMPILER=clang++-19 -DCMAKE_EXE_LINKER_FLAGS=-fuse-ld=lld-19 -DCMAKE_SHARED_LINKER_FLAGS=-fuse-ld=lld-19 \
    -DCMAKE_C_COMPILER_LAUNCHER=ccache -DCMAKE_CXX_COMPILER_LAUNCHER=ccache -DCMAKE_DISABLE_FIND_PACKAGE_EXPAT=ON -DCMAKE_DISABLE_FIND_PACKAGE_ZLIB=ON \
    -DDESTDIR=/w/deps-linux -DDEP_DOWNLOAD_DIR=/w/dl-linux "$@" ;;
fetch)   # downloads and checks the archives, builds nothing; also uv, which installs what a plugin needs (version and checksum from the engine)
  "$H/root.sh" net sh -ec 'cd "$1"; shift; for l; do f=dep_$l-prefix/src/dep_$l-stamp/download-dep_$l.cmake; if [ -e "$f" ]; then echo "$l"; cmake -P "$f"; fi; done
    c=/w/work/orca/CMakeLists.txt; v=$(sed -n "s/^set(ORCA_UV_VERSION \"\(.*\)\")/\1/p" $c); h=$(sed -n "s/^set(ORCA_UV_SHA256_x86_64-unknown-linux-gnu *\"\(.*\)\")/\1/p" $c); u=/w/dl-linux/uv; mkdir -p $u
    [ -x $u/uv ] || { curl -fsSL -o $u/uv.tar.gz https://github.com/astral-sh/uv/releases/download/$v/uv-x86_64-unknown-linux-gnu.tar.gz
      echo "$h  $u/uv.tar.gz" | sha256sum -c; tar -C $u --strip-components=1 -xzf $u/uv.tar.gz uv-x86_64-unknown-linux-gnu/uv; }' _ "$B" ${STEPS[*]} ;;
build) shift; [ $# -eq 0 ] || STEPS=("$@")
  for s in "${STEPS[@]}"; do t=(); for l in $s; do t+=("dep_$l"); done
    echo "=== $s"; "$HEAVY" "$MEM" "deps-linux${PART:-}" "$H/root.sh" run ninja -C "$B" -j1 -k0 "${t[@]}"; done; echo "all libraries are ready" ;;
*) sed -n '2,4p' "$0"; exit 2 ;;
esac
