/**
 * THerD Commons — Contract Tests for v1.1.0 Message Types
 *
 * Tests FlatBuffers serialization/deserialization for:
 *   Test 1: ServerHandshake.player_node_id round-trip
 *   Test 2: ObjectStateChange round-trip
 *   Test 3: ObjectStateBroadcast round-trip
 *   Test 4: Write ObjectStateChange to /tmp/therd_osc_c.bin (cross-language)
 *   Test 5: Read ObjectStateBroadcast from /tmp/therd_osb_rust.bin (if present)
 *
 * Uses manual flatcc start/add/end builder pattern (Phase 14 decision).
 * Union payload is read via: (CastType)THerD_Protocol_XXXMessage_payload(msg)
 *
 * Build: gcc -I../../generated/c -I${FLATCC_DIR}/include \
 *             -o test-c c/test_protocol.c -L${FLATCC_DIR}/lib -lflatccrt
 */

#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <stdint.h>

#include "therd_protocol_reader.h"
#include "therd_protocol_builder.h"
#include "therd_protocol_verifier.h"
#include "flatcc/flatcc_builder.h"

/* -------------------------------------------------------------------------
 * Helpers
 * ---------------------------------------------------------------------- */

static int g_pass = 0;
static int g_fail = 0;

#define ASSERT_TRUE(cond, msg) \
    do { if (cond) { printf("  PASS: %s\n", msg); g_pass++; } \
         else      { printf("  FAIL: %s\n", msg); g_fail++; } } while(0)

#define ASSERT_EQ_U32(a, b, msg) \
    do { uint32_t _a = (uint32_t)(a), _b = (uint32_t)(b); \
         if (_a == _b) { printf("  PASS: %s (%u)\n", msg, _a); g_pass++; } \
         else          { printf("  FAIL: %s (got %u, want %u)\n", msg, _a, _b); g_fail++; } } while(0)

#define ASSERT_STR_EQ(a, b, msg) \
    do { const char *_a = (const char *)(a); const char *_b = (b); \
         if (_a && _b && strcmp(_a, _b) == 0) { printf("  PASS: %s (%s)\n", msg, _a); g_pass++; } \
         else { printf("  FAIL: %s (got '%s', want '%s')\n", msg, _a ? _a : "(null)", _b ? _b : "(null)"); g_fail++; } } while(0)

static void *finalize_buf(flatcc_builder_t *B, size_t *size_out) {
    return flatcc_builder_finalize_aligned_buffer(B, size_out);
}

/* Write bytes to file. Returns 0 on success. */
static int write_file(const char *path, const void *data, size_t size) {
    FILE *f = fopen(path, "wb");
    if (!f) return -1;
    fwrite(data, 1, size, f);
    fclose(f);
    return 0;
}

/* Read file to heap buffer. Returns NULL if not found (not a fatal error). */
static void *read_file(const char *path, size_t *size_out) {
    FILE *f = fopen(path, "rb");
    if (!f) return NULL;
    fseek(f, 0, SEEK_END);
    long sz = ftell(f);
    rewind(f);
    if (sz <= 0) { fclose(f); return NULL; }
    void *buf = malloc((size_t)sz);
    if (!buf) { fclose(f); return NULL; }
    fread(buf, 1, (size_t)sz, f);
    fclose(f);
    *size_out = (size_t)sz;
    return buf;
}

/* =========================================================================
 * Test 1: ServerHandshake with player_node_id round-trip
 * ====================================================================== */
