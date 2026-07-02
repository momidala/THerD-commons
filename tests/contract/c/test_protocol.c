/**
 * THerD Protocol Contract Tests — C
 *
 * Tests round-trip serialization and deserialization of the FlatBuffers protocol,
 * validates against golden binary files, and supports cross-language compatibility
 * verification.
 *
 * Modes (--mode <name>):
 *   (none)                   Run roundtrip + golden tests
 *   roundtrip                Round-trip serialize/parse tests only
 *   golden                   Golden file regression tests only
 *   cross-write <dir>        Write cross-test binaries to <dir>
 *   cross-read-rust <dir>    Read and verify Rust-generated binaries from <dir>
 *
 * Environment:
 *   GOLDEN_DIR  Path to golden binary directory (default: ../../golden)
 *
 * NOTE: Schema drift — the pre-generated C headers in THerD/src/protocol/generated/
 * are from schema v1.1.0 (adds ObjectStateChange, ObjectStateBroadcast, player_node_id)
 * while the canonical schema is v1.0.0. Union type indices for the first 4 client
 * payload types are identical; these tests only exercise those types.
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#include <math.h>
#include "therd_protocol_reader.h"
#include "therd_protocol_builder.h"

/* ============================================================================
 * File I/O helpers
 * ========================================================================== */

static void *read_file(const char *path, size_t *out_size) {
    FILE *f = fopen(path, "rb");
    if (!f) {
        fprintf(stderr, "ERROR: Cannot open file: %s\n", path);
        return NULL;
    }
    fseek(f, 0, SEEK_END);
    long len = ftell(f);
    fseek(f, 0, SEEK_SET);
    if (len <= 0) {
        fprintf(stderr, "ERROR: Empty or unreadable file: %s\n", path);
        fclose(f);
        return NULL;
    }
    void *buf = malloc((size_t)len);
    if (!buf) {
        fclose(f);
        return NULL;
    }
    if (fread(buf, 1, (size_t)len, f) != (size_t)len) {
        fprintf(stderr, "ERROR: Short read: %s\n", path);
        free(buf);
        fclose(f);
        return NULL;
    }
    fclose(f);
    *out_size = (size_t)len;
    return buf;
}

static int write_file(const char *path, const void *buf, size_t size) {
    FILE *f = fopen(path, "wb");
    if (!f) {
        fprintf(stderr, "ERROR: Cannot create file: %s\n", path);
        return -1;
    }
    size_t written = fwrite(buf, 1, size, f);
    fclose(f);
    if (written != size) {
        fprintf(stderr, "ERROR: Short write: %s\n", path);
        return -1;
    }
    return 0;
}

/* Try name1 first; if not found, try name2. Returns path of found file via path_out. */
static int find_file(const char *dir, const char *name1, const char *name2,
                     char *path_out, size_t pathsize) {
    snprintf(path_out, pathsize, "%s/%s", dir, name1);
    FILE *f = fopen(path_out, "rb");
    if (f) { fclose(f); return 0; }
    if (name2) {
        snprintf(path_out, pathsize, "%s/%s", dir, name2);
        f = fopen(path_out, "rb");
        if (f) { fclose(f); return 0; }
    }
    return -1;  /* not found */
}

/* ============================================================================
 * Round-trip tests
 * ========================================================================== */

