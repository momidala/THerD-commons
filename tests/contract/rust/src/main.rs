/*!
 * THerD Protocol Contract Tests — Rust
 *
 * Tests round-trip serialization and deserialization of the FlatBuffers protocol,
 * validates against golden binary files, and supports cross-language compatibility
 * verification.
 *
 * Usage:
 *   (no args)                        Run roundtrip + golden tests
 *   --mode roundtrip                 Round-trip serialize/parse tests only
 *   --mode golden <dir>              Golden file regression tests
 *   --mode cross-write <dir>         Write cross-test binaries to <dir>
 *   --mode cross-read <dir>          Read and verify C-generated binaries from <dir>
 *   --mode golden-write <dir>        Regenerate Rust-format golden binaries into
 *                                    <dir> (see scripts/regenerate-golden.sh)
 *
 * Environment:
 *   GOLDEN_DIR  Path to golden binary directory (default: ../../../golden)
 *
 * Schema: v1.1.0. Covers the v1.0.0 message set plus the v1.1.0 additions:
 * ObjectStateChange (ClientPayload), ObjectStateBroadcast (ServerPayload),
 * and ServerHandshake.player_node_id.
 */

#[allow(warnings, clippy::all)]
mod therd_protocol_generated {
    include!(concat!(env!("OUT_DIR"), "/therd_protocol_generated.rs"));
}

use therd_protocol_generated::ther_d::protocol::*;

use std::env;
use std::fs;
use std::path::Path;

// ============================================================================
// File I/O helpers
// ============================================================================

fn read_file(path: &str) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("Cannot read {}: {}", path, e))
}

fn write_file(path: &str, data: &[u8]) {
    fs::write(path, data).unwrap_or_else(|e| panic!("Cannot write {}: {}", path, e));
}

/// Try name1 first, then name2. Returns the path that exists.
fn find_file<'a>(dir: &str, name1: &'a str, name2: &'a str) -> Option<String> {
    let p1 = format!("{}/{}", dir, name1);
    if Path::new(&p1).exists() {
        return Some(p1);
    }
    let p2 = format!("{}/{}", dir, name2);
    if Path::new(&p2).exists() {
        return Some(p2);
    }
    None
}

// ============================================================================
// Round-trip tests
// ============================================================================

fn test_handshake_roundtrip() {
    let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);

    let client_version = fbb.create_string("test-client/0.1.0");
    let hs = ClientHandshake::create(
        &mut fbb,
        &ClientHandshakeArgs {
            protocol_version: 1,
            client_version: Some(client_version),
        },
    );
    let msg = ClientMessage::create(
        &mut fbb,
        &ClientMessageArgs {
            payload_type: ClientPayload::ClientHandshake,
            payload: Some(hs.as_union_value()),
            sequence: 42,
            timestamp: 0.0,
        },
    );
    finish_client_message_buffer(&mut fbb, msg);

    let buf = fbb.finished_data().to_vec();
    let parsed = root_as_client_message(&buf).expect("parse failed");

    assert_eq!(parsed.sequence(), 42);
    assert_eq!(parsed.payload_type(), ClientPayload::ClientHandshake);

    let parsed_hs = parsed
        .payload_as_client_handshake()
        .expect("payload_as_client_handshake");
    assert_eq!(parsed_hs.protocol_version(), 1);
    assert_eq!(parsed_hs.client_version(), Some("test-client/0.1.0"));

    println!("PASS: test_handshake_roundtrip");
}

fn test_state_update_roundtrip() {
    let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);

    let pos = Vec3::new(1.5, 2.5, 3.5);
    let rot = Quat::new(0.0, 0.7071068, 0.0, 0.7071068);
    let su = StateUpdate::create(
        &mut fbb,
        &StateUpdateArgs {
            node_id: 99,
            position: Some(&pos),
            rotation: Some(&rot),
            changed_flags: 3,
        },
    );
    let msg = ClientMessage::create(
        &mut fbb,
        &ClientMessageArgs {
            payload_type: ClientPayload::StateUpdate,
            payload: Some(su.as_union_value()),
            sequence: 7,
            timestamp: 0.0,
        },
    );
    finish_client_message_buffer(&mut fbb, msg);

    let buf = fbb.finished_data().to_vec();
    let parsed = root_as_client_message(&buf).expect("parse failed");

    assert_eq!(parsed.sequence(), 7);
    assert_eq!(parsed.payload_type(), ClientPayload::StateUpdate);

    let parsed_su = parsed
        .payload_as_state_update()
        .expect("payload_as_state_update");
    assert_eq!(parsed_su.node_id(), 99);

    let p = parsed_su.position().expect("position");
    assert!((p.x() - 1.5_f32).abs() < 1e-5, "position.x={}", p.x());
    assert!((p.y() - 2.5_f32).abs() < 1e-5, "position.y={}", p.y());
    assert!((p.z() - 3.5_f32).abs() < 1e-5, "position.z={}", p.z());

    let r = parsed_su.rotation().expect("rotation");
    assert!(r.x().abs() < 1e-5, "rotation.x={}", r.x());
    assert!((0.70..0.72).contains(&r.y()), "rotation.y={}", r.y());
    assert!(r.z().abs() < 1e-5, "rotation.z={}", r.z());
    assert!((0.70..0.72).contains(&r.w()), "rotation.w={}", r.w());

    assert_eq!(parsed_su.changed_flags(), 3);

    println!("PASS: test_state_update_roundtrip");
}

