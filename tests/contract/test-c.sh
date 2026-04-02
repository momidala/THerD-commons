#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"

# FLATCC_DIR: optional path to flatcc source/install directory.
# If set, use its include/ and lib/ directories.
# If unset, assume flatcc headers and libflatccrt.a are on system paths.
FLATCC_DIR="${FLATCC_DIR:-}"

FLATCC_INCLUDE_FLAGS="-I../../generated/c"
FLATCC_LINK_FLAGS=""
if [ -n "${FLATCC_DIR}" ]; then
    FLATCC_INCLUDE_FLAGS="${FLATCC_INCLUDE_FLAGS} -I${FLATCC_DIR}/include"
    FLATCC_LINK_FLAGS="-L${FLATCC_DIR}/lib -lflatccrt"
fi

echo "Generating C code..."
../../scripts/generate-c.sh ../../generated/c

echo "Building C test..."
# shellcheck disable=SC2086
gcc ${FLATCC_INCLUDE_FLAGS} -o test-c c/test_protocol.c ${FLATCC_LINK_FLAGS}

echo "Running C test..."
./test-c

rm -f test-c
echo "PASS: C contract test complete"