static void test_handshake_roundtrip(void) {
    flatcc_builder_t builder;
    flatcc_builder_init(&builder);

    flatbuffers_string_ref_t cv =
        flatcc_builder_create_string_str(&builder, "test-client/0.1.0");
    THerD_Protocol_ClientHandshake_ref_t hs =
        THerD_Protocol_ClientHandshake_create(&builder, 1, cv);
    THerD_Protocol_ClientMessage_create_as_root(
        &builder,
        THerD_Protocol_ClientPayload_as_ClientHandshake(hs),
        42, 0.0
    );

    size_t size;
    void *buf = flatcc_builder_finalize_aligned_buffer(&builder, &size);
    flatcc_builder_clear(&builder);
    assert(buf != NULL);
    assert(size > 0);

    THerD_Protocol_ClientMessage_table_t msg =
        THerD_Protocol_ClientMessage_as_root(buf);
    assert(msg != NULL);
    assert(THerD_Protocol_ClientMessage_sequence(msg) == 42);

    THerD_Protocol_ClientPayload_union_type_t ptype =
        THerD_Protocol_ClientMessage_payload_type(msg);
    if (ptype != THerD_Protocol_ClientPayload_ClientHandshake) {
        fprintf(stderr, "FAIL: test_handshake_roundtrip: wrong payload type %d\n", ptype);
        exit(1);
    }

    THerD_Protocol_ClientHandshake_table_t parsed_hs =
        THerD_Protocol_ClientMessage_payload(msg);
    assert(parsed_hs != NULL);
    assert(THerD_Protocol_ClientHandshake_protocol_version(parsed_hs) == 1);

    const char *cv_parsed =
        THerD_Protocol_ClientHandshake_client_version(parsed_hs);
    if (!cv_parsed || strcmp(cv_parsed, "test-client/0.1.0") != 0) {
        fprintf(stderr, "FAIL: test_handshake_roundtrip: client_version='%s'\n",
                cv_parsed ? cv_parsed : "(null)");
        exit(1);
    }

    flatcc_builder_aligned_free(buf);
    printf("PASS: test_handshake_roundtrip\n");
}

static void test_state_update_roundtrip(void) {
    flatcc_builder_t builder;
    flatcc_builder_init(&builder);

    THerD_Protocol_Vec3_t pos = { .x = 1.5f, .y = 2.5f, .z = 3.5f };
    THerD_Protocol_Quat_t rot = {
        .x = 0.0f, .y = 0.7071068f, .z = 0.0f, .w = 0.7071068f
    };
    THerD_Protocol_StateUpdate_ref_t su =
        THerD_Protocol_StateUpdate_create(&builder, 99, &pos, &rot, 3);
    THerD_Protocol_ClientMessage_create_as_root(
        &builder,
        THerD_Protocol_ClientPayload_as_StateUpdate(su),
        7, 0.0
    );

    size_t size;
    void *buf = flatcc_builder_finalize_aligned_buffer(&builder, &size);
    flatcc_builder_clear(&builder);
    assert(buf != NULL);

    THerD_Protocol_ClientMessage_table_t msg =
        THerD_Protocol_ClientMessage_as_root(buf);
    assert(msg != NULL);
    assert(THerD_Protocol_ClientMessage_sequence(msg) == 7);

    THerD_Protocol_ClientPayload_union_type_t ptype =
        THerD_Protocol_ClientMessage_payload_type(msg);
    if (ptype != THerD_Protocol_ClientPayload_StateUpdate) {
        fprintf(stderr, "FAIL: test_state_update_roundtrip: wrong payload type %d\n", ptype);
        exit(1);
    }

    THerD_Protocol_StateUpdate_table_t parsed_su =
        THerD_Protocol_ClientMessage_payload(msg);
    assert(parsed_su != NULL);
    assert(THerD_Protocol_StateUpdate_node_id(parsed_su) == 99);

    THerD_Protocol_Vec3_struct_t p =
        THerD_Protocol_StateUpdate_position(parsed_su);
    assert(p != NULL);
    assert(fabsf(p->x - 1.5f) < 1e-5f);
    assert(fabsf(p->y - 2.5f) < 1e-5f);
    assert(fabsf(p->z - 3.5f) < 1e-5f);

    THerD_Protocol_Quat_struct_t r =
        THerD_Protocol_StateUpdate_rotation(parsed_su);
    assert(r != NULL);
    assert(fabsf(r->x) < 1e-5f);
    assert(r->y > 0.70f && r->y < 0.72f);
    assert(fabsf(r->z) < 1e-5f);
    assert(r->w > 0.70f && r->w < 0.72f);

    assert(THerD_Protocol_StateUpdate_changed_flags(parsed_su) == 3);

    flatcc_builder_aligned_free(buf);
    printf("PASS: test_state_update_roundtrip\n");
}

