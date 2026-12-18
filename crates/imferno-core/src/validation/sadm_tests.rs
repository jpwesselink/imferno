//! ST 2067-203 / ST 2067-204 CPL-level rules, on the Fraunhofer S-ADM test
//! material and on edits of its compliant CPL.

use crate::cpl::parse_cpl;
use crate::validation::validate_cpl;
use crate::{Severity, ValidationIssue};

const COMPLIANT: &str = include_str!(
    "../../../../test-data/SADM/ST2067-203_audio_track_file__compliant/CPL_3a8d80e8-80ab-4152-be80-3ba86c032ead.xml"
);
const NO_PARAMETER_SET: &str = include_str!(
    "../../../../test-data/SADM/ST2067-203_CPL__non_compliant_no_virtual_track_parameterset/CPL_86bf532c-cdde-46aa-9038-8e5651d0b78d.xml"
);
const UNKNOWN_MODE: &str = include_str!(
    "../../../../test-data/SADM/ST2067-203_CPL__non_compliant_unkown_operational_mode/CPL_4c71a219-0a14-4faa-8526-985e48098a97.xml"
);
const WRONG_TRACK_ID: &str = include_str!(
    "../../../../test-data/SADM/ST2067-203_CPL__non_compliant_wrong_track_id/CPL_8c99c449-9100-4bcc-9c3e-ef8ea6796cde.xml"
);

const PARAMETER_SET: &str = r#"<imfsadm:MGASADMVirtualTrackParameterSet xmlns:imfsadm="http://www.smpte-ra.org/ns/2067-203/2022">
      <imfsadm:Id>urn:uuid:347920ac-14e3-4f53-9747-3e4443080724</imfsadm:Id>
      <imfsadm:TrackId>urn:uuid:8a186ab1-74bf-417a-ba8a-ebee2e8ac191</imfsadm:TrackId>
      <imfsadm:MGASADMOperationalMode>http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-A</imfsadm:MGASADMOperationalMode>
    </imfsadm:MGASADMVirtualTrackParameterSet>"#;

const RESOURCE_ID: &str = "urn:uuid:f0b72e45-7c98-4f8f-8989-16950877f781";
const TRACK_ID: &str = "urn:uuid:8a186ab1-74bf-417a-ba8a-ebee2e8ac191";

fn validate(xml: &str) -> Vec<ValidationIssue> {
    let cpl = parse_cpl(xml).expect("CPL parses");
    validate_cpl(&cpl)
}

/// The compliant CPL with its parameter set replaced by `sets`.
fn with_sets(sets: &str) -> String {
    assert!(COMPLIANT.contains(PARAMETER_SET));
    COMPLIANT.replace(PARAMETER_SET, sets)
}

/// The compliant CPL with one edit.
fn edit(from: &str, to: &str) -> String {
    assert!(COMPLIANT.contains(from), "{from}");
    COMPLIANT.replacen(from, to, 1)
}

/// A parameter set of the compliant CPL with other content.
fn set(id: &str, track: &str, mode: &str, rest: &str) -> String {
    format!(
        r#"<imfsadm:MGASADMVirtualTrackParameterSet xmlns:imfsadm="http://www.smpte-ra.org/ns/2067-203/2022">
      <imfsadm:Id>{id}</imfsadm:Id><imfsadm:TrackId>{track}</imfsadm:TrackId>
      <imfsadm:MGASADMOperationalMode>{mode}</imfsadm:MGASADMOperationalMode>{rest}
    </imfsadm:MGASADMVirtualTrackParameterSet>"#
    )
}

const MODE_A: &str = "http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-A";

fn selector(resource: &str, links: &[&str]) -> String {
    let links: String = links
        .iter()
        .map(|l| {
            format!("<imfsadm:MGASoundfieldGroupLinkID>{l}</imfsadm:MGASoundfieldGroupLinkID>")
        })
        .collect();
    format!(
        "<imfsadm:MGASADMSoundfieldGroupSelector><imfsadm:ResourceId>{resource}</imfsadm:ResourceId>{links}</imfsadm:MGASADMSoundfieldGroupSelector>"
    )
}

