//! CLI settings: rule overrides, `--skip-disk-checks` and exit codes.
//!
//! Each test builds a one-asset package in a temp directory (an ST 2067-2
//! PKL listing `a.bin`) and runs the debug binary on it. The asset is then
//! rewritten to give a hash mismatch (same size, other bytes) or a size
//! mismatch.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn cli() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_imferno"))
}

fn run(args: &[&str]) -> Output {
    Command::new(cli())
        .args(args)
        .output()
        .expect("run imferno")
}

const CONTENT: &[u8] = b"hello";
/// Base64 SHA-1 of `hello`.
const HASH: &str = "qvTGHdzF6KLavt4PO0gs2a6pQ00=";

/// A one-asset package. The asset is not a Table 19 asset, so its Id is the
/// Type 5 UUID of `hello` (ST 2067-2 §7.3.1: SHA-1 digest as the name).
fn package(asset: &[u8]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("a.bin"), asset).unwrap();
    std::fs::write(
        root.join("PKL.xml"),
        format!(
            r#"<?xml version="1.0"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/PKL">
<Id>urn:uuid:aaaaaaaa-0000-4000-8000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>t</Issuer><Creator>t</Creator>
<AssetList>
  <Asset>
    <Id>urn:uuid:fa5f5d99-596b-54d9-8ac5-715b5fe0f3d9</Id>
    <Hash>{HASH}</Hash>
    <Size>{}</Size>
    <Type>application/octet-stream</Type>
    <HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>
  </Asset>
</AssetList>
</PackingList>"#,
            CONTENT.len()
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("ASSETMAP.xml"),
        r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-4000-8000-000000000004</Id>
<Creator>t</Creator><VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate><Issuer>t</Issuer>
<AssetList>
  <Asset><Id>urn:uuid:aaaaaaaa-0000-4000-8000-000000000001</Id><PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList></Asset>
  <Asset><Id>urn:uuid:fa5f5d99-596b-54d9-8ac5-715b5fe0f3d9</Id>
    <ChunkList><Chunk><Path>a.bin</Path></Chunk></ChunkList></Asset>
</AssetList>
</AssetMap>"#,
    )
    .unwrap();
    std::fs::write(
        root.join("VOLINDEX.xml"),
        r#"<?xml version="1.0"?>
<VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>1</Index></VolumeIndex>"#,
    )
    .unwrap();
    dir
}

/// Same size as the PKL says, other bytes: only the hash is wrong.
fn hash_mismatch() -> tempfile::TempDir {
    package(b"hellO")
}

/// One byte more than the PKL says.
fn size_mismatch() -> tempfile::TempDir {
    package(b"hello!")
}

fn clean() -> tempfile::TempDir {
    package(CONTENT)
}

/// `validate <dir> -f json <extra>`: exit code and the codes per bucket.
fn json(dir: &Path, extra: &[&str]) -> (i32, serde_json::Value) {
    let mut args = vec!["validate", dir.to_str().unwrap(), "-f", "json"];
    args.extend_from_slice(extra);
    let out = run(&args);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}); stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (
        out.status.code().expect("exit code"),
        v["validation"].clone(),
    )
}

/// Codes in one bucket (`errors`, `warnings`, `suppressed`, ...) ending in `/name`.
fn count(validation: &serde_json::Value, bucket: &str, name: &str) -> usize {
    validation[bucket]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|i| {
                    i["code"]
                        .as_str()
                        .is_some_and(|c| c.ends_with(&format!("/{name}")))
                })
                .count()
        })
        .unwrap_or(0)
}

/// Names of the coverage notices (findings that say part of the input was
/// not validated) in every bucket, suppressed included, sorted.
fn coverage_notices(validation: &serde_json::Value) -> Vec<String> {
    use imferno_core::catalogue::imferno::NOT_VALIDATED;
    let mut names: Vec<String> = ["critical", "errors", "warnings", "info", "suppressed"]
        .iter()
        .filter_map(|b| validation[b].as_array())
        .flatten()
        .filter_map(|i| i["code"].as_str()?.rsplit('/').next())
        .filter(|n| NOT_VALIDATED.iter().any(|r| r.name() == *n))
        .map(str::to_string)
        .collect();
    names.sort();
    names
}

// ── K3: rule overrides apply to the hash pass ───────────────────────────────

