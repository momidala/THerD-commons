# THerD Platform Protocol Specification

**Version:** 1.1.0
**Date:** 2026-07-17
**Status:** Active

## 1. Overview

### Purpose

This document defines the communication contract between THerD clients (C implementation) and THerD-Server (Rust implementation). The protocol enables:

- Real-time scene state synchronization across multiple AR clients
- GPS-based world positioning and coordinate transforms
- RTK GPS correction relay for centimeter-accurate positioning
- Artist-authored world distribution (assets and metadata)
- Version negotiation and schema evolution

### Core Design Principles

- **Zero-copy efficiency:** FlatBuffers serialization enables direct buffer access for 60fps AR performance
- **Type safety:** Schema-enforced message structure prevents protocol violations
- **Forward compatibility:** Schema evolution allows new features without breaking existing clients
- **Transport separation:** Large asset downloads use HTTP; real-time messages use WebSocket

### Transport Layer

| Protocol | Purpose | Data Format |
|----------|---------|-------------|
| **HTTP GET** | World asset download (models, textures, audio, compiled bytecode) | Binary files with SHA-256 verification |
| **HTTP POST** | World upload from artists | GravityAR source or compiled bytecode package |
| **WebSocket (binary)** | Real-time messages (handshake, state sync, RTK corrections, errors) | FlatBuffers binary frames |

### Serialization

- **WebSocket messages:** FlatBuffers binary serialization (schema: `protocol/therd_protocol.fbs`)
- **HTTP metadata:** JSON acceptable for REST metadata endpoints (world list, server status)
- **HTTP assets:** Raw binary files (GLTF, PNG, WAV, compiled bytecode)

### Schema Source of Truth

All message structures are defined in `protocol/therd_protocol.fbs`. This schema is compiled by:

- **flatcc** (C client code generation)
- **flatc --rust** (Rust server code generation)

Both tools produce wire-compatible binary output from the same schema file.

## 2. Transport Boundaries

### HTTP - Asset Transfer

**World Asset Download:**

- **Method:** HTTP GET
- **URL pattern:** `/assets/{world_id}/{asset_path}`
- **Headers:** Support `Range` requests for resume capability
- **Verification:** Client validates SHA-256 hash from `WorldMetadata.asset_manifest`
- **Caching:** Client uses hash as cache key (content-addressable storage)

**World Upload:**

- **Method:** HTTP POST
- **URL pattern:** `/worlds`
- **Content-Type:** `multipart/form-data` or `application/octet-stream`
- **Body:** GravityAR source code or pre-compiled bytecode package
- **Response:** JSON with world_id and compilation status

### WebSocket - Real-Time Messages

**Connection:**

- **URL pattern:** `ws://server:port/ws` or `wss://server:port/ws` (TLS)
- **Subprotocol:** `Sec-WebSocket-Protocol: therd-v1`
- **Frame type:** Binary frames only (text frames are protocol violations)

**Frame Structure:**

Each WebSocket binary frame contains exactly one FlatBuffers buffer. No additional framing is needed - WebSocket provides message boundaries per RFC 6455.

```
┌─────────────────────────────────┐
│ WebSocket Binary Frame          │
│ ┌─────────────────────────────┐ │
│ │ FlatBuffers Buffer          │ │
│ │ - File identifier: "THRD"   │ │
│ │ - Root: ClientMessage or    │ │
│ │         ServerMessage       │ │
│ └─────────────────────────────┘ │
└─────────────────────────────────┘
```

**Message Direction:**

- **Client → Server:** `ClientMessage` envelope containing `ClientPayload` union
- **Server → Client:** `ServerMessage` envelope containing `ServerPayload` union

## 3. Connection Flow

### Initial Connection Sequence

