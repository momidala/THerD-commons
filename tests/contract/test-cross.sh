#!/usr/bin/env bash
# Cross-language round-trip test: C <-> Rust FlatBuffers interoperability
#
# Step 1: C test writes /tmp/therd_osc_c.bin (ObjectStateChange)
# Step 2: Rust test reads C file, writes /tmp/therd_osb_rust.bin (ObjectStateBroadcast)
# Step 3: Second C run reads Rust-written file (Test 5)
#
# This proves wire-format interoperability between the C client and Rust server.
set -e
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

echo "--- Cross-language round-trip test ---"
echo ""
echo "Step 1: C test (writes /tmp/therd_osc_c.bin)..."
./test-c.sh

echo ""
echo "Step 2: Rust test (reads C file, writes /tmp/therd_osb_rust.bin)..."
./test-rust.sh

echo ""
echo "Step 3: C test again (reads Rust-written file via Test 5)..."
./test-c.sh

echo ""
echo "Cross-language round-trip: PASS"
