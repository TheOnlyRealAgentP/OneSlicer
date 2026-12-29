# The Rust library src/toolpaths, built by cargo. Needs the Rust target of the platform (rustup target add ...).
find_program(CARGO_EXECUTABLE cargo HINTS "$ENV{HOME}/.cargo/bin" /usr/lib/sdk/rust-stable/bin REQUIRED)

if (ANDROID)
    set(_triple_arm64-v8a aarch64-linux-android)
    set(_triple_x86_64 x86_64-linux-android)
    set(_triple ${_triple_${ANDROID_ABI}})
elseif (EMSCRIPTEN)
    set(_triple wasm32-unknown-emscripten)
elseif (NOT CMAKE_CROSSCOMPILING)
    set(_triple "")   # the machine it is built on
endif ()
if (NOT DEFINED _triple)
    message(FATAL_ERROR "toolpaths: no Rust target known for this platform")
endif ()

set(_out "${CMAKE_CURRENT_BINARY_DIR}/cargo")
set(_args build --release --locked --offline --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml" --target-dir "${_out}")
if (_triple)
    list(APPEND _args --target ${_triple})
endif ()
if (MSVC)
    set(_name toolpaths.lib)
else ()
    set(_name libtoolpaths.a)
endif ()
set(_library "${_out}/${_triple}/release/${_name}")

file(GLOB _sources CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/src/*.rs")
add_custom_command(OUTPUT "${_library}"
    # no paths of the machine it is built on inside the program
    COMMAND ${CMAKE_COMMAND} -E env "RUSTFLAGS=--remap-path-prefix=${CMAKE_SOURCE_DIR}=. --remap-path-prefix=$ENV{HOME}=~" ${CARGO_EXECUTABLE} ${_args}
    DEPENDS ${_sources} "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml" "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.lock"
    COMMENT "Building toolpaths (Rust)"
    VERBATIM)
add_custom_target(toolpaths_cargo DEPENDS "${_library}")

add_library(toolpaths INTERFACE)
add_dependencies(toolpaths toolpaths_cargo)
target_include_directories(toolpaths INTERFACE "${CMAKE_CURRENT_SOURCE_DIR}/include")
target_link_libraries(toolpaths INTERFACE "${_library}")
if (UNIX AND NOT ANDROID)
    target_link_libraries(toolpaths INTERFACE ${CMAKE_DL_LIBS} pthread)
endif ()
