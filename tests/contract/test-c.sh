#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"

echo "Generating C code..."
../../scripts/generate-c.sh ../../generated/c

echo "Building C test..."
gcc -I../../generated/c -o test-c c/test_protocol.c

echo "Running C test..."
./test-c

rm -f test-c
echo "PASS: C contract test complete"
