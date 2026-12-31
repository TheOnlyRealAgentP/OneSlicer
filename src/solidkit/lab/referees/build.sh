#!/usr/bin/env bash
# Builds the referees against the libraries in the folder REF (manifold, tbb, occt). Nothing of this is shipped.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ref=${REF:?set REF to the folder with the libraries to compare with}
mkdir -p "$ref/bin"
if [ -d "$ref/manifold" ] && { [ "${1:-all}" = all ] || [ "$1" = manifold ]; }; then
  /usr/bin/g++ -std=c++17 -O3 -DNDEBUG -DMANIFOLD_PAR=1 -I"$ref/manifold/include" -I"$ref/tbb/include" "$here/referee_manifold.cpp" -o "$ref/bin/referee_manifold" \
    -L"$ref/manifold/lib64" -L"$ref/manifold/lib" -L"$ref/tbb/lib64" -L"$ref/tbb/lib" -lmanifold -ltbb -Wl,-rpath,"$ref/tbb/lib64:$ref/tbb/lib"
  echo "referee_manifold built"
fi
if [ -d "$ref/occt" ] && [ -f "$here/referee_occt.cpp" ] && { [ "${1:-all}" = all ] || [ "$1" = occt ]; }; then
  inc=$(dirname "$(find "$ref/occt" -name BRepAlgoAPI_Fuse.hxx | head -1)")
  lib=$(dirname "$(find "$ref/occt" -name libTKernel.a | head -1)")
  for r in occt change; do
  /usr/bin/g++ -std=c++17 -O2 -I"$inc" "$here/referee_$r.cpp" -o "$ref/bin/referee_$r" -L"$lib" \
    -Wl,--start-group -lTKFillet -lTKOffset -lTKBool -lTKBO -lTKPrim -lTKMesh -lTKShHealing -lTKTopAlgo -lTKGeomAlgo -lTKBRep -lTKGeomBase -lTKG3d -lTKG2d -lTKMath -lTKernel -Wl,--end-group -lpthread -ldl
  done
  echo "referee_occt built"
fi
