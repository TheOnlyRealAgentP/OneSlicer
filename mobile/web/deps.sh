#!/usr/bin/env bash
# The libraries the engine needs, built for a web page. usage: deps.sh mt|st|mt64|host [library...]
#   mt    with threads (needs shared memory)      st    without threads
#   mt64  with threads and 64-bit memory          host  for this computer, to compare print files
# The archives come from their official places, or are the ones the normal build already downloaded (dl-orca); each is checked by its checksum. Only
# oneTBB is newer than there, for WebAssembly support.
set -euo pipefail
H=$HOME/tablet-ports/slicers; S=${SLICERS:-$H}; V=$1; shift; W=$(cd "$(dirname "$0")" && pwd)
B=$S/build/web-deps-$V; P=$B/usr; JOBS=${JOBS:-4}; LOG=$S/port/log/web-deps-$V; mkdir -p "$B/src" "$P" "$LOG" "$S/tmp/dl"
export PATH=/usr/bin:/bin:$HOME/tablet-ports/env/bin CMAKE_POLICY_VERSION_MINIMUM=3.5 CMAKE_GENERATOR=Ninja; unset CONDA_PREFIX
source "$W/where.sh"; source "$W/env.sh" "$V"
tbb=2022.3.0; tbb_sum=01598a46c1162c27253a0de0236f520fd8ee8166e9ebb84a4243574f88e6e50a
# an archive by its checksum: already here, downloaded by the normal build, or fetched
get() { local f=$S/tmp/dl/$1; [ -f "$f" ] || { local o; o=$(find "$H/dl-orca" "$S/dl-orca" -name "$1" 2>/dev/null | head -1 || true); if [ -n "$o" ]; then cp "$o" "$f"; else curl -sSL --fail -o "$f" "$3"; fi; }
  echo "$2  $f" | sha256sum -c --quiet >&2 || { rm -f "$f"; exit 1; }; echo "$f"; }
say() { echo "$(date +%T) $V: $*"; }
run() { local n=$1; shift; "$@" >> "$LOG/$n.log" 2>&1 || { tail -40 "$LOG/$n.log"; say "$n FAILED ($LOG/$n.log)"; exit 1; }; }
open() { rm -rf "$B/src/$1" "$B/src/$1-build"; mkdir -p "$B/src/$1"; case $2 in *.zip) (cd "$B/src/$1" && unzip -q "$2");; *) tar -xf "$2" -C "$B/src/$1";; esac; (cd "$B/src/$1" && [ "$(ls | wc -l)" = 1 ] && d=$(ls) && mv "$d" ../"$1.tmp" && cd .. && rmdir "$1" && mv "$1.tmp" "$1") || true; }
cm() { local n=$1 s=$2; shift 2; run "$n" $EMCMAKE cmake -S "$s" -B "$B/src/$n-build" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$P" -DBUILD_SHARED_LIBS=OFF -DCMAKE_C_FLAGS="$FLAGS" -DCMAKE_CXX_FLAGS="$FLAGS" -DCMAKE_POSITION_INDEPENDENT_CODE=OFF "$@"
  run "$n" cmake --build "$B/src/$n-build" -j"$JOBS"; run "$n" cmake --install "$B/src/$n-build"; }
have() { [ -e "$P/.$1" ] && { say "$1 is there"; return 0; }; say "$1"; : > "$LOG/$1.log"; return 1; }
lib() { have "$1" && return; "b_$1"; touch "$P/.$1"; }