/// Findings of ST 2067-203 / -204 (any edition).
fn plugin(issues: &[ValidationIssue]) -> Vec<&ValidationIssue> {
    issues
        .iter()
        .filter(|i| i.code.starts_with("ST2067-203:") || i.code.starts_with("ST2067-204:"))
        .collect()
}

fn codes(issues: &[ValidationIssue]) -> Vec<String> {
    let mut c: Vec<String> = plugin(issues).iter().map(|i| i.code.clone()).collect();
    c.sort();
    c
}

fn notice(issues: &[ValidationIssue]) -> Vec<&ValidationIssue> {
    issues
        .iter()
        .filter(|i| i.code == "IMFERNO:Cpl/ExtensionSequenceNotValidated")
        .collect()
}

const L1: &str = "urn:uuid:46034060-e93c-4b9a-8a32-82af42e6ccd3";
const L2: &str = "urn:uuid:0357a60a-58ad-4df3-afb7-5ce45497073c";

// ── Fraunhofer test material ─────────────────────────────────────────────────

#[test]
fn compliant_cpl_has_no_plugin_findings() {
    let issues = validate(COMPLIANT);
    assert!(plugin(&issues).is_empty(), "{issues:#?}");
}

#[test]
fn no_virtual_track_parameter_set_is_reported() {
    let issues = validate(NO_PARAMETER_SET);
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetMissing"],
        "{issues:#?}"
    );
    assert_eq!(plugin(&issues)[0].severity, Severity::Error);
}

#[test]
fn unknown_operational_mode_is_reported() {
    let issues = validate(UNKNOWN_MODE);
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.4.4/OperationalModeUnknown"],
        "{issues:#?}"
    );
    assert!(plugin(&issues)[0]
        .full_text()
        .contains("#Operational-Mode-XYZ"));
}

#[test]
fn wrong_track_id_is_reported() {
    let issues = validate(WRONG_TRACK_ID);
    assert_eq!(
        codes(&issues),
        [
            "ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetMissing",
            "ST2067-203:2023:6.3.4.3/VirtualTrackParameterSetOrphaned",
        ],
        "{issues:#?}"
    );
}

// ── The not-validated notice says what is still not validated ────────────────

#[test]
fn notice_is_narrowed_to_what_is_not_validated() {
    let issues = validate(COMPLIANT);
    let found = notice(&issues);
    assert_eq!(found.len(), 1, "{issues:#?}");
    let m = &found[0].full_text();
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!(
        found[0].message,
        "Only partly checked: the S-ADM audio (ST 2067-203) in this CPL; its track files and \
         audio metadata are not checked yet."
    );
    for s in [
        "MGASADMSignalSequence (namespace",
        "CPL-level constraints of ST 2067-203:2023",
        "not checked yet",
        "MGA S-ADM Track Files",
        "S-ADM metadata",
        "not fully validated",
    ] {
        assert!(m.contains(s), "{s}: {m}");
    }
}

#[test]
fn notice_of_other_kinds_is_not_narrowed() {
    let xml = COMPLIANT.replace(
        "imfsadm:MGASADMSignalSequence",
        "imfsadm:OtherSignalSequence",
    );
    let issues = validate(&xml);
    let found = notice(&issues);
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(
        found[0]
            .message
            .contains("imferno cannot check this kind yet"),
        "{}",
        found[0].message
    );
}

// ── §6.3.4.1–§6.3.4.4 parameter sets ─────────────────────────────────────────

#[test]
fn two_parameter_sets_for_one_virtual_track_are_reported() {
    let other = set(
        "urn:uuid:00000000-0000-4000-8000-000000000001",
        TRACK_ID,
        MODE_A,
        "",
    );
    let issues = validate(&with_sets(&format!("{PARAMETER_SET}{other}")));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetDuplicate"],
        "{issues:#?}"
    );
}

