#!/bin/bash
source "$(dirname "$0")/common.sh"

OUTPUT_DIR="${1:-$REPO_ROOT/generated/rust}"

info "Generating Rust code from FlatBuffers schema..."
info "Schema: $SCHEMA_FILE"
info "Output: $OUTPUT_DIR"

# Check for flatc
if ! command -v flatc &> /dev/null; then
    error "flatc not found. Install FlatBuffers compiler."
    exit 1
fi

# Create output directory
mkdir -p "$OUTPUT_DIR"

# Generate Rust code
flatc --rust -o "$OUTPUT_DIR" "$SCHEMA_FILE"

if [ $? -eq 0 ]; then
    info "Rust code generation complete: $OUTPUT_DIR"
    ls -lh "$OUTPUT_DIR"
else
    error "Rust code generation failed"
    exit 1
fi