fn test_world_metadata_roundtrip() {
    let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);

    /* Use NYC coordinates matching the golden file */
    let origin = GpsPosition::new(40.7128_f64, -74.006_f64, 10.0_f64);
    let world_id = fbb.create_string("test-world");
    let name = fbb.create_string("Test World");
    let wm = WorldMetadata::create(
        &mut fbb,
        &WorldMetadataArgs {
            world_id: Some(world_id),
            name: Some(name),
            origin: Some(&origin),
            version: 1,
            asset_manifest: None,
        },
    );
    let smsg = ServerMessage::create(
        &mut fbb,
        &ServerMessageArgs {
            payload_type: ServerPayload::WorldMetadata,
            payload: Some(wm.as_union_value()),
            sequence: 0,
            timestamp: 0.0,
        },
    );
    fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));

    let buf = fbb.finished_data().to_vec();
    let parsed =
        flatbuffers::root::<ServerMessage<'_>>(&buf).expect("ServerMessage parse failed");

    assert_eq!(parsed.payload_type(), ServerPayload::WorldMetadata);

    let parsed_wm = parsed
        .payload_as_world_metadata()
        .expect("payload_as_world_metadata");
    assert_eq!(parsed_wm.world_id(), Some("test-world"));
    assert_eq!(parsed_wm.name(), Some("Test World"));
    assert_eq!(parsed_wm.version(), 1);

    let orig = parsed_wm.origin().expect("origin");
    assert!(
        (orig.latitude() - 40.7128_f64).abs() < 1e-9,
        "latitude={}",
        orig.latitude()
    );
    assert!(
        (orig.longitude() - (-74.006_f64)).abs() < 1e-9,
        "longitude={}",
        orig.longitude()
    );
    assert!(
        (orig.altitude() - 10.0_f64).abs() < 1e-6,
        "altitude={}",
        orig.altitude()
    );

    println!("PASS: test_world_metadata_roundtrip");
}

// ============================================================================
// Round-trip tests — v1.1.0 types
// ============================================================================

fn test_server_handshake_player_node_id() {
    let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);

    let sv = fbb.create_string("test-server/1.0.0");
    let hs = ServerHandshake::create(
        &mut fbb,
        &ServerHandshakeArgs {
            protocol_version: 1,
            server_version: Some(sv),
            accepted: true,
            reject_reason: None,
            player_node_id: 42,
        },
    );
    let smsg = ServerMessage::create(
        &mut fbb,
        &ServerMessageArgs {
            payload_type: ServerPayload::ServerHandshake,
            payload: Some(hs.as_union_value()),
            sequence: 0,
            timestamp: 0.0,
        },
    );
    fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));

    let buf = fbb.finished_data().to_vec();
    let parsed =
        flatbuffers::root::<ServerMessage<'_>>(&buf).expect("ServerMessage parse failed");

    assert_eq!(parsed.payload_type(), ServerPayload::ServerHandshake);
    let parsed_hs = parsed
        .payload_as_server_handshake()
        .expect("payload_as_server_handshake");
    assert_eq!(parsed_hs.protocol_version(), 1);
    assert_eq!(parsed_hs.server_version(), Some("test-server/1.0.0"));
    assert!(parsed_hs.accepted());
    assert_eq!(parsed_hs.player_node_id(), 42, "player_node_id");

    println!("PASS: test_server_handshake_player_node_id");
}

