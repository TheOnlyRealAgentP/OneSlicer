# shellcheck shell=bash disable=SC2034  # these are for the scripts that source this file
# Compiler settings for one kind of build, sourced by deps.sh and engine.sh. $1: mt | st | mt64 | host
# One kind of exceptions everywhere (WebAssembly's own, in the older form that every Chrome since 95 knows), threads only where the page may have shared memory.
_emsdk=${SLICERS:-$HOME/tablet-ports/slicers}/env/emsdk
EMCMAKE='' EMCONFIGURE='' EMMAKE='' AUTOHOST='' TBBOPT='' B2="toolset=gcc" FLAGS="-O3 -DNDEBUG"
# no paths of the machine it is built on inside the program: they carry the name of its user (messages of Boost, CGAL and NLopt name their files)
FLAGS="$FLAGS -ffile-prefix-map=$HOME=home -ffile-prefix-map=${SLICERS:-$HOME/tablet-ports/slicers}=."
if [ "$1" != host ]; then
  # the cache is in build/, not in env/: Emscripten empties it when it is called by another path, and env/ may be a link that several folders share
  export EM_CONFIG=$_emsdk/.emscripten EMSDK=$_emsdk EM_CACHE=${SLICERS:-$HOME/tablet-ports/slicers}/build/em-cache-$1 EMSDK_PYTHON=/usr/bin/python3 EMCC_CORES=${JOBS:-4}
  export PATH=$_emsdk/upstream/emscripten:$_emsdk/upstream/bin:$PATH EM_COMPILER_WRAPPER=${EM_COMPILER_WRAPPER-ccache} CCACHE_DIR=${SLICERS:-$HOME/tablet-ports/slicers}/env/ccache CCACHE_MAXSIZE=15G
  EMCMAKE=emcmake EMCONFIGURE=emconfigure EMMAKE=emmake AUTOHOST="--host=wasm32-unknown-emscripten --build=x86_64-pc-linux-gnu" B2="toolset=clang-24"
  FLAGS="$FLAGS -fwasm-exceptions -sSUPPORT_LONGJMP=wasm -sWASM_LEGACY_EXCEPTIONS=1"
  case $1 in mt) FLAGS="$FLAGS -pthread";; mt64) FLAGS="$FLAGS -pthread -sMEMORY64=1"; AUTOHOST="--host=wasm64-unknown-emscripten --build=x86_64-pc-linux-gnu";; st) FLAGS="$FLAGS -DBOOST_HAS_THREADS -DBOOST_HAS_PTHREADS"; TBBOPT="-DEMSCRIPTEN_WITHOUT_PTHREAD=true";; *) echo "unknown kind $1" >&2; exit 2;; esac
fi
