//! Extension Sequences (ST 2067-3 §6.9.3) in a real package: the ST 2067-203
//! test material puts its MGA S-ADM audio in an `imfsadm:MGASADMSignalSequence`,
//! a Sequence kind imferno does not model. Its EssenceDescriptor and Track
//! File references still count.

use corpus_tests::{corpus_dir, validate_package};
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
            .any(|i| i.code.ends_with("/UnreferencedAsset") && i.message.contains(SADM_TRACK_FILE)),
        "{all:#?}"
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
