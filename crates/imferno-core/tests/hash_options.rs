//! Hash verification through `ValidationOptions`: on by default (strict),
//! off with `skip_hashes` or `skip_disk_checks`, and run through the same
//! pipeline as every other check (package rules, rule overrides).

use imferno_core::diagnostics::rules::RuleSeverity;
use imferno_core::package::{read_dir, validate_package, Imferno, RulesConfig, ValidationOptions};
use imferno_core::{ValidationIssue, ValidationReport};

fn all(report: &ValidationReport) -> Vec<&ValidationIssue> {
    report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .collect()
}

fn count(report: &ValidationReport, name: &str) -> usize {
    all(report)
        .into_iter()
        .filter(|i| i.rule_name() == name)
        .count()
}

/// Base64 SHA-1 of `hello`.
const HASH: &str = "qvTGHdzF6KLavt4PO0gs2a6pQ00=";

/// One-asset package whose PKL says `a.bin` is `hello`; the file holds `asset`.
/// `a.bin` is not a Table 19 asset: its Id is the Type 5 UUID of `hello`
/// (ST 2067-2 §7.3.1).
fn package(asset: &[u8]) -> tempfile::TempDir {
    package_with("a.bin", asset, "application/octet-stream")
}

/// [`package`] with the asset at `name`, listed as type `ty`.
fn package_with(name: &str, asset: &[u8], ty: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join(name), asset).unwrap();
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
    <Size>5</Size>
    <Type>{ty}</Type>
    <HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>
  </Asset>
</AssetList>
</PackingList>"#
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("ASSETMAP.xml"),
        format!(
            r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-4000-8000-000000000004</Id>
<Creator>t</Creator><VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate><Issuer>t</Issuer>
<AssetList>
  <Asset><Id>urn:uuid:aaaaaaaa-0000-4000-8000-000000000001</Id><PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList></Asset>
  <Asset><Id>urn:uuid:fa5f5d99-596b-54d9-8ac5-715b5fe0f3d9</Id>
    <ChunkList><Chunk><Path>{name}</Path></Chunk></ChunkList></Asset>
</AssetList>
</AssetMap>"#
        ),
    )
    .unwrap();
    dir
}

fn parse(dir: &tempfile::TempDir) -> Imferno {
    Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse")
}

/// K6: hash verification is on by default; a corrupt asset of the right
/// size is not compliant.
#[test]
fn hashes_are_verified_by_default() {
    let dir = package(b"hellO");
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "ChecksumMismatch"), 1, "{report}");
    assert!(!report.is_compliant, "{report}");

    let result = validate_package(read_dir(dir.path()).unwrap(), &ValidationOptions::default());
    assert_eq!(count(&result.validation, "ChecksumMismatch"), 1);
}

/// H48: hashing adds to the package checks, it does not replace them: the
/// unlisted-file notice (and every other package rule) still runs.
#[test]
fn hashing_keeps_every_package_rule() {
    let dir = package(b"hellO");
    std::fs::write(dir.path().join("extra.bin"), b"x").unwrap();
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "ChecksumMismatch"), 1, "{report}");
    assert_eq!(count(&report, "UnlistedEssence"), 1, "{report}");
}

/// ST 2067-2 §7.3.1: the Packing List may carry assets Table 19 does not
/// list (a QC report, a README). Nothing is expected to reference them, so
/// `a.bin`, listed as application/octet-stream, is not an unreferenced
/// asset, and neither is a text/markdown README.
#[test]
fn other_assets_of_the_packing_list_are_not_unreferenced() {
    let dir = package(b"hello");
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "UnreferencedAsset"), 0, "{report}");
    assert!(
        report.errors.is_empty() && report.warnings.is_empty(),
        "{report}"
    );

    let pkl = dir.path().join("PKL.xml");
    let text = std::fs::read_to_string(&pkl).unwrap();
    std::fs::write(
        &pkl,
        text.replace("application/octet-stream", "text/markdown"),
    )
    .unwrap();
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "UnreferencedAsset"), 0, "{report}");
    assert!(
        report.errors.is_empty() && report.warnings.is_empty(),
        "{report}"
    );
}

/// The exemption above is for files that are neither MXF nor XML. A Track
/// File the Packing List lists as application/octet-stream, or a CPL it
/// lists as text/plain, is still an unreferenced asset when nothing uses
/// it: the file decides, not the listed type. A README.md listed as
/// text/markdown is not.
#[test]
fn a_track_file_or_cpl_under_another_type_is_still_unreferenced() {
    // An MXF header partition pack key (ST 377-1 §7.1), under a name that
    // does not say MXF.
    let mxf = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x02, 0x04,
        0x00, 0x83, 0x00, 0x00, 0x00,
    ];
    let dir = package_with("a.bin", &mxf, "application/octet-stream");
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "UnreferencedAsset"), 1, "{report}");

    let dir = package_with("a.mxf", b"hello", "application/octet-stream");
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "UnreferencedAsset"), 1, "{report}");

    let cpl = "\u{feff}<?xml version=\"1.0\"?>\n<CompositionPlaylist/>";
    let dir = package_with("a.txt", cpl.as_bytes(), "text/plain");
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "UnreferencedAsset"), 1, "{report}");

    let dir = package_with("README.md", b"# Test package\n", "text/markdown");
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "UnreferencedAsset"), 0, "{report}");
}

