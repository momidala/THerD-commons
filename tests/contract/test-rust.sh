#!/bin/bash
# THerD Protocol — Rust contract test runner
#
# Runs the Rust contract tests. build.rs regenerates the FlatBuffers Rust
# bindings at build time via flatc (must be on PATH).
#
# Environment:
#   GOLDEN_DIR  Override path to golden binary directory
set -euo pipefail

TESTS_CONTRACT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$TESTS_CONTRACT_DIR/../.." && pwd)"
GOLDEN_DIR="${GOLDEN_DIR:-$REPO_ROOT/tests/golden}"
RUST_DIR="$TESTS_CONTRACT_DIR/rust"

source "$REPO_ROOT/scripts/common.sh"
REPO_ROOT="$(cd "$TESTS_CONTRACT_DIR/../.." && pwd)"

# ============================================================================
# Validate flatc availability
# ============================================================================

if ! command -v flatc &>/dev/null; then
    error "flatc not found — install with:"
    error "  sudo apt-get install flatbuffers-compiler"
    error "or download from https://github.com/google/flatbuffers/releases"
    exit 1
fi

FLATC_VERSION="$(flatc --version 2>&1 | head -1)"
info "Using $FLATC_VERSION"

# ============================================================================
# Build and run
# ============================================================================

info "Building Rust contract tests (build.rs generates bindings) ..."
cd "$RUST_DIR"
cargo build 2>&1

info "=== Running Rust contract tests ==="
export GOLDEN_DIR
cargo run -- 2>&1

info "PASS: Rust contract tests complete"