fn test_object_state_change_roundtrip() {
    let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);

    let key = fbb.create_string("color");
    let value = fbb.create_string("\"red\"");
    let osc = ObjectStateChange::create(
        &mut fbb,
        &ObjectStateChangeArgs {
            node_id: 7,
            key: Some(key),
            value: Some(value),
        },
    );
    let msg = ClientMessage::create(
        &mut fbb,
        &ClientMessageArgs {
            payload_type: ClientPayload::ObjectStateChange,
            payload: Some(osc.as_union_value()),
            sequence: 11,
            timestamp: 0.0,
        },
    );
    finish_client_message_buffer(&mut fbb, msg);

    let buf = fbb.finished_data().to_vec();
    let parsed = root_as_client_message(&buf).expect("parse failed");

    assert_eq!(parsed.sequence(), 11);
    assert_eq!(parsed.payload_type(), ClientPayload::ObjectStateChange);

    let parsed_osc = parsed
        .payload_as_object_state_change()
        .expect("payload_as_object_state_change");
    assert_eq!(parsed_osc.node_id(), 7);
    assert_eq!(parsed_osc.key(), Some("color"));
    assert_eq!(parsed_osc.value(), Some("\"red\""));

    println!("PASS: test_object_state_change_roundtrip");
}

fn test_object_state_broadcast_roundtrip() {
    let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);

    let key = fbb.create_string("color");
    let value = fbb.create_string("\"red\"");
    let osb = ObjectStateBroadcast::create(
        &mut fbb,
        &ObjectStateBroadcastArgs {
            node_id: 7,
            key: Some(key),
            value: Some(value),
            source_client_id: 1000,
        },
    );
    let smsg = ServerMessage::create(
        &mut fbb,
        &ServerMessageArgs {
            payload_type: ServerPayload::ObjectStateBroadcast,
            payload: Some(osb.as_union_value()),
            sequence: 0,
            timestamp: 0.0,
        },
    );
    fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));

    let buf = fbb.finished_data().to_vec();
    let parsed =
        flatbuffers::root::<ServerMessage<'_>>(&buf).expect("ServerMessage parse failed");

    assert_eq!(parsed.payload_type(), ServerPayload::ObjectStateBroadcast);
    let parsed_osb = parsed
        .payload_as_object_state_broadcast()
        .expect("payload_as_object_state_broadcast");
    assert_eq!(parsed_osb.node_id(), 7);
    assert_eq!(parsed_osb.key(), Some("color"));
    assert_eq!(parsed_osb.value(), Some("\"red\""));
    assert_eq!(parsed_osb.source_client_id(), 1000, "source_client_id");

    println!("PASS: test_object_state_broadcast_roundtrip");
}

// ============================================================================
// Golden file tests
// ============================================================================

fn test_golden_handshake(path: &str) {
    let buf = read_file(path);
    let msg = root_as_client_message(&buf)
        .unwrap_or_else(|e| panic!("test_golden_handshake: parse failed for {}: {}", path, e));

    assert_eq!(
        msg.payload_type(),
        ClientPayload::ClientHandshake,
        "test_golden_handshake: wrong payload type"
    );

    let hs = msg
        .payload_as_client_handshake()
        .expect("test_golden_handshake: payload_as_client_handshake");
    assert_eq!(
        hs.protocol_version(),
        1,
        "test_golden_handshake: protocol_version"
    );
    assert_eq!(
        hs.client_version(),
        Some("THerD-Client/0.1.0"),
        "test_golden_handshake: client_version"
    );

    println!("PASS: test_golden_handshake ({})", path);
}

fn test_golden_state_update(path: &str) {
    let buf = read_file(path);
    let msg = root_as_client_message(&buf)
        .unwrap_or_else(|e| panic!("test_golden_state_update: parse failed for {}: {}", path, e));

    assert_eq!(
        msg.payload_type(),
        ClientPayload::StateUpdate,
        "test_golden_state_update: wrong payload type"
    );

    let su = msg
        .payload_as_state_update()
        .expect("test_golden_state_update: payload_as_state_update");
    assert_eq!(su.node_id(), 42, "test_golden_state_update: node_id");

    let p = su.position().expect("test_golden_state_update: position");
    assert!((p.x() - 1.5_f32).abs() < 1e-5, "position.x={}", p.x());
    assert!((p.y() - 2.5_f32).abs() < 1e-5, "position.y={}", p.y());
    assert!((p.z() - 3.5_f32).abs() < 1e-5, "position.z={}", p.z());

    /* Golden file stores ~0.707 (not exact sqrt(2)/2) — assert in [0.70, 0.72] */
    let r = su.rotation().expect("test_golden_state_update: rotation");
    assert!(
        (0.70..0.72_f32).contains(&r.y()),
        "rotation.y={}",
        r.y()
    );
    assert!(
        (0.70..0.72_f32).contains(&r.w()),
        "rotation.w={}",
        r.w()
    );

    assert_eq!(su.changed_flags(), 3, "test_golden_state_update: changed_flags");

    println!("PASS: test_golden_state_update ({})", path);
}