```
Client                                  Server
  |                                        |
  | 1. WebSocket Upgrade Request           |
  |    Sec-WebSocket-Protocol: therd-v1    |
  |--------------------------------------->|
  |                                        |
  | 2. 101 Switching Protocols             |
  |    Sec-WebSocket-Protocol: therd-v1    |
  |<---------------------------------------|
  |                                        |
  | 3. ClientHandshake                     |
  |    - protocol_version: 1               |
  |    - client_version: "THerD 0.1.0"     |
  |--------------------------------------->|
  |                                        |
  |                     4. Validate version|
  |                                        |
  | 5. ServerHandshake                     |
  |    - accepted: true                    |
  |    - protocol_version: 1               |
  |    - player_node_id: 0 (no world yet)  |
  |<---------------------------------------|
  |                                        |
  | 6. JoinWorld                           |
  |    - world_id: "artist_world_v1"       |
  |--------------------------------------->|
  |                                        |
  |                     7. Load world data |
  |                                        |
  | 8. WorldMetadata                       |
  |    - origin: GpsPosition               |
  |    - asset_manifest: [AssetEntry]      |
  |<---------------------------------------|
  |                                        |
  | 9. HTTP GET for missing assets         |
  |    (parallel download, hash verify)    |
  |<======================================>|
  |                                        |
  | 10. WorldStateSnapshot                 |
  |     - nodes: [NodeState]               |
  |<---------------------------------------|
  |                                        |
  | 11. ServerHandshake (second)           |
  |     - player_node_id: <assigned>       |
  |<---------------------------------------|
  |                                        |
  | 12. ObjectStateBroadcast (0..N)        |
  |     - source_client_id: 0              |
  |     (persisted object state replay --  |
  |      only when the world's manifest    |
  |      sets persist_state: true; see §8) |
  |<---------------------------------------|
  |                                        |
  | 13. Steady State                       |
  |     StateUpdate ←→ StateBroadcast      |
  |     ObjectStateChange ←→               |
  |       ObjectStateBroadcast             |
  |     RtkCorrection ←                    |
  |<======================================>|
  |                                        |
```

**Two-ServerHandshake pattern:** The server sends `ServerHandshake` twice. The first (step 5)
carries `player_node_id: 0` because no player node exists until the client joins a world. The
second (step 11, immediately after `WorldStateSnapshot`) carries the real server-assigned
`player_node_id` for this client's session. Clients use the second value as their identity for
`ObjectStateBroadcast.source_client_id` comparisons (see §8).

### Rejection Flow

If the server rejects the connection (incompatible version, server full, etc.):

```
Client                                  Server
  |                                        |
  | ClientHandshake                        |
  |--------------------------------------->|
  |                                        |
  | ServerHandshake                        |
  |   - accepted: false                    |
  |   - reject_reason: "Protocol version   |
  |     2 required. Update THerD client."  |
  |<---------------------------------------|
  |                                        |
  | WebSocket Close (1000)                 |
  |<======================================>|
```

### Clean Disconnect

```
Client                                  Server
  |                                        |
  | LeaveWorld                             |
  |--------------------------------------->|
  |                                        |
  |                     Remove from world  |
  |                                        |
  | WebSocket Close (1000)                 |
  |<======================================>|
```

## 4. Version Negotiation

### Protocol Version Strategy

- **Wire format:** Protocol version is a monotonically increasing `uint32` (not semver)
- **Current version:** 1
- **Schema evolution:** New optional fields do NOT increment version
- **Breaking changes:** Removed fields, changed semantics, or incompatible type changes increment version

### Version Compatibility Rules

- **Server support:** Current version + one previous version (rolling deprecation)
- **Client requirement:** Must support at least current version
- **Rejection:** Incompatible clients receive `ServerHandshake.accepted = false` with human-readable `reject_reason`

### Two-Layer Negotiation

**Layer 1: WebSocket Subprotocol (Quick Rejection)**

Client sends `Sec-WebSocket-Protocol: therd-v1` during HTTP upgrade. Server refuses connection entirely if subprotocol not recognized.

```http
# Client Request
Sec-WebSocket-Protocol: therd-v1

# Server Rejection (if unknown)
HTTP/1.1 400 Bad Request
```

**Layer 2: FlatBuffers Handshake (Fine-Grained)**

After WebSocket connection established, `ClientHandshake` and `ServerHandshake` messages exchange exact protocol_version numbers for fine-grained capability negotiation.

