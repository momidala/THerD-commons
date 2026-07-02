use std::env;
use std::path::Path;
use std::process::Command;

fn main() {
    // Schema is 3 levels up from tests/contract/rust/
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let schema = Path::new(&manifest_dir)
        .join("../../../schema/therd_protocol.fbs");
    let schema_str = schema
        .to_str()
        .expect("schema path is not valid UTF-8");

    let out_dir = env::var("OUT_DIR").unwrap();

    let status = Command::new("flatc")
        .args(["--rust", "-o", &out_dir, schema_str])
        .status()
        .expect(
            "flatc not found — install with: sudo apt-get install flatbuffers-compiler\n\
             or download from https://github.com/google/flatbuffers/releases",
        );

    assert!(status.success(), "flatc failed to generate Rust code");

    println!("cargo:rerun-if-changed={}", schema_str);
    println!("cargo:rerun-if-changed=build.rs");
}
