//! Application #5 (ST 2067-50:2018, ACES) on the test packages in
//! `test-data/Application5/`. They hold the XML only (no MXF), so every
//! finding comes from the CPL; what only the Track Files show is reported
//! as not validated.
//!
//! Expected findings, from the spec text:
//! - every Application #5 image descriptor carries Alpha Transparency (shall
//!   not be present), a Video Line Map of {1, 0} or none (shall be present and
//!   {0, 0}) and no ScanningDirection (shall be present): ST 2065-5:2016
//!   Tables 10 and 16, applied by ST 2067-50 §5.2;
//! - a Target Frame Index of 4 in a 4-frame essence names no frame of it
//!   (§8.2.5.6: counted from zero);
//! - `NoContainerConstraintsSubDescriptor`: the image descriptors have no
//!   ContainerConstraintsSubDescriptor (ST 2065-5:2016 §5, ST 379-2 §7);
//! - `DiscontinuityAndVideoLineMapError`: the second image descriptor has no
//!   Video Line Map. The two descriptors differ only in their ACES authoring
//!   information and Target Frames, which are no §6.2 characteristic, so
//!   §9.2 is not broken; any discontinuity in the essence itself is not
//!   visible without the MXF files;
//! - `MultiAppIMP`: the CPL that names Application #5 uses a JPEG 2000 CDCI
//!   descriptor (§8.2.1 requires RGBA, ST 2065-5 an ACES container and
//!   coding, linear transfer and ACES primaries).

use std::path::{Path, PathBuf};

use imferno_core::package::{read_dir, validate, ValidationOptions, ValidationResult};
use imferno_core::ValidationIssue;

fn package(name: &str) -> ValidationResult {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data/Application5")
        .join(name);
    run(&dir)
}

fn run(dir: &Path) -> ValidationResult {
    validate(
        read_dir(dir).expect("package reads"),
        &ValidationOptions::default(),
    )
}

fn all(result: &ValidationResult) -> Vec<&ValidationIssue> {
    let v = &result.validation;
    v.critical
        .iter()
        .chain(&v.errors)
        .chain(&v.warnings)
        .chain(&v.info)
        .collect()
}

/// The ST 2067-50 codes reported, sorted, with their count.
fn app5_codes(result: &ValidationResult) -> Vec<(String, usize)> {
    let mut codes: Vec<String> = all(result)
        .into_iter()
        .filter(|i| i.code.starts_with("ST2067-50"))
        .map(|i| i.code.clone())
        .collect();
    codes.sort();
    let mut out: Vec<(String, usize)> = Vec::new();
    for c in codes {
        match out.last_mut() {
            Some((last, n)) if *last == c => *n += 1,
            _ => out.push((c, 1)),
        }
    }
    out
}

fn has(result: &ValidationResult, code: &str) -> bool {
    all(result).iter().any(|i| i.code == code)
}

fn expect(result: &ValidationResult, expected: &[(&str, usize)]) {
    let got = app5_codes(result);
    let want: Vec<(String, usize)> = expected
        .iter()
        .map(|(c, n)| (format!("ST2067-50:2018:{c}"), *n))
        .collect();
    assert_eq!(got, want);
}

const NOT_FULLY: &str = "IMFERNO:Cpl/ApplicationNotFullyValidated";
const NO_APP: &str = "IMFERNO:Package/ApplicationProfileNotValidated";

#[test]
fn app5_test_package() {
    let r = package("PhotonApp5Test");
    expect(
        &r,
        &[
            ("5.2/DescriptorItemNotAllowed", 2),
            ("5.2/ScanningDirection", 2),
            ("5.2/VideoLineMap", 2),
            ("8.2.5.6/TargetFrameIndex", 1),
            // The TIFF Target Frames are little-endian (II); Annex C.1
            // requires MM.
            ("C.1/TargetFrameTiffHeader", 2),
        ],
    );
    assert!(has(&r, NOT_FULLY));
    // The Image Track File is in the package and was read: the notice
    // names only what is still not checked.
    let notice = all(&r).into_iter().find(|i| i.code == NOT_FULLY).unwrap();
    assert!(
        notice.message.contains("image track files"),
        "{}",
        notice.message
    );
    let detail = notice.detail.as_deref().unwrap_or("");
    assert!(!detail.contains("TIFF and PNG"), "{detail}");
    assert!(!has(&r, NO_APP), "the Application #5 rules ran");
    assert!(!r.validation.is_fully_validated);
}

#[test]
fn app5_discontinuity_and_video_line_map_package() {
    let r = package("PhotonApp5TestDiscontinuityAndVideoLineMapError");
    expect(
        &r,
        &[
            ("5.2/DescriptorItemNotAllowed", 2),
            ("5.2/ScanningDirection", 2),
            ("5.2/VideoLineMap", 2),
            ("8.2.5.6/TargetFrameIndex", 1),
            // The TIFF Target Frames are little-endian (II); Annex C.1
            // requires MM.
            ("C.1/TargetFrameTiffHeader", 2),
        ],
    );
    let missing = all(&r)
        .into_iter()
        .filter(|i| i.code == "ST2067-50:2018:5.2/VideoLineMap")
        .filter(|i| i.message.contains("no Video Line Map"))
        .count();
    assert_eq!(missing, 1, "one descriptor has no Video Line Map");
    assert!(has(&r, NOT_FULLY));
}

#[test]
fn app5_no_container_constraints_sub_descriptor_package() {
    let r = package("PhotonApp5TestNoContainerConstraintsSubDescriptor");
    expect(
        &r,
        &[
            ("5.2/ContainerConstraintsSubDescriptorMissing", 2),
            ("5.2/DescriptorItemNotAllowed", 2),
            ("5.2/ScanningDirection", 2),
            ("5.2/VideoLineMap", 2),
            ("8.2.5.6/TargetFrameIndex", 1),
            // The TIFF Target Frames are little-endian (II); Annex C.1
            // requires MM.
            ("C.1/TargetFrameTiffHeader", 2),
        ],
    );
    assert!(has(&r, NOT_FULLY));
}

#[test]
fn multi_app_package() {
    let r = package("MultiAppIMP");
    expect(
        &r,
        &[
            ("5.2/ColorPrimaries", 1),
            ("5.2/PictureEssenceCoding", 1),
            ("5.2/TransferCharacteristic", 1),
            ("8.2.1/EssenceContainer", 1),
            ("8.2.1/ImageDescriptorNotRgba", 1),
        ],
    );
    // The Application #2 CPL is checked by its own validator, and the CPL
    // with an unknown ApplicationIdentification is reported as such.
    let unknown: Vec<_> = all(&r).into_iter().filter(|i| i.code == NO_APP).collect();
    assert_eq!(unknown.len(), 1, "{unknown:#?}");
    assert_eq!(
        unknown[0].location.cpl_id.as_ref().map(|id| id.to_string()),
        Some("be8dd1cf-f6e0-4455-ac6f-b22d28557755".to_string())
    );
}