```
ClientHandshake.protocol_version: 1
ServerHandshake.protocol_version: 1
ServerHandshake.accepted: true
```

### Future Compatibility

When protocol version 2 is released:

- Server supports versions 1 and 2
- Version 1 clients continue to work
- Version 2 clients get new features
- When version 3 releases, version 1 support is dropped

## 5. Schema Evolution Rules

### Allowed Changes (No Version Bump)

- **Add new fields:** Always append to end of table, never insert or reorder
- **Add new message types:** Append to union, old clients ignore unknown types
- **Add new enum values:** Append to end, old clients treat as unknown
- **Deprecate fields:** Mark in schema comments, never remove

### Forbidden Changes (Require Version Bump)

- **Remove fields:** Even deprecated fields cannot be deleted
- **Reorder fields:** Field ID assignment must remain stable
- **Change field types:** Cannot change `uint32` to `uint64`, etc.
- **Change table to struct or vice versa:** Memory layout incompatible

### Evolution Enforcement

**CI Validation:**

```bash
flatc --conform protocol/versions/v1.1.0/therd_protocol.fbs -- protocol/therd_protocol.fbs
```

This command validates that the current schema is a legal evolution of the v1.1.0 baseline (the last released version snapshot). Any violation fails the CI build.

**Reference:** https://flatbuffers.dev/evolution/

### Schema Versioning Workflow

1. Make schema changes (add optional fields only)
2. Run `flatc --conform` locally to validate evolution
3. Update schema comments to document new fields
4. Regenerate C and Rust code from schema
5. CI validates schema evolution before merge
6. On major version bump, archive new baseline in `protocol/versions/v{X}.0.0/`

## 6. World Coordinate System

### GPS Origin Specification

Each world has an artist-specified GPS origin coordinate. This origin is the point in the real world that maps to local coordinates `[0, 0, 0]`.

**Protocol transmission:** Server sends origin in `WorldMetadata.origin` (type: `GpsPosition`)

```
WorldMetadata {
  world_id: "downtown_exhibit"
  name: "Downtown Art Exhibit"
  origin: GpsPosition {
    latitude: 47.6062
    longitude: -122.3321
    altitude: 10.0
  }
}
```

### Coordinate Conversion

**Client-side transform:** Client uses `therd_gps_to_local(tracker, gps_pos)` to convert GPS coordinates to local ENU (East-North-Up) coordinates relative to world origin.

**Existing API:** The C function signature already exists:

```c
therd_vec3 therd_gps_to_local(const therd_gps_tracker* tracker,
                              const therd_gps_position* gps_pos);
```

**Client setup:**

1. Receive `WorldMetadata` with origin
2. Configure GPS tracker with origin: `config.origin = metadata.origin`
3. All scene node positions are in local coordinates relative to origin
4. GPS-based AR anchors converted via `therd_gps_to_local()`

### Why This Matters

Without a shared origin, each client would compute different local coordinates for the same GPS position, causing objects to appear in different places for different users.

## 7. RTK Correction Relay

### Purpose

RTK (Real-Time Kinematic) GPS provides centimeter-accurate positioning. It requires correction data from a base station. The server relays these corrections to all connected clients.

### Message Flow

```
NTRIP Caster → Server → Client 1, Client 2, ...
(Base Station)         (GPS Rovers)
```

### Protocol Details

**Server role:** Server connects to NTRIP caster (RTK base station), receives RTCM3 binary frames, wraps each frame in `RtkCorrection` message, broadcasts to all clients.

**Message structure:**

```
RtkCorrection {
  rtcm_data: [ubyte]    // Raw RTCM3 binary frame (opaque)
  timestamp: double     // Server time when received
}
```

**Frequency:** ~1 Hz (matches typical base station correction rate)

**Frame boundaries:** One `RtkCorrection` message per RTCM3 frame. Do not batch multiple frames.

### Client Processing

Client receives `RtkCorrection`, extracts `rtcm_data` bytes, passes directly to GPS library (libgps) without parsing RTCM structure.

```c
void handle_rtk_correction(const uint8_t* rtcm_data, size_t len) {
    // Pass opaque bytes to GPS library
    gps_inject_rtcm(rtcm_data, len);
}
```