#[test]
fn duplicate_parameter_set_id_is_reported() {
    let other = set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        MODE_A,
        "",
    );
    let issues = validate(&with_sets(&format!("{PARAMETER_SET}{other}")));
    assert_eq!(
        codes(&issues),
        [
            "ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetDuplicate",
            "ST2067-203:2023:6.3.4.2/VirtualTrackParameterSetIdDuplicate",
        ],
        "{issues:#?}"
    );
}

#[test]
fn parameter_set_without_track_id_is_invalid() {
    let bad = PARAMETER_SET.replace(
        "<imfsadm:TrackId>urn:uuid:8a186ab1-74bf-417a-ba8a-ebee2e8ac191</imfsadm:TrackId>",
        "",
    );
    let issues = validate(&with_sets(&bad));
    assert_eq!(
        codes(&issues),
        [
            "ST2067-203:2023:6.3.1/MGASADMVirtualTrackParameterSetElementMissing",
            "ST2067-203:2023:6.3.1/MGASADMVirtualTrackParameterSetUnexpectedElement",
            "ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetMissing",
        ],
        "{issues:#?}"
    );
}

#[test]
fn parameter_set_with_bare_uuid_is_invalid() {
    let bad = set("347920ac-14e3-4f53-9747-3e4443080724", TRACK_ID, MODE_A, "");
    let issues = validate(&with_sets(&bad));
    assert!(
        codes(&issues)
            .contains(&"ST2067-203:2023:6.3.1/MGASADMVirtualTrackParameterSetValueInvalid".into()),
        "{issues:#?}"
    );
}

#[test]
fn vendor_extension_in_a_parameter_set_is_skipped() {
    let ok = set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        MODE_A,
        r#"<v:Note xmlns:v="urn:example:v"><v:Id>x</v:Id></v:Note>"#,
    );
    let issues = validate(&with_sets(&ok));
    assert!(plugin(&issues).is_empty(), "{issues:#?}");
}

#[test]
fn parameter_set_of_another_namespace_is_not_one() {
    let foreign = PARAMETER_SET.replace(
        "xmlns:imfsadm=\"http://www.smpte-ra.org/ns/2067-203/2022\"",
        "xmlns:imfsadm=\"urn:example:not-2067-203\"",
    );
    let issues = validate(&with_sets(&foreign));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetMissing"],
        "{issues:#?}"
    );
}

#[test]
fn empty_operational_mode_is_unknown() {
    let issues = validate(&with_sets(&set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        "",
        "",
    )));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.4.4/OperationalModeUnknown"],
        "{issues:#?}"
    );
}

#[test]
fn operational_mode_defined_elsewhere_is_a_warning() {
    let issues = validate(&with_sets(&set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        "urn:example:operational-mode-b",
        "",
    )));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:7.1/OperationalModeNotRecognized"],
        "{issues:#?}"
    );
    assert_eq!(plugin(&issues)[0].severity, Severity::Warning);
}

#[test]
fn parameter_set_without_any_sequence_is_reported() {
    let xml = COMPLIANT.replace("imfsadm:MGASADMSignalSequence", "cc:MainAudioSequence");
    let issues = validate(&xml);
    assert!(
        codes(&issues).contains(&"ST2067-203:2023:6.3.4.3/VirtualTrackParameterSetOrphaned".into()),
        "{issues:#?}"
    );
}

// ── §6.3.4.5 / §6.3.5 soundfield group selectors ─────────────────────────────

#[test]
fn valid_selector_passes() {
    let issues = validate(&with_sets(&set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        MODE_A,
        &selector(RESOURCE_ID, &[L1, L2]),
    )));
    assert!(plugin(&issues).is_empty(), "{issues:#?}");
}

