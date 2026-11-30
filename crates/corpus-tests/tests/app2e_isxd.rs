//! ST 2067-202 (ISXD Plug-in) constraint validation tests against corpus files.
//!
//! Canonical code shape: `ST2067-202:{year}:{clause}/{cause}`.

use corpus_tests::{errors, read_cpl};
use imferno_core::validation::{AppIsxdPlugin2023, ConstraintsValidator};

// ── VALID ─────────────────────────────────────────────────────────────────────

/// ST 2067-202: A fully conformant ISXD CPL produces no errors.
#[test]
fn isxd_valid_cpl() {
    let cpl = read_cpl("ISXD/CPL_ISXD_TEST_1.xml");
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert!(
        errors(&issues).is_empty(),
        "expected no errors; got: {:#?}",
        errors(&issues)
    );
}

// ── INVALID ───────────────────────────────────────────────────────────────────

/// AUDIT-19 regression guard: an ISXDDataEssenceDescriptor WITHOUT a
/// `ContainerConstraintsSubDescriptor` is CONFORMANT to ST 2067-202.
/// "ContainerConstraints" appears nowhere in -202 prose; §9.2 says
/// implementations "may extend" the descriptor and "shall ignore
/// unrecognized SubDescriptors" — the deleted `SubDescriptorMissing`
/// rule belonged to the ST 2127 lineage (ST 2067-203), not -202.
#[test]
fn isxd_missing_sub_descriptor_is_conformant() {
    let cpl = read_cpl("ISXD/CPL_ISXD_TEST_SubDescriptorMissingTest.xml");
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert!(
        !errors(&issues)
            .iter()
            .any(|i| i.code.contains("SubDescriptorMissing")),
        "deleted SubDescriptorMissing rule (AUDIT-19) must not fire; got: {:#?}",
        errors(&issues)
    );
}

/// ST 2067-202 §6: Resources in the same ISXDSequence shall reference descriptors
/// with the same NamespaceURI.
///
/// Canonical code: `ST2067-202:2023:6/NamespaceUriMismatch`
#[test]
fn isxd_namespace_uri_mismatch() {
    let cpl = read_cpl("ISXD/CPL_ISXD_TEST_NamespaceUriMismatch.xml");
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert!(
        errors(&issues)
            .iter()
            .any(|i| i.code.contains("6/NamespaceUriMismatch")),
        "expected NamespaceUriMismatch; got: {:#?}",
        errors(&issues)
    );
}

/// ST 2067-202 §6: ISXDSequence shall contain at least one Resource.
///
/// Canonical code: `ST2067-202:2023:6/ISXDSequenceNoResources`
#[test]
fn isxd_sequence_no_resources() {
    let cpl = read_cpl("ISXD/CPL_ISXD_TEST_EmptyIsxdTrack.xml");
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert!(
        errors(&issues)
            .iter()
            .any(|i| i.code.contains("6/ISXDSequenceNoResources")),
        "expected ISXDSequenceNoResources; got: {:#?}",
        errors(&issues)
    );
}

/// ST 2067-202 §6: ISXDSequence Resource.SourceEncoding shall reference an
/// ISXDDataEssenceDescriptor (here it references a WAVEPCMDescriptor).
///
/// Canonical code: `ST2067-202:2023:6/ISXDSequenceSourceEncodingInvalid`
#[test]
fn isxd_sequence_wrong_source_encoding() {
    let cpl = read_cpl("ISXD/CPL_ISXD_TEST_NonIsxdResource.xml");
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert!(
        errors(&issues)
            .iter()
            .any(|i| i.code.contains("6/ISXDSequenceSourceEncodingInvalid")),
        "expected ISXDSequenceSourceEncodingInvalid; got: {:#?}",
        errors(&issues)
    );
}

/// ST 2067-202 §9.3: DataEssenceCoding shall be the UTF-8 Text Data Essence
/// Coding UL (Table 6). The fixture carries the ISXD *container* UL instead
/// (AUDIT-21 gap fix).
///
/// Canonical code: `ST2067-202:2023:9.3/DataEssenceCodingInvalid`
#[test]
fn isxd_wrong_data_essence_coding() {
    let cpl = read_cpl("ISXD/CPL_ISXD_TEST_WrongDataEssenceCoding.xml");
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert!(
        errors(&issues)
            .iter()
            .any(|i| i.code.contains("9.3/DataEssenceCodingInvalid")),
        "expected DataEssenceCodingInvalid (§9.3 Table 6); got: {:#?}",
        errors(&issues)
    );
}

/// ST 2067-202 §6: "A Composition ... that references an ISXD Track File,
/// shall contain one or more ISXD Virtual Tracks." The fixture references
/// the ISXDDataEssenceDescriptor from a MainAudioSequence and carries no
/// ISXDSequence (AUDIT-21 gap fix).
///
/// Canonical code: `ST2067-202:2023:6/ISXDVirtualTrackMissing`
#[test]
fn isxd_referenced_without_isxd_virtual_track() {
    let cpl = read_cpl("ISXD/CPL_ISXD_TEST_NoIsxdTrack.xml");
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert!(
        errors(&issues)
            .iter()
            .any(|i| i.code.contains("6/ISXDVirtualTrackMissing")),
        "expected ISXDVirtualTrackMissing (§6); got: {:#?}",
        errors(&issues)
    );
}