### RTCM3 Frame Structure (Informational)

The protocol does NOT parse RTCM3, but for reference:

```
[Preamble: 0xD3] [10-bit Length] [Message Payload] [24-bit CRC]
```

All RTCM3 parsing is handled by the GPS library, not the protocol layer.

## 8. State Synchronization

### Update Types

**Client → Server:**

`StateUpdate` - Client sends when local scene node modified (user interaction, physics, animation)

**Server → All Clients (except sender):**

`StateBroadcast` - Server echoes received updates to all other clients in same world

**Initial Load:**

`WorldStateSnapshot` - Server sends complete world state when client joins

### StateUpdate Message

```
StateUpdate {
  node_id: uint32
  position: Vec3
  rotation: Quat
  changed_flags: ubyte  // Bitmask: 1=position, 2=rotation, 4=scale
}
```

**changed_flags bitmask:**

- `0x01` (bit 0): position field is valid
- `0x02` (bit 1): rotation field is valid
- `0x04` (bit 2): scale field is valid (currently unused, reserved)

**Why bitmask:** Avoids sending unchanged data. If only position changed, set `changed_flags = 0x01` and ignore rotation field.

### State Broadcast Flow

```
Client A                Server                  Client B, C
   |                       |                        |
   | StateUpdate           |                        |
   |   node_id: 42         |                        |
   |   position: (1,2,3)   |                        |
   |   changed_flags: 0x01 |                        |
   |--------------------->|                        |
   |                       |                        |
   |                       | Validate               |
   |                       | Broadcast              |
   |                       |                        |
   |                       | StateBroadcast         |
   |                       |   updates: [...]       |
   |                       |   source_client_id: A  |
   |                       |----------------------->|
```

**Server validation:** Server validates node_id exists, client has permission to modify it, values are within bounds, before broadcasting.

### Performance Targets

- **Latency:** < 100ms from client update to other clients receiving broadcast
- **Update rate:** Support up to 20 Hz per client (50ms between updates)
- **Concurrency:** 10+ simultaneous clients in same world

### Full State Snapshot

Used for initial load and reconnection after disconnect.

```
WorldStateSnapshot {
  nodes: [NodeState]
  timestamp: double
}

NodeState {
  node_id: uint32
  name: string
  node_type: ubyte
  position: Vec3
  rotation: Quat
  scale: Vec3
  visible: bool
  parent_id: uint32
}
```

Client applies snapshot to rebuild complete scene graph.

### Object State Synchronization

Alongside the per-frame transform sync above (`StateUpdate`/`StateBroadcast`), the protocol
supports discrete, persistable key/value state on scene nodes for multiuser worlds (for example:
"this vase is broken", "this door is open"). This is a v1.1.0 addition.

**Client → Server:**

`ObjectStateChange` - Sent when a Gravity script calls `object.setState(key, value)`. `value` is
JSON-encoded (string, number, boolean, or null).

```
ObjectStateChange {
  node_id: uint32
  key: string
  value: string
}
```

**Server → All Clients (except sender):**

`ObjectStateBroadcast` - Server relays the change to every other connected client. Receiving
clients apply it as if `object.setState(key, value)` had been called locally.

```
ObjectStateBroadcast {
  node_id: uint32
  key: string
  value: string
  source_client_id: uint32
}
```

**`source_client_id` semantics:**

- **Client-originated change:** `source_client_id` is the sending client's server-assigned
  `player_node_id` (see §3, second `ServerHandshake`). Receiving clients skip broadcasts whose
  `source_client_id` matches their own `player_node_id` - they already applied the change
  locally when they sent it.
- **Server-originated replay:** `source_client_id` is `0`. This identifies state replayed from
  persistent storage when a client joins a world with persistence enabled (below) - it did not
  originate from any currently-connected client.

**World-state persistence:**

When a world's `manifest.json` sets `persist_state: true`:

- Every accepted `ObjectStateChange` is broadcast as above, and also upserted into the server's
  persistent state store, keyed by `(node_id, key)`.