#[test]
fn rule_off_suppresses_checksum_mismatch() {
    let pkg = hash_mismatch();
    let (code, v) = json(pkg.path(), &["--rule", "ChecksumMismatch=off"]);
    assert_eq!(count(&v, "errors", "ChecksumMismatch"), 0, "{v:#}");
    assert_eq!(count(&v, "suppressed", "ChecksumMismatch"), 1, "{v:#}");
    assert_eq!(code, 0, "{v:#}");
}

#[test]
fn rule_warn_downgrades_checksum_mismatch() {
    let pkg = hash_mismatch();
    let (code, v) = json(pkg.path(), &["--rule", "ChecksumMismatch=warn"]);
    assert_eq!(count(&v, "errors", "ChecksumMismatch"), 0, "{v:#}");
    assert_eq!(count(&v, "warnings", "ChecksumMismatch"), 1, "{v:#}");
    assert_eq!(code, 0, "{v:#}");
}

#[test]
fn rules_config_file_applies_to_hash_pass() {
    let pkg = hash_mismatch();
    let cfg = pkg.path().join("rules.json");
    std::fs::write(&cfg, r#"{"ChecksumMismatch":"off"}"#).unwrap();
    let (code, v) = json(pkg.path(), &["--rules-config", cfg.to_str().unwrap()]);
    assert_eq!(count(&v, "errors", "ChecksumMismatch"), 0, "{v:#}");
    assert_eq!(code, 0, "{v:#}");
}

/// A profile the docs playground downloads, as its serializer (the WASM
/// `formatRulesConfig`, which is `RulesConfig::to_json`) writes it. The WASM
/// tests check that `formatRulesConfig` gives this file byte for byte.
const PLAYGROUND_PROFILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/RulesConfig/playground-profile.imferno.json"
);

/// The CLI takes a playground profile unchanged with `--rules-config` and
/// applies exactly what the same overrides given inline apply.
#[test]
fn playground_profile_is_a_rules_config_file() {
    use imferno_core::diagnostics::rules::{RuleSeverity, RulesConfig};
    let mut rules = RulesConfig::default();
    rules.set_raw("ChecksumMismatch".into(), RuleSeverity::Warn);
    rules.set_raw("ST2067-2:2020/FileNotFound".into(), RuleSeverity::Info);
    let text = std::fs::read_to_string(PLAYGROUND_PROFILE).unwrap();
    assert_eq!(rules.to_json(), text);
    assert_eq!(RulesConfig::from_json_checked(&text).unwrap(), rules);

    let pkg = hash_mismatch();
    let (code, mut from_file) = json(pkg.path(), &["--rules-config", PLAYGROUND_PROFILE]);
    let (inline_code, mut inline) = json(
        pkg.path(),
        &[
            "--rule",
            "ChecksumMismatch=warn",
            "--rule",
            "ST2067-2:2020/FileNotFound=info",
        ],
    );
    assert_eq!(
        count(&from_file, "warnings", "ChecksumMismatch"),
        1,
        "{from_file:#}"
    );
    assert_eq!(code, 0, "{from_file:#}");
    assert_eq!(code, inline_code);
    // The same report, apart from when it was made.
    from_file["timestamp"].take();
    inline["timestamp"].take();
    assert_eq!(from_file, inline);
}