static int test_server_handshake_player_node_id(void) {
    printf("[Test 1] ServerHandshake.player_node_id round-trip\n");

    flatcc_builder_t B;
    flatcc_builder_init(&B);

    THerD_Protocol_ServerMessage_start_as_root(&B);

    THerD_Protocol_ServerHandshake_start(&B);
    THerD_Protocol_ServerHandshake_protocol_version_add(&B, 1);
    THerD_Protocol_ServerHandshake_server_version_create_str(&B, "0.1.0");
    THerD_Protocol_ServerHandshake_accepted_add(&B, flatbuffers_true);
    THerD_Protocol_ServerHandshake_player_node_id_add(&B, 42);
    THerD_Protocol_ServerHandshake_ref_t hs = THerD_Protocol_ServerHandshake_end(&B);

    THerD_Protocol_ServerMessage_payload_add(
        &B, THerD_Protocol_ServerPayload_as_ServerHandshake(hs));
    THerD_Protocol_ServerMessage_sequence_add(&B, 0);
    THerD_Protocol_ServerMessage_timestamp_add(&B, 0.0);
    THerD_Protocol_ServerMessage_end_as_root(&B);

    size_t size;
    void *buf = finalize_buf(&B, &size);
    ASSERT_TRUE(buf != NULL, "buffer allocated");
    if (!buf) { flatcc_builder_clear(&B); return 1; }

    /* Verify */
    int vr = THerD_Protocol_ServerMessage_verify_as_root(buf, size);
    ASSERT_TRUE(vr == 0, "verify_as_root succeeds");

    /* Read back */
    THerD_Protocol_ServerMessage_table_t msg =
        THerD_Protocol_ServerMessage_as_root(buf);
    ASSERT_TRUE(msg != NULL, "as_root non-null");

    THerD_Protocol_ServerPayload_union_type_t ptype =
        THerD_Protocol_ServerMessage_payload_type(msg);
    ASSERT_TRUE(ptype == THerD_Protocol_ServerPayload_ServerHandshake,
                "payload type == ServerHandshake");

    THerD_Protocol_ServerHandshake_table_t payload =
        (THerD_Protocol_ServerHandshake_table_t)THerD_Protocol_ServerMessage_payload(msg);
    ASSERT_TRUE(payload != NULL, "ServerHandshake payload non-null");
    ASSERT_TRUE(THerD_Protocol_ServerHandshake_accepted(payload) == flatbuffers_true,
                "accepted == true");
    ASSERT_EQ_U32(THerD_Protocol_ServerHandshake_player_node_id(payload), 42,
                  "player_node_id == 42");

    flatcc_builder_aligned_free(buf);
    flatcc_builder_clear(&B);
    printf("[Test 1] PASS\n\n");
    return 0;
}

/* =========================================================================
 * Test 2: ObjectStateChange round-trip
 * ====================================================================== */
static int test_object_state_change_roundtrip(void) {
    printf("[Test 2] ObjectStateChange round-trip\n");

    flatcc_builder_t B;
    flatcc_builder_init(&B);

    THerD_Protocol_ClientMessage_start_as_root(&B);

    THerD_Protocol_ObjectStateChange_start(&B);
    THerD_Protocol_ObjectStateChange_node_id_add(&B, 7);
    THerD_Protocol_ObjectStateChange_key_create_str(&B, "color");
    THerD_Protocol_ObjectStateChange_value_create_str(&B, "\"red\"");
    THerD_Protocol_ObjectStateChange_ref_t osc = THerD_Protocol_ObjectStateChange_end(&B);

    THerD_Protocol_ClientMessage_payload_add(
        &B, THerD_Protocol_ClientPayload_as_ObjectStateChange(osc));
    THerD_Protocol_ClientMessage_sequence_add(&B, 0);
    THerD_Protocol_ClientMessage_timestamp_add(&B, 0.0);
    THerD_Protocol_ClientMessage_end_as_root(&B);

    size_t size;
    void *buf = finalize_buf(&B, &size);
    ASSERT_TRUE(buf != NULL, "buffer allocated");
    if (!buf) { flatcc_builder_clear(&B); return 1; }

    /* Verify */
    int vr = THerD_Protocol_ClientMessage_verify_as_root(buf, size);
    ASSERT_TRUE(vr == 0, "verify_as_root succeeds");

    /* Read back */
    THerD_Protocol_ClientMessage_table_t msg =
        THerD_Protocol_ClientMessage_as_root(buf);
    ASSERT_TRUE(msg != NULL, "as_root non-null");

    THerD_Protocol_ClientPayload_union_type_t ptype =
        THerD_Protocol_ClientMessage_payload_type(msg);
    ASSERT_TRUE(ptype == THerD_Protocol_ClientPayload_ObjectStateChange,
                "payload type == ObjectStateChange");

    THerD_Protocol_ObjectStateChange_table_t payload =
        (THerD_Protocol_ObjectStateChange_table_t)THerD_Protocol_ClientMessage_payload(msg);
    ASSERT_TRUE(payload != NULL, "ObjectStateChange payload non-null");
    ASSERT_EQ_U32(THerD_Protocol_ObjectStateChange_node_id(payload), 7,
                  "node_id == 7");
    ASSERT_STR_EQ(THerD_Protocol_ObjectStateChange_key(payload), "color",
                  "key == \"color\"");
    ASSERT_STR_EQ(THerD_Protocol_ObjectStateChange_value(payload), "\"red\"",
                  "value == \"\\\"red\\\"\"");

    flatcc_builder_aligned_free(buf);
    flatcc_builder_clear(&B);
    printf("[Test 2] PASS\n\n");
    return 0;
}

