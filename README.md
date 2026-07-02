# THerD Commons

Shared FlatBuffers protocol schema for THerD client-server communication.

## Overview

This repository contains the protocol definition (FlatBuffers schema) used by:
- THerD client (C implementation)
- THerD-Server (Rust implementation)

## Structure

- `schema/` - FlatBuffers schema files (.fbs)
- `docs/` - Protocol specification and evolution history
- `tests/` - Contract tests and golden files for regression
  - `tests/golden/` - C-generated reference binaries (committed)
  - `tests/golden/rust/` - Rust-generated reference binaries (committed)
  - `tests/contract/c/` - C round-trip and golden tests
  - `tests/contract/rust/` - Rust round-trip and golden tests (build.rs regenerates bindings)
- `scripts/` - Code generation scripts for C and Rust

## Usage

Add as submodule to your project:

```bash
git submodule add https://github.com/momidala/THerD-commons.git
git submodule update --init
```

Generate code:

```bash
# C code generation
./scripts/generate-c.sh

# Rust code generation
./scripts/generate-rust.sh
```

## Testing

Run all contract tests with a single entry point:

```bash
./test-all.sh
```

Or run individual test suites:

```bash
cd tests/contract

# C roundtrip + golden regression (requires THerD submodule built)
./test-c.sh

# Rust roundtrip + golden regression (requires flatc on PATH)
./test-rust.sh

# Cross-language C↔Rust compatibility
./test-cross.sh
```

### Golden files

The `tests/golden/` directory contains committed reference binaries used for
regression testing. Each binary encodes a known message:

| File | Contents |
|------|----------|
| `handshake_v1.bin` | `ClientMessage{ClientHandshake{protocol_version=1, client_version="THerD-Client/0.1.0"}}` |
| `state_update_v1.bin` | `ClientMessage{StateUpdate{node_id=42, position={1.5,2.5,3.5}, changed_flags=3}}` |
| `world_metadata_v1.bin` | `ServerMessage{WorldMetadata{world_id="test-world-001", origin={40.7128,-74.006,10.0}}}` |
| `server_handshake_v1_1.bin` | `ServerMessage{ServerHandshake{protocol_version=1, server_version="THerD-Server/0.1.0", accepted=true, player_node_id=42}}` |
| `object_state_change_v1_1.bin` | `ClientMessage{ObjectStateChange{node_id=7, key="color", value="\"red\""}}` |
| `object_state_broadcast_v1_1.bin` | `ServerMessage{ObjectStateBroadcast{node_id=7, key="color", value="\"red\"", source_client_id=1000}}` |

The `tests/golden/rust/` subdirectory contains the same logical messages encoded
by the Rust flatbuffers crate (identical "THRD" file identifier, slightly different
internal layout in some cases but mutually parseable).

Golden files pin the wire format — a failing golden test means the wire format
drifted. Regenerate them only on an intentional wire-format change, using
`scripts/regenerate-golden.sh` (it refuses to overwrite v1.0.0 pins that differ
from the regenerated output unless `--force` is given).

### Prerequisites

- C tests: THerD submodule built (`cmake -B build && cmake --build build`)
- Rust tests: `flatc` on PATH (v25.12+ recommended)
- Cross tests: both of the above

## Schema Evolution

Protocol changes must maintain backward compatibility. See `docs/PROTOCOL_SPEC.md`
for versioning rules. The canonical schema is `schema/therd_protocol.fbs` (v1.1.0).
Archived baselines: `docs/versions/v1.0.0/`, `docs/versions/v1.1.0/`.

## License

MIT License — See LICENSE file for details.