/// A rules config file with a bad severity is an invocation error naming
/// the key.
#[test]
fn bad_rules_config_file_names_the_key() {
    let pkg = clean();
    let cfg = pkg.path().join("bad.imferno.json");
    std::fs::write(&cfg, r#"{"FileNotFound": "fatal"}"#).unwrap();
    let out = run(&[
        "validate",
        pkg.path().to_str().unwrap(),
        "--rules-config",
        cfg.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("`FileNotFound`: unknown severity `fatal`"),
        "{stderr}"
    );
}

#[test]
fn rule_off_suppresses_size_mismatch_with_hashing_on() {
    let pkg = size_mismatch();
    let (code, v) = json(pkg.path(), &["--rule", "SizeMismatch=off"]);
    assert_eq!(count(&v, "errors", "SizeMismatch"), 0, "{v:#}");
    assert_eq!(code, 0, "{v:#}");
}

/// The hash pass does not report the size check a second time.
#[test]
fn size_mismatch_reported_once() {
    let pkg = size_mismatch();
    let (_, v) = json(pkg.path(), &[]);
    assert_eq!(count(&v, "errors", "SizeMismatch"), 1, "{v:#}");
}

#[test]
fn checksum_mismatch_is_an_error_by_default() {
    let pkg = hash_mismatch();
    let (code, v) = json(pkg.path(), &[]);
    assert_eq!(count(&v, "errors", "ChecksumMismatch"), 1, "{v:#}");
    assert_eq!(code, 1, "{v:#}");
}

#[test]
fn skip_hashes_skips_the_hash_check() {
    let pkg = hash_mismatch();
    let (code, v) = json(pkg.path(), &["--skip-hashes"]);
    assert_eq!(count(&v, "errors", "ChecksumMismatch"), 0, "{v:#}");
    assert_eq!(code, 0, "{v:#}");
}

// ── K4: --skip-disk-checks skips size and hash checks ───────────────────────

#[test]
fn skip_disk_checks_skips_size_check() {
    let pkg = size_mismatch();
    let (code, v) = json(pkg.path(), &["--skip-disk-checks"]);
    assert_eq!(count(&v, "errors", "SizeMismatch"), 0, "{v:#}");
    assert_eq!(code, 0, "{v:#}");
}

#[test]
fn skip_disk_checks_skips_hashing() {
    let pkg = hash_mismatch();
    let (code, v) = json(pkg.path(), &["--skip-disk-checks"]);
    assert_eq!(count(&v, "errors", "ChecksumMismatch"), 0, "{v:#}");
    assert_eq!(code, 0, "{v:#}");
}

/// Without the disk checks the Track Files were not read: the report says
/// so and is not fully validated, also with the notice switched off.
#[test]
fn skip_disk_checks_is_not_fully_validated() {
    let pkg = size_mismatch();
    let (code, v) = json(pkg.path(), &["--skip-disk-checks"]);
    assert_eq!(count(&v, "info", "DiskChecksNotRun"), 1, "{v:#}");
    assert_eq!(v["is_fully_validated"], false, "{v:#}");
    assert_eq!(code, 0, "{v:#}");

    let (code, v) = json(
        pkg.path(),
        &[
            "--skip-disk-checks",
            "--rule",
            "DiskChecksNotRun=off",
            "--require-full-validation",
        ],
    );
    assert_eq!(count(&v, "info", "DiskChecksNotRun"), 0, "{v:#}");
    assert_eq!(count(&v, "suppressed", "DiskChecksNotRun"), 1, "{v:#}");
    assert_eq!(v["is_fully_validated"], false, "{v:#}");
    assert_eq!(code, 4, "{v:#}");
}

/// With the disk checks run, no notice.
#[test]
fn disk_checks_run_gives_no_notice() {
    let pkg = hash_mismatch();
    let (_, v) = json(pkg.path(), &["--skip-hashes"]);
    assert_eq!(count(&v, "info", "DiskChecksNotRun"), 0, "{v:#}");
    assert_eq!(v["is_fully_validated"], true, "{v:#}");
}

// ── K5: exit codes in every output format ───────────────────────────────────

const FORMATS: [&str; 5] = ["summary", "markdown", "csv", "json", "sarif"];

fn exit_code(dir: &Path, format: &str, extra: &[&str]) -> i32 {
    let mut args = vec!["validate", dir.to_str().unwrap(), "-f", format];
    args.extend_from_slice(extra);
    run(&args).status.code().expect("exit code")
}

#[test]
fn exit_0_for_a_clean_package_in_every_format() {
    let pkg = clean();
    for f in FORMATS {
        assert_eq!(exit_code(pkg.path(), f, &[]), 0, "format {f}");
    }
}

#[test]
fn exit_1_for_errors_in_every_format() {
    let pkg = hash_mismatch();
    for f in FORMATS {
        assert_eq!(exit_code(pkg.path(), f, &[]), 1, "format {f}");
    }
}

#[test]
fn exit_zero_forces_0_in_every_format() {
    let pkg = hash_mismatch();
    for f in FORMATS {
        assert_eq!(exit_code(pkg.path(), f, &["--exit-zero"]), 0, "format {f}");
    }
}

#[test]
fn exit_1_when_the_package_cannot_be_loaded_in_every_format() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist");
    for f in FORMATS {
        assert_eq!(exit_code(dir.path(), f, &[]), 1, "empty dir, format {f}");
        assert_eq!(exit_code(&missing, f, &[]), 1, "missing dir, format {f}");
    }
}

#[test]
fn exit_zero_forces_0_when_the_package_cannot_be_loaded() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist");
    for f in FORMATS {
        for p in [dir.path(), missing.as_path()] {
            assert_eq!(exit_code(p, f, &["--exit-zero"]), 0, "{p:?}, format {f}");
        }
    }
}

