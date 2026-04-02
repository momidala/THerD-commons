#!/bin/bash
# THerD Protocol — C contract test runner
#
# Locates flatcc headers and runtime from the THerD submodule, compiles
# test_protocol.c, and runs all test modes.
#
# Environment:
#   GOLDEN_DIR          Override path to golden binary directory
#   THERD_GENERATED_H   Override path to pre-generated C headers directory
#   FLATCC_DIR          Override path to a flatcc source/install prefix.
#                       Sets FLATCC_INCLUDE=$FLATCC_DIR/include and
#                       FLATCC_LIB=$FLATCC_DIR/lib unless those are set
#                       explicitly. Required for CI where flatcc is built
#                       from source (not installed system-wide).
#   FLATCC_INCLUDE      Override path to flatcc include directory
#   FLATCC_LIB          Override path to flatcc library directory
set -euo pipefail

# Save this script's directory before sourcing common.sh (which resets SCRIPT_DIR)
TESTS_CONTRACT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$TESTS_CONTRACT_DIR/../.." && pwd)"
GOLDEN_DIR="${GOLDEN_DIR:-$REPO_ROOT/tests/golden}"

source "$REPO_ROOT/scripts/common.sh"
# Note: common.sh resets SCRIPT_DIR and REPO_ROOT to its own paths.
# Use TESTS_CONTRACT_DIR and REPO_ROOT (re-derived below).
REPO_ROOT="$(cd "$TESTS_CONTRACT_DIR/../.." && pwd)"

# ============================================================================
# Locate flatcc headers and runtime from the THerD submodule
# ============================================================================

THERD_DIR="$REPO_ROOT/../THerD"

# Pre-generated C headers (v1.1.0 headers, backward-compatible for v1.0.0 types)
THERD_GENERATED_H="${THERD_GENERATED_H:-$THERD_DIR/src/protocol/generated}"

# FLATCC_DIR: optional single-prefix override (e.g. CI builds flatcc from
# source). Explicit FLATCC_INCLUDE / FLATCC_LIB take precedence over it.
FLATCC_DIR="${FLATCC_DIR:-}"
if [ -n "$FLATCC_DIR" ]; then
    FLATCC_INCLUDE="${FLATCC_INCLUDE:-$FLATCC_DIR/include}"
    FLATCC_LIB="${FLATCC_LIB:-$FLATCC_DIR/lib}"
fi

# flatcc include/lib from THerD's CMake FetchContent build
FLATCC_INCLUDE="${FLATCC_INCLUDE:-$THERD_DIR/build/_deps/flatcc-src/include}"
FLATCC_LIB="${FLATCC_LIB:-$THERD_DIR/build/_deps/flatcc-src/lib}"

# Validate all paths exist
if [ ! -f "$THERD_GENERATED_H/therd_protocol_builder.h" ]; then
    error "Cannot find pre-generated C headers at: $THERD_GENERATED_H"
    error "Build the THerD submodule first: cd $THERD_DIR && cmake -B build -DTHERD_PLATFORM_DESKTOP=ON && cmake --build build"
    exit 1
fi

if [ ! -d "$FLATCC_INCLUDE/flatcc" ]; then
    error "Cannot find flatcc include directory at: $FLATCC_INCLUDE"
    error "Build the THerD submodule first to fetch flatcc via CMake"
    exit 1
fi

if [ ! -f "$FLATCC_LIB/libflatccrt.a" ]; then
    error "Cannot find flatcc runtime library at: $FLATCC_LIB/libflatccrt.a"
    error "Build the THerD submodule first to build flatcc"
    exit 1
fi

info "Using pre-generated headers: $THERD_GENERATED_H"
info "Using flatcc include:        $FLATCC_INCLUDE"
info "Using flatcc lib:            $FLATCC_LIB"
info "Using golden directory:      $GOLDEN_DIR"

# ============================================================================
# Compile
# ============================================================================

BINARY="/tmp/therd_protocol_c_test_$$"
trap "rm -f $BINARY" EXIT

info "Compiling tests/contract/c/test_protocol.c ..."
gcc \
    -I "$THERD_GENERATED_H" \
    -I "$FLATCC_INCLUDE" \
    "$TESTS_CONTRACT_DIR/c/test_protocol.c" \
    -L "$FLATCC_LIB" \
    -lflatccrt -lm \
    -o "$BINARY"
info "Compile OK"

# ============================================================================
# Run tests
# ============================================================================

export GOLDEN_DIR

info "=== Roundtrip tests ==="
"$BINARY" --mode roundtrip

info "=== Golden file tests ==="
"$BINARY" --mode golden "$GOLDEN_DIR"

info "PASS: C contract tests complete"
