//! ST 2067-203 (MGA S-ADM) Track File rules on the Fraunhofer S-ADM test
//! packages in `test-data/SADM`: one compliant package and packages with one
//! deliberate defect each.
//!
//! The MXF fixtures are not in git (`scripts/fetch-test-data.sh`). Locally a
//! test skips when its file is absent; in CI an absent fixture fails.

use std::path::PathBuf;

use imferno_core::package::{read_dir, Imferno, ValidationOptions, ValidationReport};

fn test_data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data")
}

/// The report of package `SADM/ST2067-203_<name>`, or `None` when its MXF
/// is absent locally.
fn report(name: &str) -> Option<ValidationReport> {
    let dir = test_data().join("SADM").join(format!("ST2067-203_{name}"));
    let mxf = dir.join(format!("ST2067-203_{name}.mxf"));
    if !mxf.exists() {
        assert!(
            std::env::var_os("CI").is_none(),
            "fixture {} is missing in CI",
            mxf.display()
        );
        return None;
    }
    Some(
        Imferno::parse(read_dir(&dir).expect("read package"))
            .expect("package parses")
            .validate(&ValidationOptions {
                skip_hashes: true,
                ..Default::default()
            }),
    )
}

fn rule(code: &str) -> &str {
    code.rsplit('/').next().unwrap_or(code)
}

/// Each defective package is reported by the named ST 2067-203 rule, with
/// the expected severity.
#[test]
fn each_track_file_defect_is_caught_by_its_rule() {
    let cases: &[(&str, &str, bool)] = &[
        ("16bit", "TrackFileQuantizationBits", true),
        ("44100Hz", "TrackFileAudioSampleRate", true),
        (
            "ADMAudioProgrammeID_missing",
            "OperationalModeALabelItems",
            true,
        ),
        (
            "ContainerContraintsSubDescriptor_missing",
            "ContainerConstraintsSubDescriptorMissing",
            true,
        ),
        (
            "MCAContent_missing",
            "SoundfieldGroupLabelItemMissing",
            false,
        ),
        ("MCATagName_missing", "MCATagNameMissing", true),
        ("MCATagName_wrong", "SoundfieldGroupLabelValue", true),
        ("MCATagSymbol_missing", "SoundfieldGroupLabelValue", true),
        ("MCATagSymbol_wrong", "SoundfieldGroupLabelValue", true),
        ("MCATitle_missing", "SoundfieldGroupLabelItemMissing", false),
        (
            "MCATitleVersion_missing",
            "SoundfieldGroupLabelItemMissing",
            false,
        ),
        (
            "MCAUseClass_missing",
            "SoundfieldGroupLabelItemMissing",
            false,
        ),
        (
            "SADM_MGAAudioMetadataIdentifier_wrong",
            "SADMSectionCount",
            true,
        ),
        ("SADM_MGAMetadataIndex_wrong", "SADMSectionNotFirst", true),
        (
            "SADMAudioMetadataSubDescriptor_missing",
            "SADMSubDescriptorMismatch",
            true,
        ),
        ("two_SADM_sections", "SADMSectionCount", true),
    ];
    for (defect, expected, error) in cases {
        let Some(r) = report(&format!("audio_track_file__non_compliant_{defect}")) else {
            continue;
        };
        let list = if *error { &r.errors } else { &r.warnings };
        assert!(
            list.iter()
                .any(|i| i.code.starts_with("ST2067-203:2023:") && rule(&i.code) == *expected),
            "{defect}: expected {expected}; errors {:#?} warnings {:#?}",
            r.errors,
            r.warnings
        );
        // Every finding is one plain sentence.
        for i in r.errors.iter().chain(&r.warnings) {
            assert!(
                i.message.ends_with('.') && i.message.len() <= 140,
                "{}",
                i.message
            );
        }
    }
}

/// The compliant package has no errors, and its not-validated notice now
/// lists only the S-ADM metadata and what the essence shows.
#[test]
fn the_compliant_package_has_no_errors_and_a_narrowed_notice() {
    let Some(r) = report("audio_track_file__compliant") else {
        return;
    };
    // Its Track File leaves the Generation UID out of its header metadata
    // sets, which ST 2067-5 §5.3.1 asks of every set.
    let errors: Vec<_> = r
        .errors
        .iter()
        .filter(|i| !i.code.ends_with("/GenerationIdMissing"))
        .collect();
    assert!(errors.is_empty() && r.critical.is_empty(), "{errors:#?}");
    assert!(!r.is_fully_validated);
    let notice = r
        .warnings
        .iter()
        .find(|i| i.code == "IMFERNO:Cpl/ExtensionSequenceNotValidated")
        .expect("notice");
    assert_eq!(
        notice.message,
        "Only partly checked: the S-ADM audio metadata itself (ST 2067-203) isn't checked yet; \
         the CPL and MXF parts were."
    );
    let detail = notice.detail.as_deref().unwrap_or_default();
    assert!(detail.contains("at Track File level"), "{detail}");
    assert!(
        !detail.contains("MGASoundfieldGroupLinkID against"),
        "{detail}"
    );
}

/// The two defects that are not errors under ST 2067-203:2023: wrong
/// MCAContent / MCAUseClass values (the ST 377-41 vocabulary is only a
/// "should" for application standards, ST 2127-1:2022 §9.1).
#[test]
fn vocabulary_values_are_not_errors() {
    for defect in ["MCAContent_wrong", "MCAUseClass_wrong"] {
        let Some(r) = report(&format!("audio_track_file__non_compliant_{defect}")) else {
            continue;
        };
        let errors: Vec<_> = r
            .errors
            .iter()
            .filter(|i| !i.code.ends_with("/GenerationIdMissing"))
            .collect();
        assert!(errors.is_empty(), "{defect}: {errors:#?}");
    }
}