#[test]
fn selector_for_an_unknown_resource_is_reported() {
    let issues = validate(&with_sets(&set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        MODE_A,
        &selector("urn:uuid:00000000-0000-4000-8000-0000000000ff", &[L1]),
    )));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.5.2/SoundfieldGroupSelectorResourceIdOrphaned"],
        "{issues:#?}"
    );
}

#[test]
fn two_selectors_for_one_resource_are_reported() {
    let rest = format!(
        "{}{}",
        selector(RESOURCE_ID, &[L1]),
        selector(RESOURCE_ID, &[L2])
    );
    let issues = validate(&with_sets(&set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        MODE_A,
        &rest,
    )));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.4.5/SoundfieldGroupSelectorDuplicate"],
        "{issues:#?}"
    );
}

#[test]
fn link_id_listed_twice_is_reported() {
    let issues = validate(&with_sets(&set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        MODE_A,
        &selector(RESOURCE_ID, &[L1, L1]),
    )));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.4.5/SoundfieldGroupLinkIdDuplicate"],
        "{issues:#?}"
    );
}

#[test]
fn selector_without_link_id_is_invalid() {
    let issues = validate(&with_sets(&set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        MODE_A,
        &selector(RESOURCE_ID, &[]),
    )));
    assert!(
        codes(&issues).contains(
            &"ST2067-203:2023:6.3.1/MGASADMSoundfieldGroupSelectorTypeElementMissing".into()
        ),
        "{issues:#?}"
    );
}

// ── §6.3.2 / §6.3.3 Edit Rate ────────────────────────────────────────────────

const SADM_EDIT_RATE: &str =
    "<EditRate>50 1</EditRate>\n              <IntrinsicDuration>10</IntrinsicDuration>";

#[test]
fn edit_rate_not_a_multiple_of_the_main_image_is_reported() {
    let issues = validate(&edit(
        SADM_EDIT_RATE,
        "<EditRate>48 1</EditRate>\n              <IntrinsicDuration>10</IntrinsicDuration>",
    ));
    assert!(
        codes(&issues).contains(&"ST2067-203:2023:6.3.2/EditRateNotMultipleOfMainImage".into()),
        "{issues:#?}"
    );
}

#[test]
fn edit_rate_twice_the_main_image_passes() {
    let issues = validate(&edit(
        SADM_EDIT_RATE,
        "<EditRate>100 1</EditRate>\n              <IntrinsicDuration>10</IntrinsicDuration>",
    ));
    assert!(
        !codes(&issues).contains(&"ST2067-203:2023:6.3.2/EditRateNotMultipleOfMainImage".into()),
        "{issues:#?}"
    );
}

#[test]
fn edit_rate_changing_within_the_virtual_track_is_reported() {
    let second = "</Resource>\n            <Resource xsi:type=\"TrackFileResourceType\">\
        <Id>urn:uuid:00000000-0000-4000-8000-000000000002</Id><EditRate>100 1</EditRate>\
        <IntrinsicDuration>20</IntrinsicDuration><SourceDuration>20</SourceDuration>\
        <SourceEncoding>urn:uuid:27487f12-11ac-48a6-b415-8a4322456bc6</SourceEncoding>\
        <TrackFileId>urn:uuid:7f8c0ad3-1b06-4f6b-be23-cc7ae3fca304</TrackFileId>\
        </Resource>\n          </ResourceList>\n        </imfsadm:MGASADMSignalSequence>";
    let issues = validate(&edit(
        "</Resource>\n          </ResourceList>\n        </imfsadm:MGASADMSignalSequence>",
        second,
    ));
    assert!(
        codes(&issues).contains(&"ST2067-203:2023:6.3.3/EditRateNotHomogeneous".into()),
        "{issues:#?}"
    );
}

// ── ST 2067-204:2026-05 ──────────────────────────────────────────────────────