fn test_golden_world_metadata(path: &str) {
    let buf = read_file(path);
    /*
     * This file is a ServerMessage wrapping WorldMetadata.
     * GPS: lat=40.7128, lon=-74.006, alt=10.0 (New York City)
     * world_id="test-world-001", name="Test World", version=1
     */
    let msg = flatbuffers::root::<ServerMessage<'_>>(&buf)
        .unwrap_or_else(|e| panic!("test_golden_world_metadata: parse failed for {}: {}", path, e));

    assert_eq!(
        msg.payload_type(),
        ServerPayload::WorldMetadata,
        "test_golden_world_metadata: wrong payload type"
    );

    let wm = msg
        .payload_as_world_metadata()
        .expect("test_golden_world_metadata: payload_as_world_metadata");

    assert_eq!(
        wm.world_id(),
        Some("test-world-001"),
        "test_golden_world_metadata: world_id"
    );
    assert_eq!(
        wm.name(),
        Some("Test World"),
        "test_golden_world_metadata: name"
    );
    assert_eq!(wm.version(), 1, "test_golden_world_metadata: version");

    let orig = wm.origin().expect("test_golden_world_metadata: origin");
    assert!(
        (orig.latitude() - 40.7128_f64).abs() < 1e-9,
        "latitude={} (expected 40.7128)",
        orig.latitude()
    );
    assert!(
        (orig.longitude() - (-74.006_f64)).abs() < 1e-9,
        "longitude={} (expected -74.006)",
        orig.longitude()
    );
    assert!(
        (orig.altitude() - 10.0_f64).abs() < 1e-6,
        "altitude={} (expected 10.0)",
        orig.altitude()
    );

    println!("PASS: test_golden_world_metadata ({})", path);
}

// ============================================================================
// Golden / cross verifiers — v1.1.0 types
//
// Pinned values (see scripts/regenerate-golden.sh):
//   server_handshake_v1_1.bin       pv=1, sv="THerD-Server/0.1.0",
//                                   accepted=true, player_node_id=42
//   object_state_change_v1_1.bin    node_id=7, key="color", value="\"red\""
//   object_state_broadcast_v1_1.bin node_id=7, key="color", value="\"red\"",
//                                   source_client_id=1000
// ============================================================================

fn verify_server_handshake_v1_1(path: &str) {
    let buf = read_file(path);
    let msg = flatbuffers::root::<ServerMessage<'_>>(&buf)
        .unwrap_or_else(|e| panic!("verify_server_handshake_v1_1: parse failed {}: {}", path, e));

    assert_eq!(
        msg.payload_type(),
        ServerPayload::ServerHandshake,
        "verify_server_handshake_v1_1: wrong payload type"
    );
    let hs = msg
        .payload_as_server_handshake()
        .expect("verify_server_handshake_v1_1: payload_as_server_handshake");
    assert_eq!(hs.protocol_version(), 1, "protocol_version");
    assert!(hs.accepted(), "accepted");
    assert_eq!(hs.player_node_id(), 42, "player_node_id");

    println!(
        "PASS: verify_server_handshake_v1_1 ({}, player_node_id={})",
        path,
        hs.player_node_id()
    );
}

fn verify_object_state_change_v1_1(path: &str) {
    let buf = read_file(path);
    let msg = root_as_client_message(&buf)
        .unwrap_or_else(|e| panic!("verify_object_state_change_v1_1: parse failed {}: {}", path, e));

    assert_eq!(
        msg.payload_type(),
        ClientPayload::ObjectStateChange,
        "verify_object_state_change_v1_1: wrong payload type"
    );
    let osc = msg
        .payload_as_object_state_change()
        .expect("verify_object_state_change_v1_1: payload_as_object_state_change");
    assert_eq!(osc.node_id(), 7, "node_id");
    assert_eq!(osc.key(), Some("color"), "key");
    assert_eq!(osc.value(), Some("\"red\""), "value");

    println!("PASS: verify_object_state_change_v1_1 ({})", path);
}

