//! IAB (ST 2067-201) and ISXD (ST 2067-202) rules on the track files
//! themselves, checked through a package validation of real MXF material.
//!
//! The MXF fixtures are not in git (`scripts/fetch-test-data.sh`). Locally
//! a test skips when its file is absent, like the other fixture-gated tests;
//! in CI (`CI` set, where the workflow fetches them) an absent fixture fails
//! the test instead of passing it silently.

use std::path::{Path, PathBuf};

use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::ValidationIssue;

fn test_data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data")
}

/// The bytes of the fixture `rel` (under `test-data`), or `None` when it is
/// absent locally. In CI an absent fixture is a failure.
fn fixture(rel: &str) -> Option<Vec<u8>> {
    let path = test_data().join(rel);
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if std::env::var_os("CI").is_some() => {
            panic!("fixture {} is missing in CI: {e}", path.display())
        }
        Err(_) => None,
    }
}

/// Whether the fixture `rel` is present; in CI an absent fixture is a
/// failure.
fn has_fixture(rel: &str) -> bool {
    let present = test_data().join(rel).exists();
    assert!(
        present || std::env::var_os("CI").is_none(),
        "fixture {rel} is missing in CI"
    );
    present
}

/// Copy the package `name` into a temporary directory, with its track file
/// `track_file` replaced by `contents`.
fn package_with(name: &str, track_file: &str, contents: &[u8]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("tempdir");
    for entry in std::fs::read_dir(test_data().join(name)).expect("package dir") {
        let entry = entry.expect("entry");
        if entry.file_type().expect("type").is_file() {
            std::fs::copy(entry.path(), tmp.path().join(entry.file_name())).expect("copy");
        }
    }
    std::fs::write(tmp.path().join(track_file), contents).expect("write track file");
    tmp
}

fn validate(dir: &Path) -> Vec<ValidationIssue> {
    let report = Imferno::parse(read_dir(dir).expect("read package"))
        .expect("package parses")
        .validate(&ValidationOptions {
            skip_hashes: true,
            ..Default::default()
        });
    report
        .critical
        .into_iter()
        .chain(report.errors)
        .chain(report.warnings)
        .chain(report.info)
        .collect()
}

fn codes_with<'a>(issues: &'a [ValidationIssue], part: &str) -> Vec<&'a ValidationIssue> {
    issues.iter().filter(|i| i.code.contains(part)).collect()
}

// ── ST 2067-201 §5.2: ConformsToSpecifications ───────────────────────────────

const IAB_PACKAGE: &str = "IAB/CompleteIMP";
const IAB_TRACK_FILE: &str = "meridian_2398_Atmos_20190603_first10s.mxf";

/// The IAB track file of `IAB/CompleteIMP` swapped for the corpus file `mxf`.
fn iab_package_with(mxf: &str) -> Option<tempfile::TempDir> {
    let bytes = fixture(&format!("IAB/MXF/{mxf}"))?;
    Some(package_with(IAB_PACKAGE, IAB_TRACK_FILE, &bytes))
}

/// ST 2067-201 §5.2 (2019, 2021, 2026): "The ConformsToSpecifications
/// element specified in Annex B shall be present". This corpus file's
/// Preface has none.
#[test]
fn iab_track_file_without_conforms_to_specifications() {
    let Some(pkg) = iab_package_with("meridian_2398_IAB_5f_no_conformstospecifications.mxf") else {
        return;
    };
    let issues = validate(pkg.path());
    let hits = codes_with(&issues, "ConformsToSpecifications");
    assert_eq!(hits.len(), 1, "{hits:#?}");
    // IAB/CompleteIMP is ST 2067-2:2016, so ST 2067-201:2019.
    assert_eq!(
        hits[0].code,
        "ST2067-201:2019:5.2/ConformsToSpecificationsMissing"
    );
    assert_eq!(hits[0].severity, imferno_core::Severity::Error);
}

