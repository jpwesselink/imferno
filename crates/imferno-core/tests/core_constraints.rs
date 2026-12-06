//! ST 2067-2 CPL constraints, per edition: Table 4 Sample Rate (2020
//! §5.3.4.1), Table 6 Reference Audio Alignment Level (§5.3.5), Segment
//! duration (§6.6), timed text Resource type (§6.3.3), CDP Virtual Tracks
//! (§6.3.5), the Main Marker Virtual Track (§6.3.6) and stereoscopic
//! Resources (2013, 2016 Annex D; 2020 Annex C). A real CPL from
//! `test-data/`, edited per case and validated under a pinned edition.

use std::path::PathBuf;

use imferno_core::catalogue::st2067_2;
use imferno_core::cpl::parse_cpl;
use imferno_core::validation::{
    validate_cpl_with_registry, ConfigurableValidatorRegistry, CoreSpecTarget, ValidatorSelection,
};
use imferno_core::{Severity, ValidationIssue};

const CPL: &str = "OPL/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml";
const CC: &str = "http://www.smpte-ra.org/schemas/2067-2/2013";

fn cpl() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data")
        .join(CPL);
    std::fs::read_to_string(path).unwrap()
}

/// `xml` with the first occurrence of `from` replaced; it must occur.
fn edit(xml: &str, from: &str, to: &str) -> String {
    assert!(xml.contains(from), "{from:?} not found");
    xml.replacen(from, to, 1)
}

fn issues(xml: &str, core: CoreSpecTarget) -> Vec<ValidationIssue> {
    let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
        core_spec: Some(core),
        ..Default::default()
    });
    validate_cpl_with_registry(&parse_cpl(xml).expect("CPL parses"), &registry)
}

fn with<'a>(
    issues: &'a [ValidationIssue],
    rule: &imferno_core::diagnostics::Rule<st2067_2::St2067_2Edition>,
) -> Vec<&'a ValidationIssue> {
    issues.iter().filter(|i| i.is(rule)).collect()
}

const ALL: [CoreSpecTarget; 3] = [
    CoreSpecTarget::St2067_2_2013,
    CoreSpecTarget::St2067_2_2016,
    CoreSpecTarget::St2067_2_2020,
];

/// The test CPL's audio descriptor with a Reference Audio Alignment Level.
fn with_alignment_level(xml: &str) -> String {
    edit(
        xml,
        " <r1:ReferenceImageEditRate>",
        " <r1:ReferenceAudioAlignmentLevel>-20</r1:ReferenceAudioAlignmentLevel>\n <r1:ReferenceImageEditRate>",
    )
}

/// A Sequence element of the ST 2067-2 namespace, inserted before the
/// MainImageSequence of the test CPL.
fn insert_sequence(xml: &str, seq: &str) -> String {
    edit(
        xml,
        "<cc:MainImageSequence",
        &format!("{seq}\n<cc:MainImageSequence"),
    )
}

fn subtitles(track: &str, kind: &str) -> String {
    format!(
        r#"<cc:{kind} xmlns:cc="{CC}">
<Id>urn:uuid:{track}-0000-4000-8000-000000000001</Id>
<TrackId>urn:uuid:{track}-0000-4000-8000-000000000000</TrackId>
<ResourceList>
<Resource xsi:type="TrackFileResourceType">
<Id>urn:uuid:{track}-0000-4000-8000-000000000002</Id>
<EditRate>60000 1001</EditRate>
<IntrinsicDuration>40</IntrinsicDuration>
<TrackFileId>urn:uuid:{track}-0000-4000-8000-000000000003</TrackFileId>
</Resource>
</ResourceList>
</cc:{kind}>"#
    )
}

fn cdp(track: &str, parent: &str) -> String {
    let ns = "http://www.smpte-ra.org/schemas/2067-2/2016";
    format!(
        r#"<cc:CDPSequence xmlns:cc="{ns}">
<Id>urn:uuid:{track}-0000-4000-8000-000000000001</Id>
<TrackId>urn:uuid:{track}-0000-4000-8000-000000000000</TrackId>
<ResourceList>
<Resource xsi:type="TrackFileResourceType">
<Id>urn:uuid:{track}-0000-4000-8000-000000000002</Id>
<EditRate>60000 1001</EditRate>
<IntrinsicDuration>40</IntrinsicDuration>
<TrackFileId>urn:uuid:{track}-0000-4000-8000-000000000003</TrackFileId>
</Resource>
</ResourceList>
<cc:ParentTrackID>urn:uuid:{parent}-0000-4000-8000-000000000000</cc:ParentTrackID>
</cc:CDPSequence>"#
    )
}