#[test]
fn load_failure_in_json_is_a_parse_error_finding() {
    let dir = tempfile::tempdir().unwrap();
    let (code, v) = json(dir.path(), &[]);
    assert_eq!(count(&v, "critical", "ParseError"), 1, "{v:#}");
    assert_eq!(code, 1);
    let (code, v) = json(&dir.path().join("does-not-exist"), &[]);
    assert_eq!(count(&v, "critical", "ParseError"), 1, "{v:#}");
    assert_eq!(code, 1);
}

#[test]
fn exit_2_for_an_invalid_invocation() {
    let pkg = clean();
    let p = pkg.path().to_str().unwrap();
    for f in FORMATS {
        // Bad --rule syntax, bad severity, unreadable rules config, bad flag.
        for extra in [
            &["--rule", "ChecksumMismatch"][..],
            &["--rule", "ChecksumMismatch=loud"][..],
            &["--rules-config", "/nonexistent/rules.json"][..],
            &["--no-such-flag"][..],
        ] {
            let mut args = vec!["validate", p, "-f", f];
            args.extend_from_slice(extra);
            let code = run(&args).status.code().unwrap();
            assert_eq!(code, 2, "format {f}, args {extra:?}");
        }
    }
}

/// A rule raised to `error` fails the run like any other error, in every
/// format: `UnlistedEssence` is an info notice by default (`extra.bin` is
/// not in the Asset Map).
#[test]
fn rule_raised_to_error_gives_exit_1() {
    let pkg = clean();
    std::fs::write(pkg.path().join("extra.bin"), b"x").unwrap();
    for f in FORMATS {
        assert_eq!(exit_code(pkg.path(), f, &[]), 0, "default, format {f}");
        assert_eq!(
            exit_code(pkg.path(), f, &["--rule", "UnlistedEssence=error"]),
            1,
            "format {f}"
        );
    }
}

/// SARIF for a package that cannot be loaded names the input path as the
/// package root and keeps the hint about the required files.
#[test]
fn sarif_load_failure_names_the_input_path_and_hints() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().to_str().unwrap();
    for target in [p.to_string(), format!("{p}/does-not-exist")] {
        let out = run(&["validate", &target, "-f", "sarif"]);
        assert_eq!(out.status.code(), Some(1));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let base = v["runs"][0]["originalUriBaseIds"]["PKGROOT"]["uri"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let last = Path::new(&target).file_name().unwrap().to_str().unwrap();
        assert!(base.contains(last), "PKGROOT {base:?} for {target}: {v:#}");
        let text = v.to_string();
        assert!(text.contains("ASSETMAP.xml"), "{v:#}");
    }
}

/// A load failure (unreadable or unparsable package) in text formats: an
/// error with a hint and exit 1, or, when the rules turn `ParseError` off,
/// a warning that says why and exit 0. Never "Error:" with exit 0.
#[test]
fn text_load_failure_message_matches_the_exit_status() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist");
    for p in [dir.path(), missing.as_path()] {
        let p = p.to_str().unwrap();
        let out = run(&["validate", p]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{p}: {stderr}");
        assert!(stderr.contains("Error: Failed to"), "{p}: {stderr}");
        assert!(stderr.contains("ASSETMAP.xml"), "{p}: hint: {stderr}");

        let out = run(&["validate", p, "--rule", "ParseError=off"]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{p}: {stderr}");
        assert!(!stderr.contains("Error:"), "{p}: {stderr}");
        assert!(stderr.contains("Failed to"), "{p}: {stderr}");
        assert!(stderr.contains("ParseError"), "{p}: {stderr}");
    }
}

// ── --require-full-validation: exit 4 when not fully validated ──────────────

/// Compliant ST 2067-203 test package: its MGASADMSignalSequence is not
/// validated, so the report is compliant but not fully validated. Disk
/// checks are skipped so the test does not need the MXF files.
const SADM_PACKAGE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/SADM/ST2067-203_audio_track_file__compliant"
);