fn verify_object_state_broadcast_v1_1(path: &str) {
    let buf = read_file(path);
    let msg = flatbuffers::root::<ServerMessage<'_>>(&buf).unwrap_or_else(|e| {
        panic!(
            "verify_object_state_broadcast_v1_1: parse failed {}: {}",
            path, e
        )
    });

    assert_eq!(
        msg.payload_type(),
        ServerPayload::ObjectStateBroadcast,
        "verify_object_state_broadcast_v1_1: wrong payload type"
    );
    let osb = msg
        .payload_as_object_state_broadcast()
        .expect("verify_object_state_broadcast_v1_1: payload_as_object_state_broadcast");
    assert_eq!(osb.node_id(), 7, "node_id");
    assert_eq!(osb.key(), Some("color"), "key");
    assert_eq!(osb.value(), Some("\"red\""), "value");
    assert_eq!(osb.source_client_id(), 1000, "source_client_id");

    println!(
        "PASS: verify_object_state_broadcast_v1_1 ({}, source_client_id={})",
        path,
        osb.source_client_id()
    );
}

/// Golden wrapper: verify all three v1.1.0 golden files in a directory.
fn test_golden_v1_1(dir: &str) {
    verify_server_handshake_v1_1(&format!("{}/server_handshake_v1_1.bin", dir));
    verify_object_state_change_v1_1(&format!("{}/object_state_change_v1_1.bin", dir));
    verify_object_state_broadcast_v1_1(&format!("{}/object_state_broadcast_v1_1.bin", dir));
}

// ============================================================================
// Cross-language write — Rust writes binaries for C to read
// ============================================================================

fn write_cross_test_messages(dir: &str) {
    /* rust_handshake.bin: protocol_version=1, client_version="cross-test/1.0.0", seq=5 */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);
        let cv = fbb.create_string("cross-test/1.0.0");
        let hs = ClientHandshake::create(
            &mut fbb,
            &ClientHandshakeArgs {
                protocol_version: 1,
                client_version: Some(cv),
            },
        );
        let msg = ClientMessage::create(
            &mut fbb,
            &ClientMessageArgs {
                payload_type: ClientPayload::ClientHandshake,
                payload: Some(hs.as_union_value()),
                sequence: 5,
                timestamp: 0.0,
            },
        );
        finish_client_message_buffer(&mut fbb, msg);
        let path = format!("{}/rust_handshake.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    /* rust_world_metadata.bin: world_id="test-world", origin={40.7128,-74.006,10.0} */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(512);
        let origin = GpsPosition::new(40.7128_f64, -74.006_f64, 10.0_f64);
        let world_id = fbb.create_string("test-world");
        let name = fbb.create_string("Cross Test World");
        let wm = WorldMetadata::create(
            &mut fbb,
            &WorldMetadataArgs {
                world_id: Some(world_id),
                name: Some(name),
                origin: Some(&origin),
                version: 1,
                asset_manifest: None,
            },
        );
        let smsg = ServerMessage::create(
            &mut fbb,
            &ServerMessageArgs {
                payload_type: ServerPayload::WorldMetadata,
                payload: Some(wm.as_union_value()),
                sequence: 5,
                timestamp: 0.0,
            },
        );
        fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));
        let path = format!("{}/rust_world_metadata.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    /* rust_server_handshake.bin: pv=1, accepted=true, player_node_id=42 */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);
        let sv = fbb.create_string("cross-test-server/1.0.0");
        let hs = ServerHandshake::create(
            &mut fbb,
            &ServerHandshakeArgs {
                protocol_version: 1,
                server_version: Some(sv),
                accepted: true,
                reject_reason: None,
                player_node_id: 42,
            },
        );
        let smsg = ServerMessage::create(
            &mut fbb,
            &ServerMessageArgs {
                payload_type: ServerPayload::ServerHandshake,
                payload: Some(hs.as_union_value()),
                sequence: 5,
                timestamp: 0.0,
            },
        );
        fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));
        let path = format!("{}/rust_server_handshake.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    /* rust_object_state_broadcast.bin: node_id=7, key="color", value="\"red\"",
     * source_client_id=1000 */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);
        let key = fbb.create_string("color");
        let value = fbb.create_string("\"red\"");
        let osb = ObjectStateBroadcast::create(
            &mut fbb,
            &ObjectStateBroadcastArgs {
                node_id: 7,
                key: Some(key),
                value: Some(value),
                source_client_id: 1000,
            },
        );
        let smsg = ServerMessage::create(
            &mut fbb,
            &ServerMessageArgs {
                payload_type: ServerPayload::ObjectStateBroadcast,
                payload: Some(osb.as_union_value()),
                sequence: 5,
                timestamp: 0.0,
            },
        );
        fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));
        let path = format!("{}/rust_object_state_broadcast.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    println!("PASS: write_cross_test_messages");
}