/// The compliant CPL turned into an ADM one (ST 2067-204 names).
fn as_adm(xml: &str) -> String {
    xml.replace("imfsadm:MGASADMSignalSequence", "imfadm:ADMAudioSequence")
        .replace(
            "xmlns:imfsadm=\"http://www.smpte-ra.org/ns/2067-203/2022\">",
            "xmlns:imfsadm=\"http://www.smpte-ra.org/ns/2067-204/2022\">",
        )
        .replace(
            "MGASADMVirtualTrackParameterSet",
            "ADMAudioVirtualTrackParameterSet",
        )
        .replace("MGASADMOperationalMode", "ADMOperationalMode")
        .replace(
            "http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-A",
            "http://www.smpte-ra.org/ns/2067-204/2022#Operational-Mode-A",
        )
}

#[test]
fn adm_compliant_cpl_has_no_plugin_findings_and_a_narrowed_notice() {
    let issues = validate(&as_adm(COMPLIANT));
    assert!(plugin(&issues).is_empty(), "{issues:#?}");
    let found = notice(&issues);
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(
        found[0]
            .full_text()
            .contains("CPL-level constraints of ST 2067-204:2026-05"),
        "{}",
        found[0].full_text()
    );
}

#[test]
fn adm_rules_carry_the_2026_05_edition() {
    let issues = validate(&as_adm(NO_PARAMETER_SET));
    assert_eq!(
        codes(&issues),
        ["ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetMissing"],
        "{issues:#?}"
    );
}

/// ST 2067-204 has no integer-multiple rule (its §6.3.2 NOTE).
#[test]
fn adm_edit_rate_need_not_be_a_multiple_of_the_main_image() {
    let issues = validate(&as_adm(&edit(
        SADM_EDIT_RATE,
        "<EditRate>48 1</EditRate>\n              <IntrinsicDuration>10</IntrinsicDuration>",
    )));
    assert!(plugin(&issues).is_empty(), "{issues:#?}");
}

#[test]
fn adm_parameter_set_does_not_satisfy_sadm() {
    // An ADM parameter set does not describe an MGA S-ADM Virtual Track.
    let xml = edit(
        "xmlns:imfsadm=\"http://www.smpte-ra.org/ns/2067-203/2022\">",
        "xmlns:imfsadm=\"http://www.smpte-ra.org/ns/2067-204/2022\">",
    );
    let issues = validate(&xml);
    assert!(
        codes(&issues).contains(&"ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetMissing".into()),
        "{issues:#?}"
    );
}

// ── §6.3.2 Resources of type TrackFileResourceType ───────────────────────────

/// The S-ADM Resource of the compliant CPL, declared as `ty` instead of
/// TrackFileResourceType.
fn sadm_resource_as(xml: &str, ty: &str) -> String {
    let at = xml
        .find("MGASADMSignalSequence")
        .expect("an S-ADM sequence");
    let (head, tail) = xml.split_at(at);
    format!(
        "{head}{}",
        tail.replacen(
            "xsi:type=\"TrackFileResourceType\"",
            &format!("xsi:type=\"{ty}\""),
            1
        )
    )
}

#[test]
fn resource_of_another_type_is_reported() {
    let issues = validate(&sadm_resource_as(COMPLIANT, "MarkerResourceType"));
    assert!(
        codes(&issues).contains(&"ST2067-203:2023:6.3.2/SequenceResourceNotTrackFile".into()),
        "{issues:#?}"
    );
}

#[test]
fn adm_resource_of_another_type_is_reported() {
    let issues = validate(&as_adm(&sadm_resource_as(COMPLIANT, "MarkerResourceType")));
    assert!(
        codes(&issues).contains(&"ST2067-204:2026-05:6.3.2/SequenceResourceNotTrackFile".into()),
        "{issues:#?}"
    );
}

