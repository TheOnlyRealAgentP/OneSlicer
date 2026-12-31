# The program for STEP files: one thread, a memory of its own (../engine.sh step).
cmake_minimum_required(VERSION 3.22)
project(web_step CXX)
set(CMAKE_CXX_STANDARD 17)
set(DEPS "" CACHE PATH "Libraries made by ../deps.sh, with occt")
find_package(OpenCASCADE CONFIG REQUIRED PATHS "${DEPS}/lib/cmake/occt" NO_DEFAULT_PATH NO_CMAKE_FIND_ROOT_PATH)
add_executable(step step.cpp)
target_include_directories(step SYSTEM PRIVATE "${OpenCASCADE_INCLUDE_DIR}")
target_link_libraries(step PRIVATE TKDESTEP TKXCAF TKMesh)
target_link_options(step PRIVATE -O2 -sMODULARIZE=1 -sEXPORT_ES6=1 -sEXPORT_NAME=createStep -sENVIRONMENT=worker,node -sALLOW_MEMORY_GROWTH=1 -sMAXIMUM_MEMORY=4GB -sINITIAL_MEMORY=32MB -sSTACK_SIZE=8MB
    -sFORCE_FILESYSTEM=1 -sEXPORTED_RUNTIME_METHODS=FS,ccall,HEAPU8 -sINCOMING_MODULE_JS_API=wasmMemory,instantiateWasm,onProgress,print,printErr,onAbort,locateFile -sASSERTIONS=0)
set_target_properties(step PROPERTIES SUFFIX ".mjs")
