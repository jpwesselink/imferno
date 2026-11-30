//! Coverage per Sequence kind: Extension Sequences the CPL model does not
//! name, ISXD and Marker sequences in the generic ST 2067-3 checks, the
//! sequence kind of a Virtual Track, Resource types within a Sequence, and
//! the conditional EssenceDescriptorList of ST 2067-2 §6.8.

use super::validate_cpl;
use crate::cpl::parse_cpl;
use crate::ValidationIssue;

const CPL_NS: &str = "http://www.smpte-ra.org/schemas/2067-3/2016";

fn u(n: u32) -> String {
    format!("urn:uuid:00000000-0000-0000-0000-{n:012}")
}

/// A ST 2067-3:2016 CPL at 24/1 with the given EssenceDescriptor Ids (none:
/// no EssenceDescriptorList) and one Segment per SequenceList body.
fn cpl_xml(eds: &[u32], segments: &[String]) -> String {
    let edl = if eds.is_empty() {
        String::new()
    } else {
        let list: String = eds
            .iter()
            .map(|n| {
                format!(
                    "<EssenceDescriptor><Id>{}</Id><r0:WAVEPCMDescriptor \
                     xmlns:r0=\"http://www.smpte-ra.org/reg/395/2014/13/1/aaf\"/>\
                     </EssenceDescriptor>",
                    u(*n)
                )
            })
            .collect();
        format!("<EssenceDescriptorList>{list}</EssenceDescriptorList>")
    };
    let segs: String = segments
        .iter()
        .enumerate()
        .map(|(i, body)| {
            format!(
                "<Segment><Id>{}</Id><SequenceList>{body}</SequenceList></Segment>",
                u(900 + i as u32)
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="{CPL_NS}" xmlns:cc="http://www.smpte-ra.org/schemas/2067-2/2016" xmlns:isxd="http://www.smpte-ra.org/ns/2067-202/2022" xmlns:x="urn:example:extension" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <Id>{}</Id>
  <IssueDate>2024-01-01T00:00:00Z</IssueDate>
  <ContentTitle>Coverage</ContentTitle>
  {edl}
  <EditRate>24 1</EditRate>
  <SegmentList>{segs}</SegmentList>
</CompositionPlaylist>"#,
        u(1)
    )
}

/// A Sequence element `tag` with one Resource per body.
fn seq(tag: &str, id: u32, track: u32, resources: &[String]) -> String {
    let list: String = resources.concat();
    format!(
        "<{tag}><Id>{}</Id><TrackId>{}</TrackId><ResourceList>{list}</ResourceList></{tag}>",
        u(id),
        u(track)
    )
}

/// A TrackFileResource of `dur` edit units at the Composition Edit Rate.
fn tf(id: u32, dur: u64, ed: u32, file: u32) -> String {
    format!(
        "<Resource xsi:type=\"TrackFileResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>{dur}</IntrinsicDuration>\
         <SourceEncoding>{}</SourceEncoding><TrackFileId>{}</TrackFileId></Resource>",
        u(id),
        u(ed),
        u(file)
    )
}

/// A MarkerResource of `dur` edit units at the Composition Edit Rate.
fn marker(id: u32, dur: u64) -> String {
    format!(
        "<Resource xsi:type=\"MarkerResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>{dur}</IntrinsicDuration>\
         <Marker><Label>FFOC</Label><Offset>0</Offset></Marker></Resource>",
        u(id)
    )
}

fn validate(xml: &str) -> Vec<ValidationIssue> {
    let cpl = parse_cpl(xml).expect("CPL parses");
    validate_cpl(&cpl)
}

/// The findings whose code ends in `/rule`.
fn with_rule<'a>(issues: &'a [ValidationIssue], rule: &str) -> Vec<&'a ValidationIssue> {
    let suffix = format!("/{rule}");
    issues
        .iter()
        .filter(|i| i.code.ends_with(&suffix))
        .collect()
}

fn image(dur: u64) -> String {
    seq("cc:MainImageSequence", 10, 100, &[tf(20, dur, 500, 600)])
}

// ── K2: Extension Sequences keep their references ───────────────────────────

