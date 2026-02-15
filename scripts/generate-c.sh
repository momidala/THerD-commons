#!/bin/bash
source "$(dirname "$0")/common.sh"

OUTPUT_DIR="${1:-$REPO_ROOT/generated/c}"

info "Generating C code from FlatBuffers schema..."
info "Schema: $SCHEMA_FILE"
info "Output: $OUTPUT_DIR"

# Check for flatcc
if ! command -v flatcc &> /dev/null; then
    error "flatcc not found. Install flatcc v0.6.1 or later."
    exit 1
fi

# Create output directory
mkdir -p "$OUTPUT_DIR"

# Generate C code
flatcc -a -o "$OUTPUT_DIR" "$SCHEMA_FILE"

if [ $? -eq 0 ]; then
    info "C code generation complete: $OUTPUT_DIR"
    ls -lh "$OUTPUT_DIR"
else
    error "C code generation failed"
    exit 1
fi