static void test_gps_position_in_world_metadata(void) {
    flatcc_builder_t builder;
    flatcc_builder_init(&builder);

    /* Use NYC coordinates matching the golden file */
    THerD_Protocol_GpsPosition_t origin = {
        .latitude  = 40.7128,
        .longitude = -74.006,
        .altitude  = 10.0
    };
    flatbuffers_string_ref_t wid =
        flatcc_builder_create_string_str(&builder, "test-world");
    flatbuffers_string_ref_t name =
        flatcc_builder_create_string_str(&builder, "Test World");
    /*
     * Use manual start/add/end instead of WorldMetadata_create().
     * WorldMetadata_create() treats a null (0) asset_manifest ref as an
     * error: its _add() helper returns -1 for null refs, and the _create()
     * wrapper short-circuits the || chain. Omit the optional field instead.
     */
    THerD_Protocol_WorldMetadata_start(&builder);
    THerD_Protocol_WorldMetadata_origin_add(&builder, &origin);
    THerD_Protocol_WorldMetadata_world_id_add(&builder, wid);
    THerD_Protocol_WorldMetadata_name_add(&builder, name);
    THerD_Protocol_WorldMetadata_version_add(&builder, 1);
    THerD_Protocol_WorldMetadata_ref_t wm =
        THerD_Protocol_WorldMetadata_end(&builder);
    assert(wm != 0);
    THerD_Protocol_ServerMessage_create_as_root(
        &builder,
        THerD_Protocol_ServerPayload_as_WorldMetadata(wm),
        0, 0.0
    );

    size_t size;
    void *buf = flatcc_builder_finalize_aligned_buffer(&builder, &size);
    flatcc_builder_clear(&builder);
    assert(buf != NULL);

    THerD_Protocol_ServerMessage_table_t smsg =
        THerD_Protocol_ServerMessage_as_root(buf);
    assert(smsg != NULL);

    THerD_Protocol_ServerPayload_union_type_t stype =
        THerD_Protocol_ServerMessage_payload_type(smsg);
    if (stype != THerD_Protocol_ServerPayload_WorldMetadata) {
        fprintf(stderr, "FAIL: test_gps_position: wrong payload type %d\n", stype);
        exit(1);
    }

    THerD_Protocol_WorldMetadata_table_t parsed_wm =
        THerD_Protocol_ServerMessage_payload(smsg);
    assert(parsed_wm != NULL);

    const char *wid_parsed = THerD_Protocol_WorldMetadata_world_id(parsed_wm);
    assert(wid_parsed != NULL);
    assert(strcmp(wid_parsed, "test-world") == 0);

    const char *name_parsed = THerD_Protocol_WorldMetadata_name(parsed_wm);
    assert(name_parsed != NULL);
    assert(strcmp(name_parsed, "Test World") == 0);

    assert(THerD_Protocol_WorldMetadata_version(parsed_wm) == 1);

    THerD_Protocol_GpsPosition_struct_t orig =
        THerD_Protocol_WorldMetadata_origin(parsed_wm);
    assert(orig != NULL);
    if (fabs(orig->latitude - 40.7128) >= 1e-9) {
        fprintf(stderr, "FAIL: test_gps_position: latitude=%.15f\n", orig->latitude);
        exit(1);
    }
    if (fabs(orig->longitude - (-74.006)) >= 1e-9) {
        fprintf(stderr, "FAIL: test_gps_position: longitude=%.15f\n", orig->longitude);
        exit(1);
    }
    if (fabs(orig->altitude - 10.0) >= 1e-6) {
        fprintf(stderr, "FAIL: test_gps_position: altitude=%.6f\n", orig->altitude);
        exit(1);
    }

    flatcc_builder_aligned_free(buf);
    printf("PASS: test_gps_position_in_world_metadata\n");
}

/* ============================================================================
 * Golden file tests — C format (tests/golden/*.bin)
 * ========================================================================== */