/// ST 2067-203 test material: the MGASoundEssenceDescriptor is referenced
/// only from an `imfsadm:MGASADMSignalSequence` (ST 2067-3 §6.1.10.1, §6.9.3).
#[test]
fn sadm_signal_sequence_references_its_essence_descriptor() {
    let xml = include_str!(
        "../../../../test-data/SADM/ST2067-203_audio_track_file__compliant/CPL_3a8d80e8-80ab-4152-be80-3ba86c032ead.xml"
    );
    let issues = validate(xml);
    assert!(
        with_rule(&issues, "DanglingEssenceDescriptor").is_empty(),
        "{:#?}",
        with_rule(&issues, "DanglingEssenceDescriptor")
    );
}

/// A ST 2067-2 Sequence kind imferno does not model (CommentarySequence)
/// still references its EssenceDescriptor.
#[test]
fn unmodelled_sequence_kind_references_its_essence_descriptor() {
    let xml = cpl_xml(
        &[500, 501],
        &[format!(
            "{}{}",
            image(24),
            seq("cc:CommentarySequence", 11, 101, &[tf(21, 24, 501, 601)])
        )],
    );
    let issues = validate(&xml);
    assert!(
        with_rule(&issues, "DanglingEssenceDescriptor").is_empty(),
        "{issues:#?}"
    );
}

/// Control: a descriptor no Resource references is still dangling.
#[test]
fn unreferenced_essence_descriptor_is_still_dangling() {
    let xml = cpl_xml(
        &[500, 501, 502],
        &[format!(
            "{}{}",
            image(24),
            seq("x:VendorSequence", 11, 101, &[tf(21, 24, 501, 601)])
        )],
    );
    let issues = validate(&xml);
    let dangling = with_rule(&issues, "DanglingEssenceDescriptor");
    assert_eq!(dangling.len(), 1, "{issues:#?}");
    assert!(dangling[0].message.contains(&u(502)[9..]));
}

// ── H28: ISXD sequences in the generic Resource and Virtual Track checks ─────

fn isxd(id: u32, track: u32, resource: String) -> String {
    seq("isxd:ISXDSequence", id, track, &[resource])
}

#[test]
fn isxd_resource_duration_beyond_intrinsic_duration_is_reported() {
    let res = format!(
        "<Resource xsi:type=\"TrackFileResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>100</IntrinsicDuration><EntryPoint>50</EntryPoint>\
         <SourceDuration>80</SourceDuration>\
         <SourceEncoding>{}</SourceEncoding><TrackFileId>{}</TrackFileId></Resource>",
        u(21),
        u(501),
        u(601)
    );
    let xml = cpl_xml(
        &[500, 501],
        &[format!("{}{}", image(80), isxd(11, 101, res))],
    );
    let issues = validate(&xml);
    assert_eq!(
        with_rule(&issues, "ResourceDuration").len(),
        1,
        "{issues:#?}"
    );
}

#[test]
fn isxd_resource_id_duplicating_an_image_resource_id_is_reported() {
    let xml = cpl_xml(
        &[500, 501],
        &[format!(
            "{}{}",
            image(24),
            isxd(11, 101, tf(20, 24, 501, 601))
        )],
    );
    let issues = validate(&xml);
    assert_eq!(
        with_rule(&issues, "UniqueResourceId").len(),
        1,
        "{issues:#?}"
    );
}

#[test]
fn isxd_resource_without_track_file_id_is_reported() {
    let res = format!(
        "<Resource xsi:type=\"TrackFileResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>24</IntrinsicDuration><SourceEncoding>{}</SourceEncoding></Resource>",
        u(21),
        u(501)
    );
    let xml = cpl_xml(
        &[500, 501],
        &[format!("{}{}", image(24), isxd(11, 101, res))],
    );
    let issues = validate(&xml);
    assert_eq!(with_rule(&issues, "TrackFileId").len(), 1, "{issues:#?}");
}

#[test]
fn isxd_virtual_track_missing_from_a_segment_is_reported() {
    let xml = cpl_xml(
        &[500, 501],
        &[
            format!("{}{}", image(24), isxd(11, 101, tf(21, 24, 501, 601))),
            seq("cc:MainImageSequence", 12, 100, &[tf(22, 24, 500, 600)]),
        ],
    );
    let issues = validate(&xml);
    let found = with_rule(&issues, "VirtualTrackContinuity");
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(found[0].message.contains("ISXDSequence"), "{found:#?}");
}