// ============================================================================
// Golden write — regenerate Rust-format golden binaries with pinned values
//
// Invoked by scripts/regenerate-golden.sh. Writes ALL Rust-format golden
// files (v1.0.0 and v1.1.0) into <dir>. The script diffs the v1.0.0 output
// against the committed files and refuses to overwrite them if they differ.
// ============================================================================

fn write_golden_files(dir: &str) {
    /* handshake_v1.bin: pv=1, cv="THerD-Client/0.1.0", seq=0 */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);
        let cv = fbb.create_string("THerD-Client/0.1.0");
        let hs = ClientHandshake::create(
            &mut fbb,
            &ClientHandshakeArgs {
                protocol_version: 1,
                client_version: Some(cv),
            },
        );
        let msg = ClientMessage::create(
            &mut fbb,
            &ClientMessageArgs {
                payload_type: ClientPayload::ClientHandshake,
                payload: Some(hs.as_union_value()),
                sequence: 0,
                timestamp: 0.0,
            },
        );
        finish_client_message_buffer(&mut fbb, msg);
        let path = format!("{}/handshake_v1.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    /* state_update_v1.bin: node_id=42, pos={1.5,2.5,3.5},
     * rot={0,0.707,0,0.707}, flags=3, seq=0.
     * NOTE: the committed golden stores exactly 0.707f (0x3F34FDF4), not
     * 0.7071068f — keep 0.707 for byte-identity with the committed pin. */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);
        let pos = Vec3::new(1.5, 2.5, 3.5);
        let rot = Quat::new(0.0, 0.707, 0.0, 0.707);
        let su = StateUpdate::create(
            &mut fbb,
            &StateUpdateArgs {
                node_id: 42,
                position: Some(&pos),
                rotation: Some(&rot),
                changed_flags: 3,
            },
        );
        let msg = ClientMessage::create(
            &mut fbb,
            &ClientMessageArgs {
                payload_type: ClientPayload::StateUpdate,
                payload: Some(su.as_union_value()),
                sequence: 0,
                timestamp: 0.0,
            },
        );
        finish_client_message_buffer(&mut fbb, msg);
        let path = format!("{}/state_update_v1.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    /* world_metadata_v1.bin: world_id="test-world-001", name="Test World",
     * origin NYC, version=1, one asset entry {models/cube.glb, abc123def456, 1024} */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(512);
        let origin = GpsPosition::new(40.7128_f64, -74.006_f64, 10.0_f64);
        let world_id = fbb.create_string("test-world-001");
        let name = fbb.create_string("Test World");
        let apath = fbb.create_string("models/cube.glb");
        let ahash = fbb.create_string("abc123def456");
        let ae = AssetEntry::create(
            &mut fbb,
            &AssetEntryArgs {
                path: Some(apath),
                hash: Some(ahash),
                size: 1024,
            },
        );
        let avec = fbb.create_vector(&[ae]);
        let wm = WorldMetadata::create(
            &mut fbb,
            &WorldMetadataArgs {
                world_id: Some(world_id),
                name: Some(name),
                origin: Some(&origin),
                version: 1,
                asset_manifest: Some(avec),
            },
        );
        let smsg = ServerMessage::create(
            &mut fbb,
            &ServerMessageArgs {
                payload_type: ServerPayload::WorldMetadata,
                payload: Some(wm.as_union_value()),
                sequence: 0,
                timestamp: 0.0,
            },
        );
        fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));
        let path = format!("{}/world_metadata_v1.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    /* server_handshake_v1_1.bin: pv=1, sv="THerD-Server/0.1.0", accepted,
     * player_node_id=42, seq=0 */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);
        let sv = fbb.create_string("THerD-Server/0.1.0");
        let hs = ServerHandshake::create(
            &mut fbb,
            &ServerHandshakeArgs {
                protocol_version: 1,
                server_version: Some(sv),
                accepted: true,
                reject_reason: None,
                player_node_id: 42,
            },
        );
        let smsg = ServerMessage::create(
            &mut fbb,
            &ServerMessageArgs {
                payload_type: ServerPayload::ServerHandshake,
                payload: Some(hs.as_union_value()),
                sequence: 0,
                timestamp: 0.0,
            },
        );
        fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));
        let path = format!("{}/server_handshake_v1_1.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    /* object_state_change_v1_1.bin: node_id=7, key="color", value="\"red\"", seq=0 */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);
        let key = fbb.create_string("color");
        let value = fbb.create_string("\"red\"");
        let osc = ObjectStateChange::create(
            &mut fbb,
            &ObjectStateChangeArgs {
                node_id: 7,
                key: Some(key),
                value: Some(value),
            },
        );
        let msg = ClientMessage::create(
            &mut fbb,
            &ClientMessageArgs {
                payload_type: ClientPayload::ObjectStateChange,
                payload: Some(osc.as_union_value()),
                sequence: 0,
                timestamp: 0.0,
            },
        );
        finish_client_message_buffer(&mut fbb, msg);
        let path = format!("{}/object_state_change_v1_1.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    /* object_state_broadcast_v1_1.bin: node_id=7, key="color", value="\"red\"",
     * source_client_id=1000, seq=0 */
    {
        let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(256);
        let key = fbb.create_string("color");
        let value = fbb.create_string("\"red\"");
        let osb = ObjectStateBroadcast::create(
            &mut fbb,
            &ObjectStateBroadcastArgs {
                node_id: 7,
                key: Some(key),
                value: Some(value),
                source_client_id: 1000,
            },
        );
        let smsg = ServerMessage::create(
            &mut fbb,
            &ServerMessageArgs {
                payload_type: ServerPayload::ObjectStateBroadcast,
                payload: Some(osb.as_union_value()),
                sequence: 0,
                timestamp: 0.0,
            },
        );
        fbb.finish(smsg, Some(CLIENT_MESSAGE_IDENTIFIER));
        let path = format!("{}/object_state_broadcast_v1_1.bin", dir);
        write_file(&path, fbb.finished_data());
        println!("  wrote {}", path);
    }

    println!("PASS: write_golden_files");
}