- Every client that joins that world - not only the first joiner - receives the full
  accumulated object state as a sequence of `ObjectStateBroadcast` messages with
  `source_client_id: 0`, sent after the initial `WorldStateSnapshot` and the second
  `ServerHandshake` (see §3, step 12).
- If `persist_state` is unset or `false`, object state is in-memory only for the life of the
  running world (lost when the last player leaves or the server restarts), and no replay occurs
  on join.
- A fresh world upload clears any previously persisted object state for that world - a new
  upload means a fresh start.

## 9. Error Handling

### Error Message Types

**Recoverable Errors:** Server sends `ServerError` message

```
ServerError {
  code: uint32
  message: string
}
```

**Unrecoverable Errors:** Server sends WebSocket Close frame

### Error Code Registry

| Code | Name | Description | Recovery |
|------|------|-------------|----------|
| 1000 | UNKNOWN | Generic error | Retry with exponential backoff |
| 1001 | WORLD_NOT_FOUND | Requested world_id does not exist | Prompt user for valid world |
| 1002 | VERSION_MISMATCH | Protocol version incompatible | Update client software |
| 1003 | SERVER_FULL | Maximum client capacity reached | Retry later |
| 1004 | INVALID_MESSAGE | Malformed FlatBuffers message | Client bug - report |
| 1005 | PERMISSION_DENIED | Client lacks permission for action | Check authentication |

### Error Handling Rules

**Client responsibilities:**

1. Always verify FlatBuffers buffers before parsing
2. Handle `ServerError` messages gracefully (log, notify user)
3. Implement exponential backoff for reconnection
4. Display `reject_reason` from `ServerHandshake` to user

**Server responsibilities:**

1. Verify all incoming FlatBuffers messages
2. Validate state updates before broadcasting
3. Send meaningful error messages (actionable by artists)
4. Log all protocol violations for security monitoring

### WebSocket Close Codes

| Code | Reason | When Used |
|------|--------|-----------|
| 1000 | Normal Closure | Client sent `LeaveWorld`, clean disconnect |
| 1002 | Protocol Error | Invalid FlatBuffers message, wrong frame type |
| 1003 | Unsupported Data | Text frame received (only binary allowed) |
| 1008 | Policy Violation | Rate limiting, banned client |
| 1011 | Server Error | Internal server error, cannot continue |

## 10. Security Considerations

### Input Validation

**Buffer verification:**

All network-received FlatBuffers messages MUST be verified before parsing.

```c
// C client (flatcc)
int ret = THerD_Protocol_ServerMessage_verify_as_root(buf, len);
if (ret != 0) {
    // Invalid buffer - discard and log
    return;
}
```

```rust
// Rust server (flatbuffers crate)
let msg = flatbuffers::root::<ClientMessage>(buf)
    .map_err(|e| /* Invalid buffer - discard and log */)?;
```

**Why:** FlatBuffers' zero-copy design reads directly from network buffer. Malformed buffers can cause out-of-bounds reads. The verifier checks all offsets, sizes, and alignment.

### State Update Validation

Server MUST validate before broadcasting:

- `node_id` exists in world
- Client has permission to modify node
- Position/rotation values are within reasonable bounds (prevent overflow attacks)
- Update rate is within limits (prevent DoS via flooding)

### Asset Verification

**Hash validation:** Client MUST verify SHA-256 hash of downloaded assets against `AssetEntry.hash` from `WorldMetadata.asset_manifest`.

**Purpose:** Prevents asset tampering, enables content-addressable caching.

### Authentication (Deferred to v2)

**Current version (v1):** No authentication. All clients can connect to server.

**Future version (v2):** Will add authentication requirements (see REQUIREMENTS.md AUTH-* items).

**Implication:** v1 servers should only be deployed on trusted networks or with external authentication layer (VPN, firewall).

### Rate Limiting

Server should implement per-client rate limits:

- StateUpdate messages: max 20 Hz
- Message size: max 1 MB per FlatBuffers buffer
- Connection attempts: max 5 per minute per IP

### Transport Security

**Production deployment:** Use `wss://` (WebSocket over TLS) for encrypted transport.

**Development:** `ws://` acceptable on localhost or trusted LAN.

