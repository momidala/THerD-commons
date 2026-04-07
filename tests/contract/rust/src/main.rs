// THerD Commons — Contract Tests for v1.1.0 Message Types (Rust)
//
// Tests FlatBuffers serialization/deserialization for:
//   Test 1: ServerHandshake.player_node_id round-trip
//   Test 2: ObjectStateChange round-trip
//   Test 3: ObjectStateBroadcast round-trip
//   Test 4: Write ObjectStateBroadcast to /tmp/therd_osb_rust.bin (cross-language)
//   Test 5: Read ObjectStateChange from /tmp/therd_osc_c.bin (if present)

use flatbuffers::FlatBufferBuilder;

// Include generated protocol types
mod therd_protocol_generated;
use therd_protocol_generated::ther_d::protocol::{
    ClientMessage, ClientMessageArgs, ClientPayload,
    ObjectStateBroadcast, ObjectStateBroadcastArgs,
    ObjectStateChange, ObjectStateChangeArgs,
    ServerHandshake, ServerHandshakeArgs,
    ServerMessage, ServerMessageArgs, ServerPayload,
    root_as_client_message,
};

const FILE_IDENTIFIER: &str = "THRD";

// =========================================================================
// Test 1: ServerHandshake with player_node_id round-trip
// =========================================================================
fn test_server_handshake_player_node_id() -> bool {
    println!("[Test 1] ServerHandshake.player_node_id round-trip");

    let mut builder = FlatBufferBuilder::new();
    let server_version = builder.create_string("0.1.0");

    let handshake = ServerHandshake::create(
        &mut builder,
        &ServerHandshakeArgs {
            protocol_version: 1,
            server_version: Some(server_version),
            accepted: true,
            reject_reason: None,
            player_node_id: 42,
        },
    );

    let msg = ServerMessage::create(
        &mut builder,
        &ServerMessageArgs {
            payload_type: ServerPayload::ServerHandshake,
            payload: Some(handshake.as_union_value()),
            sequence: 0,
            timestamp: 0.0,
        },
    );

    builder.finish(msg, Some(FILE_IDENTIFIER));
    let buf = builder.finished_data().to_vec();

    // Parse back
    let server_msg = flatbuffers::root::<ServerMessage>(&buf)
        .expect("ServerMessage root parse failed");

    assert_eq!(server_msg.payload_type(), ServerPayload::ServerHandshake,
               "payload type should be ServerHandshake");

    let payload = server_msg.payload_as_server_handshake()
        .expect("ServerHandshake payload should exist");

    assert_eq!(payload.player_node_id(), 42, "player_node_id should be 42");
    assert!(payload.accepted(), "accepted should be true");

    println!("  PASS: player_node_id == {}", payload.player_node_id());
    println!("  PASS: accepted == {}", payload.accepted());
    println!("[Test 1] PASS\n");
    true
}

// =========================================================================
// Test 2: ObjectStateChange round-trip
// =========================================================================
fn test_object_state_change_roundtrip() -> bool {
    println!("[Test 2] ObjectStateChange round-trip");

    let mut builder = FlatBufferBuilder::new();
    let key = builder.create_string("color");
    let value = builder.create_string("\"red\"");

    let osc = ObjectStateChange::create(
        &mut builder,
        &ObjectStateChangeArgs {
            node_id: 7,
            key: Some(key),
            value: Some(value),
        },
    );

    let msg = ClientMessage::create(
        &mut builder,
        &ClientMessageArgs {
            payload_type: ClientPayload::ObjectStateChange,
            payload: Some(osc.as_union_value()),
            sequence: 0,
            timestamp: 0.0,
        },
    );

    builder.finish(msg, Some(FILE_IDENTIFIER));
    let buf = builder.finished_data().to_vec();

    // Parse back
    let client_msg = root_as_client_message(&buf)
        .expect("ClientMessage root parse failed");

    assert_eq!(client_msg.payload_type(), ClientPayload::ObjectStateChange,
               "payload type should be ObjectStateChange");

    let payload = client_msg.payload_as_object_state_change()
        .expect("ObjectStateChange payload should exist");

    assert_eq!(payload.node_id(), 7, "node_id should be 7");
    assert_eq!(payload.key(), Some("color"), "key should be 'color'");
    assert_eq!(payload.value(), Some("\"red\""), "value should be '\"red\"'");

    println!("  PASS: node_id == {}", payload.node_id());
    println!("  PASS: key == {:?}", payload.key());
    println!("  PASS: value == {:?}", payload.value());
    println!("[Test 2] PASS\n");
    true
}

