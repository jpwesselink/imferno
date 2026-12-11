//! CLI Integration Tests
//!
//! Tests all CLI commands with real test data to ensure they work correctly
//! after the library API refactoring.

use std::path::PathBuf;
use std::process::Command;

const TEST_PACKAGE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/MERIDIAN_161006"
);
const INVALID_PACKAGE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/MissingFilesAndAssetMapEntries"
);

fn get_cli_binary() -> PathBuf {
    // Try to find the binary in the workspace target directory
    let mut path = std::env::current_dir().expect("Failed to get current dir");

    // Navigate to the workspace root if we're in a subdirectory
    while !path.join("Cargo.toml").exists() || !path.join("crates").exists() {
        if !path.pop() {
            panic!("Could not find workspace root");
        }
    }

    path.push("target");
    path.push("debug");
    path.push("imferno");
    path
}

fn run_cli_command(args: &[&str]) -> (bool, String, String) {
    let output = Command::new(get_cli_binary())
        .args(args)
        .output()
        .expect("Failed to execute CLI command");

    let success = output.status.success();
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    (success, stdout, stderr)
}

#[test]
fn test_cli_help() {
    let (success, stdout, _) = run_cli_command(&["--help"]);

    assert!(success);
    assert!(stdout.contains("SMPTE ST 2067 IMF validator"));
    assert!(stdout.contains("cpl"));
    assert!(stdout.contains("validate"));
    // export and report are deprecated (hidden from help)
}

#[test]
fn test_cli_cpl_default() {
    let (success, stdout, stderr) = run_cli_command(&["cpl", TEST_PACKAGE]);

    assert!(success, "CLI cpl failed: {}", stderr);
    assert!(stdout.contains("CPL Details"));
    assert!(stdout.contains("ID: 0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85"));
    assert!(stdout.contains("Title: MERIDIAN"));
    assert!(stdout.contains("Kind: Test"));
    assert!(stdout.contains("Annotation: Meridian UHD 5994P"));
    assert!(stdout.contains("Segments: 1"));
}

#[test]
fn test_cli_cpl_with_uuid() {
    let uuid = "urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85";
    let (success, stdout, stderr) = run_cli_command(&["cpl", TEST_PACKAGE, "--uuid", uuid]);

    assert!(success, "CLI cpl with UUID failed: {}", stderr);
    assert!(stdout.contains("CPL Details"));
    assert!(stdout.contains("ID: 0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85"));
    assert!(stdout.contains("Title: MERIDIAN"));
}

#[test]
fn test_cli_cpl_single_file() {
    let cpl_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../imferno-core/tests/fixtures/iab/cpl-iab-2026-conformant.xml"
    );
    let (success, stdout, stderr) = run_cli_command(&["cpl", cpl_path]);

    assert!(success, "CLI cpl on single file failed: {}", stderr);
    assert!(stdout.contains("CPL Details"));
    assert!(stdout.contains("2026 conformant IAB sample"));
}

#[test]
fn test_cli_cpl_invalid_uuid() {
    let (success, _stdout, stderr) =
        run_cli_command(&["cpl", TEST_PACKAGE, "--uuid", "invalid-uuid"]);

    assert!(!success);
    assert!(stderr.contains("not found") || stderr.contains("invalid"));
}

