//! Hash verification through `ValidationOptions`: on by default (strict),
//! off with `skip_hashes` or `skip_disk_checks`, and run through the same
//! pipeline as every other check (package rules, rule overrides).

use imferno_core::diagnostics::rules::RuleSeverity;
use imferno_core::package::{read_dir, validate, Imferno, RulesConfig, ValidationOptions};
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
    <Id>urn:uuid:cccccccc-0000-4000-8000-000000000099</Id>
    <Hash>{HASH}</Hash>
    <Size>5</Size>
    <Type>application/octet-stream</Type>
    <HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>
  </Asset>
</AssetList>
</PackingList>"#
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
  <Asset><Id>urn:uuid:cccccccc-0000-4000-8000-000000000099</Id>
    <ChunkList><Chunk><Path>a.bin</Path></Chunk></ChunkList></Asset>
</AssetList>
</AssetMap>"#,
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

    let result = validate(read_dir(dir.path()).unwrap(), &ValidationOptions::default());
    assert_eq!(count(&result.validation, "ChecksumMismatch"), 1);
}

/// H48: hashing adds to the package checks, it does not replace them: the
/// unreferenced-asset notice (and every other package rule) still runs.
#[test]
fn hashing_keeps_every_package_rule() {
    let dir = package(b"hellO");
    let report = parse(&dir).validate(&ValidationOptions::default());
    assert_eq!(count(&report, "ChecksumMismatch"), 1, "{report}");
    assert_eq!(count(&report, "UnreferencedAsset"), 1, "{report}");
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
