# THerD-commons - Shared Protocol Schema

**Component:** Cross-language protocol definitions
**Language:** FlatBuffers schema (.fbs)
**Purpose:** Single source of truth for client-server communication
**Organization:** Momidala Consulting, LLC

## Auto-Load Context

Before working on this component, read these files:

@../INTEGRATION.md - How protocol fits in the platform
@../INTERFACES.md - Complete protocol specification
@CONTEXT.md - Schema architecture and design decisions

## Component Overview

THerD-commons defines the contract between all THerD components:
- **Binary Protocol** - Client-server messages (FlatBuffers)
- **World Package Schema** - manifest.json structure
- **Code Generation** - Build-time bindings (C, Rust, Python, TypeScript)
- **Contract Testing** - Cross-language validation

**Why FlatBuffers?**
- Zero-copy deserialization (critical for 60Hz client updates)
- Cross-language support (C, Rust, Python, TypeScript)
- Backward/forward compatibility (schema evolution)
- Binary format (smaller than JSON, faster than protobuf)
- Strongly typed (compile-time validation)

## Working in This Repo

**Schema work** (here):
- Edit schema/therd_protocol.fbs
- Update contract tests
- Version the schema (semantic versioning)
- Document breaking changes

**Planning work** (parent repo):
- `cd ../` to THerD-platform root
- Protocol changes planned as integration phases
- Breaking changes coordinated across components

**Consumer updates** (other repos):
- THerD/ - Regenerate C headers
- THerD-Server/ - Regenerate Rust code
- Aria-Studio/ - Regenerate Python/TypeScript bindings

## Schema Files

**Primary schema:** `schema/therd_protocol.fbs`

Core message types:
```flatbuffers
// Primitives (matching C structs exactly)
struct Vec3 { x:float; y:float; z:float; }
struct Quat { x:float; y:float; z:float; w:float; }
struct GpsPosition { latitude:double; longitude:double; altitude:double; }

// Client → Server (union name: ClientPayload)
union ClientPayload {
  ClientHandshake,
  JoinWorld,
  StateUpdate,
  LeaveWorld,
  ObjectStateChange     // v1.1.0: discrete script state change (setState)
}

// Server → Client (union name: ServerPayload)
union ServerPayload {
  ServerHandshake,      // v1.1.0: adds player_node_id (server-assigned player node, 0 = none)
  WorldMetadata,
  WorldStateSnapshot,
  StateBroadcast,
  RtkCorrection,
  ServerError,
  ObjectStateBroadcast  // v1.1.0: server relays ObjectStateChange to other clients
}
```

## Integration Points

**Consumed by:**
- **THerD Client (C)** - Generated headers via flatcc
- **THerD-Server (Rust)** - Generated code via flatc
- **Aria-Studio (Python)** - Python bindings: REQUIRED — not yet implemented
- **TypeScript (test tooling)** - TypeScript bindings: REQUIRED — not yet implemented

**Build integration:**

C (CMake) — build-time generation via CMake FetchContent flatcc:
```cmake
add_custom_command(
  OUTPUT ${CMAKE_BINARY_DIR}/generated/protocol/therd_protocol_builder.h
  COMMAND flatcc -a -o ${CMAKE_BINARY_DIR}/generated/protocol
          ${THERD_COMMONS}/schema/therd_protocol.fbs
  DEPENDS ${THERD_COMMONS}/schema/therd_protocol.fbs
)
```

Rust (build.rs) — flatc regenerates at build time:
```rust
// tests/contract/rust/build.rs
Command::new("flatc")
    .args(["--rust", "-o", &out_dir, schema_str])
    .status()
    .expect("flatc not found");
```

## Versioning Strategy

**Semantic versioning:**
- **Major** - Breaking changes (remove field, change type, incompatible behavior)
- **Minor** - New features (add optional field, new message type)
- **Patch** - Documentation only (no code changes)

**Current version:** v1.1.0 (embedded in handshake messages)

