cmake_minimum_required(VERSION 3.16)

project(mgrapp LANGUAGES NONE)

# Use a plain bin directory so the project does not require a C compiler.
set(CMAKE_INSTALL_BINDIR "bin" CACHE PATH "Installation directory for executables")

find_program(CARGO_EXECUTABLE cargo)
if(NOT CARGO_EXECUTABLE)
    message(FATAL_ERROR "cargo was not found in PATH")
endif()

find_program(RUSTC_EXECUTABLE rustc)
if(NOT RUSTC_EXECUTABLE)
    message(FATAL_ERROR "rustc was not found in PATH")
endif()

execute_process(
    COMMAND "${RUSTC_EXECUTABLE}" --version
    OUTPUT_VARIABLE RUSTC_VERSION_OUTPUT
    OUTPUT_STRIP_TRAILING_WHITESPACE
    RESULT_VARIABLE RUSTC_VERSION_RESULT
)
if(NOT RUSTC_VERSION_RESULT EQUAL 0)
    message(FATAL_ERROR "Failed to run ${RUSTC_EXECUTABLE} --version")
endif()

if(NOT RUSTC_VERSION_OUTPUT MATCHES "^rustc ([0-9]+\\.[0-9]+\\.[0-9]+)")
    message(FATAL_ERROR "Unable to parse rustc version: ${RUSTC_VERSION_OUTPUT}")
endif()
set(RUSTC_VERSION "${CMAKE_MATCH_1}")

set(MGRAP_MIN_RUST_VERSION "1.98")

if(RUSTC_VERSION VERSION_LESS "${MGRAP_MIN_RUST_VERSION}")
    message(FATAL_ERROR
        "Rust ${RUSTC_VERSION} is too old; version ${MGRAP_MIN_RUST_VERSION} or newer is required"
    )
endif()

set(CARGO_TARGET_DIR "${CMAKE_BINARY_DIR}/cargo-target")
set(MGRAP_BINARY "${CARGO_TARGET_DIR}/release/mgrapp${CMAKE_EXECUTABLE_SUFFIX}")

set(MGRAP_CARGO_BUILD_ARGS
    build
    --release
    --locked
    --manifest-path "${CMAKE_SOURCE_DIR}/Cargo.toml"
    --target-dir "${CARGO_TARGET_DIR}"
)

# Support for cross-compiling via an explicit Rust target triple.
# This can be passed with -DMGRAP_RUST_TARGET=<triple>, or via the standard
# CARGO_BUILD_TARGET environment variable.
if(NOT DEFINED MGRAP_RUST_TARGET AND DEFINED ENV{CARGO_BUILD_TARGET})
    set(MGRAP_RUST_TARGET "$ENV{CARGO_BUILD_TARGET}")
endif()
if(MGRAP_RUST_TARGET)
    list(APPEND MGRAP_CARGO_BUILD_ARGS --target "${MGRAP_RUST_TARGET}")
    set(MGRAP_BINARY
        "${CARGO_TARGET_DIR}/${MGRAP_RUST_TARGET}/release/mgrapp${CMAKE_EXECUTABLE_SUFFIX}"
    )
endif()

file(GLOB_RECURSE MGRAP_RUST_SOURCES CONFIGURE_DEPENDS "${CMAKE_SOURCE_DIR}/src/*.rs")

add_custom_command(
    OUTPUT "${MGRAP_BINARY}"
    COMMAND "${CARGO_EXECUTABLE}" ${MGRAP_CARGO_BUILD_ARGS}
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
    DEPENDS
        "${CMAKE_SOURCE_DIR}/Cargo.toml"
        "${CMAKE_SOURCE_DIR}/Cargo.lock"
        ${MGRAP_RUST_SOURCES}
    COMMENT "Building mgrapp with Cargo"
    VERBATIM
)

add_custom_target(mgrapp ALL DEPENDS "${MGRAP_BINARY}")

install(PROGRAMS "${MGRAP_BINARY}" DESTINATION "${CMAKE_INSTALL_BINDIR}")