/* =========================================================================
 * Test 3: ObjectStateBroadcast round-trip
 * ====================================================================== */
static int test_object_state_broadcast_roundtrip(void) {
    printf("[Test 3] ObjectStateBroadcast round-trip\n");

    flatcc_builder_t B;
    flatcc_builder_init(&B);

    THerD_Protocol_ServerMessage_start_as_root(&B);

    THerD_Protocol_ObjectStateBroadcast_start(&B);
    THerD_Protocol_ObjectStateBroadcast_node_id_add(&B, 7);
    THerD_Protocol_ObjectStateBroadcast_key_create_str(&B, "color");
    THerD_Protocol_ObjectStateBroadcast_value_create_str(&B, "\"red\"");
    THerD_Protocol_ObjectStateBroadcast_source_client_id_add(&B, 1000);
    THerD_Protocol_ObjectStateBroadcast_ref_t osb = THerD_Protocol_ObjectStateBroadcast_end(&B);

    THerD_Protocol_ServerMessage_payload_add(
        &B, THerD_Protocol_ServerPayload_as_ObjectStateBroadcast(osb));
    THerD_Protocol_ServerMessage_sequence_add(&B, 0);
    THerD_Protocol_ServerMessage_timestamp_add(&B, 0.0);
    THerD_Protocol_ServerMessage_end_as_root(&B);

    size_t size;
    void *buf = finalize_buf(&B, &size);
    ASSERT_TRUE(buf != NULL, "buffer allocated");
    if (!buf) { flatcc_builder_clear(&B); return 1; }

    /* Verify */
    int vr = THerD_Protocol_ServerMessage_verify_as_root(buf, size);
    ASSERT_TRUE(vr == 0, "verify_as_root succeeds");

    /* Read back */
    THerD_Protocol_ServerMessage_table_t msg =
        THerD_Protocol_ServerMessage_as_root(buf);
    ASSERT_TRUE(msg != NULL, "as_root non-null");

    THerD_Protocol_ServerPayload_union_type_t ptype =
        THerD_Protocol_ServerMessage_payload_type(msg);
    ASSERT_TRUE(ptype == THerD_Protocol_ServerPayload_ObjectStateBroadcast,
                "payload type == ObjectStateBroadcast");

    THerD_Protocol_ObjectStateBroadcast_table_t payload =
        (THerD_Protocol_ObjectStateBroadcast_table_t)THerD_Protocol_ServerMessage_payload(msg);
    ASSERT_TRUE(payload != NULL, "ObjectStateBroadcast payload non-null");
    ASSERT_EQ_U32(THerD_Protocol_ObjectStateBroadcast_node_id(payload), 7,
                  "node_id == 7");
    ASSERT_STR_EQ(THerD_Protocol_ObjectStateBroadcast_key(payload), "color",
                  "key == \"color\"");
    ASSERT_STR_EQ(THerD_Protocol_ObjectStateBroadcast_value(payload), "\"red\"",
                  "value == \"\\\"red\\\"\"");
    ASSERT_EQ_U32(THerD_Protocol_ObjectStateBroadcast_source_client_id(payload), 1000,
                  "source_client_id == 1000");

    flatcc_builder_aligned_free(buf);
    flatcc_builder_clear(&B);
    printf("[Test 3] PASS\n\n");
    return 0;
}

/* =========================================================================
 * Test 4: Write ObjectStateChange binary for Rust cross-language test
 * ====================================================================== */