/// ST 2067-202 §6: "The Edit Rate of an ISXD Virtual Track shall be equal
/// to the Edit Rate of the Main Image Virtual Track." The resource declares
/// EditRate 48/1 against a 24/1 Main Image track (AUDIT-21 gap fix — this
/// fixture previously only errored via the invented AUDIT-19 rule).
///
/// Canonical code: `ST2067-202:2023:6/EditRateMismatch`
#[test]
fn isxd_edit_rate_mismatch_produces_error() {
    let cpl = read_cpl("ISXD/CPL_ISXD_TEST_EditRateMismatch.xml");
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert!(
        errors(&issues)
            .iter()
            .any(|i| i.code.contains("6/EditRateMismatch")),
        "expected ISXD §6 EditRateMismatch; got: {:#?}",
        errors(&issues)
    );
}

// ── §9.1: Essence Container UL ────────────────────────────────────────────────

/// The Frame Wrapped ISXD Container UL (§9.1 Table 3) as the descriptor of
/// `ISXD/CompleteIMP/CPL_ISXD_TEST_1.xml` carries it.
const ISXD_CONTAINER: &str =
    "<r1:ContainerFormat>urn:smpte:ul:060e2b34.04010105.0e090607.01010103</r1:ContainerFormat>";

fn isxd_complete_imp_cpl(container_format: &str) -> imferno_core::cpl::CompositionPlaylist {
    let path = corpus_tests::corpus_dir().join("ISXD/CompleteIMP/CPL_ISXD_TEST_1.xml");
    let xml = std::fs::read_to_string(&path).expect("read CPL");
    assert_eq!(xml.matches(ISXD_CONTAINER).count(), 1);
    imferno_core::cpl::parse_cpl(&xml.replace(ISXD_CONTAINER, container_format))
        .expect("CPL parses")
}

fn container_codes(issues: &[imferno_core::ValidationIssue]) -> Vec<&str> {
    errors(issues)
        .into_iter()
        .filter(|i| i.code.starts_with("ST2067-202:2023:9.1/"))
        .map(|i| i.code.as_str())
        .collect()
}

/// ST 2067-202 §9.1: "The value for the Essence Container UL shall be as
/// defined in Table 3" (FrameWrappedISXDContainer), "on its own in the
/// Essence Descriptor". A WAV clip-wrapped container UL is not it.
#[test]
fn isxd_descriptor_with_another_essence_container_ul() {
    let cpl = isxd_complete_imp_cpl(
        "<r1:ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.02060200</r1:ContainerFormat>",
    );
    let issues = AppIsxdPlugin2023.validate_cpl(&cpl);
    assert_eq!(
        container_codes(&issues),
        ["ST2067-202:2023:9.1/EssenceContainerInvalid"],
        "{issues:#?}"
    );
}

/// The descriptor carries no Essence Container UL at all. ST 2067-202 §9.1
/// constrains only its value; its presence follows from ST 2067-2 §6.8
/// ("The entire File Descriptor structure ... shall be mapped to ... a
/// single EssenceDescriptor") with the File Descriptor's Essence Container
/// a Required item (ST 377-1 Annex F.2). `CPL_ISXD_TEST_1.xml` is
/// ST 2067-2:2020.
#[test]
fn isxd_descriptor_without_essence_container_ul() {
    let cpl = isxd_complete_imp_cpl("");
    let issues = imferno_core::validation::validate_cpl(&cpl);
    assert!(container_codes(&issues).is_empty(), "{issues:#?}");
    let missing: Vec<&str> = errors(&issues)
        .into_iter()
        .map(|i| i.code.as_str())
        .filter(|c| c.contains("ContainerFormatMissing"))
        .collect();
    assert_eq!(
        missing,
        ["ST2067-2:2020:6.8/EssenceDescriptorContainerFormatMissing"],
        "{issues:#?}"
    );
}

/// The Table 3 UL as delivered, and with another version byte (byte 8,
/// ignored per ST 377-1 §6.3 and photon#408), pass; so do the other
/// corpus CPLs.
#[test]
fn isxd_frame_wrapped_container_ul_passes() {
    for container in [
        ISXD_CONTAINER,
        "<r1:ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0e090607.01010103</r1:ContainerFormat>",
    ] {
        let issues = AppIsxdPlugin2023.validate_cpl(&isxd_complete_imp_cpl(container));
        assert!(container_codes(&issues).is_empty(), "{issues:#?}");
    }
    for rel in [
        "ISXD/CPL_ISXD_TEST_1.xml",
        "ISXD/CompleteIMP2/CPL_ISXD_TEST_1.xml",
    ] {
        let issues = AppIsxdPlugin2023.validate_cpl(&read_cpl(rel));
        assert!(container_codes(&issues).is_empty(), "{rel}: {issues:#?}");
    }
}
