# THerD-commons Context

**Component:** Shared Protocol Schema
**Language:** FlatBuffers schema (.fbs)
**Purpose:** Define client-server communication contract

## Architecture Decisions

**Why FlatBuffers?**
- Zero-copy deserialization (critical for 60Hz client updates)
- Cross-language support (C, Rust, Python, TypeScript)
- Backward/forward compatibility (schema evolution)
- Binary format (smaller than JSON, faster than protobuf)
- Strongly typed (compile-time validation)

**Why Shared Schema Repository?**
- Single source of truth for protocol
- Versioned releases (breaking changes coordinated)
- Contract testing (C ↔ Rust compatibility validation)
- Code generation at build time (no manual serialization)

**Schema-First Development:**
- Update schema first, then implementations
- Breaking changes increment major version
- Contract tests prevent drift between client/server

## Key Responsibilities

- **Protocol Definition:** Binary message formats
  - ClientPayload union (ClientHandshake, JoinWorld, StateUpdate, LeaveWorld, ObjectStateChange)
  - ServerPayload union (ServerHandshake, WorldMetadata, WorldStateSnapshot, StateBroadcast, RtkCorrection, ServerError, ObjectStateBroadcast)
  - Envelope tables (ClientMessage, ServerMessage) wrapping the unions
  - Primitive types (Vec3, Quat, GpsPosition)

- **World Package Schema:** manifest.json structure
  - Required fields (name, version, entry_script)
  - Optional fields (gps_origin, slam_origin, assets)
  - Validation rules (semantic versioning, path traversal prevention)

- **Code Generation:** FlatBuffers compilers
  - C headers (flatcc) for THerD client — IMPLEMENTED (CMake build-time)
  - Rust code (flatc) for THerD-Server — IMPLEMENTED (build.rs)
  - Python bindings (flatc) for Aria-Studio — REQUIRED, not yet implemented
  - TypeScript definitions (flatc) for testing — REQUIRED, not yet implemented

## Integration

**Build-Time Code Generation:**

**C (THerD client) — build-time generation via CMake FetchContent flatcc:**
```cmake
# CMakeLists.txt
add_custom_command(
  OUTPUT ${CMAKE_BINARY_DIR}/generated/protocol/therd_protocol_builder.h
  COMMAND flatcc -a -o ${CMAKE_BINARY_DIR}/generated/protocol
          ${THERD_COMMONS}/schema/therd_protocol.fbs
  DEPENDS ${THERD_COMMONS}/schema/therd_protocol.fbs
)
```

**Rust (contract tests) — flatc regenerates at build time:**
```rust
// tests/contract/rust/build.rs
fn main() {
    let schema = /* path to therd_protocol.fbs */;
    Command::new("flatc")
        .args(["--rust", "-o", &out_dir, schema])
        .status()
        .expect("flatc not found");
}
```

**Protocol Contract:** Defined in `schema/therd_protocol.fbs`
- See: `../INTERFACES.md` for complete protocol specification
- Version compatibility rules enforce major version matching

**Planning:** Managed from `THerD-platform/.planning/`
- Protocol changes planned as integration phases
- Component-specific context documented here

## Schema Files

**Location:** `schema/therd_protocol.fbs`

**Core Types:**
```flatbuffers
// Primitives (matching C structs)
struct Vec3 {
  x: float;
  y: float;
  z: float;
}

struct Quat {
  x: float;
  y: float;
  z: float;
  w: float;
}

struct GpsPosition {
  latitude: double;
  longitude: double;
  altitude: double;
  // No accuracy field — accuracy is not in the protocol schema (v1.0.0 or v1.1.0)
}

// Client → Server messages (union name: ClientPayload)
union ClientPayload {
  ClientHandshake,
  JoinWorld,
  StateUpdate,
  LeaveWorld,
  ObjectStateChange     // v1.1.0: discrete script state change (setState)
}

// Server → Client messages (union name: ServerPayload)
union ServerPayload {
  ServerHandshake,      // v1.1.0: adds player_node_id (0 = no player node)
  WorldMetadata,
  WorldStateSnapshot,
  StateBroadcast,
  RtkCorrection,
  ServerError,
  ObjectStateBroadcast  // v1.1.0: server relays ObjectStateChange to other clients
}
```

**Version Compatibility:**
- Schema version embedded in handshake messages
- Major version mismatch → disconnect with error
- Minor version mismatch → log warning, continue with degraded features

## Contract Testing

**Location:** `tests/contract/`

**C Test:**
```bash
./test-c.sh
# Compiles schema → generates C code → serializes message → validates binary
```

**Rust Test:**
```bash
./test-rust.sh
# Compiles schema → generates Rust code → serializes message → validates binary
```

**Cross-Language Test:**
```bash
./test-cross.sh
# C writes binary → Rust reads (validates compatibility)
# Rust writes binary → C reads (validates compatibility)
```

**CI Integration:**
- Run contract tests on every schema change
- Block PRs if tests fail
- Ensure client/server stay in sync

## Dependencies

**Build-Time:**
- FlatBuffers compiler (flatc) v2.0+
- flatcc (C code generator) v0.6+

**Runtime (Generated Code):**
- C: flatcc runtime library
- Rust: flatbuffers crate
- Python: flatbuffers package
- TypeScript: flatbuffers npm package

**No Runtime Dependency on Schema:**
- Schema only needed at build time
- Generated code is self-contained
- Binary format is stable (forward/backward compatible)

## Versioning Strategy

**Semantic Versioning:**
- **Major:** Breaking changes (remove field, change type, incompatible behavior)
- **Minor:** New features (add optional field, new message type)
- **Patch:** Documentation, comments, no code changes

**Current Version:** v1.1.0 (adds ServerHandshake.player_node_id, ObjectStateChange, ObjectStateBroadcast — non-breaking minor additions; archived at docs/versions/v1.1.0/)

**Breaking Change Process:**
1. Increment major version in schema
2. Update both THerD client and THerD-Server simultaneously
3. Deploy server first (reject old clients)
4. Release updated client
5. Archive old schema version in `schema/archive/v0/`

**Backward Compatibility:**
- Add new fields as optional
- Never remove or rename existing fields
- Use new message types for new features
- Maintain old message types indefinitely (or until major version bump)

## Related Components

- **THerD (Client):** `../THerD/` - Consumes C headers (flatcc)
- **THerD-Server:** `../THerD-Server/` - Consumes Rust code (flatc)
- **Aria-Studio:** `../Aria-Studio/` - Uses manifest.json schema
- **Integration Docs:** `../INTEGRATION.md`, `../INTERFACES.md`

---

*Component context maintained separately from platform planning*
*Protocol specifications: See `../INTERFACES.md`*