#[test]
fn test_cli_validate_success() {
    // The MERIDIAN reference fixture's ContentKind "Test" is not a Table 3
    // value (Table 3 lists lowercase "test"; ST 2067-3 §6.1.8 match is
    // exact). Its App #2E 2016 image descriptor also has no DisplayF2Offset,
    // which ST 2067-20:2016 Table 7 (applied by ST 2067-21:2016 §4.1)
    // requires. With its MXF files present, its image EssenceDescriptor
    // lists a PHDRMetadataTrackSubDescriptor that the image Track File does
    // not carry (ST 2067-2 §6.8), and its progressive image Track File is
    // labelled FU, which ST 422:2014 §5.3 (ST 2067-20:2016 §6.1.2)
    // prohibits. Suppress those rules via `--rule` so the
    // test verifies the end-to-end CLI flow rather than re-litigating the
    // sample's known findings.
    let (success, stdout, stderr) = run_cli_command(&[
        "validate",
        TEST_PACKAGE,
        "--rule",
        "ContentKindUnknown=off",
        "--rule",
        "ST2067-20/DisplayF2Offset=off",
        "--rule",
        "ST2067-2/EssenceDescriptorDiffersFromTrackFile=off",
        "--rule",
        "ST2067-20/WrappingNotP1=off",
    ]);

    assert!(success, "CLI validate failed: {}", stderr);
    assert!(stdout.contains("ASSETMAP.xml"));
    assert!(stdout.contains("CPL"));
    assert!(
        stdout.contains("valid"),
        "Expected 'valid' in output: {}",
        stdout
    );
}

#[test]
fn test_cli_validate_failure() {
    let (success, stdout, stderr) = run_cli_command(&["validate", INVALID_PACKAGE]);

    // This particular test package actually validates successfully but has 0 CPLs
    // which is a valid structure but unusual
    if success {
        assert!(
            stdout.contains("0 CPL(s) parsed")
                || stdout.contains("Validation failed")
                || stdout.contains("✗")
        );
    } else {
        // If it fails to parse, that's also expected
        assert!(!stderr.is_empty());
    }
}

#[test]
fn test_cli_validate_format_sarif() {
    let (_, stdout, stderr) = run_cli_command(&[
        "validate",
        INVALID_PACKAGE,
        "--skip-hashes",
        "--format",
        "sarif",
    ]);
    let log: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}); stderr: {stderr}"));
    assert_eq!(log["version"], "2.1.0");
    let run = &log["runs"][0];
    assert_eq!(run["tool"]["driver"]["name"], "imferno");
    let results = run["results"].as_array().expect("results");
    assert!(results.iter().any(|r| r["level"] == "error"), "{log:#}");
    for r in results {
        let id = r["ruleId"].as_str().unwrap();
        assert!(id.contains('/') && !id.contains(':'), "{id} is a rule id");
    }
}

#[test]
fn test_cli_error_handling_invalid_path() {
    let invalid_path = "/nonexistent/path/to/package";

    let (success, _stdout, stderr) = run_cli_command(&["validate", invalid_path]);
    assert!(!success);
    assert!(!stderr.is_empty());
}

#[test]
fn test_cli_error_handling_invalid_args() {
    // Test invalid format
    let (success, _stdout, stderr) =
        run_cli_command(&["validate", TEST_PACKAGE, "--format", "invalid"]);
    assert!(!success);
    assert!(stderr.contains("invalid") || stderr.contains("error"));

    // Test missing required arguments
    let (success, _stdout, stderr) = run_cli_command(&["validate"]);
    assert!(!success);
    assert!(!stderr.is_empty());
}

#[test]
fn test_cli_performance() {
    use std::time::Instant;

    // Same rule suppression as test_cli_validate_success — see comment there.
    for cmd in &["validate", "cpl"] {
        let start = Instant::now();
        let mut args: Vec<&str> = vec![cmd, TEST_PACKAGE];
        if *cmd == "validate" {
            args.extend_from_slice(&[
                "--rule",
                "ContentKindUnknown=off",
                "--rule",
                "ST2067-20/DisplayF2Offset=off",
                "--rule",
                "ST2067-2/EssenceDescriptorDiffersFromTrackFile=off",
                "--rule",
                "ST2067-20/WrappingNotP1=off",
            ]);
        }
        let (success, _stdout, _stderr) = run_cli_command(&args);
        let duration = start.elapsed();

        assert!(success, "Command {} failed", cmd);
        // Only a hang guard: a wall-clock limit tight enough to catch a
        // slowdown flakes on a busy machine. Growth on hostile input is
        // checked by the linear-time tests in imferno-core.
        assert!(
            duration.as_secs() < 60,
            "Command {} took too long: {:?}",
            cmd,
            duration
        );
    }
}