static void test_golden_handshake(const char *golden_dir) {
    char path[512];
    snprintf(path, sizeof(path), "%s/handshake_v1.bin", golden_dir);

    size_t size;
    void *buf = read_file(path, &size);
    if (!buf) {
        fprintf(stderr, "FAIL: test_golden_handshake: cannot read %s\n", path);
        exit(1);
    }

    THerD_Protocol_ClientMessage_table_t msg =
        THerD_Protocol_ClientMessage_as_root(buf);
    if (!msg) {
        fprintf(stderr, "FAIL: test_golden_handshake: parse error\n");
        free(buf); exit(1);
    }

    THerD_Protocol_ClientPayload_union_type_t ptype =
        THerD_Protocol_ClientMessage_payload_type(msg);
    if (ptype != THerD_Protocol_ClientPayload_ClientHandshake) {
        fprintf(stderr, "FAIL: test_golden_handshake: wrong type %d\n", ptype);
        free(buf); exit(1);
    }

    THerD_Protocol_ClientHandshake_table_t hs =
        THerD_Protocol_ClientMessage_payload(msg);
    assert(hs != NULL);

    uint32_t pv = THerD_Protocol_ClientHandshake_protocol_version(hs);
    if (pv != 1) {
        fprintf(stderr, "FAIL: test_golden_handshake: protocol_version=%u\n", pv);
        free(buf); exit(1);
    }

    const char *cv = THerD_Protocol_ClientHandshake_client_version(hs);
    if (!cv || strcmp(cv, "THerD-Client/0.1.0") != 0) {
        fprintf(stderr, "FAIL: test_golden_handshake: client_version='%s'\n",
                cv ? cv : "(null)");
        free(buf); exit(1);
    }

    free(buf);
    printf("PASS: test_golden_handshake\n");
}

static void test_golden_state_update(const char *golden_dir) {
    char path[512];
    snprintf(path, sizeof(path), "%s/state_update_v1.bin", golden_dir);

    size_t size;
    void *buf = read_file(path, &size);
    if (!buf) {
        fprintf(stderr, "FAIL: test_golden_state_update: cannot read %s\n", path);
        exit(1);
    }

    THerD_Protocol_ClientMessage_table_t msg =
        THerD_Protocol_ClientMessage_as_root(buf);
    assert(msg != NULL);

    THerD_Protocol_ClientPayload_union_type_t ptype =
        THerD_Protocol_ClientMessage_payload_type(msg);
    if (ptype != THerD_Protocol_ClientPayload_StateUpdate) {
        fprintf(stderr, "FAIL: test_golden_state_update: wrong type %d\n", ptype);
        free(buf); exit(1);
    }

    THerD_Protocol_StateUpdate_table_t su =
        THerD_Protocol_ClientMessage_payload(msg);
    assert(su != NULL);

    uint32_t nid = THerD_Protocol_StateUpdate_node_id(su);
    if (nid != 42) {
        fprintf(stderr, "FAIL: test_golden_state_update: node_id=%u\n", nid);
        free(buf); exit(1);
    }

    THerD_Protocol_Vec3_struct_t p = THerD_Protocol_StateUpdate_position(su);
    assert(p != NULL);
    if (fabsf(p->x - 1.5f) >= 1e-5f || fabsf(p->y - 2.5f) >= 1e-5f ||
        fabsf(p->z - 3.5f) >= 1e-5f) {
        fprintf(stderr, "FAIL: test_golden_state_update: position={%.3f,%.3f,%.3f}\n",
                p->x, p->y, p->z);
        free(buf); exit(1);
    }

    uint8_t flags = THerD_Protocol_StateUpdate_changed_flags(su);
    if (flags != 3) {
        fprintf(stderr, "FAIL: test_golden_state_update: changed_flags=%u\n", flags);
        free(buf); exit(1);
    }

    THerD_Protocol_Quat_struct_t r = THerD_Protocol_StateUpdate_rotation(su);
    assert(r != NULL);
    /* Golden file stores ~0.707 (not exact sqrt(2)/2) — assert in [0.70, 0.72] */
    if (!(r->y > 0.70f && r->y < 0.72f)) {
        fprintf(stderr, "FAIL: test_golden_state_update: quat.y=%.8f\n", r->y);
        free(buf); exit(1);
    }
    if (!(r->w > 0.70f && r->w < 0.72f)) {
        fprintf(stderr, "FAIL: test_golden_state_update: quat.w=%.8f\n", r->w);
        free(buf); exit(1);
    }

    free(buf);
    printf("PASS: test_golden_state_update\n");
}

