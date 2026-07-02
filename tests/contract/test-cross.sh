#!/bin/bash
# THerD Protocol — Cross-language compatibility test
#
# Verifies that C-generated and Rust-generated FlatBuffers binaries are
# mutually parseable:
#   Phase 1: Rust binary    → C reads it
#   Phase 2: C binary       → Rust reads it
#
# Requires both the C test binary (compiled here) and the Rust test binary
# (cargo build) to be available.
#
# Environment:
#   GOLDEN_DIR          Override golden directory (default: tests/golden)
#   THERD_GENERATED_H   Override pre-generated C headers path
#   FLATCC_INCLUDE      Override flatcc include path
#   FLATCC_LIB          Override flatcc lib path
set -euo pipefail

TESTS_CONTRACT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$TESTS_CONTRACT_DIR/../.." && pwd)"
GOLDEN_DIR="${GOLDEN_DIR:-$REPO_ROOT/tests/golden}"
RUST_DIR="$TESTS_CONTRACT_DIR/rust"
THERD_DIR="$REPO_ROOT/../THerD"

source "$REPO_ROOT/scripts/common.sh"
REPO_ROOT="$(cd "$TESTS_CONTRACT_DIR/../.." && pwd)"

# Validate flatc
if ! command -v flatc &>/dev/null; then
    error "flatc not found — required for Rust code generation"
    error "  sudo apt-get install flatbuffers-compiler"
    exit 1
fi

# ============================================================================
# Locate C build dependencies
# ============================================================================

THERD_GENERATED_H="${THERD_GENERATED_H:-$THERD_DIR/src/protocol/generated}"
FLATCC_INCLUDE="${FLATCC_INCLUDE:-$THERD_DIR/build/_deps/flatcc-src/include}"
FLATCC_LIB="${FLATCC_LIB:-$THERD_DIR/build/_deps/flatcc-src/lib}"

if [ ! -f "$THERD_GENERATED_H/therd_protocol_builder.h" ]; then
    error "Pre-generated C headers not found at: $THERD_GENERATED_H"
    error "Build THerD submodule first (cmake + cmake --build)"
    exit 1
fi

# ============================================================================
# Build C test binary
# ============================================================================

C_BINARY="/tmp/therd_cross_test_c_$$"
trap "rm -f $C_BINARY" EXIT

info "Compiling C test binary ..."
gcc \
    -I "$THERD_GENERATED_H" \
    -I "$FLATCC_INCLUDE" \
    "$TESTS_CONTRACT_DIR/c/test_protocol.c" \
    -L "$FLATCC_LIB" \
    -lflatccrt -lm \
    -o "$C_BINARY"
info "C compile OK"

# ============================================================================
# Build Rust test binary
# ============================================================================

info "Building Rust test binary (flatc regenerates bindings) ..."
cd "$RUST_DIR"
cargo build 2>&1
RUST_BINARY="$RUST_DIR/target/debug/therd-protocol-test"

if [ ! -f "$RUST_BINARY" ]; then
    error "Rust binary not found at: $RUST_BINARY"
    exit 1
fi
info "Rust binary: $RUST_BINARY"

# ============================================================================
# Create shared temp dir for cross-test binaries
# ============================================================================

CROSS_DIR="$(mktemp -d /tmp/therd_cross_XXXXXX)"
CROSS_DIR_SAVED="$CROSS_DIR"
trap "rm -rf $CROSS_DIR_SAVED; rm -f $C_BINARY" EXIT
info "Cross-test staging dir: $CROSS_DIR"

# ============================================================================
# Phase 1: Rust writes → C reads
# ============================================================================

info "=== Phase 1: Rust writes binaries ==="
export GOLDEN_DIR
"$RUST_BINARY" --mode cross-write "$CROSS_DIR"

info "=== Phase 1: C reads Rust-generated binaries ==="
"$C_BINARY" --mode cross-read-rust "$CROSS_DIR"

# ============================================================================
# Phase 2: C writes → Rust reads
# ============================================================================

info "=== Phase 2: C writes binaries ==="
"$C_BINARY" --mode cross-write "$CROSS_DIR"

info "=== Phase 2: Rust reads C-generated binaries ==="
"$RUST_BINARY" --mode cross-read "$CROSS_DIR"

info "PASS: cross-language compatibility tests complete"
