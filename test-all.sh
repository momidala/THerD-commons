#!/bin/bash
# THerD-commons — unified test entry point
#
# Runs all contract tests in order:
#   1. C roundtrip + golden regression
#   2. Rust roundtrip + golden regression
#   3. Cross-language C↔Rust compatibility
#
# Environment:
#   GOLDEN_DIR  Override golden binary directory (default: tests/golden)
#   SKIP_CROSS  Set to 1 to skip cross-language tests (e.g. CI without Rust)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GOLDEN_DIR="${GOLDEN_DIR:-$REPO_ROOT/tests/golden}"
SKIP_CROSS="${SKIP_CROSS:-0}"

source "$REPO_ROOT/scripts/common.sh"

export GOLDEN_DIR

info "========================================"
info "THerD-commons contract tests"
info "golden dir: $GOLDEN_DIR"
info "========================================"

info ""
info "--- C contract tests ---"
bash "$REPO_ROOT/tests/contract/test-c.sh"

info ""
info "--- Rust contract tests ---"
bash "$REPO_ROOT/tests/contract/test-rust.sh"

if [ "$SKIP_CROSS" = "1" ]; then
    warn "SKIP_CROSS=1 — skipping cross-language tests"
else
    info ""
    info "--- Cross-language tests ---"
    bash "$REPO_ROOT/tests/contract/test-cross.sh"
fi

info ""
info "========================================"
info "PASS: all THerD-commons contract tests"
info "========================================"