// ── XML character encoding (§4.3) ───────────────────────────────────────────

#[test]
fn a_cpl_declared_in_another_encoding_is_reported() {
    for ed in ALL {
        assert!(with(&issues(&cpl(), ed), &st2067_2::XmlDocumentNotUtf8).is_empty());
    }
    let xml = edit(&cpl(), "encoding=\"UTF-8\"", "encoding=\"ISO-8859-1\"");
    for ed in ALL {
        let found = issues(&xml, ed);
        let hits = with(&found, &st2067_2::XmlDocumentNotUtf8);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert!(hits[0].code.ends_with(":4.3/XmlDocumentNotUtf8"));
    }
}

// ── Table 4 Sample Rate (2020 §5.3.4.1) ────────────────────────────────────

#[test]
fn sample_rate_differing_from_audio_sample_rate_is_reported_under_2020_only() {
    let clean = cpl();
    assert!(with(
        &issues(&clean, CoreSpecTarget::St2067_2_2020),
        &st2067_2::SampleRateNotAudioSampleRate
    )
    .is_empty());
    let xml = edit(
        &clean,
        "<r1:SampleRate>48000/1</r1:SampleRate>",
        "<r1:SampleRate>96000/1</r1:SampleRate>",
    );
    let found = issues(&xml, CoreSpecTarget::St2067_2_2020);
    let hits = with(&found, &st2067_2::SampleRateNotAudioSampleRate);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert_eq!(hits[0].severity, Severity::Error);
    assert_eq!(
        hits[0].code,
        "ST2067-2:2020:5.3.4.1/SampleRateNotAudioSampleRate"
    );
    for ed in [CoreSpecTarget::St2067_2_2013, CoreSpecTarget::St2067_2_2016] {
        assert!(with(&issues(&xml, ed), &st2067_2::SampleRateNotAudioSampleRate).is_empty());
    }
}

// ── Table 6 Reference Audio Alignment Level (§5.3.5) ───────────────────────

#[test]
fn missing_reference_audio_alignment_level_is_a_warning_in_every_edition() {
    let present = with_alignment_level(&cpl());
    for ed in ALL {
        assert!(with(
            &issues(&present, ed),
            &st2067_2::ReferenceAudioAlignmentLevelMissing
        )
        .is_empty());
        let found = issues(&cpl(), ed);
        let hits = with(&found, &st2067_2::ReferenceAudioAlignmentLevelMissing);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert_eq!(hits[0].severity, Severity::Warning);
        assert!(hits[0]
            .code
            .ends_with(":5.3.5/ReferenceAudioAlignmentLevelMissing"));
    }
}

// ── Segment duration (§6.6) ────────────────────────────────────────────────

#[test]
fn segment_shorter_than_one_frame_is_reported() {
    for ed in ALL {
        assert!(with(&issues(&cpl(), ed), &st2067_2::SegmentShorterThanOneFrame).is_empty());
    }
    // Every Sequence of the Segment lasts zero edit units.
    let xml = cpl()
        .replace(
            "<IntrinsicDuration>40</IntrinsicDuration>",
            "<IntrinsicDuration>0</IntrinsicDuration>",
        )
        .replace(
            "<SourceDuration>40</SourceDuration>",
            "<SourceDuration>0</SourceDuration>",
        )
        .replace(
            "<SourceDuration>32032</SourceDuration>",
            "<SourceDuration>0</SourceDuration>",
        );
    for ed in ALL {
        let found = issues(&xml, ed);
        let hits = with(&found, &st2067_2::SegmentShorterThanOneFrame);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert!(hits[0].code.ends_with(":6.6/SegmentShorterThanOneFrame"));
    }
}

// ── Main Marker Virtual Track (§6.3.6, 2016 and 2020) ──────────────────────