// =========================================================================
// Test 3: ObjectStateBroadcast round-trip
// =========================================================================
fn test_object_state_broadcast_roundtrip() -> bool {
    println!("[Test 3] ObjectStateBroadcast round-trip");

    let mut builder = FlatBufferBuilder::new();
    let key = builder.create_string("color");
    let value = builder.create_string("\"red\"");

    let osb = ObjectStateBroadcast::create(
        &mut builder,
        &ObjectStateBroadcastArgs {
            node_id: 7,
            key: Some(key),
            value: Some(value),
            source_client_id: 1000,
        },
    );

    let msg = ServerMessage::create(
        &mut builder,
        &ServerMessageArgs {
            payload_type: ServerPayload::ObjectStateBroadcast,
            payload: Some(osb.as_union_value()),
            sequence: 0,
            timestamp: 0.0,
        },
    );

    builder.finish(msg, Some(FILE_IDENTIFIER));
    let buf = builder.finished_data().to_vec();

    // Parse back
    let server_msg = flatbuffers::root::<ServerMessage>(&buf)
        .expect("ServerMessage root parse failed");

    assert_eq!(server_msg.payload_type(), ServerPayload::ObjectStateBroadcast,
               "payload type should be ObjectStateBroadcast");

    let payload = server_msg.payload_as_object_state_broadcast()
        .expect("ObjectStateBroadcast payload should exist");

    assert_eq!(payload.node_id(), 7, "node_id should be 7");
    assert_eq!(payload.key(), Some("color"), "key should be 'color'");
    assert_eq!(payload.value(), Some("\"red\""), "value should be '\"red\"'");
    assert_eq!(payload.source_client_id(), 1000, "source_client_id should be 1000");

    println!("  PASS: node_id == {}", payload.node_id());
    println!("  PASS: key == {:?}", payload.key());
    println!("  PASS: value == {:?}", payload.value());
    println!("  PASS: source_client_id == {}", payload.source_client_id());
    println!("[Test 3] PASS\n");
    true
}

// =========================================================================
// Test 4: Write ObjectStateBroadcast for C cross-language test
// =========================================================================
fn test_write_osb_for_c() -> bool {
    println!("[Test 4] Write ObjectStateBroadcast to /tmp/therd_osb_rust.bin");

    let mut builder = FlatBufferBuilder::new();
    let key = builder.create_string("health");
    let value = builder.create_string("100");

    let osb = ObjectStateBroadcast::create(
        &mut builder,
        &ObjectStateBroadcastArgs {
            node_id: 7,
            key: Some(key),
            value: Some(value),
            source_client_id: 1000,
        },
    );

    let msg = ServerMessage::create(
        &mut builder,
        &ServerMessageArgs {
            payload_type: ServerPayload::ObjectStateBroadcast,
            payload: Some(osb.as_union_value()),
            sequence: 0,
            timestamp: 0.0,
        },
    );

    builder.finish(msg, Some(FILE_IDENTIFIER));
    let buf = builder.finished_data().to_vec();

    std::fs::write("/tmp/therd_osb_rust.bin", &buf)
        .expect("Failed to write /tmp/therd_osb_rust.bin");

    println!("  PASS: wrote {} bytes to /tmp/therd_osb_rust.bin", buf.len());
    println!("[Test 4] PASS\n");
    true
}

// =========================================================================
// Test 5: Read ObjectStateChange written by C test
// Skip if /tmp/therd_osc_c.bin does not exist
// =========================================================================
fn test_read_osc_from_c() -> bool {
    println!("[Test 5] Read ObjectStateChange from /tmp/therd_osc_c.bin");

    let data = match std::fs::read("/tmp/therd_osc_c.bin") {
        Ok(d) => d,
        Err(_) => {
            println!("  SKIP: /tmp/therd_osc_c.bin not found (run C test first)\n");
            return true;
        }
    };

    let client_msg = root_as_client_message(&data)
        .expect("C-written buf: ClientMessage root parse failed");

    assert_eq!(client_msg.payload_type(), ClientPayload::ObjectStateChange,
               "C buf: payload type should be ObjectStateChange");

    let payload = client_msg.payload_as_object_state_change()
        .expect("C buf: ObjectStateChange payload should exist");

    assert_eq!(payload.node_id(), 7, "C buf: node_id should be 7");
    assert_eq!(payload.key(), Some("color"), "C buf: key should be 'color'");

    println!("  PASS: C buf node_id == {}", payload.node_id());
    println!("  PASS: C buf key == {:?}", payload.key());
    println!("[Test 5] PASS\n");
    true
}

// =========================================================================
// main
// =========================================================================
fn main() {
    println!("=== THerD Protocol v1.1.0 Contract Tests (Rust) ===\n");

    let mut pass = 0u32;
    let mut fail = 0u32;

    let tests: &[(&str, fn() -> bool)] = &[
        ("ServerHandshake.player_node_id", test_server_handshake_player_node_id),
        ("ObjectStateChange round-trip",   test_object_state_change_roundtrip),
        ("ObjectStateBroadcast round-trip", test_object_state_broadcast_roundtrip),
        ("Write OSB for C",                test_write_osb_for_c),
        ("Read OSC from C",                test_read_osc_from_c),
    ];

    for (name, test_fn) in tests {
        if test_fn() {
            pass += 1;
        } else {
            eprintln!("FAILED: {}", name);
            fail += 1;
        }
    }

    println!("=== Results: {} passed, {} failed ===", pass, fail);
    if fail > 0 {
        std::process::exit(1);
    }
}