b_headers() { mkdir -p "$P/include/eigen3"; rm -f "$P/include/CGAL" "$P/include/cereal"   # headers only, the same for every processor
  open eigen "$(get eigen-5.0.1.zip 0dbb1f9e3aaad66f352c03227d8c983f6f0b49e0b07e71a7300f4abcc01aee12 https://gitlab.com/libeigen/eigen/-/archive/5.0.1/eigen-5.0.1.zip)"; patch -s -d "$B/src/eigen" -p1 < "$ORCA/deps/Eigen/0001-SSE2-compare-of-64-bit-numbers.patch"; cp -r "$B"/src/eigen/{Eigen,unsupported} "$P/include/eigen3/"
  open cgal "$(get CGAL-6.2.1.zip eebd737d9b7f0199647ba5c1f9f6c7a3d0651aacef9c2fd4dedc52da6c25edbe https://github.com/CGAL/cgal/releases/download/v6.2.1/CGAL-6.2.1.zip)"; cp -r "$B/src/cgal/include/CGAL" "$P/include/"
  open cereal "$(get v1.3.0.zip 71642cb54658e98c8f07a0f0d08bf9766f1c3771496936f6014169d3726d9657 https://github.com/USCiLab/cereal/archive/refs/tags/v1.3.0.zip)"; cp -r "$B/src/cereal/include/cereal" "$P/include/"; }