## 11. Message Reference

### Client Messages

| Message | Fields | When Sent |
|---------|--------|-----------|
| `ClientHandshake` | protocol_version, client_version | First message after WebSocket connection |
| `JoinWorld` | world_id | After successful handshake, to join a world |
| `StateUpdate` | node_id, position, rotation, changed_flags | When local scene node is modified |
| `LeaveWorld` | (empty) | Before WebSocket close for clean disconnect |
| `ObjectStateChange` | node_id, key, value | When a Gravity script calls `object.setState(key, value)` (multiuser worlds; see §8 Object State Synchronization) |

### Server Messages

| Message | Fields | When Sent |
|---------|--------|-----------|
| `ServerHandshake` | protocol_version, server_version, accepted, reject_reason, player_node_id | Sent twice per connection: once after ClientHandshake (player_node_id=0) and again after JoinWorld (real assigned player_node_id) - see §3 |
| `WorldMetadata` | world_id, name, origin, version, asset_manifest | Response to JoinWorld |
| `WorldStateSnapshot` | nodes, timestamp | After WorldMetadata (initial load) or on reconnect |
| `StateBroadcast` | updates, source_client_id | When server relays StateUpdate to other clients |
| `ObjectStateBroadcast` | node_id, key, value, source_client_id | When server relays ObjectStateChange to other clients (source_client_id=player_node_id), or replays persisted object state on join (source_client_id=0); see §8 |
| `RtkCorrection` | rtcm_data, timestamp | ~1 Hz, relaying base station corrections |
| `ServerError` | code, message | When recoverable error occurs |

## 12. Implementation Checklist

### Client (C) Implementation

- [ ] Integrate flatcc via CMake FetchContent
- [ ] Generate C code: `flatcc -a -o THerD/src/protocol/generated/ protocol/therd_protocol.fbs`
- [ ] Implement WebSocket client with binary frame support
- [ ] Implement connection flow (handshake → join → state sync)
- [ ] Always verify buffers before parsing
- [ ] Implement SHA-256 asset verification
- [ ] Pass RTK corrections to GPS library without parsing

### Server (Rust) Implementation

- [ ] Add `flatbuffers` and `flatbuffers-build` to Cargo.toml
- [ ] Generate Rust code in build.rs: `flatc --rust`
- [ ] Implement WebSocket server (binary frames, subprotocol negotiation)
- [ ] Implement connection flow (handshake → join → state sync)
- [ ] Always verify buffers before parsing
- [ ] Validate state updates before broadcasting
- [ ] Connect to NTRIP caster for RTK relay
- [ ] Implement world asset serving via HTTP

### CI/CD

- [ ] Add `flatc --conform` check to CI pipeline
- [ ] Run cross-language contract tests (golden files)
- [ ] Validate that C-serialized buffers can be read by Rust
- [ ] Validate that Rust-serialized buffers can be read by C

## Appendix: References

- **FlatBuffers Schema:** https://flatbuffers.dev/schema/
- **FlatBuffers Evolution:** https://flatbuffers.dev/evolution/
- **WebSocket Protocol (RFC 6455):** https://datatracker.ietf.org/doc/html/rfc6455
- **RTCM3 Message List:** https://www.use-snip.com/kb/knowledge-base/rtcm-3-message-list/
- **WGS84 Coordinate System:** https://en.wikipedia.org/wiki/World_Geodetic_System

## Document History

| Version | Date | Changes |
|---------|------|---------|
| 1.0.0 | 2026-02-14 | Initial protocol specification for Phase 1 |
| 1.1.0 | 2026-07-17 | Doc-only catch-up (D-C7) to the v1.1.0 schema (already shipped): documented `ObjectStateChange`/`ObjectStateBroadcast` (discrete per-object key/value state, §8), `ServerHandshake.player_node_id` and the two-handshake connection flow (§3), and world-state persistence replay semantics (`source_client_id=0` for server-originated replay, §8). Corrected the `flatc --conform` baseline reference in §5 from the stale v1.0.0 pin to v1.1.0, matching the CI schema-guard job. No schema or code changes. |