/// §5.2: "... and contain a single instance of the Universal Label (UL)
/// specified in Table 4.1" (IMF_IABTrackFileLevel0,
/// 060E2B34.0401010D.01010201.02000000). This corpus file carries
/// ...01010201.03000000 instead.
#[test]
fn iab_track_file_with_wrong_conforms_to_specifications_value() {
    let Some(pkg) =
        iab_package_with("meridian_2398_IAB_5f_wrong_conformstospecifications_value.mxf")
    else {
        return;
    };
    let issues = validate(pkg.path());
    let hits = codes_with(&issues, "ConformsToSpecifications");
    assert_eq!(hits.len(), 1, "{hits:#?}");
    assert_eq!(
        hits[0].code,
        "ST2067-201:2019:5.2/ConformsToSpecificationsInvalid"
    );
}

/// The IAB track files that carry the Table 4.1 UL get no §5.2 finding.
#[test]
fn iab_track_file_with_level_0_label_passes() {
    for mxf in [
        "meridian_2398_IAB_5f.mxf",
        "meridian_2398_IAB_5f_wrong_subdesc_sg.mxf",
    ] {
        let Some(pkg) = iab_package_with(mxf) else {
            continue;
        };
        let issues = validate(pkg.path());
        assert!(
            codes_with(&issues, "ConformsToSpecifications").is_empty(),
            "{mxf}: {issues:#?}"
        );
    }
    if has_fixture(&format!("{IAB_PACKAGE}/{IAB_TRACK_FILE}")) {
        let issues = validate(&test_data().join(IAB_PACKAGE));
        assert!(codes_with(&issues, "ConformsToSpecifications").is_empty());
    }
}

// ── The ISXD Essence Container UL in the track file ──────────────────────────

const ISXD_PACKAGE: &str = "ISXD/CompleteIMP";
const ISXD_TRACK_FILE: &str = "ISXD_TEST_1_01_dovi_isxd.mxf";
/// FrameWrappedISXDContainer, ST 2067-202:2023 §9.1 Table 3.
const ISXD_CONTAINER: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x05, 0x0e, 0x09, 0x06, 0x07, 0x01, 0x01, 0x01, 0x03,
];
/// Local tag 3004 (Essence Container) with a 16-byte length: what precedes
/// the UL in the File Descriptor, not in a batch.
const DESCRIPTOR_ITEM: [u8; 4] = [0x30, 0x04, 0x00, 0x10];

/// The ISXD track file with byte 13 (not the ignored version byte) of the
/// Table 3 UL changed: in the File Descriptor (`descriptor`) and/or in the
/// Preface and partition pack batches (`batches`).
fn isxd_package_patched(descriptor: bool, batches: bool) -> Option<tempfile::TempDir> {
    let mut bytes = fixture(&format!("{ISXD_PACKAGE}/{ISXD_TRACK_FILE}"))?;
    let (mut in_descriptor, mut in_batches) = (0, 0);
    for at in 4..bytes.len().saturating_sub(16) {
        if bytes[at..at + 16] != ISXD_CONTAINER {
            continue;
        }
        let is_descriptor = bytes[at - 4..at] == DESCRIPTOR_ITEM;
        if is_descriptor {
            in_descriptor += 1;
        } else {
            in_batches += 1;
        }
        if (is_descriptor && descriptor) || (!is_descriptor && batches) {
            bytes[at + 12] = 0x02;
        }
    }
    assert!(in_descriptor >= 1, "the File Descriptor");
    assert!(in_batches >= 2, "the partition packs and the Preface");
    Some(package_with(ISXD_PACKAGE, ISXD_TRACK_FILE, &bytes))
}