// ── H29: MarkerSequence in continuity, segment duration and integer CEU ──────

#[test]
fn marker_virtual_track_missing_from_a_segment_is_reported() {
    let xml = cpl_xml(
        &[500],
        &[
            format!(
                "{}{}",
                seq("MarkerSequence", 11, 101, &[marker(21, 24)]),
                image(24)
            ),
            seq("cc:MainImageSequence", 12, 100, &[tf(22, 24, 500, 600)]),
        ],
    );
    let issues = validate(&xml);
    let found = with_rule(&issues, "VirtualTrackContinuity");
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(found[0].message.contains("MarkerSequence"), "{found:#?}");
}

#[test]
fn marker_sequence_shorter_than_the_segment_is_reported() {
    let xml = cpl_xml(
        &[500],
        &[format!(
            "{}{}",
            seq("MarkerSequence", 11, 101, &[marker(21, 100)]),
            image(240)
        )],
    );
    let issues = validate(&xml);
    assert_eq!(
        with_rule(&issues, "SegmentDuration").len(),
        1,
        "{issues:#?}"
    );
}

#[test]
fn marker_sequence_of_fractional_edit_units_is_reported() {
    // 10001 units at 1000/1 = 240.024 Composition Edit Units at 24/1.
    let res = format!(
        "<Resource xsi:type=\"MarkerResourceType\"><Id>{}</Id><EditRate>1000 1</EditRate>\
         <IntrinsicDuration>10001</IntrinsicDuration>\
         <Marker><Label>FFOC</Label><Offset>0</Offset></Marker></Resource>",
        u(21)
    );
    let xml = cpl_xml(
        &[500],
        &[format!(
            "{}{}",
            seq("MarkerSequence", 11, 101, &[res]),
            image(240)
        )],
    );
    let issues = validate(&xml);
    let found = with_rule(&issues, "SegmentDurationIntegerEditUnits");
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(found[0].message.contains("Marker"), "{found:#?}");
}

/// Control: a Marker Virtual Track in every Segment, as long as the Segment.
#[test]
fn marker_virtual_track_in_every_segment_passes() {
    let xml = cpl_xml(
        &[500],
        &[
            format!(
                "{}{}",
                seq("MarkerSequence", 11, 101, &[marker(21, 24)]),
                image(24)
            ),
            format!(
                "{}{}",
                seq("MarkerSequence", 13, 101, &[marker(23, 48)]),
                seq("cc:MainImageSequence", 12, 100, &[tf(22, 48, 500, 600)])
            ),
        ],
    );
    let issues = validate(&xml);
    for rule in [
        "VirtualTrackContinuity",
        "SegmentDuration",
        "SegmentDurationIntegerEditUnits",
    ] {
        assert!(with_rule(&issues, rule).is_empty(), "{rule}: {issues:#?}");
    }
}

// ── M8: one TrackId, one kind of Sequence ───────────────────────────────────

#[test]
fn track_id_used_by_different_sequence_kinds_is_reported() {
    let xml = cpl_xml(
        &[500, 501],
        &[
            format!(
                "{}{}",
                image(24),
                seq("cc:SubtitlesSequence", 11, 101, &[tf(21, 24, 501, 601)])
            ),
            format!(
                "{}{}",
                seq("cc:MainImageSequence", 12, 100, &[tf(22, 24, 500, 600)]),
                seq("cc:MainAudioSequence", 13, 101, &[tf(23, 24, 501, 601)])
            ),
        ],
    );
    let issues = validate(&xml);
    let found = with_rule(&issues, "VirtualTrackSequenceKind");
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(
        found[0].message.contains("SubtitlesSequence")
            && found[0].message.contains("MainAudioSequence"),
        "{found:#?}"
    );
}

// ── M11: Resource types within a Sequence ───────────────────────────────────

#[test]
fn sequence_mixing_resource_types_is_reported() {
    let other = format!(
        "<Resource xsi:type=\"x:OtherResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>24</IntrinsicDuration>\
         <SourceEncoding>{}</SourceEncoding><TrackFileId>{}</TrackFileId></Resource>",
        u(22),
        u(500),
        u(600)
    );
    let xml = cpl_xml(
        &[500],
        &[seq(
            "cc:MainImageSequence",
            10,
            100,
            &[tf(20, 24, 500, 600), other],
        )],
    );
    let issues = validate(&xml);
    assert_eq!(
        with_rule(&issues, "ResourceTypeMixed").len(),
        1,
        "{issues:#?}"
    );
}