/// A Resource declared TrackFileResourceType without its TrackFileId breaks
/// the CPL schema; §6.3.2 is not reported for it as well.
#[test]
fn resource_without_track_file_id_is_a_schema_error() {
    let issues = validate(&edit(
        "<TrackFileId>urn:uuid:7f8c0ad3-1b06-4f6b-be23-cc7ae3fca304</TrackFileId>",
        "",
    ));
    let all: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    assert!(
        all.contains(&"ST2067-3:2020:5.1/TrackFileResourceTypeElementMissing")
            || all.contains(&"ST2067-3:2016:5.1/TrackFileResourceTypeElementMissing"),
        "{all:#?}"
    );
    assert!(
        !all.contains(&"ST2067-203:2023:6.3.2/SequenceResourceNotTrackFile"),
        "{all:#?}"
    );
}

// ── Review follow-up ─────────────────────────────────────────────────────────

#[test]
fn bad_id_with_a_good_track_id_is_only_invalid() {
    // The set names its Virtual Track; one cause, one report (no Missing).
    let bad = set("347920ac-14e3-4f53-9747-3e4443080724", TRACK_ID, MODE_A, "");
    let issues = validate(&with_sets(&bad));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.1/MGASADMVirtualTrackParameterSetValueInvalid"],
        "{issues:#?}"
    );
}

#[test]
fn bad_link_id_with_a_good_track_id_is_only_invalid() {
    let bad = set(
        "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724",
        TRACK_ID,
        MODE_A,
        &selector(RESOURCE_ID, &["not-a-uuid"]),
    );
    let issues = validate(&with_sets(&bad));
    assert_eq!(
        codes(&issues),
        ["ST2067-203:2023:6.3.1/MGASADMSoundfieldGroupSelectorTypeValueInvalid"],
        "{issues:#?}"
    );
}

#[test]
fn invalid_second_set_for_a_virtual_track_is_a_duplicate() {
    let other = set("not-a-uuid", TRACK_ID, MODE_A, "");
    let issues = validate(&with_sets(&format!("{PARAMETER_SET}{other}")));
    assert_eq!(
        codes(&issues),
        [
            "ST2067-203:2023:6.3.1/MGASADMVirtualTrackParameterSetValueInvalid",
            "ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetDuplicate",
        ],
        "{issues:#?}"
    );
}

#[test]
fn equal_edit_rates_written_differently_are_homogeneous() {
    let second = "</Resource>\n            <Resource xsi:type=\"TrackFileResourceType\">\
        <Id>urn:uuid:00000000-0000-4000-8000-000000000002</Id><EditRate>100 2</EditRate>\
        <IntrinsicDuration>20</IntrinsicDuration><SourceDuration>20</SourceDuration>\
        <SourceEncoding>urn:uuid:27487f12-11ac-48a6-b415-8a4322456bc6</SourceEncoding>\
        <TrackFileId>urn:uuid:7f8c0ad3-1b06-4f6b-be23-cc7ae3fca304</TrackFileId>\
        </Resource>\n          </ResourceList>\n        </imfsadm:MGASADMSignalSequence>";
    let issues = validate(&edit(
        "</Resource>\n          </ResourceList>\n        </imfsadm:MGASADMSignalSequence>",
        second,
    ));
    assert!(plugin(&issues).is_empty(), "{issues:#?}");
}

#[test]
fn degenerate_edit_rate_is_not_a_multiple_finding() {
    // A zero Edit Rate, of the Virtual Track or of the Main Image, is no
    // evidence about §6.3.2.
    let sadm_zero = edit(
        SADM_EDIT_RATE,
        "<EditRate>0 1</EditRate>\n              <IntrinsicDuration>10</IntrinsicDuration>",
    );
    let image_zero = edit(
        "<IntrinsicDuration>500</IntrinsicDuration>",
        "<EditRate>0 1</EditRate><IntrinsicDuration>500</IntrinsicDuration>",
    );
    for xml in [sadm_zero, image_zero] {
        // The plug-in rules alone: the Core Constraints' Segment duration
        // check divides by a zero Main Image rate (a separate defect).
        let cpl = parse_cpl(&xml).expect("CPL parses");
        let mut issues = Vec::new();
        super::validate(
            &cpl,
            &super::SADM,
            crate::catalogue::st2067_203::St2067_203Edition::V2023,
            &mut issues,
        );
        assert!(
            !codes(&issues)
                .contains(&"ST2067-203:2023:6.3.2/EditRateNotMultipleOfMainImage".into()),
            "{issues:#?}"
        );
    }
}

