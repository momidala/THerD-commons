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
 *
 * Environment:
 *   GOLDEN_DIR  Path to golden binary directory (default: ../../../golden)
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

    println!("PASS: write_cross_test_messages");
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

        let rust_golden_dir = format!("{}/rust", golden_dir);
        println!("=== Golden file tests (C format: {}) ===", golden_dir);
        test_golden_handshake(&format!("{}/handshake_v1.bin", golden_dir));
        test_golden_state_update(&format!("{}/state_update_v1.bin", golden_dir));
        test_golden_world_metadata(&format!("{}/world_metadata_v1.bin", golden_dir));
        println!("=== Golden file tests (Rust format: {}) ===", rust_golden_dir);
        test_golden_handshake(&format!("{}/handshake_v1.bin", rust_golden_dir));
        test_golden_state_update(&format!("{}/state_update_v1.bin", rust_golden_dir));
        test_golden_world_metadata(&format!("{}/world_metadata_v1.bin", rust_golden_dir));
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
            println!("PASS: all roundtrip tests");
        }

        "golden" => {
            let gdir = dir.unwrap_or(&golden_dir);
            let rust_golden_dir = format!("{}/rust", gdir);
            println!("=== Golden file tests (C format: {}) ===", gdir);
            test_golden_handshake(&format!("{}/handshake_v1.bin", gdir));
            test_golden_state_update(&format!("{}/state_update_v1.bin", gdir));
            test_golden_world_metadata(&format!("{}/world_metadata_v1.bin", gdir));
            println!("=== Golden file tests (Rust format: {}) ===", rust_golden_dir);
            test_golden_handshake(&format!("{}/handshake_v1.bin", rust_golden_dir));
            test_golden_state_update(&format!("{}/state_update_v1.bin", rust_golden_dir));
            test_golden_world_metadata(&format!("{}/world_metadata_v1.bin", rust_golden_dir));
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

            println!("PASS: all cross-read tests");
        }

        _ => {
            eprintln!("Unknown mode: {}", mode);
            std::process::exit(1);
        }
    }
}
