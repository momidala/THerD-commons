#!/bin/bash
# THerD Protocol — Golden binary regeneration
#
# Golden files pin the wire format. They are the drift protection between the
# C client and Rust server: each language reads the other's golden binaries
# and asserts field-level values. Regenerating them REPLACES the pinned wire
# format, which is only legitimate when the wire format is INTENTIONALLY
# changed (a protocol major-version bump or a deliberate re-pin after a
# documented builder-layout change). Never regenerate them to "fix" a failing
# test — a failing golden test means the wire format drifted, which is
# exactly what these files exist to catch.
#
# What this script does:
#   1. Rebuilds the C and Rust contract test binaries.
#   2. Runs each binary's `--mode golden-write` into a staging directory
#      (C binary → C-format files, Rust binary → Rust-format files).
#   3. Diffs the regenerated v1.0.0 files against the committed ones.
#      - Byte-identical: nothing to do for that file.
#      - Different: the file is NOT overwritten unless --force is given.
#        (Regeneration through a different flatcc/flatbuffers version or
#        builder call order can produce different — but wire-compatible —
#        bytes. The committed pin stays authoritative.)
#   4. Installs the v1.1.0 files (server_handshake_v1_1.bin,
#      object_state_change_v1_1.bin, object_state_broadcast_v1_1.bin).
#
# Pinned golden values:
#   handshake_v1.bin                pv=1, cv="THerD-Client/0.1.0"
#   state_update_v1.bin             node_id=42, pos={1.5,2.5,3.5},
#                                   rot={0,~0.7071,0,~0.7071}, flags=3
#   world_metadata_v1.bin           "test-world-001"/"Test World",
#                                   origin={40.7128,-74.006,10.0}, version=1,
#                                   assets=[{models/cube.glb, abc123def456, 1024}]
#   server_handshake_v1_1.bin       pv=1, sv="THerD-Server/0.1.0",
#                                   accepted=true, player_node_id=42
#   object_state_change_v1_1.bin    node_id=7, key="color", value="\"red\""
#   object_state_broadcast_v1_1.bin node_id=7, key="color", value="\"red\"",
#                                   source_client_id=1000
#
# Usage:
#   scripts/regenerate-golden.sh           # install v1.1.0 files, protect v1.0.0
#   scripts/regenerate-golden.sh --force   # overwrite ALL golden files
#
# Environment: same as tests/contract/test-c.sh (THERD_GENERATED_H,
# FLATCC_DIR, FLATCC_INCLUDE, FLATCC_LIB) plus flatc on PATH for Rust.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$SCRIPT_DIR/common.sh"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

GOLDEN_DIR="$REPO_ROOT/tests/golden"
RUST_DIR="$REPO_ROOT/tests/contract/rust"
THERD_DIR="$REPO_ROOT/../THerD"

FORCE=0
if [ "${1:-}" = "--force" ]; then
    FORCE=1
    warn "--force: ALL golden files will be overwritten (v1.0.0 included)"
fi

# ============================================================================
# Tool checks
# ============================================================================

if ! command -v gcc &>/dev/null; then
    error "gcc not found. Install: sudo apt-get install build-essential"
    exit 1
fi
if ! command -v flatc &>/dev/null; then
    error "flatc not found. Install: sudo apt-get install flatbuffers-compiler"
    exit 1
fi
if ! command -v cargo &>/dev/null; then
    error "cargo not found. Install: https://rustup.rs"
    exit 1
fi

# C header / flatcc runtime locations (same resolution as test-c.sh)
THERD_GENERATED_H="${THERD_GENERATED_H:-$THERD_DIR/src/protocol/generated}"
FLATCC_DIR="${FLATCC_DIR:-}"
if [ -n "$FLATCC_DIR" ]; then
    FLATCC_INCLUDE="${FLATCC_INCLUDE:-$FLATCC_DIR/include}"
    FLATCC_LIB="${FLATCC_LIB:-$FLATCC_DIR/lib}"
fi
FLATCC_INCLUDE="${FLATCC_INCLUDE:-$THERD_DIR/build/_deps/flatcc-src/include}"
FLATCC_LIB="${FLATCC_LIB:-$THERD_DIR/build/_deps/flatcc-src/lib}"

if [ ! -f "$THERD_GENERATED_H/therd_protocol_builder.h" ]; then
    error "Pre-generated C headers not found at: $THERD_GENERATED_H"
    error "Build the THerD submodule first, or set THERD_GENERATED_H"
    exit 1
fi
if [ ! -f "$FLATCC_LIB/libflatccrt.a" ]; then
    error "flatcc runtime not found at: $FLATCC_LIB/libflatccrt.a"
    error "Build the THerD submodule first, or set FLATCC_DIR / FLATCC_LIB"
    exit 1
fi

# ============================================================================
# Build test binaries
# ============================================================================

C_BINARY="/tmp/therd_golden_regen_c_$$"
STAGE="$(mktemp -d /tmp/therd_golden_regen_XXXXXX)"
trap 'rm -f "$C_BINARY"; rm -rf "$STAGE"' EXIT

info "Compiling C contract test binary ..."
gcc \
    -I "$THERD_GENERATED_H" \
    -I "$FLATCC_INCLUDE" \
    "$REPO_ROOT/tests/contract/c/test_protocol.c" \
    -L "$FLATCC_LIB" \
    -lflatccrt -lm \
    -o "$C_BINARY"

info "Building Rust contract test binary (flatc regenerates bindings) ..."
(cd "$RUST_DIR" && cargo build --quiet)
RUST_BINARY="$RUST_DIR/target/debug/therd-protocol-test"

# ============================================================================
# Stage regenerated files
# ============================================================================

mkdir -p "$STAGE/c" "$STAGE/rust"

info "C golden-write → $STAGE/c"
"$C_BINARY" --mode golden-write "$STAGE/c"

info "Rust golden-write → $STAGE/rust"
"$RUST_BINARY" --mode golden-write "$STAGE/rust"

# ============================================================================
# Install with v1.0.0 protection
# ============================================================================

V1_0_FILES="handshake_v1.bin state_update_v1.bin world_metadata_v1.bin"
V1_1_FILES="server_handshake_v1_1.bin object_state_change_v1_1.bin object_state_broadcast_v1_1.bin"

install_set() {
    local src_dir="$1" dst_dir="$2"

    for f in $V1_0_FILES; do
        if [ ! -f "$dst_dir/$f" ]; then
            info "NEW      $dst_dir/$f"
            cp "$src_dir/$f" "$dst_dir/$f"
        elif cmp -s "$src_dir/$f" "$dst_dir/$f"; then
            info "IDENTICAL $dst_dir/$f (regeneration reproduces committed bytes)"
        elif [ "$FORCE" -eq 1 ]; then
            warn "OVERWRITE $dst_dir/$f (--force; wire pin REPLACED)"
            cp "$src_dir/$f" "$dst_dir/$f"
        else
            warn "PROTECTED $dst_dir/$f — regenerated bytes differ from the"
            warn "          committed pin; keeping the committed file."
            warn "          (Use --force only for an intentional re-pin.)"
        fi
    done

    for f in $V1_1_FILES; do
        cp "$src_dir/$f" "$dst_dir/$f"
        info "INSTALLED $dst_dir/$f"
    done
}

info "--- C-format golden files ($GOLDEN_DIR) ---"
install_set "$STAGE/c" "$GOLDEN_DIR"

info "--- Rust-format golden files ($GOLDEN_DIR/rust) ---"
install_set "$STAGE/rust" "$GOLDEN_DIR/rust"

info "Done. Verify with: ./test-all.sh"