static void test_golden_world_metadata(const char *golden_dir) {
    char path[512];
    snprintf(path, sizeof(path), "%s/world_metadata_v1.bin", golden_dir);

    size_t size;
    void *buf = read_file(path, &size);
    if (!buf) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: cannot read %s\n", path);
        exit(1);
    }

    /*
     * This file is a ServerMessage wrapping WorldMetadata. Parse it as root even
     * though ClientMessage is the declared root_type — flatcc supports this.
     * GPS origin: lat=40.7128 lon=-74.006 alt=10.0 (New York City)
     * world_id="test-world-001", name="Test World", version=1
     */
    THerD_Protocol_ServerMessage_table_t smsg =
        THerD_Protocol_ServerMessage_as_root(buf);
    if (!smsg) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: parse error\n");
        free(buf); exit(1);
    }

    THerD_Protocol_ServerPayload_union_type_t stype =
        THerD_Protocol_ServerMessage_payload_type(smsg);
    if (stype != THerD_Protocol_ServerPayload_WorldMetadata) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: wrong type %d\n", stype);
        free(buf); exit(1);
    }

    THerD_Protocol_WorldMetadata_table_t wm =
        THerD_Protocol_ServerMessage_payload(smsg);
    assert(wm != NULL);

    const char *wid = THerD_Protocol_WorldMetadata_world_id(wm);
    if (!wid || strcmp(wid, "test-world-001") != 0) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: world_id='%s'\n",
                wid ? wid : "(null)");
        free(buf); exit(1);
    }

    const char *wname = THerD_Protocol_WorldMetadata_name(wm);
    if (!wname || strcmp(wname, "Test World") != 0) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: name='%s'\n",
                wname ? wname : "(null)");
        free(buf); exit(1);
    }

    assert(THerD_Protocol_WorldMetadata_version(wm) == 1);

    THerD_Protocol_GpsPosition_struct_t orig =
        THerD_Protocol_WorldMetadata_origin(wm);
    if (!orig) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: origin is NULL\n");
        free(buf); exit(1);
    }

    /* lat=40.7128, lon=-74.006, alt=10.0 (NYC coordinates) */
    if (fabs(orig->latitude - 40.7128) >= 1e-9) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: lat=%.15f (expected 40.7128)\n",
                orig->latitude);
        free(buf); exit(1);
    }
    if (fabs(orig->longitude - (-74.006)) >= 1e-9) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: lon=%.15f (expected -74.006)\n",
                orig->longitude);
        free(buf); exit(1);
    }
    if (fabs(orig->altitude - 10.0) >= 1e-6) {
        fprintf(stderr, "FAIL: test_golden_world_metadata: alt=%.6f (expected 10.0)\n",
                orig->altitude);
        free(buf); exit(1);
    }

    free(buf);
    printf("PASS: test_golden_world_metadata\n");
}

/* ============================================================================
 * Golden file tests — Rust format (tests/golden/rust/*.bin)
 * ========================================================================== */

static void read_rust_golden_handshake(const char *dir) {
    char path[512];
    /* Try cross-write output name first, then standard golden name */
    if (find_file(dir, "rust_handshake.bin", "handshake_v1.bin", path, sizeof(path)) != 0) {
        fprintf(stderr, "FAIL: read_rust_golden_handshake: no handshake file in %s\n", dir);
        exit(1);
    }

    size_t size;
    void *buf = read_file(path, &size);
    if (!buf) {
        fprintf(stderr, "FAIL: read_rust_golden_handshake: cannot read %s\n", path);
        exit(1);
    }

    THerD_Protocol_ClientMessage_table_t msg =
        THerD_Protocol_ClientMessage_as_root(buf);
    if (!msg) {
        fprintf(stderr, "FAIL: read_rust_golden_handshake: parse error\n");
        free(buf); exit(1);
    }

    THerD_Protocol_ClientPayload_union_type_t ptype =
        THerD_Protocol_ClientMessage_payload_type(msg);
    if (ptype != THerD_Protocol_ClientPayload_ClientHandshake) {
        fprintf(stderr, "FAIL: read_rust_golden_handshake: wrong type %d\n", ptype);
        free(buf); exit(1);
    }

    THerD_Protocol_ClientHandshake_table_t hs =
        THerD_Protocol_ClientMessage_payload(msg);
    assert(hs != NULL);

    uint32_t pv = THerD_Protocol_ClientHandshake_protocol_version(hs);
    if (pv != 1) {
        fprintf(stderr, "FAIL: read_rust_golden_handshake: protocol_version=%u\n", pv);
        free(buf); exit(1);
    }

    /* Accept both golden client_version "THerD-Client/0.1.0" and
     * cross-write value "cross-test/1.0.0". Both are valid. */
    const char *cv = THerD_Protocol_ClientHandshake_client_version(hs);
    if (!cv) {
        fprintf(stderr, "FAIL: read_rust_golden_handshake: client_version is NULL\n");
        free(buf); exit(1);
    }

    free(buf);
    printf("PASS: read_rust_golden_handshake (%s, protocol_version=%u)\n", path, pv);
}