/// Many distinct types: one finding, the list capped at ten names.
#[test]
fn mixed_resource_type_list_is_capped() {
    let resources: Vec<String> = (0..25u32)
        .map(|i| {
            format!(
                "<Resource xsi:type=\"x:Type{i}\"><Id>{}</Id>\
                 <IntrinsicDuration>1</IntrinsicDuration>\
                 <SourceEncoding>{}</SourceEncoding><TrackFileId>{}</TrackFileId></Resource>",
                u(1000 + i),
                u(500),
                u(600)
            )
        })
        .collect();
    let xml = cpl_xml(&[500], &[seq("cc:MainImageSequence", 10, 100, &resources)]);
    let issues = validate(&xml);
    let found = with_rule(&issues, "ResourceTypeMixed");
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(found[0].message.contains("}Type9 "), "{}", found[0].message);
    assert!(
        !found[0].message.contains("}Type10"),
        "{}",
        found[0].message
    );
    assert!(
        found[0].message.ends_with("and 15 more"),
        "{}",
        found[0].message
    );
}

#[test]
fn marker_sequence_holding_a_track_file_resource_is_reported() {
    let xml = cpl_xml(
        &[500],
        &[format!(
            "{}{}",
            seq("MarkerSequence", 11, 101, &[tf(21, 24, 500, 600)]),
            image(24)
        )],
    );
    let issues = validate(&xml);
    assert_eq!(
        with_rule(&issues, "MarkerSequenceResourceType").len(),
        1,
        "{issues:#?}"
    );
}

/// Controls: the same type spelled with and without a prefix, and a
/// MarkerResourceType from the CPL namespace under a prefix.
#[test]
fn resource_types_resolved_by_namespace_pass() {
    let prefixed = format!(
        "<Resource xmlns:c=\"{CPL_NS}\" xsi:type=\"c:TrackFileResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>24</IntrinsicDuration>\
         <SourceEncoding>{}</SourceEncoding><TrackFileId>{}</TrackFileId></Resource>",
        u(22),
        u(500),
        u(600)
    );
    let marker_prefixed = format!(
        "<Resource xmlns:c=\"{CPL_NS}\" xsi:type=\"c:MarkerResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>48</IntrinsicDuration>\
         <Marker><Label>FFOC</Label><Offset>0</Offset></Marker></Resource>",
        u(23)
    );
    let xml = cpl_xml(
        &[500],
        &[format!(
            "{}{}",
            seq("MarkerSequence", 11, 101, &[marker(21, 0), marker_prefixed]),
            seq(
                "cc:MainImageSequence",
                10,
                100,
                &[tf(20, 24, 500, 600), prefixed]
            )
        )],
    );
    let issues = validate(&xml);
    for rule in ["ResourceTypeMixed", "MarkerSequenceResourceType"] {
        assert!(with_rule(&issues, rule).is_empty(), "{rule}: {issues:#?}");
    }
}

// ── L8: the EssenceDescriptorList is required only with Track Files ──────────

#[test]
fn essence_descriptor_list_not_required_without_track_files() {
    let xml = cpl_xml(&[], &[seq("MarkerSequence", 11, 101, &[marker(21, 24)])]);
    let issues = validate(&xml);
    assert!(
        with_rule(&issues, "EssenceDescriptorList").is_empty(),
        "{issues:#?}"
    );
}

#[test]
fn essence_descriptor_list_required_with_track_files() {
    let res = format!(
        "<Resource xsi:type=\"TrackFileResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>24</IntrinsicDuration><TrackFileId>{}</TrackFileId></Resource>",
        u(21),
        u(601)
    );
    // A Track File referenced only from an Extension Sequence still counts.
    let xml = cpl_xml(&[], &[seq("x:VendorSequence", 11, 101, &[res])]);
    let issues = validate(&xml);
    assert_eq!(
        with_rule(&issues, "EssenceDescriptorList").len(),
        1,
        "{issues:#?}"
    );
}

