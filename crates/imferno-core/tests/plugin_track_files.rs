//! IAB (ST 2067-201) and ISXD (ST 2067-202) rules on the track files
//! themselves, checked through a package validation of real MXF material.
//!
//! The MXF fixtures are not in git (`scripts/fetch-test-data.sh`); each test
//! skips when its file is absent, like the other fixture-gated tests.

use std::path::{Path, PathBuf};

use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::ValidationIssue;

fn test_data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data")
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
    let path = test_data().join("IAB/MXF").join(mxf);
    let bytes = std::fs::read(&path).ok()?;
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
            return;
        };
        let issues = validate(pkg.path());
        assert!(
            codes_with(&issues, "ConformsToSpecifications").is_empty(),
            "{mxf}: {issues:#?}"
        );
    }
    if test_data().join(IAB_PACKAGE).join(IAB_TRACK_FILE).exists() {
        let issues = validate(&test_data().join(IAB_PACKAGE));
        assert!(codes_with(&issues, "ConformsToSpecifications").is_empty());
    }
}

// ── ST 2067-202 §9.1: Essence Container UL in the track file ─────────────────

const ISXD_PACKAGE: &str = "ISXD/CompleteIMP";
const ISXD_TRACK_FILE: &str = "ISXD_TEST_1_01_dovi_isxd.mxf";
/// FrameWrappedISXDContainer, ST 2067-202:2023 §9.1 Table 3.
const ISXD_CONTAINER: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x05, 0x0e, 0x09, 0x06, 0x07, 0x01, 0x01, 0x01, 0x03,
];

fn isxd_codes(issues: &[ValidationIssue]) -> Vec<&ValidationIssue> {
    codes_with(issues, "ST2067-202:2023:9.1/")
}

/// ST 2067-202 §9.1: "The Essence Container UL is used within a batch of
/// ULs in Partition Packs and the Preface set and on its own in the Essence
/// Descriptor", and its value "shall be as defined in Table 3". The real
/// ISXD track file with every copy of that UL changed (byte 13, so not the
/// ignored version byte) is reported for the descriptor, the Preface and
/// the header partition pack.
#[test]
fn isxd_track_file_with_another_essence_container_ul() {
    let Ok(mut bytes) = std::fs::read(test_data().join(ISXD_PACKAGE).join(ISXD_TRACK_FILE)) else {
        return;
    };
    let mut patched = 0;
    for at in 0..bytes.len().saturating_sub(16) {
        if bytes[at..at + 16] == ISXD_CONTAINER {
            bytes[at + 12] = 0x02;
            patched += 1;
        }
    }
    assert!(patched >= 3, "partition packs, Preface and descriptor");
    let pkg = package_with(ISXD_PACKAGE, ISXD_TRACK_FILE, &bytes);
    let issues = validate(pkg.path());
    let hits = isxd_codes(&issues);
    assert!(
        hits.iter()
            .all(|i| i.code == "ST2067-202:2023:9.1/EssenceContainerInvalid"),
        "{hits:#?}"
    );
    for place in ["Essence Descriptor", "Preface", "header partition pack"] {
        assert!(
            hits.iter().any(|i| i.message.contains(place)),
            "{place}: {hits:#?}"
        );
    }
}

/// The real ISXD track file, unchanged, gets no §9.1 finding.
#[test]
fn isxd_track_file_with_frame_wrapped_container_passes() {
    if !test_data()
        .join(ISXD_PACKAGE)
        .join(ISXD_TRACK_FILE)
        .exists()
    {
        return;
    }
    let issues = validate(&test_data().join(ISXD_PACKAGE));
    assert!(isxd_codes(&issues).is_empty(), "{issues:#?}");
}