// ============================================================================
// Cross-read — Rust reads C-generated binaries
// ============================================================================

fn read_c_golden_handshake(path: &str) {
    let buf = read_file(path);
    let msg = root_as_client_message(&buf)
        .unwrap_or_else(|e| panic!("read_c_golden_handshake: parse failed {}: {}", path, e));

    assert_eq!(
        msg.payload_type(),
        ClientPayload::ClientHandshake,
        "read_c_golden_handshake: wrong payload type"
    );
    let hs = msg
        .payload_as_client_handshake()
        .expect("read_c_golden_handshake: payload_as_client_handshake");
    assert_eq!(
        hs.protocol_version(),
        1,
        "read_c_golden_handshake: protocol_version"
    );

    /* Accept both "THerD-Client/0.1.0" (golden) and "cross-test/1.0.0" (cross-write) */
    assert!(
        hs.client_version().is_some(),
        "read_c_golden_handshake: client_version is None"
    );

    println!(
        "PASS: read_c_golden_handshake ({}, cv={:?})",
        path,
        hs.client_version()
    );
}

fn read_c_golden_state_update(path: &str) {
    let buf = read_file(path);
    let msg = root_as_client_message(&buf)
        .unwrap_or_else(|e| panic!("read_c_golden_state_update: parse failed {}: {}", path, e));

    assert_eq!(
        msg.payload_type(),
        ClientPayload::StateUpdate,
        "read_c_golden_state_update: wrong payload type"
    );
    let su = msg
        .payload_as_state_update()
        .expect("read_c_golden_state_update: payload_as_state_update");

    /* Verify node_id is non-zero (golden=42, cross-write=10 — both valid) */
    assert!(
        su.node_id() > 0,
        "read_c_golden_state_update: node_id={} (expected > 0)",
        su.node_id()
    );

    println!(
        "PASS: read_c_golden_state_update ({}, node_id={})",
        path,
        su.node_id()
    );
}

// ============================================================================
// Main
// ============================================================================