#[test]
fn notice_says_parameter_sets_were_not_checked_when_unreadable() {
    let mut cpl = parse_cpl(COMPLIANT).expect("CPL parses");
    // The source text cannot be read to its end.
    cpl.source_xml = Some(COMPLIANT.replace("</CompositionPlaylist>", "</Broken>"));
    let issues = validate_cpl(&cpl);
    let found = notice(&issues);
    assert_eq!(found.len(), 1, "{issues:#?}");
    let m = &found[0].full_text();
    assert!(
        !m.contains("Virtual Track Parameter Sets, Operational Mode"),
        "claims parameter sets were checked: {m}"
    );
    assert!(
        m.contains("Virtual Track Parameter Sets could not be read"),
        "{m}"
    );
}

#[test]
fn notice_says_track_ids_were_not_checked_with_an_unreadable_sequence() {
    let mut cpl = parse_cpl(COMPLIANT).expect("CPL parses");
    let sl = &mut cpl.segment_list.segments[0].sequence_list;
    sl.unreadable_extension_sequences
        .push(crate::cpl::UnreadableExtensionSequence {
            name: "MGASADMSignalSequence".to_string(),
            namespace: Some(super::URI_2067_203_2022.to_string()),
            reason: "IntrinsicDuration beyond u64".to_string(),
            not_sequence_type: None,
            source_encodings: Vec::new(),
            track_file_ids: Vec::new(),
            unrecovered_references: 0,
            span: 0..0,
        });
    let issues = validate_cpl(&cpl);
    let m = &notice(&issues)[0].full_text();
    assert!(
        m.contains(
            "could not be read, so its Resources and Edit Rate were not checked, nor whether each \
         Virtual Track Parameter Set's TrackId"
        ),
        "{m}"
    );
}