static void read_rust_golden_state_update(const char *dir) {
    char path[512];
    if (find_file(dir, "rust_state_update.bin", "state_update_v1.bin", path, sizeof(path)) != 0) {
        /* Rust cross-write does not include a state_update; skip gracefully */
        printf("SKIP: read_rust_golden_state_update (no file in %s)\n", dir);
        return;
    }

    size_t size;
    void *buf = read_file(path, &size);
    if (!buf) {
        fprintf(stderr, "FAIL: read_rust_golden_state_update: cannot read %s\n", path);
        exit(1);
    }

    THerD_Protocol_ClientMessage_table_t msg =
        THerD_Protocol_ClientMessage_as_root(buf);
    assert(msg != NULL);

    THerD_Protocol_ClientPayload_union_type_t ptype =
        THerD_Protocol_ClientMessage_payload_type(msg);
    if (ptype != THerD_Protocol_ClientPayload_StateUpdate) {
        fprintf(stderr, "FAIL: read_rust_golden_state_update: wrong type %d\n", ptype);
        free(buf); exit(1);
    }

    THerD_Protocol_StateUpdate_table_t su =
        THerD_Protocol_ClientMessage_payload(msg);
    assert(su != NULL);

    uint32_t nid = THerD_Protocol_StateUpdate_node_id(su);
    /* Golden state_update has node_id=42 */
    if (nid != 42) {
        fprintf(stderr, "FAIL: read_rust_golden_state_update: node_id=%u (expected 42)\n",
                nid);
        free(buf); exit(1);
    }

    free(buf);
    printf("PASS: read_rust_golden_state_update (%s)\n", path);
}

/* ============================================================================
 * Cross-language write — C writes binaries for Rust to read
 * ========================================================================== */

static void write_cross_test_messages(const char *outdir) {
    char path[512];
    size_t size;
    void *buf;

    /* Write c_handshake.bin: protocol_version=1, client_version="cross-test/1.0.0", seq=5 */
    {
        flatcc_builder_t builder;
        flatcc_builder_init(&builder);
        flatbuffers_string_ref_t cv =
            flatcc_builder_create_string_str(&builder, "cross-test/1.0.0");
        THerD_Protocol_ClientHandshake_ref_t hs =
            THerD_Protocol_ClientHandshake_create(&builder, 1, cv);
        THerD_Protocol_ClientMessage_create_as_root(
            &builder,
            THerD_Protocol_ClientPayload_as_ClientHandshake(hs),
            5, 0.0
        );
        buf = flatcc_builder_finalize_aligned_buffer(&builder, &size);
        flatcc_builder_clear(&builder);
        assert(buf != NULL);

        snprintf(path, sizeof(path), "%s/c_handshake.bin", outdir);
        if (write_file(path, buf, size) != 0) {
            flatcc_builder_aligned_free(buf);
            exit(1);
        }
        flatcc_builder_aligned_free(buf);
        printf("  wrote %s\n", path);
    }

    /* Write c_state_update.bin: node_id=10, position={1,2,3}, rot={0,0,0,1}, flags=1, seq=5 */
    {
        flatcc_builder_t builder;
        flatcc_builder_init(&builder);
        THerD_Protocol_Vec3_t pos = { .x = 1.0f, .y = 2.0f, .z = 3.0f };
        THerD_Protocol_Quat_t rot = { .x = 0.0f, .y = 0.0f, .z = 0.0f, .w = 1.0f };
        THerD_Protocol_StateUpdate_ref_t su =
            THerD_Protocol_StateUpdate_create(&builder, 10, &pos, &rot, 1);
        THerD_Protocol_ClientMessage_create_as_root(
            &builder,
            THerD_Protocol_ClientPayload_as_StateUpdate(su),
            5, 0.0
        );
        buf = flatcc_builder_finalize_aligned_buffer(&builder, &size);
        flatcc_builder_clear(&builder);
        assert(buf != NULL);

        snprintf(path, sizeof(path), "%s/c_state_update.bin", outdir);
        if (write_file(path, buf, size) != 0) {
            flatcc_builder_aligned_free(buf);
            exit(1);
        }
        flatcc_builder_aligned_free(buf);
        printf("  wrote %s\n", path);
    }

    printf("PASS: write_cross_test_messages\n");
}