// ── The model keeps Extension Sequences per Segment ─────────────────────────

/// Each Segment keeps its own Extension Sequences in document order, with
/// element name and namespace; a child without SequenceType content is
/// skipped (as before) and does not fail the parse.
#[test]
fn extension_sequences_are_kept_per_segment() {
    let xml = cpl_xml(
        &[500, 501],
        &[
            format!(
                "{}{}<x:Note>not a sequence</x:Note>{}",
                seq("x:FirstSequence", 11, 101, &[tf(21, 24, 501, 601)]),
                image(24),
                seq("cc:CommentarySequence", 12, 102, &[tf(22, 24, 501, 601)])
            ),
            seq("cc:MainImageSequence", 13, 100, &[tf(23, 24, 500, 600)]),
        ],
    );
    let cpl = parse_cpl(&xml).expect("CPL parses");
    let first = &cpl.segment_list.segments[0]
        .sequence_list
        .extension_sequences;
    let names: Vec<_> = first
        .iter()
        .map(|s| (s.name.as_str(), s.namespace.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            ("FirstSequence", Some("urn:example:extension")),
            (
                "CommentarySequence",
                Some("http://www.smpte-ra.org/schemas/2067-2/2016")
            ),
        ]
    );
    assert_eq!(
        first[1].resource_list.resources[0].id.to_string(),
        u(22)[9..]
    );
    let second = &cpl.segment_list.segments[1].sequence_list;
    assert!(second.extension_sequences.is_empty());
    assert_eq!(second.main_image_sequences.len(), 1);
}

// ── H8: content imferno does not validate is reported ───────────────────────

fn not_validated(issues: &[ValidationIssue]) -> Vec<&ValidationIssue> {
    issues
        .iter()
        .filter(|i| i.code == "IMFERNO:Cpl/ExtensionSequenceNotValidated")
        .collect()
}

/// The ST 2067-203 test material: one notice naming the S-ADM sequence, a
/// Warning (not an Error: nothing is known to be wrong).
#[test]
fn sadm_signal_sequence_is_reported_as_not_validated() {
    let xml = include_str!(
        "../../../../test-data/SADM/ST2067-203_audio_track_file__compliant/CPL_3a8d80e8-80ab-4152-be80-3ba86c032ead.xml"
    );
    let issues = validate(xml);
    let found = not_validated(&issues);
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert_eq!(found[0].severity, crate::Severity::Warning);
    for s in [
        "MGASADMSignalSequence",
        "http://www.smpte-ra.org/ns/2067-203/2022",
        "ST 2067-203",
        "not validated",
    ] {
        assert!(found[0].message.contains(s), "{s}: {}", found[0].message);
    }
}

/// One notice per Sequence kind and CPL, however many Segments carry it;
/// each kind is named.
#[test]
fn one_notice_per_extension_sequence_kind() {
    let xml = cpl_xml(
        &[500, 501],
        &[
            format!(
                "{}{}{}",
                image(24),
                seq("x:VendorSequence", 11, 101, &[tf(21, 24, 501, 601)]),
                seq("cc:CommentarySequence", 12, 102, &[tf(22, 24, 501, 601)])
            ),
            format!(
                "{}{}{}",
                seq("cc:MainImageSequence", 13, 100, &[tf(23, 24, 500, 600)]),
                seq("x:VendorSequence", 14, 101, &[tf(24, 24, 501, 601)]),
                seq("cc:CommentarySequence", 15, 102, &[tf(25, 24, 501, 601)])
            ),
        ],
    );
    let issues = validate(&xml);
    let found = not_validated(&issues);
    assert_eq!(found.len(), 2, "{issues:#?}");
    assert!(found.iter().any(|i| i.message.contains("VendorSequence")));
    assert!(found
        .iter()
        .any(|i| i.message.contains("CommentarySequence")));
}

/// Control: a CPL with only modelled Sequences gets no notice.
#[test]
fn modelled_sequences_get_no_not_validated_notice() {
    let xml = cpl_xml(
        &[500],
        &[format!(
            "{}{}",
            seq("MarkerSequence", 11, 101, &[marker(21, 24)]),
            image(24)
        )],
    );
    assert!(not_validated(&validate(&xml)).is_empty());
}