fn sadm_exit(format: &str, extra: &[&str]) -> i32 {
    let mut args = vec!["--skip-disk-checks"];
    args.extend_from_slice(extra);
    exit_code(Path::new(SADM_PACKAGE), format, &args)
}

#[test]
fn not_fully_validated_exits_0_by_default() {
    for f in FORMATS {
        assert_eq!(sadm_exit(f, &[]), 0, "format {f}");
    }
}

/// The S-ADM notice is a Warning. The other coverage notices are
/// DiskChecksNotRun (the MXF files are not read) and
/// SupplementalTrackFilesNotValidated (the S-ADM Track Files are not in the
/// package). That the S-ADM notice
/// alone clears the flag is proved in corpus-tests (extension_sequences).
#[test]
fn require_full_validation_exits_4_when_not_fully_validated() {
    let (_, v) = json(Path::new(SADM_PACKAGE), &["--skip-disk-checks"]);
    assert_eq!(
        count(&v, "warnings", "ExtensionSequenceNotValidated"),
        1,
        "{v:#}"
    );
    assert_eq!(
        coverage_notices(&v),
        [
            "DiskChecksNotRun",
            "ExtensionSequenceNotValidated",
            "SupplementalTrackFilesNotValidated"
        ],
        "{v:#}"
    );
    for f in FORMATS {
        assert_eq!(
            sadm_exit(f, &["--require-full-validation"]),
            4,
            "format {f}"
        );
    }
}

/// Switching the notice off hides it, not the fact: still 4. The notice
/// moves to `suppressed`; corpus-tests (extension_sequences) proves that it
/// alone still clears the flag there.
#[test]
fn require_full_validation_is_not_defeated_by_switching_the_notice_off() {
    let (_, v) = json(
        Path::new(SADM_PACKAGE),
        &[
            "--skip-disk-checks",
            "--rule",
            "ExtensionSequenceNotValidated=off",
        ],
    );
    assert_eq!(
        count(&v, "warnings", "ExtensionSequenceNotValidated"),
        0,
        "{v:#}"
    );
    assert_eq!(
        count(&v, "suppressed", "ExtensionSequenceNotValidated"),
        1,
        "{v:#}"
    );
    assert_eq!(
        coverage_notices(&v),
        [
            "DiskChecksNotRun",
            "ExtensionSequenceNotValidated",
            "SupplementalTrackFilesNotValidated"
        ],
        "{v:#}"
    );
    for f in FORMATS {
        assert_eq!(
            sadm_exit(
                f,
                &[
                    "--require-full-validation",
                    "--rule",
                    "ExtensionSequenceNotValidated=off"
                ]
            ),
            4,
            "format {f}"
        );
    }
}

/// Errors take precedence: 1.
#[test]
fn require_full_validation_with_errors_exits_1() {
    for f in FORMATS {
        assert_eq!(
            sadm_exit(
                f,
                &[
                    "--require-full-validation",
                    "--rule",
                    "ExtensionSequenceNotValidated=error"
                ]
            ),
            1,
            "format {f}"
        );
    }
}

#[test]
fn exit_zero_wins_over_require_full_validation() {
    for f in FORMATS {
        assert_eq!(
            sadm_exit(f, &["--require-full-validation", "--exit-zero"]),
            0,
            "format {f}"
        );
    }
}

/// A package that could not be loaded was not validated at all: with the
/// load failure's ParseError turned off it is still incomplete.
#[test]
fn require_full_validation_counts_an_unloaded_package_as_incomplete() {
    let dir = tempfile::tempdir().unwrap();
    for f in FORMATS {
        assert_eq!(
            exit_code(
                dir.path(),
                f,
                &["--require-full-validation", "--rule", "ParseError=off"]
            ),
            4,
            "format {f}"
        );
        assert_eq!(
            exit_code(dir.path(), f, &["--require-full-validation"]),
            1,
            "format {f}"
        );
    }
}

/// The report of an unloaded package says it was not fully validated, also
/// when the rules turn ParseError off: the exit status follows the report.
#[test]
fn unloaded_package_report_is_not_fully_validated() {
    let dir = tempfile::tempdir().unwrap();
    for extra in [&[][..], &["--rule", "ParseError=off"][..]] {
        let (_, v) = json(dir.path(), extra);
        assert_eq!(v["is_fully_validated"], false, "{extra:?}: {v:#}");

        let mut args = vec!["validate", dir.path().to_str().unwrap(), "-f", "sarif"];
        args.extend_from_slice(extra);
        let out = run(&args);
        let s: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            s["runs"][0]["properties"]["isFullyValidated"], false,
            "{extra:?}: {s:#}"
        );
    }
}