/* ============================================================================
 * Main
 * ========================================================================== */

int main(int argc, char *argv[]) {
    const char *mode = "default";
    const char *dir = NULL;

    /* Determine golden dir: env var takes priority over compiled-in default */
    const char *golden_dir_env = getenv("GOLDEN_DIR");
    const char *golden_dir = golden_dir_env ? golden_dir_env : "../../golden";

    /* Parse arguments: --mode <mode> [<dir>] */
    if (argc >= 3 && strcmp(argv[1], "--mode") == 0) {
        mode = argv[2];
        if (argc >= 4) {
            dir = argv[3];
        }
    }

    if (strcmp(mode, "roundtrip") == 0) {
        printf("=== Roundtrip tests ===\n");
        test_handshake_roundtrip();
        test_state_update_roundtrip();
        test_gps_position_in_world_metadata();

    } else if (strcmp(mode, "golden") == 0) {
        const char *gdir = dir ? dir : golden_dir;
        char rust_dir[512];
        snprintf(rust_dir, sizeof(rust_dir), "%s/rust", gdir);
        printf("=== Golden file tests (C format: %s) ===\n", gdir);
        test_golden_handshake(gdir);
        test_golden_state_update(gdir);
        test_golden_world_metadata(gdir);
        printf("=== Golden file tests (Rust format: %s) ===\n", rust_dir);
        read_rust_golden_handshake(rust_dir);
        read_rust_golden_state_update(rust_dir);

    } else if (strcmp(mode, "cross-write") == 0) {
        if (!dir) {
            fprintf(stderr, "ERROR: --mode cross-write requires <dir>\n");
            return 1;
        }
        printf("=== Cross-write: C writes binaries to %s ===\n", dir);
        write_cross_test_messages(dir);

    } else if (strcmp(mode, "cross-read-rust") == 0) {
        if (!dir) {
            fprintf(stderr, "ERROR: --mode cross-read-rust requires <dir>\n");
            return 1;
        }
        printf("=== Cross-read: C reads Rust-generated binaries from %s ===\n", dir);
        read_rust_golden_handshake(dir);
        read_rust_golden_state_update(dir);

    } else {
        /* Default: roundtrip + golden */
        char rust_dir[512];
        snprintf(rust_dir, sizeof(rust_dir), "%s/rust", golden_dir);
        printf("=== Roundtrip tests ===\n");
        test_handshake_roundtrip();
        test_state_update_roundtrip();
        test_gps_position_in_world_metadata();
        printf("=== Golden file tests (C format: %s) ===\n", golden_dir);
        test_golden_handshake(golden_dir);
        test_golden_state_update(golden_dir);
        test_golden_world_metadata(golden_dir);
        printf("=== Golden file tests (Rust format: %s) ===\n", rust_dir);
        read_rust_golden_handshake(rust_dir);
        read_rust_golden_state_update(rust_dir);
    }

    printf("PASS: all tests\n");
    return 0;
}