/// The CPL-level rules ST 2067-204 shares with ST 2067-203, on the same
/// edits of the compliant CPL turned into an ADM one: each is reported
/// under its ST 2067-204 rule, and none on the compliant CPL.
#[test]
fn adm_parameter_set_and_selector_rules_are_reported() {
    let id = "urn:uuid:347920ac-14e3-4f53-9747-3e4443080724";
    let other = "urn:uuid:00000000-0000-4000-8000-000000000001";
    let resource = "urn:uuid:00000000-0000-4000-8000-0000000000ff";
    let two_rates = edit(
        "</Resource>\n          </ResourceList>\n        </imfsadm:MGASADMSignalSequence>",
        "</Resource>\n            <Resource xsi:type=\"TrackFileResourceType\">\
         <Id>urn:uuid:00000000-0000-4000-8000-000000000002</Id><EditRate>100 1</EditRate>\
         <IntrinsicDuration>20</IntrinsicDuration><SourceDuration>20</SourceDuration>\
         <SourceEncoding>urn:uuid:27487f12-11ac-48a6-b415-8a4322456bc6</SourceEncoding>\
         <TrackFileId>urn:uuid:7f8c0ad3-1b06-4f6b-be23-cc7ae3fca304</TrackFileId>\
         </Resource>\n          </ResourceList>\n        </imfsadm:MGASADMSignalSequence>",
    );
    let two_selectors = format!(
        "{}{}",
        selector(RESOURCE_ID, &[L1]),
        selector(RESOURCE_ID, &[L2])
    );
    let cases: Vec<(&str, String)> = vec![
        (
            "ST2067-204/VirtualTrackParameterSetDuplicate",
            with_sets(&format!(
                "{PARAMETER_SET}{}",
                set(other, TRACK_ID, MODE_A, "")
            )),
        ),
        (
            "ST2067-204/VirtualTrackParameterSetIdDuplicate",
            with_sets(&format!("{PARAMETER_SET}{}", set(id, TRACK_ID, MODE_A, ""))),
        ),
        (
            "ST2067-204/ADMAudioVirtualTrackParameterSetValueInvalid",
            with_sets(&set(&id[9..], TRACK_ID, MODE_A, "")),
        ),
        (
            "ST2067-204/VirtualTrackParameterSetOrphaned",
            WRONG_TRACK_ID.to_string(),
        ),
        (
            "ST2067-204/OperationalModeUnknown",
            with_sets(&set(id, TRACK_ID, "", "")),
        ),
        (
            "ST2067-204/OperationalModeNotRecognized",
            with_sets(&set(id, TRACK_ID, "urn:example:operational-mode-b", "")),
        ),
        (
            "ST2067-204/SoundfieldGroupSelectorResourceIdOrphaned",
            with_sets(&set(id, TRACK_ID, MODE_A, &selector(resource, &[L1]))),
        ),
        (
            "ST2067-204/SoundfieldGroupSelectorDuplicate",
            with_sets(&set(id, TRACK_ID, MODE_A, &two_selectors)),
        ),
        (
            "ST2067-204/SoundfieldGroupLinkIdDuplicate",
            with_sets(&set(
                id,
                TRACK_ID,
                MODE_A,
                &selector(RESOURCE_ID, &[L1, L1]),
            )),
        ),
        ("ST2067-204/EditRateNotHomogeneous", two_rates),
    ];
    let clean: Vec<String> = validate(&as_adm(COMPLIANT))
        .into_iter()
        .map(|i| i.rule.0)
        .collect();
    for (rule, xml) in cases {
        assert!(
            !clean.iter().any(|r| r == rule),
            "{rule} on the compliant CPL"
        );
        let xml = as_adm(&xml)
            .replace(
                "MGASADMSoundfieldGroupSelector",
                "ADMSoundfieldGroupSelector",
            )
            .replace("MGASoundfieldGroupLinkID", "ADMSoundfieldGroupLinkID");
        let issues = validate(&xml);
        assert!(
            issues.iter().any(|i| i.rule.0 == rule),
            "{rule}: {:?}",
            codes(&issues)
        );
    }
}

/// ST 2067-204:2026-05 §5.1: the EssenceDescriptors only ADM Audio
/// Sequences use are those of ADM Audio Track Files, which ST 2067-2:2020
/// §5.3.6 (MCA labels) does not apply to; one a Main Audio Sequence also
/// uses is not.
#[test]
fn descriptors_of_adm_audio_sequences_only() {
    let adm = COMPLIANT.replace("imfsadm:MGASADMSignalSequence", "imfadm:ADMAudioSequence");
    let ids = crate::validation::sadm::adm_only_descriptors(&parse_cpl(&adm).unwrap());
    assert_eq!(
        ids.into_iter().collect::<Vec<_>>(),
        ["27487f12-11ac-48a6-b415-8a4322456bc6"]
    );
    let both = adm.replacen(
        "urn:uuid:e4ad0a9e-346a-43ee-8b09-caa10a8404ba</SourceEncoding>",
        "urn:uuid:27487f12-11ac-48a6-b415-8a4322456bc6</SourceEncoding>",
        1,
    );
    let both = both.replace("cc:MainImageSequence", "cc:MainAudioSequence");
    assert!(crate::validation::sadm::adm_only_descriptors(&parse_cpl(&both).unwrap()).is_empty());
    assert!(
        crate::validation::sadm::adm_only_descriptors(&parse_cpl(COMPLIANT).unwrap()).is_empty()
    );
}