/// The findings about the Essence Container UL: ST 2067-202 §9.1 (value),
/// ST 377-1 Annex A.2 / §7.1 (batches) and Annex F.2 (presence).
fn container_codes(issues: &[ValidationIssue]) -> Vec<&str> {
    let mut codes: Vec<&str> = issues
        .iter()
        .map(|i| i.code.as_str())
        .filter(|c| {
            c.starts_with("ST2067-202:2023:9.1/")
                || c.ends_with("/PrefaceEssenceContainersIncomplete")
                || c.ends_with("/PartitionEssenceContainersIncomplete")
                || c.ends_with("/FileDescriptorEssenceContainerMissing")
        })
        .collect();
    codes.sort_unstable();
    codes
}

/// ST 2067-202:2023 §9.1: "The value for the Essence Container UL shall be
/// as defined in Table 3". Every copy of the UL changed: the descriptor
/// value is reported; the batches still list the descriptor's value, so
/// ST 377-1 has nothing to report.
#[test]
fn isxd_track_file_with_another_essence_container_ul() {
    let Some(pkg) = isxd_package_patched(true, true) else {
        return;
    };
    let issues = validate(pkg.path());
    assert_eq!(
        container_codes(&issues),
        ["ST2067-202:2023:9.1/EssenceContainerInvalid"],
        "{issues:#?}"
    );
    assert!(issues
        .iter()
        .any(|i| i.code.ends_with("/EssenceContainerInvalid")
            && i.full_text().contains("Essence Descriptor")));
}

/// ST 377-1 Annex A.2 (Preface) and §7.1 (Partition Pack): each
/// EssenceContainers "Batch shall contain all values that appear in the
/// Essence Container Property of all File Descriptors". The batches with
/// the UL changed no longer contain the descriptor's Table 3 UL.
/// `ISXD/CompleteIMP` is ST 2067-2:2020 (ST 377-1:2011), and an ISXD
/// Track File follows ST 2067-202:2023, which cites ST 377-1:2019: the
/// newest, announced.
#[test]
fn isxd_track_file_with_batches_missing_the_descriptor_ul() {
    let Some(pkg) = isxd_package_patched(false, true) else {
        return;
    };
    let issues = validate(pkg.path());
    assert_eq!(
        container_codes(&issues),
        [
            // The header and the footer partition pack, and the first
            // body partition pack.
            "ST377-1:2019:7.1/PartitionEssenceContainersIncomplete",
            "ST377-1:2019:7.1/PartitionEssenceContainersIncomplete",
            "ST377-1:2019:7.1/PartitionEssenceContainersIncomplete",
            "ST377-1:2019:A.2/PrefaceEssenceContainersIncomplete",
        ],
        "{issues:#?}"
    );
}

/// Only the descriptor changed: its value is not the Table 3 UL (§9.1), and
/// the batches, which still carry the Table 3 UL, lack the descriptor's
/// value (ST 377-1).
#[test]
fn isxd_track_file_with_another_descriptor_ul() {
    let Some(pkg) = isxd_package_patched(true, false) else {
        return;
    };
    let issues = validate(pkg.path());
    assert_eq!(
        container_codes(&issues),
        [
            "ST2067-202:2023:9.1/EssenceContainerInvalid",
            // Header, footer and the first body partition pack.
            "ST377-1:2019:7.1/PartitionEssenceContainersIncomplete",
            "ST377-1:2019:7.1/PartitionEssenceContainersIncomplete",
            "ST377-1:2019:7.1/PartitionEssenceContainersIncomplete",
            "ST377-1:2019:A.2/PrefaceEssenceContainersIncomplete",
        ],
        "{issues:#?}"
    );
}

/// The real ISXD track file, unchanged, gets none of these findings.
#[test]
fn isxd_track_file_with_frame_wrapped_container_passes() {
    if !has_fixture(&format!("{ISXD_PACKAGE}/{ISXD_TRACK_FILE}")) {
        return;
    }
    let issues = validate(&test_data().join(ISXD_PACKAGE));
    assert!(container_codes(&issues).is_empty(), "{issues:#?}");
}
