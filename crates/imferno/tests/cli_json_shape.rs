//! The key spelling of `validate --format json`, as the released CLI prints it.
//!
//! The JS packages rename keys to camelCase at their boundary
//! (`imferno_core::js_keys`); the CLI must not. Nothing in a workspace build
//! may change that: this test runs under `cargo test --workspace`, which
//! builds the CLI together with both JS bindings.

use std::process::Command;

const PACKAGE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/MERIDIAN_161006"
);

#[test]
fn validate_json_keeps_the_rust_and_xml_key_names() {
    let out = Command::new(env!("CARGO_BIN_EXE_imferno"))
        .args(["validate", PACKAGE, "--format", "json"])
        .output()
        .expect("run imferno");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}); stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    });

    // The package layer: camelCase.
    let package = json["package"].as_object().expect("package object");
    for key in [
        "rootPath",
        "assetMap",
        "packingLists",
        "compositionPlaylists",
    ] {
        assert!(package.contains_key(key), "package.{key} missing");
    }

    // The report: snake_case.
    let validation = json["validation"].as_object().expect("validation object");
    for key in [
        "is_compliant",
        "is_fully_validated",
        "is_playable",
        "errors",
    ] {
        assert!(validation.contains_key(key), "validation.{key} missing");
    }
    assert!(!validation.contains_key("isCompliant"));

    // The parsed CPL: its XML element names, repeated elements singular.
    let cpl = package["compositionPlaylists"]
        .as_object()
        .and_then(|cpls| cpls.values().next())
        .expect("a CPL");
    for key in ["Id", "ContentTitle", "EditRate", "SegmentList"] {
        assert!(cpl.get(key).is_some(), "CPL.{key} missing: {cpl}");
    }
    for key in ["id", "contentTitle", "segmentList"] {
        assert!(cpl.get(key).is_none(), "CPL.{key} is a JS name");
    }
    let segment = &cpl["SegmentList"]["Segment"][0];
    assert!(segment.get("SequenceList").is_some(), "Segment: {segment}");
    assert!(cpl["SegmentList"].get("segments").is_none());
}