**Version enforcement:**
- Major version mismatch → server disconnects client with error
- Minor version mismatch → log warning, continue with degraded features

## Breaking Change Process

When making breaking changes:

1. **Plan coordination** (in ../THerD-platform/.planning/)
   - Document why breaking change is needed
   - Plan simultaneous client/server updates

2. **Update schema** (here)
   - Increment major version
   - Update schema/therd_protocol.fbs
   - Archive old version to schema/archive/v0/

3. **Update consumers** (other repos)
   - THerD/ - Regenerate C code, update usage
   - THerD-Server/ - Regenerate Rust code, update usage
   - Update contract tests

4. **Deploy** (coordinated)
   - Deploy server first (rejects old clients)
   - Release updated client
   - Monitor version mismatches

## Contract Testing

**Location:** `tests/contract/`

Run all tests:
```bash
./test-c.sh       # C code generation + serialization
./test-rust.sh    # Rust code generation + serialization
./test-cross.sh   # C writes → Rust reads, Rust writes → C reads
```

**What tests validate:**
- Schema compiles in all languages
- Binary format is compatible across languages
- Serialization/deserialization round-trips correctly
- Version fields are present and correct

**CI integration:**
- Run contract tests on every schema change
- Block PRs if tests fail
- Prevent client/server drift

## Development Workflow

**When adding optional field:**
```flatbuffers
table ClientHandshake {
  protocol_version: uint32;
  client_version: string;
  new_field: int = 0;  // Optional with default — append only
}
```
(Real v1.1.0 example: `ServerHandshake.player_node_id: uint32` was appended
this way — old clients read 0, new clients get their assigned player node.)
- Minor version bump (backward compatible)
- Old clients: omit field (defaults to 0)
- New clients: can use field
- Server handles both

**When adding new message type:**
```flatbuffers
union ClientPayload {
  ClientHandshake,
  JoinWorld,
  StateUpdate,
  LeaveWorld,
  ObjectStateChange,
  NewMessageType  // New optional message — append only, never reorder
}
```
- Minor version bump (backward compatible)
- Old clients: never send NewMessageType
- Server: ignores unknown message types

**When removing field (BREAKING):**
- Major version bump required
- Coordinate with client/server teams
- Deploy server first to reject old clients
- Archive old schema version

## World Package Schema

**manifest.json schema** (not FlatBuffers):

Required fields:
```json
{
  "name": "world-name",
  "version": "1.0.0",
  "entry_script": "scripts/main.grav"
}
```

Optional fields:
```json
{
  "author": "Artist Name",
  "description": "World description",
  "min_therd_version": "1.0.0",
  "gps_origin": { "latitude": 37.7749, "longitude": -122.4194, "altitude": 0.0 },
  "slam_origin": { "marker_id": 0, "marker_size": 0.165, "marker_family": "tag36h11" },
  "assets": { "models": [...], "textures": [...], "audio": [...] },
  "libraries": [...]
}
```

See ../INTERFACES.md for complete specification.

## Dependencies

**Build-time:**
- FlatBuffers compiler (flatc) v2.0+
- flatcc (C code generator) v0.6+

**Runtime (generated code only):**
- C: flatcc runtime library
- Rust: flatbuffers crate
- Python: flatbuffers package
- TypeScript: flatbuffers npm package

**No runtime dependency on schema:**
- Schema only needed at build time
- Generated code is self-contained

## Best Practices

**Schema evolution:**
- Never remove or rename existing fields
- Add new fields as optional with defaults
- Use new message types for new features
- Maintain old message types (or increment major version)

**Documentation:**
- Document all fields in schema comments
- Explain units (meters, degrees, milliseconds)
- Note platform differences (C structs vs Rust types)

**Testing:**
- Add contract tests for new message types
- Test cross-language compatibility
- Validate version negotiation

## Licensing

MIT licensed - must remain unencumbered (Momidala project requirement)