fn main() {
    let args: Vec<String> = env::args().collect();

    let golden_dir_default = "../../../golden".to_string();
    let golden_dir = env::var("GOLDEN_DIR").unwrap_or(golden_dir_default);

    if args.len() < 2 {
        /* Default: roundtrip + golden */
        println!("=== Roundtrip tests ===");
        test_handshake_roundtrip();
        test_state_update_roundtrip();
        test_world_metadata_roundtrip();
        println!("=== Roundtrip tests (v1.1.0) ===");
        test_server_handshake_player_node_id();
        test_object_state_change_roundtrip();
        test_object_state_broadcast_roundtrip();

        let rust_golden_dir = format!("{}/rust", golden_dir);
        println!("=== Golden file tests (C format: {}) ===", golden_dir);
        test_golden_handshake(&format!("{}/handshake_v1.bin", golden_dir));
        test_golden_state_update(&format!("{}/state_update_v1.bin", golden_dir));
        test_golden_world_metadata(&format!("{}/world_metadata_v1.bin", golden_dir));
        test_golden_v1_1(&golden_dir);
        println!("=== Golden file tests (Rust format: {}) ===", rust_golden_dir);
        test_golden_handshake(&format!("{}/handshake_v1.bin", rust_golden_dir));
        test_golden_state_update(&format!("{}/state_update_v1.bin", rust_golden_dir));
        test_golden_world_metadata(&format!("{}/world_metadata_v1.bin", rust_golden_dir));
        test_golden_v1_1(&rust_golden_dir);
        println!("PASS: all tests");
        return;
    }

    if args[1] != "--mode" || args.len() < 3 {
        eprintln!("Usage: {} [--mode <mode> [<dir>]]", args[0]);
        std::process::exit(1);
    }

    let mode = &args[2];
    let dir = args.get(3).map(|s| s.as_str());

    match mode.as_str() {
        "roundtrip" => {
            println!("=== Roundtrip tests ===");
            test_handshake_roundtrip();
            test_state_update_roundtrip();
            test_world_metadata_roundtrip();
            println!("=== Roundtrip tests (v1.1.0) ===");
            test_server_handshake_player_node_id();
            test_object_state_change_roundtrip();
            test_object_state_broadcast_roundtrip();
            println!("PASS: all roundtrip tests");
        }

        "golden" => {
            let gdir = dir.unwrap_or(&golden_dir);
            let rust_golden_dir = format!("{}/rust", gdir);
            println!("=== Golden file tests (C format: {}) ===", gdir);
            test_golden_handshake(&format!("{}/handshake_v1.bin", gdir));
            test_golden_state_update(&format!("{}/state_update_v1.bin", gdir));
            test_golden_world_metadata(&format!("{}/world_metadata_v1.bin", gdir));
            test_golden_v1_1(gdir);
            println!("=== Golden file tests (Rust format: {}) ===", rust_golden_dir);
            test_golden_handshake(&format!("{}/handshake_v1.bin", rust_golden_dir));
            test_golden_state_update(&format!("{}/state_update_v1.bin", rust_golden_dir));
            test_golden_world_metadata(&format!("{}/world_metadata_v1.bin", rust_golden_dir));
            test_golden_v1_1(&rust_golden_dir);
            println!("PASS: all golden tests");
        }

        "cross-write" => {
            let out_dir = dir.expect("--mode cross-write requires <dir>");
            println!("=== Cross-write: Rust writes binaries to {} ===", out_dir);
            write_cross_test_messages(out_dir);
        }

        "cross-read" => {
            let src_dir = dir.expect("--mode cross-read requires <dir>");
            println!(
                "=== Cross-read: Rust reads C-generated binaries from {} ===",
                src_dir
            );

            /* Try c_handshake.bin (cross-write output) then handshake_v1.bin (golden) */
            match find_file(src_dir, "c_handshake.bin", "handshake_v1.bin") {
                Some(p) => read_c_golden_handshake(&p),
                None => {
                    eprintln!(
                        "FAIL: cross-read: no handshake file in {}",
                        src_dir
                    );
                    std::process::exit(1);
                }
            }

            /* Try c_state_update.bin then state_update_v1.bin */
            match find_file(src_dir, "c_state_update.bin", "state_update_v1.bin") {
                Some(p) => read_c_golden_state_update(&p),
                None => {
                    eprintln!(
                        "FAIL: cross-read: no state_update file in {}",
                        src_dir
                    );
                    std::process::exit(1);
                }
            }

            /* v1.1.0: c_object_state_change.bin or golden object_state_change_v1_1.bin */
            match find_file(
                src_dir,
                "c_object_state_change.bin",
                "object_state_change_v1_1.bin",
            ) {
                Some(p) => verify_object_state_change_v1_1(&p),
                None => {
                    eprintln!(
                        "FAIL: cross-read: no object_state_change file in {}",
                        src_dir
                    );
                    std::process::exit(1);
                }
            }

            println!("PASS: all cross-read tests");
        }

        "golden-write" => {
            let out_dir = dir.expect("--mode golden-write requires <dir>");
            println!(
                "=== Golden-write: Rust writes golden binaries to {} ===",
                out_dir
            );
            write_golden_files(out_dir);
        }

        _ => {
            eprintln!("Unknown mode: {}", mode);
            std::process::exit(1);
        }
    }
}