#[test]
fn skip_hashes_turns_hashing_off() {
    let dir = package(b"hellO");
    let report = parse(&dir).validate(&ValidationOptions {
        skip_hashes: true,
        ..Default::default()
    });
    assert_eq!(count(&report, "ChecksumMismatch"), 0, "{report}");
    assert!(report.is_compliant, "{report}");
}

/// `skip_disk_checks` skips every disk read: size and hash.
#[test]
fn skip_disk_checks_turns_hashing_and_size_off() {
    for asset in [&b"hellO"[..], &b"hello!"[..]] {
        let dir = package(asset);
        let report = parse(&dir).validate(&ValidationOptions {
            skip_disk_checks: true,
            ..Default::default()
        });
        assert_eq!(count(&report, "ChecksumMismatch"), 0, "{report}");
        assert_eq!(count(&report, "SizeMismatch"), 0, "{report}");
    }
}

/// Rule overrides apply to hash findings like to any other finding.
#[test]
fn rule_overrides_apply_to_hash_findings() {
    let dir = package(b"hellO");
    let mut rules = RulesConfig::default();
    rules.set_raw("ChecksumMismatch".into(), RuleSeverity::Off);
    let report = parse(&dir).validate(&ValidationOptions {
        rules,
        ..Default::default()
    });
    assert_eq!(count(&report, "ChecksumMismatch"), 0, "{report}");
    assert_eq!(report.suppressed.len(), 1, "{report}");
}

/// A size mismatch is reported once, not again by the hash pass.
#[test]
fn size_mismatch_is_reported_once() {
    let dir = package(b"hello!");
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "SizeMismatch"), 1, "{report}");
    assert_eq!(count(&report, "ChecksumMismatch"), 0, "{report}");
}

// ── Disk checks that cannot run ─────────────────────────────────────────────

/// The package's XML keyed the way `read_xml_files` keys an S3 listing.
fn s3_file_map(dir: &tempfile::TempDir) -> std::collections::HashMap<String, String> {
    ["ASSETMAP.xml", "PKL.xml"]
        .iter()
        .map(|name| {
            let xml = std::fs::read_to_string(dir.path().join(name)).unwrap();
            (format!("s3://bucket/pkg/{name}"), xml)
        })
        .collect()
}

/// The `DiskChecksNotRun` notice of `report`, which must hold exactly one.
fn disk_notice(report: &ValidationReport) -> &ValidationIssue {
    let found: Vec<_> = all(report)
        .into_iter()
        .filter(|i| i.rule_name() == "DiskChecksNotRun")
        .collect();
    assert_eq!(found.len(), 1, "{report}");
    found[0]
}

/// Remote input (s3://) has no local directory: presence, size and hash
/// checks cannot run, the Track Files are not read, and the report says so
/// and is not fully validated.
#[test]
fn remote_input_reports_that_disk_checks_did_not_run() {
    let dir = package(b"hellO");
    for skip_hashes in [false, true] {
        let options = ValidationOptions {
            skip_hashes,
            ..Default::default()
        };
        let result = validate_package(s3_file_map(&dir), &options);
        let notice = disk_notice(&result.validation);
        assert!(notice.message.contains("only the XML was"));
        assert!(!result.validation.is_fully_validated);
        assert!(result.validation.is_compliant, "{}", result.validation);
        assert_eq!(count(&result.validation, "ChecksumMismatch"), 0);
    }
}

/// Plain file names (in-memory XML) have no directory either.
#[test]
fn in_memory_input_reports_that_disk_checks_did_not_run() {
    let dir = package(b"hello");
    let files = ["ASSETMAP.xml", "PKL.xml"]
        .iter()
        .map(|n| {
            (
                n.to_string(),
                std::fs::read_to_string(dir.path().join(n)).unwrap(),
            )
        })
        .collect();
    let result = validate_package(files, &ValidationOptions::default());
    assert!(disk_notice(&result.validation)
        .message
        .contains("only the XML was"));
    assert!(!result.validation.is_fully_validated);
}