#[test]
fn a_second_marker_virtual_track_is_reported_from_2016() {
    let xml = cpl();
    let start = xml.find("<MarkerSequence>").unwrap();
    let end = xml.find("</MarkerSequence>").unwrap() + "</MarkerSequence>".len();
    let second = xml[start..end]
        .replace(
            "30ae3ea3-2e96-4103-8df9-42ffadd5c35f",
            "30ae3ea3-2e96-4103-8df9-42ffadd5c360",
        )
        .replace(
            "d8d8f419-9a02-49de-b6b9-2f43c2ba771c",
            "d8d8f419-9a02-49de-b6b9-2f43c2ba771d",
        )
        .replace(
            "155b4d8d-c3f3-438c-a3f9-e2b70a284e97",
            "155b4d8d-c3f3-438c-a3f9-e2b70a284e98",
        );
    let two = format!("{}{second}{}", &xml[..end], &xml[end..]);
    for ed in ALL {
        assert!(with(&issues(&xml, ed), &st2067_2::MainMarkerVirtualTrackCount).is_empty());
    }
    assert!(with(
        &issues(&two, CoreSpecTarget::St2067_2_2013),
        &st2067_2::MainMarkerVirtualTrackCount
    )
    .is_empty());
    for ed in [CoreSpecTarget::St2067_2_2016, CoreSpecTarget::St2067_2_2020] {
        let found = issues(&two, ed);
        let hits = with(&found, &st2067_2::MainMarkerVirtualTrackCount);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert!(hits[0].code.ends_with(":6.3.6/MainMarkerVirtualTrackCount"));
    }
}

// ── Timed text Resource type (§6.3.3) ──────────────────────────────────────

#[test]
fn a_timed_text_resource_not_of_track_file_type_is_reported() {
    let good = insert_sequence(&cpl(), &subtitles("aaaaaaaa", "SubtitlesSequence"));
    let bad = insert_sequence(
        &cpl(),
        &subtitles("aaaaaaaa", "CommentarySequence")
            .replace("TrackFileResourceType", "MarkerResourceType"),
    );
    for ed in ALL {
        assert!(with(&issues(&good, ed), &st2067_2::TimedTextResourceNotTrackFile).is_empty());
        let found = issues(&bad, ed);
        let hits = with(&found, &st2067_2::TimedTextResourceNotTrackFile);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert!(hits[0]
            .code
            .ends_with(":6.3.3/TimedTextResourceNotTrackFile"));
    }
}

// ── Ancillary data and CDP Resource type (§6.3.4, §6.3.5) ─────────────────

#[test]
fn an_ancillary_resource_not_of_track_file_type_is_reported() {
    let good = insert_sequence(&cpl(), &subtitles("aaaaaaaa", "AncillaryDataSequence"));
    let bad = insert_sequence(
        &cpl(),
        &subtitles("aaaaaaaa", "AncillaryDataSequence")
            .replace("TrackFileResourceType", "MarkerResourceType"),
    );
    for ed in ALL {
        let rule = &st2067_2::AncillaryResourceNotAncillaryTrackFile;
        assert!(with(&issues(&good, ed), rule).is_empty());
        let found = issues(&bad, ed);
        let hits = with(&found, rule);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert!(hits[0]
            .code
            .ends_with(":6.3.4/AncillaryResourceNotAncillaryTrackFile"));
    }
}

#[test]
fn a_cdp_resource_not_of_track_file_type_is_reported() {
    let base = insert_sequence(
        &cpl(),
        &subtitles("aaaaaaaa", "HearingImpairedCaptionsSequence"),
    );
    let bad = insert_sequence(
        &base,
        &cdp("cccccccc", "aaaaaaaa").replace("TrackFileResourceType", "MarkerResourceType"),
    );
    let rule = &st2067_2::CDPResourceNotAncillaryTrackFile;
    for ed in [CoreSpecTarget::St2067_2_2016, CoreSpecTarget::St2067_2_2020] {
        let found = issues(&bad, ed);
        let hits = with(&found, rule);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert!(hits[0]
            .code
            .ends_with(":6.3.5/CDPResourceNotAncillaryTrackFile"));
    }
    assert!(with(&issues(&bad, CoreSpecTarget::St2067_2_2013), rule).is_empty());
}

// ── CDP Virtual Tracks (§6.3.5, 2016 and 2020) ─────────────────────────────

#[test]
fn a_cdp_parent_track_id_must_name_a_timed_text_track() {
    let base = insert_sequence(
        &cpl(),
        &subtitles("aaaaaaaa", "HearingImpairedCaptionsSequence"),
    );
    let good = insert_sequence(&base, &cdp("cccccccc", "aaaaaaaa"));
    // Names the Main Image Virtual Track.
    let bad = insert_sequence(&base, &cdp("cccccccc", "bbbbbbbb")).replace(
        "urn:uuid:bbbbbbbb-0000-4000-8000-000000000000",
        "urn:uuid:883f7e10-8923-4540-8e1d-b01b3ca177dd",
    );
    for ed in [CoreSpecTarget::St2067_2_2016, CoreSpecTarget::St2067_2_2020] {
        assert!(with(&issues(&good, ed), &st2067_2::CDPParentTrackIdNotTimedText).is_empty());
        let found = issues(&bad, ed);
        let hits = with(&found, &st2067_2::CDPParentTrackIdNotTimedText);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert!(hits[0]
            .code
            .ends_with(":6.3.5/CDPParentTrackIdNotTimedText"));
    }
    assert!(with(
        &issues(&bad, CoreSpecTarget::St2067_2_2013),
        &st2067_2::CDPParentTrackIdNotTimedText
    )
    .is_empty());
}