static int test_write_osc_for_rust(void) {
    printf("[Test 4] Write ObjectStateChange to /tmp/therd_osc_c.bin\n");

    flatcc_builder_t B;
    flatcc_builder_init(&B);

    THerD_Protocol_ClientMessage_start_as_root(&B);

    THerD_Protocol_ObjectStateChange_start(&B);
    THerD_Protocol_ObjectStateChange_node_id_add(&B, 7);
    THerD_Protocol_ObjectStateChange_key_create_str(&B, "color");
    THerD_Protocol_ObjectStateChange_value_create_str(&B, "\"red\"");
    THerD_Protocol_ObjectStateChange_ref_t osc = THerD_Protocol_ObjectStateChange_end(&B);

    THerD_Protocol_ClientMessage_payload_add(
        &B, THerD_Protocol_ClientPayload_as_ObjectStateChange(osc));
    THerD_Protocol_ClientMessage_sequence_add(&B, 0);
    THerD_Protocol_ClientMessage_timestamp_add(&B, 0.0);
    THerD_Protocol_ClientMessage_end_as_root(&B);

    size_t size;
    void *buf = finalize_buf(&B, &size);
    ASSERT_TRUE(buf != NULL, "buffer allocated");
    if (!buf) { flatcc_builder_clear(&B); return 1; }

    int wr = write_file("/tmp/therd_osc_c.bin", buf, size);
    ASSERT_TRUE(wr == 0, "write /tmp/therd_osc_c.bin succeeded");

    flatcc_builder_aligned_free(buf);
    flatcc_builder_clear(&B);
    printf("[Test 4] PASS\n\n");
    return 0;
}

/* =========================================================================
 * Test 5: Read ObjectStateBroadcast written by Rust test
 * Skip if /tmp/therd_osb_rust.bin does not exist.
 * ====================================================================== */
static int test_read_osb_from_rust(void) {
    printf("[Test 5] Read ObjectStateBroadcast from /tmp/therd_osb_rust.bin\n");

    size_t size = 0;
    void *buf = read_file("/tmp/therd_osb_rust.bin", &size);
    if (!buf) {
        printf("  SKIP: /tmp/therd_osb_rust.bin not found (run Rust test first)\n\n");
        return 0;
    }

    /* Verify */
    int vr = THerD_Protocol_ServerMessage_verify_as_root(buf, size);
    ASSERT_TRUE(vr == 0, "Rust-written buf verify_as_root succeeds");

    /* Read back */
    THerD_Protocol_ServerMessage_table_t msg =
        THerD_Protocol_ServerMessage_as_root(buf);
    ASSERT_TRUE(msg != NULL, "Rust buf: as_root non-null");

    THerD_Protocol_ServerPayload_union_type_t ptype =
        THerD_Protocol_ServerMessage_payload_type(msg);
    ASSERT_TRUE(ptype == THerD_Protocol_ServerPayload_ObjectStateBroadcast,
                "Rust buf: payload type == ObjectStateBroadcast");

    if (ptype == THerD_Protocol_ServerPayload_ObjectStateBroadcast) {
        THerD_Protocol_ObjectStateBroadcast_table_t payload =
            (THerD_Protocol_ObjectStateBroadcast_table_t)
            THerD_Protocol_ServerMessage_payload(msg);
        ASSERT_TRUE(payload != NULL, "Rust buf: payload non-null");
        ASSERT_EQ_U32(THerD_Protocol_ObjectStateBroadcast_node_id(payload), 7,
                      "Rust buf: node_id == 7");
        ASSERT_STR_EQ(THerD_Protocol_ObjectStateBroadcast_key(payload), "health",
                      "Rust buf: key == \"health\"");
        ASSERT_STR_EQ(THerD_Protocol_ObjectStateBroadcast_value(payload), "100",
                      "Rust buf: value == \"100\"");
    }

    free(buf);
    printf("[Test 5] PASS\n\n");
    return 0;
}

/* =========================================================================
 * main
 * ====================================================================== */
int main(void) {
    printf("=== THerD Protocol v1.1.0 Contract Tests (C) ===\n\n");

    test_server_handshake_player_node_id();
    test_object_state_change_roundtrip();
    test_object_state_broadcast_roundtrip();
    test_write_osc_for_rust();
    test_read_osb_from_rust();

    printf("=== Results: %d passed, %d failed ===\n", g_pass, g_fail);
    return (g_fail > 0) ? 1 : 0;
}