const SUPPLEMENTAL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../imferno-core/tests/fixtures/supplemental"
);

/// `--with`: a supplemental package validated with its original resolves
/// the original's track files; alone, it says they were not checked.
#[test]
fn test_cli_validate_with_original_package() {
    let vf = format!("{SUPPLEMENTAL}/vf");
    let ov = format!("{SUPPLEMENTAL}/ov");
    let notice = "IMFERNO:Package/SupplementalTrackFilesNotValidated";

    let (_, alone, _) = run_cli_command(&["validate", &vf, "--skip-disk-checks", "-f", "json"]);
    assert!(alone.contains(notice), "{alone}");
    assert!(alone.contains("\"is_fully_validated\": false"), "{alone}");

    let (_, with, stderr) = run_cli_command(&[
        "validate",
        &vf,
        "--with",
        &ov,
        "--skip-disk-checks",
        "-f",
        "json",
    ]);
    assert!(!with.contains(notice), "{with}\n{stderr}");
    assert!(!with.contains("TrackFileNotInPackage"), "{with}");
    // The fixtures are XML only: with --skip-disk-checks the Track Files
    // were not read, which alone keeps the report partial.
    assert!(with.contains("IMFERNO:Package/DiskChecksNotRun"), "{with}");
    assert!(with.contains("\"is_fully_validated\": false"), "{with}");
}

/// A `--with` package that cannot be read is an invalid invocation (exit 2).
#[test]
fn test_cli_validate_with_unreadable_package() {
    let vf = format!("{SUPPLEMENTAL}/vf");
    let output = Command::new(get_cli_binary())
        .args(["validate", &vf, "--with", "/no/such/package"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--with"));
}

/// A supplemental package validated without its original is not fully
/// validated: it says its Track Files were not checked, and
/// `--require-full-validation` exits 4. With the original that notice goes
/// away and every Track File resolves. (The fixtures are XML only, so both
/// runs also carry DiskChecksNotRun; the exit status is checked only for the
/// run without the original.)
#[test]
fn test_cli_supplemental_without_original_requires_full_validation() {
    let vf = format!("{SUPPLEMENTAL}/vf");
    let ov = format!("{SUPPLEMENTAL}/ov");
    let run = |extra: &[&str]| {
        let mut args = vec![
            "validate",
            vf.as_str(),
            "--skip-disk-checks",
            "--require-full-validation",
            "-f",
            "json",
            // The fixture's CPL names no Application: an error that would
            // take precedence (exit 1).
            "--rule",
            "ApplicationIdentificationMissing=warn",
        ];
        args.extend_from_slice(extra);
        let out = Command::new(get_cli_binary())
            .args(&args)
            .output()
            .expect("Failed to execute CLI command");
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "stdout is not JSON ({e}); stderr: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        });
        (out.status.code(), v["validation"].clone())
    };
    let codes = |v: &serde_json::Value, name: &str| {
        ["critical", "errors", "warnings", "info"]
            .iter()
            .filter_map(|b| v[b].as_array())
            .flatten()
            .filter(|i| {
                i["code"]
                    .as_str()
                    .is_some_and(|c| c.ends_with(&format!("/{name}")))
            })
            .count()
    };

    let (code, alone) = run(&[]);
    assert_eq!(
        codes(&alone, "SupplementalTrackFilesNotValidated"),
        1,
        "{alone:#}"
    );
    assert_eq!(code, Some(4), "{alone:#}");

    let (_, with) = run(&["--with", &ov]);
    assert_eq!(
        codes(&with, "SupplementalTrackFilesNotValidated"),
        0,
        "{with:#}"
    );
    assert_eq!(codes(&with, "TrackFileNotInPackage"), 0, "{with:#}");
}