b_zlib() { open zlib "$(get v1.2.13.zip c2856951bbf30e30861ace3765595d86ba13f2cf01279d901f6c62258c57f4ff https://github.com/madler/zlib/archive/refs/tags/v1.2.13.zip)"; (cd "$B/src/zlib" && git init -q . && git apply "$ORCA/deps/ZLIB/0001-Respect-BUILD_SHARED_LIBS.patch"); cm zlib "$B/src/zlib" -DSKIP_INSTALL_FILES=ON; }
b_png() { local f; f=$(get libpng-1.6.59.zip 6fd97a1e5e2ac55cec0a538a9800a351eb3844086736291844ebd12db72ba433 https://github.com/glennrp/libpng/archive/refs/tags/v1.6.59.zip); open png "$f"; cm png "$B/src/png" -DPNG_SHARED=OFF -DPNG_STATIC=ON -DPNG_TESTS=OFF -DPNG_HARDWARE_OPTIMIZATIONS=OFF -DZLIB_ROOT="$P" -DZLIB_INCLUDE_DIR="$P/include" -DZLIB_LIBRARY="$P/lib/libz.a" -DM_LIBRARY=m; }
b_jpeg() { open jpeg "$(get 3.2.0.zip 1b4c2cb6cba1ca5e53b9e85eeeab02154cab4b70894c96e97a9c747a26d19d63 https://github.com/libjpeg-turbo/libjpeg-turbo/archive/refs/tags/3.2.0.zip)"; cm jpeg "$B/src/jpeg" -DENABLE_SHARED=OFF -DENABLE_STATIC=ON -DWITH_SIMD=OFF -DWITH_TURBOJPEG=OFF -DWITH_TOOLS=OFF -DWITH_TESTS=OFF; }
b_expat() { local f; f=$(get expat-2.10.0.tar.gz 5466a341f9c692ef7a958a6881311be597f8e1ce345984cf78414f54793dea4c https://github.com/libexpat/libexpat/releases/download/R_2_10_0/expat-2.10.0.tar.gz); open expat "$f"; cm expat "$B/src/expat" -DBUILD_tools=OFF -DBUILD_examples=OFF -DBUILD_tests=OFF -DBUILD_shared=OFF -DEXPAT_BUILD_TOOLS=OFF -DEXPAT_BUILD_EXAMPLES=OFF -DEXPAT_BUILD_TESTS=OFF -DEXPAT_SHARED_LIBS=OFF -DEXPAT_WITH_GETENTROPY=ON -DEXPAT_DEV_URANDOM=OFF -DEXPAT_DTD=ON -DEXPAT_GE=ON -DEXPAT_BUILD_DOCS=OFF; }
b_nlopt() { open nlopt "$(get v2.5.0.tar.gz c6dd7a5701fff8ad5ebb45a3dc8e757e61d52658de3918e38bab233e7fd3b4ae https://github.com/stevengj/nlopt/archive/v2.5.0.tar.gz)"; cm nlopt "$B/src/nlopt" -DNLOPT_PYTHON=OFF -DNLOPT_OCTAVE=OFF -DNLOPT_MATLAB=OFF -DNLOPT_GUILE=OFF -DNLOPT_SWIG=OFF -DNLOPT_TESTS=OFF; }
b_noise() { open noise "$(get 1.0.zip 96ffd6cc47898dd8147aab53d7d1b1911b507d9dbaecd5613ca2649468afd8b6 https://github.com/SoftFever/Orca-deps-libnoise/archive/refs/tags/1.0.zip)"; cm noise "$B/src/noise"; }
b_draco() { open draco "$(get 1.5.7.zip 27b72ba2d5ff3d0a9814ad40d4cb88f8dc89a35491c0866d952473f8f9416b77 https://github.com/google/draco/archive/refs/tags/1.5.7.zip)"   # the parts of the calibration prints are .drc files
  sed -i '/^  if(EMSCRIPTEN)$/s/EMSCRIPTEN/FALSE/' "$B/src/draco/cmake/draco_build_definitions.cmake"   # its settings for WebAssembly are for its own program, not for a library
  cm draco "$B/src/draco" -DDRACO_TESTS=OFF -DDRACO_JS_GLUE=OFF -DDRACO_ANIMATION_ENCODING=OFF -DDRACO_TRANSCODER_SUPPORTED=OFF -DCMAKE_CXX_FLAGS="$FLAGS -include algorithm -include iterator"; }   # newer C++ libraries no longer bring these along
b_occt() { local f; f=$(get V8_0_1.zip 7c033d917ee8f040c0512d289dcc5f02c148889d5bac17c3e25639accb44f0da https://github.com/Open-Cascade-SAS/OCCT/archive/refs/tags/V8_0_1.zip); open occt "$f"   # only for step/, not part of the engine
  (cd "$B/src/occt" && git init -q . && git apply --ignore-space-change --whitespace=nowarn "$ORCA/deps/OCCT/0001-BRepMesh-seam-pcurve-selection.patch" "$W/patches/occt-try-in-loops.patch"); local off=(); for m in ApplicationFramework DataExchange DETools Draw FoundationClasses ModelingAlgorithms ModelingData Visualization; do off+=("-DBUILD_MODULE_$m=OFF"); done
  cm occt "$B/src/occt" -DCMAKE_CXX_STANDARD=17 -DBUILD_LIBRARY_TYPE=Static -DINSTALL_DIR_LAYOUT=Unix -DINSTALL_DIR_BIN=bin/occt -DINSTALL_DIR_LIB=lib/occt -DINSTALL_DIR_INCLUDE=include/occt -DINSTALL_DIR_CMAKE=lib/cmake/occt \
    -DUSE_TK=OFF -DUSE_TBB=OFF -DUSE_FREETYPE=OFF -DUSE_FFMPEG=OFF -DUSE_VTK=OFF -DUSE_XLIB=OFF -DUSE_OPENGL=OFF -DUSE_GLES2=OFF -DBUILD_DOC_Overview=OFF "${off[@]}" -DBUILD_ADDITIONAL_TOOLKITS="TKDESTEP;TKMesh;TKXCAF" -DCMAKE_CXX_FLAGS="${FLAGS/-O3/-Os} -include mutex" -DCMAKE_C_FLAGS="${FLAGS/-O3/-Os}"; }
b_qhull() { open qhull "$(get v8.0.2.zip a378e9a39e718e289102c20d45632f873bfdc58a7a5f924246ea4b176e185f1e https://github.com/qhull/qhull/archive/v8.0.2.zip)"; cm qhull "$B/src/qhull" -DINCLUDE_INSTALL_DIR=include; }
b_gmp() { local f; f=$(get gmp-6.3.0.tar.xz a3c2b80201b89e68616f4ad30bc66aee4927c3ce50e33929ca819d5c43538898 https://ftp.gnu.org/gnu/gmp/gmp-6.3.0.tar.xz); open gmp "$f"; cd "$B/src/gmp"; run gmp patch -p1 -i "$ORCA/deps/GMP/0001-GMP_GCC15.patch"
  run gmp env CC_FOR_BUILD="gcc -std=gnu17" CFLAGS="$FLAGS -std=gnu17" CXXFLAGS="$FLAGS" $EMCONFIGURE ./configure $AUTOHOST --disable-assembly --disable-shared --enable-static --enable-cxx --prefix="$P"; run gmp $EMMAKE make -j"$JOBS"; run gmp $EMMAKE make install; }
b_mpfr() { open mpfr "$(get mpfr-4.2.2.tar.bz2 9ad62c7dc910303cd384ff8f1f4767a655124980bb6d8650fe62c815a231bb7b https://ftp.gnu.org/gnu/mpfr/mpfr-4.2.2.tar.bz2)"; cd "$B/src/mpfr"; find . \( -name configure.ac -o -name Makefile.am -o -name '*.m4' \) -exec touch -d 2000-01-01 {} +
  run mpfr env CFLAGS="$FLAGS" $EMCONFIGURE ./configure $AUTOHOST --disable-shared --enable-static --with-gmp="$P" --prefix="$P"; run mpfr $EMMAKE make -j"$JOBS"; run mpfr $EMMAKE make install; }
b_tbb() { local f=$S/tmp/dl/oneTBB-v$tbb.tar.gz; [ -f "$f" ] || curl -sSL --fail -o "$f" "https://github.com/uxlfoundation/oneTBB/archive/refs/tags/v$tbb.tar.gz"; echo "$tbb_sum  $f" | sha256sum -c --quiet; open tbb "$f"
  # its own settings for WebAssembly add a second kind of exceptions and give each worker only a 64 KB stack
  sed -i -e 's/ -fexceptions)$/)/' -e 's/ -fexceptions -sINITIAL/ -sINITIAL/' -e 's/set(TBB_EMSCRIPTEN_STACK_SIZE 65536)/set(TBB_EMSCRIPTEN_STACK_SIZE 8388608)/' "$B/src/tbb/cmake/compilers/Clang.cmake"
  sed -i "s/^#include \"cache_aligned_allocator.h\"/&\n#include <algorithm>/" "$B/src/tbb/include/oneapi/tbb/concurrent_queue.h"   # newer C++ libraries no longer bring it along
  cm tbb "$B/src/tbb" -DTBB_TEST=OFF -DTBB_EXAMPLES=OFF -DTBB_STRICT=OFF -DTBB_DISABLE_HWLOC_AUTOMATIC_SEARCH=ON -DTBB_ENABLE_IPO=OFF -DTBBMALLOC_PROXY_BUILD=OFF $TBBOPT; }
b_boost() { open boost "$(get boost-1.84.0.tar.gz 4d27e9efed0f6f152dc28db6430b9d3dfb40c0345da7342eaa5a987dde57bd95 https://github.com/boostorg/boost/releases/download/boost-1.84.0/boost-1.84.0.tar.gz)"; cd "$B/src/boost"; run boost ./bootstrap.sh; run boost ./b2 -q headers
  run boost ./b2 -q --user-config="$W/boost.jam" $B2 link=static runtime-link=static threading=multi variant=release cxxstd=17 cxxflags="$FLAGS -Wno-enum-constexpr-conversion -Wno-deprecated-declarations" cflags="$FLAGS" \
    define=BOOST_LOG_WITHOUT_SYSLOG define=BOOST_LOG_WITHOUT_IPC define=BOOST_FILESYSTEM_NO_CXX20_ATOMIC_REF boost.locale.icu=off boost.locale.iconv=off boost.locale.posix=on \
    -sZLIB_INCLUDE="$P/include" -sZLIB_LIBRARY_PATH="$P/lib" -sNO_BZIP2=1 -sNO_LZMA=1 -sNO_ZSTD=1 \
    --with-system --with-filesystem --with-regex --with-chrono --with-atomic --with-date_time --with-iostreams --with-program_options --with-log --with-nowide --with-locale --with-thread \
    -j"$JOBS" install --prefix="$P"; }
[ $# -gt 0 ] || set -- headers zlib png jpeg expat nlopt noise qhull draco gmp mpfr tbb boost
for l; do (lib "$l") || exit 1; done; say "done"
