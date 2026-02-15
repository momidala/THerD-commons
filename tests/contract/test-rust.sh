#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/rust"

echo "Generating Rust code..."
../../../scripts/generate-rust.sh ../../../generated/rust

# Copy generated code to src (Rust pattern)
cp ../../../generated/rust/* src/ 2>/dev/null || true

echo "Building Rust test..."
cargo build --release

echo "Running Rust test..."
cargo run --release

echo "PASS: Rust contract test complete"