/// Turning the disk checks off is still a partial validation: the notice
/// says they were turned off, and the report is not fully validated.
#[test]
fn skipped_disk_checks_are_reported_and_not_fully_validated() {
    let dir = package(b"hello");
    let skip = ValidationOptions {
        skip_disk_checks: true,
        ..Default::default()
    };
    let local = parse(&dir).validate(&skip);
    assert!(
        disk_notice(&local).message.contains("turned off"),
        "{local}"
    );
    assert!(!local.is_fully_validated);
    assert!(local.is_compliant, "{local}");
    // Without a folder the notice gives that reason, also when skipped.
    let remote = validate_package(s3_file_map(&dir), &skip);
    assert!(disk_notice(&remote.validation)
        .message
        .contains("only the XML was"));
    assert!(!remote.validation.is_fully_validated);
    // In-memory XML under absolute paths (what the Node `validate` gets
    // for a real folder's files): the files were not given, not turned
    // off, although the keys name a folder.
    let xml_only = ValidationOptions {
        skip_disk_checks: true,
        xml_only: true,
        ..Default::default()
    };
    let in_memory = validate_package(read_dir(dir.path()).unwrap(), &xml_only);
    let notice = disk_notice(&in_memory.validation);
    assert!(notice.message.contains("only the XML was"), "{notice:?}");
    assert!(
        !notice.full_text().contains("turned off"),
        "{}",
        notice.full_text()
    );
    assert!(!in_memory.validation.is_fully_validated);
}

/// No notice when the disk checks ran: the report is fully validated.
#[test]
fn no_disk_notice_when_checks_ran() {
    let dir = package(b"hello");
    let local = validate_package(read_dir(dir.path()).unwrap(), &ValidationOptions::default());
    assert_eq!(count(&local.validation, "DiskChecksNotRun"), 0);
    assert!(local.validation.is_fully_validated, "{}", local.validation);
}

/// Switching the notice off hides the message, not the fact: the report
/// stays not fully validated.
#[test]
fn disk_notice_switched_off_keeps_the_flag_false() {
    let dir = package(b"hello");
    let mut rules = RulesConfig::default();
    rules.set_raw("DiskChecksNotRun".into(), RuleSeverity::Off);
    let options = |skip_disk_checks| ValidationOptions {
        rules: rules.clone(),
        skip_disk_checks,
        ..Default::default()
    };
    // Without a folder the notice fires whether or not the checks were
    // turned off.
    for skip_disk_checks in [false, true] {
        let report = validate_package(s3_file_map(&dir), &options(skip_disk_checks)).validation;
        assert_eq!(count(&report, "DiskChecksNotRun"), 0, "{report}");
        assert_eq!(report.suppressed.len(), 1, "{report}");
        assert!(!report.is_fully_validated, "{report}");
    }
    // With a folder, only when they were turned off.
    for skip_disk_checks in [false, true] {
        let report = parse(&dir).validate(&options(skip_disk_checks));
        assert_eq!(count(&report, "DiskChecksNotRun"), 0, "{report}");
        assert_eq!(
            report.suppressed.len(),
            usize::from(skip_disk_checks),
            "{report}"
        );
        assert_eq!(report.is_fully_validated, !skip_disk_checks, "{report}");
    }
}

// ── validate_parallel = validate ────────────────────────────────────────────

/// Every package directory under `test-data/` (one with an ASSETMAP.xml).
#[cfg(feature = "tokio")]
fn test_data_packages() -> Vec<std::path::PathBuf> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut subdirs = Vec::new();
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                subdirs.push(p);
            } else if p
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("ASSETMAP.xml"))
            {
                out.push(dir.to_path_buf());
            }
        }
        for d in subdirs {
            walk(&d, out);
        }
    }
    let mut out = Vec::new();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data");
    walk(&root, &mut out);
    out.sort();
    out.dedup();
    out
}

/// Every finding per bucket, serialised and sorted: CPLs are validated in
/// hash-map order and contexts are hash maps, so order is not stable
/// between runs; `Value` maps serialise with sorted keys.
#[cfg(feature = "tokio")]
fn findings(report: &ValidationReport) -> Vec<(&'static str, Vec<String>)> {
    let bucket = |name, issues: &[ValidationIssue]| {
        let mut v: Vec<String> = issues
            .iter()
            .map(|i| serde_json::to_value(i).unwrap().to_string())
            .collect();
        v.sort();
        (name, v)
    };
    vec![
        bucket("critical", &report.critical),
        bucket("errors", &report.errors),
        bucket("warnings", &report.warnings),
        bucket("info", &report.info),
        bucket("suppressed", &report.suppressed),
    ]
}

/// The parallel hash pass (CLI, Node) gives exactly the findings of the
/// sequential one, on every test-data package.
#[cfg(feature = "tokio")]
#[test]
fn validate_parallel_matches_validate_on_test_data() {
    use imferno_core::package::{validate_package_parallel, HashProgressTracker};
    let packages = test_data_packages();
    assert!(packages.len() > 10, "test-data not found: {packages:?}");
    let rt = tokio::runtime::Runtime::new().unwrap();
    for dir in packages {
        let files = read_dir(&dir).unwrap();
        let options = ValidationOptions::default();
        let seq = validate_package(files.clone(), &options);
        let par = rt.block_on(validate_package_parallel(
            files,
            &options,
            4,
            std::sync::Arc::new(HashProgressTracker::new()),
        ));
        assert_eq!(
            findings(&seq.validation),
            findings(&par.validation),
            "{}",
            dir.display()
        );
    }
}