// ── An unknown element named like the model's field cannot break parsing ──────

/// A vendor element that happens to be called `ExtensionSequence` (the name
/// the model's field serialises under), malformed or repeated, must not make
/// a CPL fail to parse: unknown SequenceList children are ignored as before.
#[test]
fn vendor_element_named_extension_sequence_does_not_break_parsing() {
    for vendor in [
        "<x:ExtensionSequence>not a sequence</x:ExtensionSequence>".to_string(),
        "<x:ExtensionSequence><Foo>1</Foo></x:ExtensionSequence>".to_string(),
        format!(
            "<x:ExtensionSequence/>{}<x:ExtensionSequence>junk</x:ExtensionSequence>",
            seq("cc:MainAudioSequence", 12, 102, &[tf(22, 24, 500, 600)])
        ),
    ] {
        let xml = cpl_xml(&[500], &[format!("{}{vendor}", image(24))]);
        let cpl = parse_cpl(&xml).unwrap_or_else(|e| panic!("{vendor}: {e}"));
        let sl = &cpl.segment_list.segments[0].sequence_list;
        assert_eq!(sl.main_image_sequences.len(), 1, "{vendor}");
        assert!(sl.extension_sequences.is_empty(), "{vendor}");
    }
}

/// A well-formed one is an Extension Sequence like any other.
#[test]
fn vendor_sequence_named_extension_sequence_is_kept() {
    let xml = cpl_xml(
        &[500, 501],
        &[format!(
            "{}{}",
            image(24),
            seq("x:ExtensionSequence", 11, 101, &[tf(21, 24, 501, 601)])
        )],
    );
    let cpl = parse_cpl(&xml).expect("CPL parses");
    let ext = &cpl.segment_list.segments[0]
        .sequence_list
        .extension_sequences;
    assert_eq!(ext.len(), 1);
    assert_eq!(ext[0].name, "ExtensionSequence");
}

// ── Extension Sequences that cannot be read as SequenceType ────────────────────

const SADM_CPL: &str = include_str!(
    "../../../../test-data/SADM/ST2067-203_audio_track_file__compliant/CPL_3a8d80e8-80ab-4152-be80-3ba86c032ead.xml"
);
const SADM_ED: &str = "27487f12-11ac-48a6-b415-8a4322456bc6";
const SADM_TRACK_FILE: &str = "7f8c0ad3-1b06-4f6b-be23-cc7ae3fca304";

/// The S-ADM CPL with `from` replaced by `to` inside its MGASADMSignalSequence.
fn sadm_with(from: &str, to: &str) -> String {
    let start = SADM_CPL.find("<imfsadm:MGASADMSignalSequence").unwrap();
    let (head, tail) = SADM_CPL.split_at(start);
    assert!(tail.contains(from), "{from}");
    format!("{head}{}", tail.replacen(from, to, 1))
}

fn not_sequence_type(issues: &[ValidationIssue]) -> Vec<&ValidationIssue> {
    with_rule(issues, "ExtensionSequenceNotSequenceType")
}

/// An MGASADMSignalSequence whose Resource lacks IntrinsicDuration (required
/// by BaseResourceType, ST 2067-3 §6.10) is not of SequenceType (§6.9.3): an
/// Error naming it. It is not dropped: its references still count (no false
/// DanglingEssenceDescriptor) and it is reported as not validated.
#[test]
fn extension_sequence_without_intrinsic_duration_is_reported_not_dropped() {
    let xml = sadm_with("<IntrinsicDuration>10</IntrinsicDuration>", "");
    let cpl = parse_cpl(&xml).expect("CPL parses");
    let sl = &cpl.segment_list.segments[0].sequence_list;
    assert!(sl.extension_sequences.is_empty());
    assert_eq!(sl.unreadable_extension_sequences.len(), 1);
    let bad = &sl.unreadable_extension_sequences[0];
    assert_eq!(bad.name, "MGASADMSignalSequence");
    assert_eq!(
        bad.namespace.as_deref(),
        Some("http://www.smpte-ra.org/ns/2067-203/2022")
    );
    assert_eq!(bad.source_encodings[0].to_string(), SADM_ED);
    assert_eq!(bad.track_file_ids[0].to_string(), SADM_TRACK_FILE);

    let issues = validate_cpl(&cpl);
    let found = not_sequence_type(&issues);
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert_eq!(found[0].severity, crate::Severity::Error);
    assert!(found[0].message.contains("MGASADMSignalSequence"));
    // The field name is camelCase in the WASM build.
    assert!(
        found[0]
            .message
            .to_lowercase()
            .contains("intrinsicduration"),
        "{}",
        found[0].message
    );
    assert!(
        with_rule(&issues, "DanglingEssenceDescriptor").is_empty(),
        "{issues:#?}"
    );
    let notice = not_validated(&issues);
    assert_eq!(notice.len(), 1, "{issues:#?}");
    assert!(notice[0].message.contains("MGASADMSignalSequence"));
}

