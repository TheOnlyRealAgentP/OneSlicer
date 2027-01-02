# The Rust parts of the program (src/platekit, src/toolpaths, src/printers, src/station, src/modelsites, src/pluginkit, src/cadkit with src/solidkit and src/lessons) as one library, built by cargo. Needs the Rust target of the platform (rustup target add ...).
find_program(CARGO_EXECUTABLE cargo HINTS "$ENV{HOME}/.cargo/bin" /usr/lib/sdk/rust-stable/bin REQUIRED)

set(_env)
if (ANDROID)
    set(_triple_arm64-v8a aarch64-linux-android)
    set(_triple_x86_64 x86_64-linux-android)
    set(_triple ${_triple_${ANDROID_ABI}})
    # some crates have C and assembler in them
    string(REPLACE "-" "_" _name "${_triple}")
    set(_tools "${ANDROID_TOOLCHAIN_ROOT}/bin")
    list(APPEND _env "CC_${_name}=${_tools}/${_triple}${ANDROID_PLATFORM_LEVEL}-clang" "AR_${_name}=${_tools}/llvm-ar" "CFLAGS_${_name}=-ffile-prefix-map=$ENV{HOME}=~")
elseif (EMSCRIPTEN)
    set(_triple wasm32-unknown-emscripten)
elseif (NOT CMAKE_CROSSCOMPILING)
    set(_triple "")   # the machine it is built on
endif ()
if (NOT DEFINED _triple)
    message(FATAL_ERROR "oneslicer-rs: no Rust target known for this platform")
endif ()

get_filename_component(_src "${CMAKE_CURRENT_SOURCE_DIR}/.." ABSOLUTE)
set(_out "${CMAKE_CURRENT_BINARY_DIR}/cargo")
set(_args build --release --locked --offline --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml" --target-dir "${_out}")
if (_triple)
    list(APPEND _args --target ${_triple})
endif ()
if (EMSCRIPTEN)
    list(APPEND _args --no-default-features --features design)   # no printers and plugins in a browser
    # A fault in the design tool is answered with a sentence, as elsewhere; in the form of exceptions that the C++ parts have.
    set(_flags " -Cpanic=unwind -Cllvm-args=-wasm-use-legacy-eh")
    # what is fetched over a network is made small. (In a browser the geometry was not faster with "2".)
    foreach (_p cadkit solidkit makers image-webp jpeg-decoder png lessons examples modelsites serde serde_core serde_json ttf-parser)
        list(APPEND _args --config "profile.release.package.${_p}.opt-level='s'")
    endforeach ()
    # Rust's own library has to be built the same way, for faults and for shared memory. The stable compiler only does that when told so
    list(APPEND _env RUSTC_BOOTSTRAP=1)
    list(APPEND _args -Zbuild-std=std,panic_unwind)
    if (CMAKE_CXX_FLAGS MATCHES "-pthread")
        string(APPEND _flags " -Ctarget-feature=+atomics,+bulk-memory")
    endif ()
endif ()
if (MSVC)
    set(_file oneslicer_rs.lib)
else ()
    set(_file liboneslicer_rs.a)
endif ()
set(_library "${_out}/${_triple}/release/${_file}")

file(GLOB_RECURSE _sources CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/src/*.rs" "${_src}/platekit/src/*.rs" "${_src}/examples/src/*.rs" "${_src}/toolpaths/src/*.rs" "${_src}/printers/src/*.rs" "${_src}/station/src/*.rs" "${_src}/modelsites/src/*.rs" "${_src}/pluginkit/src/*.rs" "${_src}/cadkit/src/*.rs" "${_src}/cadkit/lessons/*.json" "${_src}/lessons/src/*.rs" "${_src}/makers/src/*.rs" "${_src}/../resources/makers/recipes/*.json" "${_src}/solidkit/src/*.rs" "${_src}/pluginkit/templates/*.py")
add_custom_command(OUTPUT "${_library}"
    # no paths of the machine it is built on inside the program
    COMMAND ${CMAKE_COMMAND} -E env ${_env} "RUSTFLAGS=--remap-path-prefix=${CMAKE_SOURCE_DIR}=. --remap-path-prefix=$ENV{HOME}=~${_flags}" ${CARGO_EXECUTABLE} ${_args}
    DEPENDS ${_sources} "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml" "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.lock" "${_src}/platekit/Cargo.toml" "${_src}/examples/Cargo.toml" "${_src}/toolpaths/Cargo.toml" "${_src}/printers/Cargo.toml" "${_src}/station/Cargo.toml" "${_src}/modelsites/Cargo.toml" "${_src}/pluginkit/Cargo.toml" "${_src}/cadkit/Cargo.toml" "${_src}/lessons/Cargo.toml" "${_src}/makers/Cargo.toml" "${_src}/solidkit/Cargo.toml"
    COMMENT "Building the Rust parts"
    VERBATIM)
add_custom_target(oneslicer_rs_cargo DEPENDS "${_library}")

add_library(oneslicer_rs INTERFACE)
add_dependencies(oneslicer_rs oneslicer_rs_cargo)
target_link_libraries(oneslicer_rs INTERFACE "${_library}")
if (UNIX AND NOT ANDROID)
    target_link_libraries(oneslicer_rs INTERFACE ${CMAKE_DL_LIBS} pthread)
endif ()

# the same library under the name of each part, with its header
foreach (_part examples platekit toolpaths printers station modelsites pluginkit cadkit)
    add_library(${_part} INTERFACE)
    target_include_directories(${_part} INTERFACE "${_src}/${_part}/include")
    target_link_libraries(${_part} INTERFACE oneslicer_rs)
endforeach ()
