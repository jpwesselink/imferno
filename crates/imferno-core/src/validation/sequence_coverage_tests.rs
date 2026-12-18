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

/// A ST 2067-2 Sequence kind imferno does not model (AncillaryDataSequence)
/// still references its EssenceDescriptor.
#[test]
fn unmodelled_sequence_kind_references_its_essence_descriptor() {
    let xml = cpl_xml(
        &[500, 501],
        &[format!(
            "{}{}",
            image(24),
            seq("cc:AncillaryDataSequence", 11, 101, &[tf(21, 24, 501, 601)])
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
    assert!(dangling[0].full_text().contains(&u(502)[9..]));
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
    assert!(found[0].full_text().contains("ISXDSequence"), "{found:#?}");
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
    assert!(
        found[0].full_text().contains("MarkerSequence"),
        "{found:#?}"
    );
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
    assert!(found[0].full_text().contains("Marker"), "{found:#?}");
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
        found[0].full_text().contains("SubtitlesSequence")
            && found[0].full_text().contains("MainAudioSequence"),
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
    assert!(
        found[0].full_text().contains("}Type9 "),
        "{}",
        found[0].message
    );
    assert!(
        !found[0].full_text().contains("}Type10"),
        "{}",
        found[0].message
    );
    assert!(
        found[0].full_text().ends_with("and 15 more"),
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
                seq("cc:AncillaryDataSequence", 12, 102, &[tf(22, 24, 501, 601)])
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
                "AncillaryDataSequence",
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
        "not checked",
    ] {
        assert!(
            found[0].full_text().contains(s),
            "{s}: {}",
            found[0].message
        );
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
                seq("cc:AncillaryDataSequence", 12, 102, &[tf(22, 24, 501, 601)])
            ),
            format!(
                "{}{}{}",
                seq("cc:MainImageSequence", 13, 100, &[tf(23, 24, 500, 600)]),
                seq("x:VendorSequence", 14, 101, &[tf(24, 24, 501, 601)]),
                seq("cc:AncillaryDataSequence", 15, 102, &[tf(25, 24, 501, 601)])
            ),
        ],
    );
    let issues = validate(&xml);
    let found = not_validated(&issues);
    assert_eq!(found.len(), 2, "{issues:#?}");
    assert!(found
        .iter()
        .any(|i| i.full_text().contains("VendorSequence")));
    assert!(found
        .iter()
        .any(|i| i.full_text().contains("AncillaryDataSequence")));
}

/// ST 2067-2 Table 14 (2013, 2016 and 2020): VisuallyImpairedText,
/// Commentary and Karaoke Sequences are modelled like Subtitles, so they
/// get no "not validated" notice and the ST 2067-3 Sequence checks apply
/// (here §7.2: a Commentary track shorter than the Segment).
#[test]
fn table_14_timed_text_sequences_are_modelled() {
    for (tag, field) in [
        ("cc:VisuallyImpairedTextSequence", 0),
        ("cc:CommentarySequence", 1),
        ("cc:KaraokeSequence", 2),
    ] {
        let xml = cpl_xml(
            &[500, 501],
            &[format!(
                "{}{}",
                image(24),
                seq(tag, 11, 101, &[tf(21, 24, 501, 601)])
            )],
        );
        let cpl = parse_cpl(&xml).expect("CPL parses");
        let sl = &cpl.segment_list.segments[0].sequence_list;
        let counts = [
            sl.visually_impaired_text_sequences.len(),
            sl.commentary_sequences.len(),
            sl.karaoke_sequences.len(),
        ];
        let mut want = [0, 0, 0];
        want[field] = 1;
        assert_eq!(counts, want, "{tag}");
        assert!(sl.extension_sequences.is_empty(), "{tag}");
        assert!(not_validated(&validate_cpl(&cpl)).is_empty(), "{tag}");
    }
    let short = cpl_xml(
        &[500, 501],
        &[format!(
            "{}{}",
            image(24),
            seq("cc:CommentarySequence", 11, 101, &[tf(21, 12, 501, 601)])
        )],
    );
    let issues = validate(&short);
    assert_eq!(
        with_rule(&issues, "SegmentDuration").len(),
        1,
        "{issues:#?}"
    );
}

/// A ForcedNarrativeSequence in the 2016 namespace is not Forced Narrative
/// (ST 2067-2 Table 14 has it from 2020 on): the notice says so. In the
/// 2020 namespace it is modelled and gets no notice.
#[test]
fn forced_narrative_outside_2020_is_reported_as_not_validated() {
    let in_2016 = cpl_xml(
        &[500, 501],
        &[format!(
            "{}{}",
            image(24),
            seq(
                "cc:ForcedNarrativeSequence",
                12,
                102,
                &[tf(22, 24, 501, 601)]
            )
        )],
    );
    let issues = validate(&in_2016);
    let found = not_validated(&issues);
    assert_eq!(found.len(), 1, "{issues:#?}");
    for s in [
        "ForcedNarrativeSequence",
        "ST 2067-2:2020",
        "http://www.smpte-ra.org/ns/2067-2/2020",
    ] {
        assert!(
            found[0].full_text().contains(s),
            "{s}: {}",
            found[0].full_text()
        );
    }

    let in_2020 =
        cpl_xml(
            &[500, 501],
            &[format!(
            "{}{}",
            image(24),
            seq("n:ForcedNarrativeSequence", 12, 102, &[tf(22, 24, 501, 601)]).replacen(
                "<n:ForcedNarrativeSequence>",
                "<n:ForcedNarrativeSequence xmlns:n=\"http://www.smpte-ra.org/ns/2067-2/2020\">",
                1
            )
        )],
        );
    assert!(not_validated(&validate(&in_2020)).is_empty());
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
/// by BaseResourceType, ST 2067-3 §6.10) breaks the CPL schema, which the
/// XSD pass checks it against (ST 2067-203 declares it `cpl:SequenceType`):
/// an Error at the Resource, and no second report of the same cause
/// (ExtensionSequenceNotSequenceType). It is not dropped: its references
/// still count (no false DanglingEssenceDescriptor) and it is reported as
/// not validated.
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
    assert!(not_sequence_type(&issues).is_empty(), "{issues:#?}");
    let found = with_rule(&issues, "TrackFileResourceTypeElementMissing");
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert_eq!(found[0].severity, crate::Severity::Error);
    // The field name is camelCase in the WASM build.
    assert!(
        found[0]
            .full_text()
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
    assert!(notice[0].full_text().contains("MGASADMSignalSequence"));
}

/// A malformed Resource Id: a schema error, and the references are still
/// recovered.
#[test]
fn extension_sequence_with_malformed_resource_id_is_reported_not_dropped() {
    let xml = sadm_with(
        "<Id>urn:uuid:f0b72e45-7c98-4f8f-8989-16950877f781</Id>",
        "<Id>not-a-uuid</Id>",
    );
    let issues = validate(&xml);
    assert!(not_sequence_type(&issues).is_empty(), "{issues:#?}");
    assert_eq!(
        with_rule(&issues, "TrackFileResourceTypeValueInvalid").len(),
        1,
        "{issues:#?}"
    );
    assert!(with_rule(&issues, "DanglingEssenceDescriptor").is_empty());
    assert_eq!(not_validated(&issues).len(), 1);
}

/// A reference that cannot be recovered either (SourceEncoding is not a UUID)
/// leaves the descriptor unreferenced; the DanglingEssenceDescriptor message
/// says why, instead of reading as if nothing pointed at it. SourceEncoding
/// is not SequenceType / BaseResourceType content (it belongs to
/// TrackFileResourceType), so this is no ExtensionSequenceNotSequenceType;
/// the malformed value is the XSD pass's to report.
#[test]
fn unrecoverable_reference_is_explained_in_the_dangling_message() {
    let xml = sadm_with(
        &format!("<SourceEncoding>urn:uuid:{SADM_ED}</SourceEncoding>"),
        "<SourceEncoding>urn:uuid:27487f12-broken</SourceEncoding>",
    );
    let issues = validate(&xml);
    assert!(not_sequence_type(&issues).is_empty(), "{issues:#?}");
    assert_eq!(not_validated(&issues).len(), 1, "{issues:#?}");
    let dangling = with_rule(&issues, "DanglingEssenceDescriptor");
    assert_eq!(dangling.len(), 1, "{issues:#?}");
    assert!(
        dangling[0].full_text().contains("could not be read"),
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
    assert!(found[0].full_text().contains("Note"));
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

// ── §6.9.3 SequenceType: only the required CPL-namespace content is judged ────
//
// "All Extension Sequences shall be derived, directly or indirectly, from
// SequenceType" is a rule on the document; whether it holds is decided on
// the content SequenceType and BaseResourceType require, in the CPL
// namespace, and nothing else. A type derived by extension may add elements
// in its own namespace, also with local names the CPL model uses.

/// A vendor Sequence of SequenceType whose Resource is of a type derived by
/// extension in the vendor namespace, with `extra` added to the Resource and
/// `seq_extra` added to the Sequence. References ED 501 and Track File 601.
fn derived_ext(seq_extra: &str, extra: &str) -> String {
    format!(
        "<x:VendorSequence><Id>{}</Id><TrackId>{}</TrackId>{seq_extra}<ResourceList>\
         <Resource xsi:type=\"x:FooResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>24</IntrinsicDuration>\
         <SourceEncoding>{}</SourceEncoding><TrackFileId>{}</TrackFileId>{extra}</Resource>\
         </ResourceList></x:VendorSequence>",
        u(11),
        u(101),
        u(21),
        u(501),
        u(601)
    )
}

/// Validates a CPL with the image sequence and `ext`, EDs 500 and 501.
fn validate_with_ext(ext: &str) -> Vec<ValidationIssue> {
    validate(&cpl_xml(&[500, 501], &[format!("{}{ext}", image(24))]))
}

#[test]
fn derived_resource_with_foreign_elements_is_sequence_type() {
    for extra in [
        "<x:Marker>vendor marker</x:Marker>",
        "<x:KeyId>label</x:KeyId>",
        "<x:Id>vendor id</x:Id>",
        "<x:TrackFileId>not a uuid</x:TrackFileId>",
        "<x:IntrinsicDuration>forever</x:IntrinsicDuration>",
        "<x:Marker>a</x:Marker><x:KeyId>b</x:KeyId><x:Id>c</x:Id>",
    ] {
        let issues = validate_with_ext(&derived_ext("", extra));
        assert!(
            not_sequence_type(&issues).is_empty(),
            "{extra}: {issues:#?}"
        );
        assert!(
            with_rule(&issues, "DanglingEssenceDescriptor").is_empty(),
            "{extra}: {issues:#?}"
        );
        assert_eq!(not_validated(&issues).len(), 1, "{extra}: {issues:#?}");
    }
}

/// A Sequence type derived by extension that adds an element named TrackId
/// (or Id, ResourceList) in its own namespace.
#[test]
fn derived_sequence_with_foreign_track_id_is_sequence_type() {
    for seq_extra in [
        "<x:TrackId>vendor track</x:TrackId>",
        "<x:Id>vendor</x:Id><x:ResourceList/>",
    ] {
        let issues = validate_with_ext(&derived_ext(seq_extra, ""));
        assert!(
            not_sequence_type(&issues).is_empty(),
            "{seq_extra}: {issues:#?}"
        );
        assert_eq!(not_validated(&issues).len(), 1);
    }
}

/// The CPL namespace bound to a prefix with a hyphen inside the Extension
/// Sequence, and a vendor prefix with a hyphen.
#[test]
fn hyphenated_prefixes_are_resolved_by_namespace() {
    let cpl_bound = format!(
        "<x:VendorSequence xmlns:c-pl=\"{CPL_NS}\"><c-pl:Id>{}</c-pl:Id>\
         <c-pl:TrackId>{}</c-pl:TrackId><c-pl:ResourceList>\
         <c-pl:Resource xsi:type=\"c-pl:TrackFileResourceType\"><c-pl:Id>{}</c-pl:Id>\
         <c-pl:IntrinsicDuration>24</c-pl:IntrinsicDuration>\
         <c-pl:SourceEncoding>{}</c-pl:SourceEncoding>\
         <c-pl:TrackFileId>{}</c-pl:TrackFileId></c-pl:Resource>\
         </c-pl:ResourceList></x:VendorSequence>",
        u(11),
        u(101),
        u(21),
        u(501),
        u(601)
    );
    let vendor = format!(
        "<x-ext:VendorSequence xmlns:x-ext=\"urn:example:hyphen\"><Id>{}</Id>\
         <TrackId>{}</TrackId><x-ext:Id>v</x-ext:Id><ResourceList>\
         <Resource xsi:type=\"x-ext:FooResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>24</IntrinsicDuration><SourceEncoding>{}</SourceEncoding>\
         <x-ext:KeyId>label</x-ext:KeyId><x-ext:Id>v</x-ext:Id></Resource>\
         </ResourceList></x-ext:VendorSequence>",
        u(11),
        u(101),
        u(21),
        u(501)
    );
    for ext in [cpl_bound, vendor] {
        let issues = validate_with_ext(&ext);
        assert!(not_sequence_type(&issues).is_empty(), "{ext}: {issues:#?}");
        assert!(
            with_rule(&issues, "DanglingEssenceDescriptor").is_empty(),
            "{ext}: {issues:#?}"
        );
        assert_eq!(not_validated(&issues).len(), 1, "{ext}: {issues:#?}");
    }
}

/// xs:nonNegativeInteger has no upper bound.
#[test]
fn intrinsic_duration_beyond_u64_is_sequence_type() {
    let ext = seq(
        "x:VendorSequence",
        11,
        101,
        &[tf(21, 24, 501, 601).replace(
            "<IntrinsicDuration>24</IntrinsicDuration>",
            "<IntrinsicDuration>123456789012345678901234567890</IntrinsicDuration>",
        )],
    );
    let issues = validate_with_ext(&ext);
    assert!(not_sequence_type(&issues).is_empty(), "{issues:#?}");
    assert!(
        with_rule(&issues, "DanglingEssenceDescriptor").is_empty(),
        "{issues:#?}"
    );
    assert_eq!(not_validated(&issues).len(), 1);
}

/// Each required item of SequenceType / BaseResourceType missing or not of
/// its type is one Error, also when a vendor element of the same local name
/// stands in for it.
#[test]
fn missing_or_malformed_sequence_type_content_is_reported() {
    let ok = derived_ext("", "");
    let id = format!("<Id>{}</Id>", u(11));
    let track = format!("<TrackId>{}</TrackId>", u(101));
    let res_id = format!("<Id>{}</Id>", u(21));
    let duration = "<IntrinsicDuration>24</IntrinsicDuration>";
    let cases: Vec<(&str, String)> = vec![
        ("Sequence Id missing", ok.replacen(&id, "", 1)),
        (
            "Sequence Id only in the vendor namespace",
            ok.replacen(&id, &format!("<x:Id>{}</x:Id>", u(11)), 1),
        ),
        (
            "Sequence Id not a urn:uuid",
            ok.replacen(&id, "<Id>00000000-0000-0000-0000-000000000011</Id>", 1),
        ),
        ("TrackId missing", ok.replacen(&track, "", 1)),
        (
            "TrackId only in the vendor namespace",
            ok.replacen(&track, &format!("<x:TrackId>{}</x:TrackId>", u(101)), 1),
        ),
        (
            "ResourceList missing",
            format!("<x:VendorSequence>{id}{track}</x:VendorSequence>"),
        ),
        (
            "ResourceList without Resource",
            format!("<x:VendorSequence>{id}{track}<ResourceList/></x:VendorSequence>"),
        ),
        ("Resource Id missing", ok.replacen(&res_id, "", 1)),
        (
            "Resource Id not a UUID",
            ok.replacen(&res_id, "<Id>urn:uuid:nope</Id>", 1),
        ),
        ("IntrinsicDuration missing", ok.replacen(duration, "", 1)),
        (
            "IntrinsicDuration negative",
            ok.replacen(duration, "<IntrinsicDuration>-1</IntrinsicDuration>", 1),
        ),
        (
            "IntrinsicDuration only in the vendor namespace",
            ok.replacen(duration, "<x:IntrinsicDuration>24</x:IntrinsicDuration>", 1),
        ),
    ];
    for (what, ext) in cases {
        let issues = validate_with_ext(&ext);
        let found = not_sequence_type(&issues);
        assert_eq!(found.len(), 1, "{what}: {issues:#?}");
        assert_eq!(found[0].severity, crate::Severity::Error, "{what}");
        assert!(found[0].full_text().contains("VendorSequence"), "{what}");
        assert_eq!(not_validated(&issues).len(), 1, "{what}: {issues:#?}");
    }
}

// ── Recovered references only suppress findings, never raise them ────────────

/// A Track File referenced only from a Sequence imferno could not read into
/// its model (here: IntrinsicDuration beyond u64, a valid SequenceType) is a
/// best-effort reference: it does not make the EssenceDescriptorList
/// required (§6.8). A modelled reference does (control above).
#[test]
fn recovered_track_file_reference_does_not_require_essence_descriptor_list() {
    let res = format!(
        "<Resource xsi:type=\"TrackFileResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>123456789012345678901234567890</IntrinsicDuration>\
         <TrackFileId>{}</TrackFileId></Resource>",
        u(21),
        u(601)
    );
    for ext in [
        seq("x:VendorSequence", 11, 101, std::slice::from_ref(&res)),
        // Not of SequenceType at all (no TrackId): reported, references
        // recovered for suppression only.
        format!(
            "<x:VendorSequence><Id>{}</Id><ResourceList>{res}</ResourceList></x:VendorSequence>",
            u(11)
        ),
    ] {
        let xml = cpl_xml(&[], std::slice::from_ref(&ext));
        let cpl = parse_cpl(&xml).expect("CPL parses");
        let sl = &cpl.segment_list.segments[0].sequence_list;
        assert_eq!(sl.unreadable_extension_sequences.len(), 1, "{ext}");
        assert_eq!(
            sl.unreadable_extension_sequences[0].track_file_ids[0].to_string(),
            u(601)[9..],
            "{ext}"
        );
        let issues = validate_cpl(&cpl);
        assert!(
            with_rule(&issues, "EssenceDescriptorList").is_empty(),
            "{ext}: {issues:#?}"
        );
    }
}

/// A known Extension Sequence (ST 2067-2 AncillaryDataSequence) whose schema is
/// vendored: the XSD pass already reports its missing IntrinsicDuration, so
/// it is not reported a second time as ExtensionSequenceNotSequenceType
/// (one report per cause). A vendor one, which no schema covers, is.
#[test]
fn sequence_type_violation_reported_by_the_xsd_pass_is_not_reported_twice() {
    let res = tf(21, 24, 501, 601).replacen("<IntrinsicDuration>24</IntrinsicDuration>", "", 1);
    let known = validate_with_ext(&seq(
        "cc:AncillaryDataSequence",
        11,
        101,
        std::slice::from_ref(&res),
    ));
    assert!(
        known.iter().any(
            |i| i.rule.0 == "ST2067-3/TrackFileResourceTypeElementMissing"
                && i.full_text().contains("IntrinsicDuration")
        ),
        "{known:#?}"
    );
    assert!(not_sequence_type(&known).is_empty(), "{known:#?}");
    assert_eq!(not_validated(&known).len(), 1, "{known:#?}");

    let vendor = validate_with_ext(&seq("x:VendorSequence", 11, 101, &[res]));
    assert_eq!(not_sequence_type(&vendor).len(), 1, "{vendor:#?}");
}

// ── Untrusted XML is read in linear time ─────────────────────────────────────

/// A CPL whose vendor Sequence (after a valid one) holds a chain of
/// CPL-namespace (default namespace) elements `depth` deep.
fn deeply_nested(depth: usize) -> String {
    let chain = format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
    cpl_xml(
        &[500, 501],
        &[format!("{}{}", image(24), derived_ext(&chain, ""))],
    )
}

/// A vendor Sequence holding a chain of elements nested 6 000 and 60 000
/// deep is read in linear time: the Sequence path checks do not rebuild the
/// element stack per element (that was O(depth^2)). The chain is foreign content of
/// a valid SequenceType, so it is no Error, and its reference is kept.
#[test]
fn deeply_nested_extension_sequence_content_is_read_in_linear_time() {
    crate::test_timing::assert_linear("parse_cpl", 6_000, deeply_nested, |xml| {
        parse_cpl(xml).expect("CPL parses")
    });
    let cpl = parse_cpl(&deeply_nested(60_000)).expect("CPL parses");
    assert_eq!(cpl.extension_sequence_scan_error, None);
    let sl = &cpl.segment_list.segments[0].sequence_list;
    let names: Vec<&str> = sl
        .extension_sequences
        .iter()
        .map(|s| s.name.as_str())
        .chain(
            sl.unreadable_extension_sequences
                .iter()
                .map(|s| s.name.as_str()),
        )
        .collect();
    assert_eq!(names, ["VendorSequence"]);
    for s in &sl.unreadable_extension_sequences {
        assert!(s.not_sequence_type.is_none(), "{:?}", s.not_sequence_type);
        assert_eq!(s.track_file_ids[0].to_string(), u(601)[9..]);
    }
}

/// Deeper than the XML reader supports (65 535 elements): time still grows
/// linearly from 7 000 to 70 000 deep, and the scan's failure is reported,
/// not ignored.
#[test]
fn extension_sequence_nested_beyond_the_reader_limit_is_reported() {
    crate::test_timing::assert_linear("parse_cpl", 7_000, deeply_nested, |xml| {
        parse_cpl(xml).expect("CPL parses")
    });
    let cpl = parse_cpl(&deeply_nested(70_000)).expect("CPL parses");
    assert!(cpl.extension_sequence_scan_error.is_some());
    let issues = validate_cpl(&cpl);
    assert_eq!(
        with_rule(&issues, "SequenceListUnreadable").len(),
        1,
        "{issues:#?}"
    );
}

// ── XSD positions are byte columns ───────────────────────────────────────────

/// uppsala reports columns in bytes. On a single-line CPL with multibyte
/// text before a known Sequence whose XSD error suppresses its duplicate,
/// the offsets must not overshoot: the known Sequence's duplicate stays
/// suppressed, and a following vendor Sequence without TrackId is still
/// reported. Several text lengths, so that reading the column as characters
/// (2 bytes short per CJK character) would land past the known Sequence or
/// inside the vendor one for some of them.
#[test]
fn xsd_error_columns_are_bytes_on_multibyte_lines() {
    let res = tf(21, 24, 501, 601).replacen("<IntrinsicDuration>24</IntrinsicDuration>", "", 1);
    let known = seq(
        "cc:AncillaryDataSequence",
        11,
        101,
        std::slice::from_ref(&res),
    );
    let vendor = format!(
        "<x:VendorSequence><Id>{}</Id><ResourceList>{}</ResourceList></x:VendorSequence>",
        u(12),
        tf(22, 24, 501, 602)
    );
    for n in (0..=600).step_by(40) {
        let xml = cpl_xml(&[500, 501], &[format!("{}{known}{vendor}", image(24))])
            .replace('\n', "")
            .replacen(
                "<ContentTitle>Coverage</ContentTitle>",
                &format!("<ContentTitle>{}</ContentTitle>", "映".repeat(n)),
                1,
            );
        let issues = validate(&xml);
        assert!(
            issues.iter().any(
                |i| i.rule.0 == "ST2067-3/TrackFileResourceTypeElementMissing"
                    && i.full_text().contains("IntrinsicDuration")
            ),
            "{n}: {issues:#?}"
        );
        let found = not_sequence_type(&issues);
        assert_eq!(found.len(), 1, "{n}: {issues:#?}");
        assert!(
            found[0].full_text().contains("VendorSequence"),
            "{n}: {found:#?}"
        );
    }
}

// ── Where a duplicate Id is reported ─────────────────────────────────────────

/// The element path a finding's location resolves to in `xml`.
fn located_path(xml: &str, issue: &ValidationIssue) -> String {
    let mut loc = issue.location.clone();
    crate::diagnostics::xml_where::XmlIndex::new(xml).locate(&mut loc);
    assert!(loc.line.is_some(), "not located: {loc:?}");
    loc.path.unwrap_or_default()
}

/// An Audio Sequence before the Image Sequence and an Extension Sequence
/// between them: the Resource reported is the one in the audio track, and
/// the path names that Resource, not another of its Id in document order.
#[test]
fn duplicate_resource_id_points_at_the_reported_resource() {
    let audio = seq("cc:MainAudioSequence", 30, 300, &[tf(20, 24, 501, 601)]);
    let ext = seq("x:FooSequence", 31, 301, &[tf(22, 24, 501, 602)]);
    let xml = cpl_xml(&[500, 501], &[format!("{audio}{ext}{}", image(24))]);
    let issues = validate(&xml);
    let dup = with_rule(&issues, "UniqueResourceId");
    assert_eq!(dup.len(), 1, "{issues:#?}");
    assert!(
        dup[0].message.contains("MainAudioSequence track"),
        "{:?}",
        dup[0].message
    );
    assert_eq!(
        located_path(&xml, dup[0]),
        "CompositionPlaylist/SegmentList/Segment/SequenceList/MainAudioSequence/ResourceList/Resource"
    );
}

/// A Sequence Id shared by an Extension Sequence, one of its Resources and
/// the Audio Sequence after it: the second Sequence of that Id in its
/// SequenceList is reported, not the Resource.
#[test]
fn duplicate_sequence_id_points_at_the_second_sequence() {
    let ext = seq("x:FooSequence", 12, 301, &[tf(12, 24, 501, 602)]);
    let audio = seq("cc:MainAudioSequence", 12, 300, &[tf(21, 24, 501, 601)]);
    let xml = cpl_xml(&[500, 501], &[format!("{ext}{audio}{}", image(24))]);
    let issues = validate(&xml);
    let dup = with_rule(&issues, "UniqueSequenceId");
    assert_eq!(dup.len(), 1, "{issues:#?}");
    assert_eq!(
        located_path(&xml, dup[0]),
        "CompositionPlaylist/SegmentList/Segment/SequenceList/MainAudioSequence"
    );
}

// ── Resources of another type, stereoscopic eyes, repeated labels ───────────

/// A timed text Resource of type MarkerResourceType is not a
/// TrackFileResourceType: ST 2067-2 §6.3.3 reports it
/// (TimedTextResourceNotTrackFile), and ST 2067-3 §6.12, which describes
/// the elements of a TrackFileResourceType, does not ask it for a
/// SourceEncoding or TrackFileId.
#[test]
fn marker_typed_timed_text_resource_is_not_asked_for_track_file_elements() {
    let subs = seq("cc:SubtitlesSequence", 30, 300, &[marker(31, 24)]);
    let xml = cpl_xml(&[500], &[format!("{}{subs}", image(24))]);
    let issues = validate(&xml);
    for rule in ["SourceEncodingMissing", "TrackFileId"] {
        assert!(with_rule(&issues, rule).is_empty(), "{rule}: {issues:#?}");
    }
}

/// The eyes of a stereoscopic Resource reference the EssenceDescriptors
/// and Track Files of their Track Files (ST 2067-2 Annex C): neither
/// descriptor is dangling, and both Track Files are referenced.
#[test]
fn stereoscopic_eyes_reference_their_essence_descriptors() {
    let eye = |tag: &str, id: u32, ed: u32, file: u32| {
        format!(
            "<cc:{tag}><Id>{}</Id><IntrinsicDuration>24</IntrinsicDuration>\
             <SourceEncoding>{}</SourceEncoding><TrackFileId>{}</TrackFileId></cc:{tag}>",
            u(id),
            u(ed),
            u(file)
        )
    };
    let stereo = format!(
        "<Resource xsi:type=\"cc:StereoImageTrackFileResourceType\"><Id>{}</Id>\
         <IntrinsicDuration>24</IntrinsicDuration>{}{}</Resource>",
        u(20),
        eye("LeftEye", 21, 500, 600),
        eye("RightEye", 22, 501, 601)
    );
    let xml = cpl_xml(
        &[500, 501],
        &[seq("cc:MainImageSequence", 10, 100, &[stereo])],
    );
    let issues = validate(&xml);
    assert!(
        with_rule(&issues, "DanglingEssenceDescriptor").is_empty(),
        "{issues:#?}"
    );
    let cpl = parse_cpl(&xml).expect("CPL parses");
    let ids = cpl.segment_list.segments[0]
        .sequence_list
        .referenced_track_file_ids();
    assert_eq!(ids.len(), 2, "{ids:?}");
}

/// A second SoundfieldGroupLabelSubDescriptor in a CPL EssenceDescriptor
/// (ST 2067-2 §5.3.6.3 allows one; the Track File's copy is reported)
/// leaves the CPL readable, next to the first or after another sub
/// descriptor; the first is kept.
#[test]
fn repeated_soundfield_group_label_leaves_the_cpl_readable() {
    let sg = |sym: &str| {
        format!(
            "<r0:SoundfieldGroupLabelSubDescriptor><r0:MCATagSymbol>{sym}</r0:MCATagSymbol>\
             </r0:SoundfieldGroupLabelSubDescriptor>"
        )
    };
    let acl = "<r0:AudioChannelLabelSubDescriptor><r0:MCATagSymbol>chL</r0:MCATagSymbol>\
               </r0:AudioChannelLabelSubDescriptor>";
    let audio = seq("cc:MainAudioSequence", 40, 400, &[tf(41, 24, 500, 700)]);
    let empty = "<r0:WAVEPCMDescriptor \
                 xmlns:r0=\"http://www.smpte-ra.org/reg/395/2014/13/1/aaf\"/>";
    for subs in [
        format!("{}{}", sg("sgST"), sg("sg51")),
        format!("{}{acl}{}", sg("sgST"), sg("sg51")),
        format!("{acl}{}{acl}{}", sg("sgST"), sg("sg51")),
    ] {
        let xml = cpl_xml(&[500], std::slice::from_ref(&audio)).replace(
            empty,
            &format!(
                "<r0:WAVEPCMDescriptor xmlns:r0=\"http://www.smpte-ra.org/reg/395/2014/13/1/aaf\">\
                 <r0:SubDescriptors>{subs}</r0:SubDescriptors></r0:WAVEPCMDescriptor>"
            ),
        );
        assert!(xml.contains("SubDescriptors"), "{xml}");
        let cpl = parse_cpl(&xml).unwrap_or_else(|e| panic!("CPL parses ({subs}): {e}"));
        let ed = &cpl
            .essence_descriptor_list
            .as_ref()
            .expect("list")
            .essence_descriptors[0];
        let sub = ed
            .wave_pcm_descriptor
            .as_ref()
            .and_then(|w| w.sub_descriptors.as_ref())
            .and_then(|s| s.soundfield_group_label_sub_descriptor.as_ref());
        assert_eq!(
            sub.and_then(|s| s.mca_tag_symbol.clone()),
            Some(crate::cpl::McaTagSymbol::parse("sgST")),
            "{subs}: {ed:#?}"
        );
    }
}