#[test]
fn require_full_validation_on_a_fully_validated_package_exits_0() {
    let pkg = clean();
    for f in FORMATS {
        assert_eq!(
            exit_code(pkg.path(), f, &["--require-full-validation"]),
            0,
            "format {f}"
        );
    }
}

/// The XML of the HT test package with its CPL's IntrinsicDuration beyond
/// 64 bits: schema-valid (`xs:nonNegativeInteger`), but imferno cannot read
/// the CPL, so its rules were not checked (CplUnparseable, a Warning).
fn unreadable_cpl_package() -> tempfile::TempDir {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data/HT/IMP");
    let dir = tempfile::tempdir().unwrap();
    for e in std::fs::read_dir(&src).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_some_and(|x| x == "xml") {
            let mut xml = std::fs::read_to_string(&path).unwrap();
            if path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("CPL_")
            {
                let from = "<IntrinsicDuration>80</IntrinsicDuration>";
                assert_eq!(xml.matches(from).count(), 1);
                xml = xml.replacen(
                    from,
                    "<IntrinsicDuration>99999999999999999999999</IntrinsicDuration>",
                    1,
                );
            }
            std::fs::write(dir.path().join(path.file_name().unwrap()), xml).unwrap();
        }
    }
    dir
}

#[test]
fn unreadable_cpl_is_a_warning_and_not_fully_validated() {
    let pkg = unreadable_cpl_package();
    let (code, v) = json(pkg.path(), &["--skip-disk-checks"]);
    assert_eq!(code, 0, "{v:#}");
    assert_eq!(count(&v, "warnings", "CplUnparseable"), 1, "{v:#}");
    assert_eq!(v["is_fully_validated"], false, "{v:#}");
    // DiskChecksNotRun is there too (MXF files not read); corpus-tests
    // (cpl_unparseable) proves CplUnparseable alone clears the flag.
    assert_eq!(
        coverage_notices(&v),
        ["CplUnparseable", "DiskChecksNotRun"],
        "{v:#}"
    );
    for f in FORMATS {
        assert_eq!(
            exit_code(pkg.path(), f, &["--skip-disk-checks"]),
            0,
            "format {f}"
        );
        assert_eq!(
            exit_code(
                pkg.path(),
                f,
                &["--skip-disk-checks", "--require-full-validation"]
            ),
            4,
            "format {f}"
        );
    }
}

/// Switching CplUnparseable off hides the notice, not the fact: still 4.
#[test]
fn unreadable_cpl_switched_off_still_exits_4_with_require_full_validation() {
    let pkg = unreadable_cpl_package();
    let off = ["--rule", "IMFERNO:Package/CplUnparseable=off"];
    let (code, v) = json(pkg.path(), &[&["--skip-disk-checks"][..], &off].concat());
    assert_eq!(code, 0, "{v:#}");
    assert_eq!(count(&v, "warnings", "CplUnparseable"), 0, "{v:#}");
    assert_eq!(count(&v, "suppressed", "CplUnparseable"), 1, "{v:#}");
    assert_eq!(v["is_fully_validated"], false, "{v:#}");
    assert_eq!(
        coverage_notices(&v),
        ["CplUnparseable", "DiskChecksNotRun"],
        "{v:#}"
    );
    for f in FORMATS {
        assert_eq!(
            exit_code(
                pkg.path(),
                f,
                &[
                    &["--skip-disk-checks", "--require-full-validation"][..],
                    &off
                ]
                .concat()
            ),
            4,
            "format {f}"
        );
    }
}

// ── `imferno cpl` exit codes ────────────────────────────────────────────────

