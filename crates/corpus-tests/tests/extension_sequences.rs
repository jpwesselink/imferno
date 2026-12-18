//! Extension Sequences (ST 2067-3 §6.9.3) in a real package: the ST 2067-203
//! test material puts its MGA S-ADM audio in an `imfsadm:MGASADMSignalSequence`,
//! a Sequence kind imferno does not model. Its EssenceDescriptor and Track
//! File references still count.

use corpus_tests::{corpus_dir, fully_validated_without, validate_package};

/// Coverage notices besides the S-ADM one that the XML-only S-ADM packages
/// carry: the MXF files are not read, and the S-ADM Track Files are not in
/// the package. Dropped so the tests prove the S-ADM notice alone clears
/// `is_fully_validated`.
const OTHER_NOTICES: &[&str] = &["DiskChecksNotRun", "SupplementalTrackFilesNotValidated"];
use std::collections::HashMap;

const PKG: &str = "SADM/ST2067-203_audio_track_file__compliant";
/// Track File of the MGASADMSignalSequence (AssetMap asset Id).
const SADM_TRACK_FILE: &str = "7f8c0ad3-1b06-4f6b-be23-cc7ae3fca304";

fn xml_files(rel: &str) -> HashMap<String, String> {
    std::fs::read_dir(corpus_dir().join(rel))
        .expect("package directory")
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "xml"))
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read_to_string(e.path()).expect("readable XML"),
            )
        })
        .collect()
}

#[test]
fn sadm_package_keeps_extension_sequence_references() {
    let report = validate_package(xml_files(PKG));
    let all: Vec<_> = report
        .critical
        .iter()
        .chain(report.errors.iter())
        .chain(report.warnings.iter())
        .chain(report.info.iter())
        .collect();
    assert!(
        !all.iter()
            .any(|i| i.code.ends_with("/DanglingEssenceDescriptor")),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|i| i.code.ends_with("/UnreferencedAsset")
                && i.full_text().contains(SADM_TRACK_FILE)),
        "{all:#?}"
    );
}

/// Every S-ADM package, the deliberately non-compliant ones included, says
/// its S-ADM content was not validated: exactly one notice per CPL, and the
/// report is not "fully validated" even where it is compliant.
#[test]
fn sadm_packages_are_not_reported_as_fully_validated() {
    let root = corpus_dir().join("SADM");
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .expect("SADM fixtures")
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.path())
        .collect();
    dirs.sort();
    assert_eq!(dirs.len(), 22);
    for dir in dirs {
        let rel = dir.strip_prefix(corpus_dir()).unwrap().to_string_lossy();
        let report = validate_package(xml_files(&rel));
        let notices: Vec<_> = report
            .warnings
            .iter()
            .filter(|i| i.code == "IMFERNO:Cpl/ExtensionSequenceNotValidated")
            .collect();
        assert_eq!(notices.len(), 1, "{rel}: {:#?}", report.warnings);
        assert!(
            notices[0].full_text().contains("MGASADMSignalSequence"),
            "{rel}"
        );
        assert!(!fully_validated_without(&report, OTHER_NOTICES), "{rel}");
    }
}

/// Switching the S-ADM notice off hides it, not the fact: it alone still
/// keeps the report from being fully validated.
#[test]
fn sadm_notice_switched_off_is_still_not_fully_validated() {
    use imferno_core::diagnostics::{RuleSeverity, RulesConfig};
    let mut rules = RulesConfig::default();
    rules.set_raw(
        "ExtensionSequenceNotValidated".to_string(),
        RuleSeverity::Off,
    );
    let report = validate_package(xml_files(PKG)).apply_rules(&rules);
    assert!(
        !report
            .warnings
            .iter()
            .any(|i| i.code == "IMFERNO:Cpl/ExtensionSequenceNotValidated"),
        "{:#?}",
        report.warnings
    );
    assert_eq!(
        report
            .suppressed
            .iter()
            .filter(|i| i.code == "IMFERNO:Cpl/ExtensionSequenceNotValidated")
            .count(),
        1,
        "{:#?}",
        report.suppressed
    );
    assert!(!fully_validated_without(&report, OTHER_NOTICES));
}

/// The text and Markdown summaries and SARIF say the compliant S-ADM package
/// was not fully validated.
#[test]
fn sadm_summary_says_not_fully_validated() {
    use imferno_core::package::{
        format_validation_result, validate_package, FormatOptions, ReportFormat,
    };
    let result = validate_package(xml_files(PKG), &Default::default());
    assert!(result.validation.is_compliant);
    assert!(!fully_validated_without(&result.validation, OTHER_NOTICES));
    for format in [ReportFormat::Text, ReportFormat::Markdown] {
        let opts = FormatOptions {
            format,
            ..FormatOptions::default()
        };
        let out = format_validation_result(&result, &opts);
        assert!(out.contains("not fully validated"), "{out}");
    }
    let sarif = imferno_core::diagnostics::sarif_from_json(
        serde_json::to_value(&result).expect("serialise"),
    )
    .expect("sarif");
    assert!(
        sarif.to_string().contains("\"isFullyValidated\":false"),
        "{sarif}"
    );
}

#[test]
fn sadm_cpl_keeps_the_extension_sequence() {
    let cpl = corpus_tests::read_cpl(&format!(
        "{PKG}/CPL_3a8d80e8-80ab-4152-be80-3ba86c032ead.xml"
    ));
    let ext = &cpl.segment_list.segments[0]
        .sequence_list
        .extension_sequences;
    assert_eq!(ext.len(), 1);
    assert_eq!(ext[0].name, "MGASADMSignalSequence");
    assert_eq!(
        ext[0].namespace.as_deref(),
        Some("http://www.smpte-ra.org/ns/2067-203/2022")
    );
    let r = &ext[0].resource_list.resources[0];
    assert_eq!(
        r.source_encoding.map(|u| u.to_string()).as_deref(),
        Some("27487f12-11ac-48a6-b415-8a4322456bc6")
    );
    assert_eq!(
        r.track_file_id.map(|u| u.to_string()).as_deref(),
        Some(SADM_TRACK_FILE)
    );
}

/// An MGASADMSignalSequence that cannot be read as SequenceType (its Resource
/// lacks IntrinsicDuration) is a schema Error, but it is not dropped: its Track File
/// is still referenced (no UnreferencedAsset), its descriptor is not dangling,
/// and the package is not fully validated.
#[test]
fn unreadable_sadm_sequence_keeps_its_references_at_package_level() {
    let mut files = xml_files(PKG);
    let cpl = files
        .get_mut("CPL_3a8d80e8-80ab-4152-be80-3ba86c032ead.xml")
        .expect("CPL");
    let start = cpl.find("<imfsadm:MGASADMSignalSequence").expect("S-ADM");
    let tail = cpl[start..].replacen("<IntrinsicDuration>10</IntrinsicDuration>", "", 1);
    cpl.replace_range(start.., &tail);
    let report = validate_package(files);
    let all: Vec<_> = report
        .critical
        .iter()
        .chain(report.errors.iter())
        .chain(report.warnings.iter())
        .chain(report.info.iter())
        .collect();
    assert!(
        report
            .errors
            .iter()
            .any(|i| i.code.ends_with("/TrackFileResourceTypeElementMissing")),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|i| i.code.ends_with("/DanglingEssenceDescriptor")),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|i| i.code.ends_with("/UnreferencedAsset")
                && i.full_text().contains(SADM_TRACK_FILE)),
        "{all:#?}"
    );
    assert!(!fully_validated_without(&report, OTHER_NOTICES));
}