#[test]
fn two_cdp_tracks_for_one_caption_track_are_reported() {
    let base = insert_sequence(
        &cpl(),
        &subtitles("aaaaaaaa", "HearingImpairedCaptionsSequence"),
    );
    let one = insert_sequence(&base, &cdp("cccccccc", "aaaaaaaa"));
    let two = insert_sequence(&one, &cdp("dddddddd", "aaaaaaaa"));
    for ed in [CoreSpecTarget::St2067_2_2016, CoreSpecTarget::St2067_2_2020] {
        assert!(with(&issues(&one, ed), &st2067_2::CDPVirtualTrackCount).is_empty());
        let found = issues(&two, ed);
        let hits = with(&found, &st2067_2::CDPVirtualTrackCount);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert!(hits[0].code.ends_with(":6.3.5/CDPVirtualTrackCount"));
    }
}

// ── Stereoscopic Resources (Annex D; 2020 Annex C) ─────────────────────────

fn stereo(left_duration: u32, right_track_file: &str, right_repeat: Option<u32>) -> String {
    let repeat = right_repeat
        .map(|r| format!("<RepeatCount>{r}</RepeatCount>"))
        .unwrap_or_default();
    let resource = format!(
        r#"<Resource xsi:type="cc:StereoImageTrackFileResourceType" xmlns:cc="{CC}">
<Id>urn:uuid:a5586a0b-1e3f-4c99-9de5-5a66f20cbaf8</Id>
<EditRate>60000 1001</EditRate>
<IntrinsicDuration>40</IntrinsicDuration>
<SourceDuration>40</SourceDuration>
<cc:LeftEye>
<Id>urn:uuid:a5586a0b-1e3f-4c99-9de5-5a66f20cbaf9</Id>
<EditRate>60000 1001</EditRate>
<IntrinsicDuration>40</IntrinsicDuration>
<SourceDuration>{left_duration}</SourceDuration>
<SourceEncoding>urn:uuid:4c109a4a-9711-4d8f-bd89-6449a0fc6738</SourceEncoding>
<TrackFileId>urn:uuid:61d91654-2650-4abf-abbc-ad2c7f640bf8</TrackFileId>
</cc:LeftEye>
<cc:RightEye>
<Id>urn:uuid:a5586a0b-1e3f-4c99-9de5-5a66f20cbafa</Id>
<EditRate>60000 1001</EditRate>
<IntrinsicDuration>40</IntrinsicDuration>
<SourceDuration>40</SourceDuration>
<SourceEncoding>urn:uuid:4c109a4a-9711-4d8f-bd89-6449a0fc6738</SourceEncoding>
<TrackFileId>urn:uuid:{right_track_file}</TrackFileId>
{repeat}</cc:RightEye>
</Resource>"#
    );
    let xml = cpl();
    let start = xml
        .find("<Resource xsi:type=\"TrackFileResourceType\">")
        .unwrap();
    let end = start + xml[start..].find("</Resource>").unwrap() + "</Resource>".len();
    format!("{}{resource}{}", &xml[..start], &xml[end..])
}

const RIGHT: &str = "61d91654-2650-4abf-abbc-ad2c7f640bf9";

#[test]
fn stereo_resource_timing_is_checked_per_edition() {
    for ed in ALL {
        assert!(with(
            &issues(&stereo(40, RIGHT, None), ed),
            &st2067_2::StereoResourceTiming
        )
        .is_empty());
        let found = issues(&stereo(20, RIGHT, None), ed);
        let hits = with(&found, &st2067_2::StereoResourceTiming);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert_eq!(hits[0].severity, Severity::Error);
    }
    // RepeatCount on an eye: 2016 and 2020 only.
    let repeat = stereo(40, RIGHT, Some(2));
    assert!(with(
        &issues(&repeat, CoreSpecTarget::St2067_2_2013),
        &st2067_2::StereoResourceTiming
    )
    .is_empty());
    for ed in [CoreSpecTarget::St2067_2_2016, CoreSpecTarget::St2067_2_2020] {
        let found = issues(&repeat, ed);
        assert_eq!(
            with(&found, &st2067_2::StereoResourceTiming).len(),
            1,
            "{found:#?}"
        );
    }
}