/// A malformed Resource Id: same, and the references are still recovered.
#[test]
fn extension_sequence_with_malformed_resource_id_is_reported_not_dropped() {
    let xml = sadm_with(
        "<Id>urn:uuid:f0b72e45-7c98-4f8f-8989-16950877f781</Id>",
        "<Id>not-a-uuid</Id>",
    );
    let issues = validate(&xml);
    assert_eq!(not_sequence_type(&issues).len(), 1, "{issues:#?}");
    assert!(with_rule(&issues, "DanglingEssenceDescriptor").is_empty());
    assert_eq!(not_validated(&issues).len(), 1);
}

/// A reference that cannot be recovered either (SourceEncoding is not a UUID)
/// leaves the descriptor unreferenced; the DanglingEssenceDescriptor message
/// says why, instead of reading as if nothing pointed at it.
#[test]
fn unrecoverable_reference_is_explained_in_the_dangling_message() {
    let xml = sadm_with(
        &format!("<SourceEncoding>urn:uuid:{SADM_ED}</SourceEncoding>"),
        "<SourceEncoding>urn:uuid:27487f12-broken</SourceEncoding>",
    );
    let issues = validate(&xml);
    assert_eq!(not_sequence_type(&issues).len(), 1, "{issues:#?}");
    let dangling = with_rule(&issues, "DanglingEssenceDescriptor");
    assert_eq!(dangling.len(), 1, "{issues:#?}");
    assert!(
        dangling[0].message.contains("could not be read"),
        "{}",
        dangling[0].message
    );
}

/// A SequenceList child with no SequenceType content at all is not a
/// Sequence (§6.9.3: each element in SequenceList shall be derived from
/// SequenceType): reported, not skipped.
#[test]
fn sequence_list_child_without_sequence_type_content_is_reported() {
    let xml = cpl_xml(
        &[500],
        &[format!("{}<x:Note>not a sequence</x:Note>", image(24))],
    );
    let issues = validate(&xml);
    let found = not_sequence_type(&issues);
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(found[0].message.contains("Note"));
    assert_eq!(not_validated(&issues).len(), 1);
}

/// When the source XML cannot be read to its end while the Extension
/// Sequences are collected (not well-formed: an end tag whose prefix differs
/// from its start tag), the gap is reported, the report is not fully validated,
/// and DanglingEssenceDescriptor is not raised from an incomplete scan.
#[test]
fn unreadable_sequence_list_is_reported_and_not_counted_as_dangling() {
    // Mismatched prefixes, same local name: the model (which strips prefixes)
    // still parses, the namespace-aware scan does not.
    let xml = SADM_CPL.replacen(
        "<imfsadm:MGASADMSignalSequence",
        "<imfadm:MGASADMSignalSequence",
        1,
    );
    let cpl = parse_cpl(&xml).expect("CPL parses");
    assert!(cpl.extension_sequence_scan_error.is_some());
    let issues = validate_cpl(&cpl);
    let found = with_rule(&issues, "SequenceListUnreadable");
    assert_eq!(found.len(), 1, "{issues:#?}");
    // A coverage notice: the XML error itself is XSD/ValidationAborted's.
    assert_eq!(found[0].severity, crate::Severity::Warning);
    assert!(
        with_rule(&issues, "DanglingEssenceDescriptor").is_empty(),
        "{issues:#?}"
    );
    let mut report = crate::ValidationReport::new(crate::diagnostics::ValidationProfile::SMPTE);
    for i in issues {
        report.add(i);
    }
    assert!(!report.is_fully_validated);
}