fn cpl_exit(args: &[&str]) -> (i32, String) {
    let mut all = vec!["cpl"];
    all.extend_from_slice(args);
    let out = run(&all);
    (
        out.status.code().expect("exit code"),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

const SAMPLE_CPL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/IMF-2020/CPL-2020_no-audio-track.xml"
);

#[test]
fn cpl_exit_0_for_a_cpl() {
    assert_eq!(cpl_exit(&[SAMPLE_CPL]).0, 0);
}

/// Document problems (unparsable CPL, no CPLs, unreadable package) are
/// failures (1), not invalid invocations (2).
#[test]
fn cpl_document_problems_exit_1() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("CPL.xml");
    std::fs::write(&bad, "<CompositionPlaylist>").unwrap();
    let (code, err) = cpl_exit(&[bad.to_str().unwrap()]);
    assert_eq!(code, 1, "parse error: {err}");

    let pkg = clean();
    let (code, err) = cpl_exit(&[pkg.path().to_str().unwrap()]);
    assert_eq!(code, 1, "no CPLs: {err}");

    let (code, err) = cpl_exit(&[dir.path().join("missing").to_str().unwrap()]);
    assert_eq!(code, 1, "unreadable package: {err}");
}

/// A `--uuid` that names no CPL in the package is an invalid argument (2).
#[test]
fn cpl_unknown_uuid_exits_2() {
    let pkg = clean();
    let (code, err) = cpl_exit(&[
        pkg.path().to_str().unwrap(),
        "--uuid",
        "urn:uuid:00000000-0000-4000-8000-000000000000",
    ]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("not found"), "{err}");
}

/// Output that cannot be written is exit 3, in every format and for `cpl`.
#[cfg(target_os = "linux")]
#[test]
fn unwritable_output_exits_3() {
    let full = || {
        std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .unwrap()
    };
    let pkg = clean();
    for f in FORMATS {
        let out = Command::new(cli())
            .args(["validate", pkg.path().to_str().unwrap(), "-f", f])
            .stdout(full())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3), "format {f}");
    }
    let out = Command::new(cli())
        .args(["cpl", SAMPLE_CPL])
        .stdout(full())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3), "cpl");
}

/// A reader that closes the pipe early (`imferno validate … | head -1`):
/// imferno stops writing and exits quietly with the validation's own exit
/// status, as other CLIs do on EPIPE. No "Broken pipe" error, no exit 3.
#[test]
fn closed_stdout_pipe_exits_with_the_validation_status() {
    let pkg = clean();
    std::fs::write(pkg.path().join("extra.bin"), b"x").unwrap();
    let p = pkg.path().to_str().unwrap();
    for (extra, expected) in [(&[][..], 0), (&["--rule", "UnlistedEssence=error"][..], 1)] {
        for f in FORMATS {
            let mut args = vec!["validate", p, "-f", f];
            args.extend_from_slice(extra);
            let mut child = Command::new(cli())
                .args(&args)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            // Close the read end before imferno writes anything.
            drop(child.stdout.take());
            let out = child.wait_with_output().unwrap();
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert_eq!(
                out.status.code(),
                Some(expected),
                "format {f} {extra:?}: {stderr}"
            );
            assert!(
                !stderr.contains("Broken pipe") && !stderr.contains("Error"),
                "format {f} {extra:?}: {stderr}"
            );
        }
    }
}

/// A directory with an ASSETMAP.xml that does not parse: the hint does not
/// tell the user to check the path (it is an IMF package directory).
#[test]
fn malformed_assetmap_on_disk_hint_does_not_blame_the_path() {
    let pkg = clean();
    std::fs::write(pkg.path().join("ASSETMAP.xml"), "<AssetMap><Id>").unwrap();
    let p = pkg.path().to_str().unwrap();

    let out = run(&["validate", p]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("hint:"), "{stderr}");
    assert!(stderr.contains("ASSETMAP.xml"), "{stderr}");
    assert!(!stderr.contains("directory"), "{stderr}");

    let (code, v) = json(pkg.path(), &[]);
    assert_eq!(code, 1);
    let text = v.to_string();
    assert!(text.contains("ASSETMAP.xml"), "{v:#}");
    assert!(!text.contains("directory"), "{v:#}");
}

/// A path that is not a package directory (missing, or no ASSETMAP.xml):
/// the hint says to check the path.
#[test]
fn not_a_package_directory_hint_names_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist");
    for p in [dir.path(), missing.as_path()] {
        let out = run(&["validate", p.to_str().unwrap()]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("IMF package directory"), "{p:?}: {stderr}");
        let (_, v) = json(p, &[]);
        assert!(
            v.to_string().contains("IMF package directory"),
            "{p:?}: {v:#}"
        );
    }
}