#[test]
fn stereo_eyes_on_one_track_file_are_reported() {
    let same = stereo(40, "61d91654-2650-4abf-abbc-ad2c7f640bf8", None);
    for ed in ALL {
        assert!(with(
            &issues(&stereo(40, RIGHT, None), ed),
            &st2067_2::StereoEyesSameTrackFile
        )
        .is_empty());
        let found = issues(&same, ed);
        assert_eq!(
            with(&found, &st2067_2::StereoEyesSameTrackFile).len(),
            1,
            "{found:#?}"
        );
    }
}

#[test]
fn a_track_file_is_one_eye_throughout() {
    let one = stereo(40, RIGHT, None);
    let start = one.find("<Resource xsi:type=\"cc:Stereo").unwrap();
    let end = start + one[start..].find("</Resource>").unwrap() + "</Resource>".len();
    let resource = &one[start..end];
    let left = "61d91654-2650-4abf-abbc-ad2c7f640bf8";
    // The same pair again, then swapped.
    let again = resource.replace(
        "a5586a0b-1e3f-4c99-9de5-5a66f20cbaf",
        "a5586a0b-1e3f-4c99-9de5-5a66f20cbae",
    );
    let swapped = again
        .replace(left, "LEFT")
        .replace(RIGHT, left)
        .replace("LEFT", RIGHT);
    let with_second = |second: &str| format!("{}{second}{}", &one[..end], &one[end..]);
    for ed in ALL {
        assert!(with(
            &issues(&with_second(&again), ed),
            &st2067_2::StereoTrackFileBothEyes
        )
        .is_empty());
        let found = issues(&with_second(&swapped), ed);
        // Reported once per Track File: both swapped files.
        let hits = with(&found, &st2067_2::StereoTrackFileBothEyes);
        assert_eq!(hits.len(), 2, "{found:#?}");
        assert_eq!(hits[0].severity, Severity::Error);
        // Both eyes of one Resource on one file is the other rule only.
        let same = issues(&stereo(40, left, None), ed);
        assert!(with(&same, &st2067_2::StereoTrackFileBothEyes).is_empty());
    }
}

/// The stereoscopic test CPL with a second segment: the test CPL's own
/// segment, whose plain Resource plays the left eye's Track File.
fn stereo_then_plain() -> String {
    let segment = |x: &str| {
        let s = x.find("<Segment>").unwrap();
        let e = s + x[s..].find("</Segment>").unwrap() + "</Segment>".len();
        x[s..e].to_string()
    };
    let second = segment(&cpl()).replace(
        "96dbf539-3926-4d52-bd49-53287f1b28af",
        "96dbf539-3926-4d52-bd49-53287f1b28b0",
    );
    edit(
        &stereo(40, RIGHT, None),
        "</SegmentList>",
        &format!("{second}\n</SegmentList>"),
    )
}

#[test]
fn a_plain_segment_of_a_stereoscopic_composition_is_reported() {
    let rule = &st2067_2::MonoscopicResourceInStereoscopicComposition;
    let xml = stereo_then_plain();
    for (ed, code) in [
        (
            CoreSpecTarget::St2067_2_2013,
            "ST2067-2:2013:6.3.1/MonoscopicResourceInStereoscopicComposition",
        ),
        (
            CoreSpecTarget::St2067_2_2016,
            "ST2067-2:2016:6.3.1/MonoscopicResourceInStereoscopicComposition",
        ),
        (
            CoreSpecTarget::St2067_2_2020,
            "ST2067-2:2020:6.3.1/MonoscopicResourceInStereoscopicComposition",
        ),
    ] {
        let found = issues(&xml, ed);
        let hits = with(&found, rule);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert_eq!(hits[0].code, code);
        assert_eq!(hits[0].severity, Severity::Warning);
        let detail = hits[0].detail.as_deref().unwrap_or_default();
        assert!(
            detail.contains("segment 2")
                && detail.contains("segment 1")
                && detail.contains("urn:uuid:61d91654-2650-4abf-abbc-ad2c7f640bf8 is also an eye"),
            "{detail}"
        );
        // Stereoscopic throughout, or plain throughout: nothing.
        assert!(with(&issues(&stereo(40, RIGHT, None), ed), rule).is_empty());
        assert!(with(&issues(&cpl(), ed), rule).is_empty());
    }
}
