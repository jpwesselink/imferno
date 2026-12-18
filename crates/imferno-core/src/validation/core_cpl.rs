//! ST 2067-2 constraints on the Composition Playlist read from its Sequences
//! and Resources: Table 4 Sample Rate (2020 §5.3.4.1), Table 6 Reference
//! Audio Alignment Level (§5.3.5), timed text Resource type (§6.3.3), CDP
//! Virtual Tracks (2016, 2020 §6.3.5), the Main Marker Virtual Track (2016,
//! 2020 §6.3.6), Segment duration (§6.6) and stereoscopic Resources (2013,
//! 2016 Annex D; 2020 Annex C).
//!
//! The Sequences the CPL model does not hold (CDPSequence and the timed
//! text sequences of Table 14 other than Subtitles, Captions and Forced
//! Narrative), xsi:type values and the LeftEye and RightEye timing are read
//! from the source XML; without it those checks are skipped.

use std::collections::{HashMap, HashSet};

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::cpl::{CompositionPlaylist, EditRate};
use crate::diagnostics::{Location, ValidationIssue};

const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// Table 14: the timed text (2013, 2016: data essence) Sequences.
/// ForcedNarrativeSequence is in the 2020 table only.
fn is_timed_text_sequence(name: &str, spec_ed: St2067_2Edition) -> bool {
    matches!(
        name,
        "SubtitlesSequence"
            | "HearingImpairedCaptionsSequence"
            | "VisuallyImpairedTextSequence"
            | "CommentarySequence"
            | "KaraokeSequence"
    ) || (name == "ForcedNarrativeSequence" && spec_ed == St2067_2Edition::V2020)
}

/// Whether `ns` is an ST 2067-2 namespace (the one Table 14 and Table 17
/// elements are declared in).
fn is_core_ns(ns: Option<&str>) -> bool {
    ns.is_some_and(|ns| {
        ns.starts_with("http://www.smpte-ra.org/schemas/2067-2/")
            || ns.starts_with("http://www.smpte-ra.org/ns/2067-2/")
    })
}

/// The text of the direct children of an element, by local name.
type Fields = HashMap<String, String>;

/// A Resource as written: its xsi:type (namespace URI, local name), its
/// direct children and, for a stereoscopic Resource, those of its eyes.
#[derive(Default)]
struct RawResource {
    xsi_type: Option<(String, String)>,
    fields: Fields,
    left: Option<Fields>,
    right: Option<Fields>,
}

/// A `SegmentList/Segment/SequenceList` child as written.
struct RawSequence {
    segment: usize,
    name: String,
    namespace: Option<String>,
    fields: Fields,
    resources: Vec<RawResource>,
}

/// Resource `idx` of `seq`: by its Id when it has one (found after
/// validation), else by its position.
fn resource_location(
    cpl: &CompositionPlaylist,
    seq: &RawSequence,
    r: &RawResource,
    idx: usize,
) -> Location {
    let loc = Location::new().with_cpl(cpl.id).with_segment(seq.segment);
    match r
        .fields
        .get("Id")
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
    {
        Some(id) => loc.with_resource_id(id),
        None => loc.with_resource(idx),
    }
}

impl RawSequence {
    fn field(&self, name: &str) -> Option<String> {
        self.fields.get(name).map(|v| normalise_uuid(v))
    }
}

fn normalise_uuid(s: &str) -> String {
    let s = s.trim();
    s.strip_prefix("urn:uuid:")
        .unwrap_or(s)
        .to_ascii_lowercase()
}

/// Every Sequence of the CPL source XML with its Resources. `None` when the
/// XML cannot be read.
fn raw_sequences(xml: &str) -> Option<Vec<RawSequence>> {
    use quick_xml::events::Event;
    use quick_xml::name::{QName, ResolveResult};

    fn bound(r: ResolveResult<'_>) -> Option<String> {
        match r {
            ResolveResult::Bound(n) => Some(n.as_ref().to_string()),
            _ => None,
        }
    }

    let mut reader = quick_xml::NsReader::from_str(xml);
    let mut out: Vec<RawSequence> = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut segment: Option<usize> = None;
    let mut open: Option<RawSequence> = None;
    // The element whose text is being read, and the text.
    let mut text_of: Option<(usize, String)> = None;
    let mut text = String::new();
    loop {
        let (ns, event) = reader.read_resolved_event().ok()?;
        match event {
            Event::Start(e) => {
                let local = e.local_name().as_ref().to_string();
                let depth = path.len() + 1;
                let in_list = path.len() >= 4
                    && path[1] == "SegmentList"
                    && path[2] == "Segment"
                    && path[3] == "SequenceList";
                if depth == 3
                    && path.get(1).is_some_and(|p| p == "SegmentList")
                    && local == "Segment"
                {
                    segment = Some(segment.map_or(0, |s| s + 1));
                }
                if in_list && depth == 5 {
                    open = Some(RawSequence {
                        segment: segment.unwrap_or(0),
                        name: local.clone(),
                        namespace: bound(ns),
                        fields: Fields::new(),
                        resources: Vec::new(),
                    });
                }
                if let Some(seq) = open.as_mut().filter(|_| in_list) {
                    if depth == 7 && local == "Resource" && path[5] == "ResourceList" {
                        let xsi_type = e
                            .attributes()
                            .flatten()
                            .find(|a| {
                                let (ans, alocal) = reader.resolver().resolve_attribute(a.key);
                                bound(ans).as_deref() == Some(XSI_NS) && alocal.as_ref() == "type"
                            })
                            .and_then(|a| {
                                let v = a
                                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                    .ok()?
                                    .trim()
                                    .to_string();
                                let (tns, tlocal) = reader.resolver().resolve(QName(&v), true);
                                Some((bound(tns)?, tlocal.as_ref().to_string()))
                            });
                        seq.resources.push(RawResource {
                            xsi_type,
                            ..Default::default()
                        });
                    }
                    if depth == 8 && path[6] == "Resource" {
                        if let Some(r) = seq.resources.last_mut() {
                            match local.as_str() {
                                "LeftEye" => r.left = Some(Fields::new()),
                                "RightEye" => r.right = Some(Fields::new()),
                                _ => {}
                            }
                        }
                    }
                    if depth == 6 || depth == 8 || depth == 9 {
                        text_of = Some((depth, local.clone()));
                        text.clear();
                    }
                }
                path.push(local);
            }
            Event::Text(t) => {
                if text_of.is_some() {
                    text.push_str(&quick_xml::escape::unescape(&t).ok()?);
                }
            }
            Event::End(_) => {
                let depth = path.len();
                if let (Some((d, name)), Some(seq)) = (&text_of, open.as_mut()) {
                    if *d == depth {
                        let value = text.trim().to_string();
                        match depth {
                            6 => {
                                seq.fields.insert(name.clone(), value);
                            }
                            8 => {
                                if let Some(r) = seq.resources.last_mut() {
                                    r.fields.insert(name.clone(), value);
                                }
                            }
                            9 => {
                                if let Some(r) = seq.resources.last_mut() {
                                    let eye = match path.get(7).map(String::as_str) {
                                        Some("LeftEye") => r.left.as_mut(),
                                        Some("RightEye") => r.right.as_mut(),
                                        _ => None,
                                    };
                                    if let Some(eye) = eye {
                                        eye.insert(name.clone(), value);
                                    }
                                }
                            }
                            _ => {}
                        }
                        text_of = None;
                    }
                }
                if depth == 5 {
                    if let Some(seq) = open.take() {
                        out.push(seq);
                    }
                }
                path.pop();
            }
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

/// Run the checks of this module.
pub(super) fn validate(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    // §4.3: XML documents are UTF-8: the bytes (when the CPL was read
    // from disk) and the encoding its XML declaration names.
    let found = if cpl.utf16 {
        Some((
            "The CPL is not encoded in UTF-8.",
            "It is encoded in UTF-16".to_string(),
        ))
    } else if cpl.not_utf8 {
        Some((
            "The CPL is not encoded in UTF-8.",
            "It holds bytes that are not UTF-8 text".to_string(),
        ))
    } else {
        cpl.source_xml
            .as_deref()
            .and_then(crate::assetmap::declared_xml_encoding)
            .filter(|e| !e.eq_ignore_ascii_case("UTF-8"))
            .map(|enc| {
                (
                    "The CPL is not declared as UTF-8.",
                    format!("XML declaration encoding=\"{enc}\""),
                )
            })
    };
    if let Some((message, detail)) = found {
        // A declaration of another encoding: the XML declaration, on the
        // first line.
        let mut location = Location::new().with_cpl(cpl.id);
        if !cpl.utf16 && !cpl.not_utf8 {
            location = location.with_line(1, Some(1));
        }
        issues.push(
            ValidationIssue::from_rule(&st2067_2::XmlDocumentNotUtf8, spec_ed, message)
                .with_detail(detail)
                .with_location(location),
        );
    }
    validate_wave_descriptor_items(cpl, spec_ed, issues);
    validate_segment_duration(cpl, spec_ed, issues);
    validate_marker_track_count(cpl, spec_ed, issues);
    let Some(seqs) = cpl.source_xml.as_deref().and_then(raw_sequences) else {
        return;
    };
    validate_timed_text_resource_types(cpl, &seqs, spec_ed, issues);
    validate_ancillary_resource_types(cpl, &seqs, spec_ed, issues);
    validate_cdp_tracks(cpl, &seqs, spec_ed, issues);
    validate_stereo_resources(cpl, &seqs, spec_ed, issues);
}

/// Table 4 (2020): Sample Rate is the Audio Sampling Rate. Table 6: the
/// Reference Audio Alignment Level should be present.
fn validate_wave_descriptor_items(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(edl) = &cpl.essence_descriptor_list else {
        return;
    };
    for ed in &edl.essence_descriptors {
        let Some(wave) = &ed.wave_pcm_descriptor else {
            continue;
        };
        let loc = Location::new().with_cpl(cpl.id).with_path(format!(
            "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]",
            ed.id
        ));
        if st2067_2::SampleRateNotAudioSampleRate.in_edition(spec_ed) {
            if let (Some(sr), Some(asr)) = (wave.sample_rate, wave.audio_sample_rate) {
                if !sr.same_rate(asr) {
                    issues.push(
                        ValidationIssue::from_rule(
                            &st2067_2::SampleRateNotAudioSampleRate,
                            spec_ed,
                            "An audio descriptor gives two different sample rates.",
                        )
                        .with_detail(format!(
                            "WAVEPCMDescriptor {}: SampleRate {sr}, AudioSampleRate {asr}",
                            ed.id
                        ))
                        .with_location(loc.clone()),
                    );
                }
            }
        }
        if wave.reference_audio_alignment_level.is_none() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::ReferenceAudioAlignmentLevelMissing,
                    spec_ed,
                    "An audio descriptor does not give its reference alignment level.",
                )
                .with_detail(format!(
                    "WAVEPCMDescriptor {}: no ReferenceAudioAlignmentLevel; §5.3.5 Table 6",
                    ed.id
                ))
                .with_location(loc),
            );
        }
    }
}

/// The duration of `resources` in Composition Edit Units, as a fraction;
/// `None` without usable edit rates or on overflow.
fn duration_ceu(resources: &[crate::cpl::Resource], cer: EditRate) -> Option<(i128, i128)> {
    fn gcd(a: i128, b: i128) -> i128 {
        if b == 0 {
            a.abs()
        } else {
            gcd(b, a % b)
        }
    }
    let (cn, cd) = (i128::from(cer.numerator), i128::from(cer.denominator));
    if cn == 0 || cd == 0 {
        return None;
    }
    let (mut num, mut den) = (0_i128, 1_i128);
    for r in resources {
        let er = r.edit_rate.unwrap_or(cer);
        let (rn, rd) = (i128::from(er.numerator), i128::from(er.denominator));
        if rn == 0 || rd == 0 {
            return None;
        }
        let dur = match r.source_duration {
            Some(d) => i128::from(d),
            None => i128::from(r.intrinsic_duration) - i128::from(r.entry_point.unwrap_or(0)),
        };
        let repeat = i128::from(r.repeat_count.unwrap_or(1).max(1));
        let (n, d) = (dur * repeat * rd * cn, rn * cd);
        num = num.checked_mul(d)?.checked_add(n.checked_mul(den)?)?;
        den = den.checked_mul(d)?;
        let g = gcd(num, den).max(1);
        num /= g;
        den /= g;
    }
    Some((num, den))
}

/// §6.6: a Segment lasts at least one image frame, i.e. one Composition
/// Edit Unit (§6.4).
fn validate_segment_duration(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(cer) = cpl.edit_rate else {
        return;
    };
    for (idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let Some(seq) = segment.sequence_list.main_image_sequences.first() else {
            continue;
        };
        let Some((num, den)) = duration_ceu(&seq.resource_list.resources, cer) else {
            continue;
        };
        if num < den {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::SegmentShorterThanOneFrame,
                    spec_ed,
                    format!("Segment {} is shorter than one image frame.", idx + 1),
                )
                .with_detail(format!(
                    "Segment {}: Main Image duration {num}/{den} edit units at {cer}",
                    segment.id
                ))
                // The Main Image Sequence that sets the Segment's duration.
                .with_location(Location::cpl_element(
                    cpl.id,
                    format!(
                        "SegmentList/Segment[{}]/SequenceList/*[Id={}]",
                        idx + 1,
                        seq.id
                    ),
                )),
            );
        }
    }
}

/// §6.3.6 (2016, 2020): zero or one Main Marker Virtual Track.
fn validate_marker_track_count(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    if !st2067_2::MainMarkerVirtualTrackCount.in_edition(spec_ed) {
        return;
    }
    let mut tracks: Vec<String> = Vec::new();
    for segment in &cpl.segment_list.segments {
        for seq in &segment.sequence_list.marker_sequences {
            let id = seq.track_id.to_string();
            if !tracks.contains(&id) {
                tracks.push(id);
            }
        }
    }
    if tracks.len() > 1 {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::MainMarkerVirtualTrackCount,
                spec_ed,
                format!(
                    "The composition has {} marker Virtual Tracks; at most one is allowed.",
                    tracks.len()
                ),
            )
            .with_detail(format!("MarkerSequence TrackIds: {}", tracks.join(", ")))
            .with_location(Location::new().with_cpl(cpl.id)),
        );
    }
}

/// Whether `name` is an AncillaryDataSequence (Table 16) or, from 2016, a
/// CDPSequence (Table 17); `Some(true)` for a CDPSequence.
fn ancillary_sequence(name: &str, spec_ed: St2067_2Edition) -> Option<bool> {
    match name {
        "AncillaryDataSequence" => Some(false),
        "CDPSequence" if spec_ed != St2067_2Edition::V2013 => Some(true),
        _ => None,
    }
}

/// The Track Files the AncillaryDataSequence (`false`) and CDPSequence
/// (`true`) Resources of `cpl` reference, as lower-case UUIDs without the
/// `urn:uuid:` prefix, for the §6.3.4 and §6.3.5 checks of the Track
/// Files. Read from the source XML; empty without it.
pub(crate) fn ancillary_track_files(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
) -> Vec<(String, bool, Location)> {
    let Some(seqs) = cpl.source_xml.as_deref().and_then(raw_sequences) else {
        return Vec::new();
    };
    let mut out: Vec<(String, bool, Location)> = Vec::new();
    for seq in seqs.iter().filter(|s| is_core_ns(s.namespace.as_deref())) {
        let Some(cdp) = ancillary_sequence(&seq.name, spec_ed) else {
            continue;
        };
        for (idx, r) in seq.resources.iter().enumerate() {
            // The Resource's Track File, or each eye's, at the eye.
            let eyes = [&r.left, &r.right].into_iter().flatten().map(|f| {
                let at = f
                    .get("Id")
                    .map(|id| id.trim())
                    .filter(|id| !id.is_empty())
                    .map_or_else(
                        || resource_location(cpl, seq, r, idx),
                        |id| {
                            Location::new()
                                .with_cpl(cpl.id)
                                .with_segment(seq.segment)
                                .with_resource_id(id)
                        },
                    );
                (f, at)
            });
            for (fields, at) in
                std::iter::once((&r.fields, resource_location(cpl, seq, r, idx))).chain(eyes)
            {
                if let Some(id) = fields.get("TrackFileId") {
                    let id = id.trim().to_ascii_lowercase();
                    let id = id.strip_prefix("urn:uuid:").unwrap_or(&id).to_string();
                    if !out.iter().any(|(i, c, _)| *i == id && *c == cdp) {
                        out.push((id, cdp, at));
                    }
                }
            }
        }
    }
    out
}

/// The kind of Track File a core Sequence's Resources reference (§6.3.1 to
/// §6.3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoreKind {
    /// MainImageSequence (§6.3.1).
    Image,
    /// MainAudioSequence (§6.3.2).
    Audio,
    /// A Table 14 sequence (§6.3.3).
    TimedText,
}

/// A Resource of a MainImageSequence, MainAudioSequence or Table 14
/// sequence that names a Track File, as written in the CPL.
#[derive(Debug, Clone)]
pub(crate) struct CoreRef {
    /// TrackFileId, lower case without `urn:uuid:`.
    pub track_file_id: String,
    pub kind: CoreKind,
    /// Element name of the Sequence.
    pub sequence: String,
    /// Index of the Segment.
    pub segment: usize,
    /// Id of the Resource, as written.
    pub resource_id: String,
    /// SourceEncoding, lower case without `urn:uuid:`.
    pub source_encoding: Option<String>,
    pub intrinsic_duration: Option<u64>,
    /// EditRate of the Resource, else of the Composition.
    pub edit_rate: Option<(u64, u64)>,
    /// An eye of a stereoscopic Resource (ST 2067-2 Annex C).
    pub eye: bool,
    /// TrackId of the Sequence, lower case without `urn:uuid:`.
    pub track_id: String,
    pub entry_point: Option<u64>,
    pub source_duration: Option<u64>,
    /// How many Resources the Sequence holds in this Segment, of any type.
    pub sequence_resources: usize,
}

fn parse_edit_rate(v: &str) -> Option<(u64, u64)> {
    let mut it = v.split_whitespace();
    let (n, d) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    (it.next().is_none() && d > 0).then_some((n, d))
}

/// The Resources of the MainImageSequence, MainAudioSequence and Table 14
/// sequences of `cpl` that name a Track File, in document order: for a
/// stereoscopic Resource, each of its eyes. Read from the source XML;
/// empty without it.
pub(crate) fn core_track_file_refs(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
) -> Vec<CoreRef> {
    let Some(seqs) = cpl.source_xml.as_deref().and_then(raw_sequences) else {
        return Vec::new();
    };
    let composition_rate = cpl
        .edit_rate
        .filter(|r| r.denominator > 0)
        .map(|r| (u64::from(r.numerator), u64::from(r.denominator)));
    let mut out = Vec::new();
    for seq in seqs.iter().filter(|s| is_core_ns(s.namespace.as_deref())) {
        let kind = match seq.name.as_str() {
            "MainImageSequence" => CoreKind::Image,
            "MainAudioSequence" => CoreKind::Audio,
            n if is_timed_text_sequence(n, spec_ed) => CoreKind::TimedText,
            _ => continue,
        };
        for r in &seq.resources {
            // A stereoscopic Resource names its Track Files in its eyes,
            // each a TrackFileResourceType (ST 2067-2 Annex C).
            let resource_rate = r.fields.get("EditRate").and_then(|v| parse_edit_rate(v));
            let eyes = r.left.iter().chain(r.right.iter()).map(|f| (f, true));
            for (f, eye) in std::iter::once((&r.fields, false)).chain(eyes) {
                let Some(id) = f.get("TrackFileId") else {
                    continue;
                };
                out.push(CoreRef {
                    track_file_id: normalise_uuid(id),
                    kind,
                    sequence: seq.name.clone(),
                    segment: seq.segment,
                    resource_id: f
                        .get("Id")
                        .map(|v| v.trim().to_string())
                        .unwrap_or_default(),
                    source_encoding: f.get("SourceEncoding").map(|v| normalise_uuid(v)),
                    intrinsic_duration: f
                        .get("IntrinsicDuration")
                        .and_then(|v| v.trim().parse().ok()),
                    edit_rate: f
                        .get("EditRate")
                        .and_then(|v| parse_edit_rate(v))
                        .or(resource_rate)
                        .or(composition_rate),
                    eye,
                    track_id: seq.field("TrackId").unwrap_or_default(),
                    entry_point: f.get("EntryPoint").and_then(|v| v.trim().parse().ok()),
                    source_duration: f.get("SourceDuration").and_then(|v| v.trim().parse().ok()),
                    sequence_resources: seq.resources.len(),
                });
            }
        }
    }
    out
}

/// 2013, 2016 Annex E; 2020 Annex D: a timed text Sequence that plays no
/// content in a Segment should hold a single Resource there. `timing`
/// gives the active intervals of the document of a Track File (by
/// [`CoreRef::track_file_id`]) when they were read and apply in this
/// edition. A Sequence is judged only when every one of its Resources
/// references a Track File whose document was read.
pub(crate) fn sparse_timed_text_issues<'a>(
    cpl: &CompositionPlaylist,
    refs: &[CoreRef],
    timing: &dyn Fn(&str) -> Option<&'a crate::mxf::ttml_timing::Timing>,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let rule = &st2067_2::SparseTimedTextNotSingleResource;
    if !rule.in_edition(spec_ed) {
        return Vec::new();
    }
    let annex = if spec_ed == St2067_2Edition::V2020 {
        "D"
    } else {
        "E"
    };
    // The timed text Sequences, by Segment, element name and TrackId, in
    // document order.
    type Key<'k> = (usize, &'k str, &'k str);
    let mut groups: Vec<(Key, Vec<&CoreRef>)> = Vec::new();
    for r in refs.iter().filter(|r| r.kind == CoreKind::TimedText) {
        let key = (r.segment, r.sequence.as_str(), r.track_id.as_str());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(r),
            None => groups.push((key, vec![r])),
        }
    }
    let mut out = Vec::new();
    for ((segment, sequence, track_id), rs) in groups {
        if rs.len() < 2 || rs.len() != rs[0].sequence_resources {
            continue;
        }
        // Whether a Resource plays content; `None` when that is not known.
        let plays = |r: &CoreRef| -> Option<bool> {
            let t = timing(&r.track_file_id)?;
            let (n, d) = r.edit_rate.filter(|(n, d)| *n > 0 && *d > 0)?;
            let entry = r.entry_point.unwrap_or(0);
            let duration = r
                .source_duration
                .or_else(|| r.intrinsic_duration?.checked_sub(entry))?;
            let secs = |units: u64| units as f64 * d as f64 / n as f64;
            Some(t.shows_content_in(secs(entry), secs(entry.saturating_add(duration))))
        };
        let mut known = true;
        let mut any = false;
        for r in &rs {
            match plays(r) {
                Some(p) => any |= p,
                None => known = false,
            }
        }
        if !known || any {
            continue;
        }
        let ids: Vec<&str> = rs.iter().map(|r| r.resource_id.as_str()).collect();
        out.push(
            ValidationIssue::from_rule(
                rule,
                spec_ed,
                format!(
                    "A timed text track shows nothing in segment {}, yet plays {} resources there.",
                    segment + 1,
                    rs.len()
                ),
            )
            .with_suggestion(
                "Play one Resource there, from a timed text track file with an empty timeline.",
            )
            .with_detail(format!(
                "{sequence} (TrackId urn:uuid:{track_id}) in Segment {} has {} Resources ({}), \
                 and no text or image of their documents is active in the stretch each one \
                 plays; Annex {annex} recommends one Resource there, whose asset carries no \
                 content for the length of the Segment",
                segment + 1,
                rs.len(),
                ids.join(", ")
            ))
            // At the first Resource of the Sequence.
            .with_location(
                Location::new()
                    .with_cpl(cpl.id)
                    .with_segment(segment)
                    .with_resource_id(rs[0].resource_id.clone()),
            ),
        );
    }
    out
}

/// §6.3.4, and 2016, 2020 §6.3.5: the Resources of AncillaryDataSequence
/// and CDPSequence elements are of TrackFileResourceType. A type of the
/// CPL namespace other than TrackFileResourceType is reported; a type of
/// another namespace may derive from it. The Track Files they reference
/// are checked when they are read (`mxf::ancillary`).
fn validate_ancillary_resource_types(
    cpl: &CompositionPlaylist,
    seqs: &[RawSequence],
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_ns = cpl.namespace.to_string();
    for seq in seqs.iter().filter(|s| is_core_ns(s.namespace.as_deref())) {
        let Some(cdp) = ancillary_sequence(&seq.name, spec_ed) else {
            continue;
        };
        let (rule, what) = if cdp {
            (
                &st2067_2::CDPResourceNotAncillaryTrackFile,
                "caption data (CDP)",
            )
        } else {
            (
                &st2067_2::AncillaryResourceNotAncillaryTrackFile,
                "ancillary data",
            )
        };
        for (idx, r) in seq.resources.iter().enumerate() {
            let Some((ns, local)) = &r.xsi_type else {
                continue;
            };
            if *ns == cpl_ns && local != "TrackFileResourceType" {
                issues.push(
                    ValidationIssue::from_rule(
                        rule,
                        spec_ed,
                        format!(
                            "An {what} Resource in segment {} does not reference a track file.",
                            seq.segment + 1
                        ),
                    )
                    .with_detail(format!(
                        "{} Resource {} is a {local}, not a TrackFileResourceType",
                        seq.name,
                        idx + 1
                    ))
                    .with_location(resource_location(cpl, seq, r, idx)),
                );
            }
        }
    }
}

/// The Resources of the `ns` / `name` sequences of `cpl` whose `xsi:type`
/// is a type of the CPL namespace other than TrackFileResourceType: the
/// sequence's Id text, the Resource's position (from 1), its type and its
/// location. A type of another namespace may derive from
/// TrackFileResourceType and is not listed. Empty without the source XML or
/// when it cannot be read.
pub(super) fn resources_not_track_file(
    cpl: &CompositionPlaylist,
    ns: &str,
    name: &str,
) -> Vec<(String, usize, String, Location)> {
    let Some(seqs) = cpl.source_xml.as_deref().and_then(raw_sequences) else {
        return Vec::new();
    };
    let cpl_ns = cpl.namespace.to_string();
    let mut out = Vec::new();
    for seq in seqs
        .iter()
        .filter(|s| s.name == name && s.namespace.as_deref() == Some(ns))
    {
        for (idx, r) in seq.resources.iter().enumerate() {
            let Some((type_ns, local)) = &r.xsi_type else {
                continue;
            };
            if *type_ns == cpl_ns && local != "TrackFileResourceType" {
                let seq_id = seq.fields.get("Id").map_or("", |v| v.trim()).to_string();
                out.push((
                    seq_id,
                    idx + 1,
                    local.clone(),
                    resource_location(cpl, seq, r, idx),
                ));
            }
        }
    }
    out
}

/// §6.3.3: the Resources of a timed text Virtual Track are of
/// TrackFileResourceType. A type of the CPL namespace other than
/// TrackFileResourceType is reported; a type of another namespace may
/// derive from it.
fn validate_timed_text_resource_types(
    cpl: &CompositionPlaylist,
    seqs: &[RawSequence],
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_ns = cpl.namespace.to_string();
    for seq in seqs {
        if !is_timed_text_sequence(&seq.name, spec_ed) || !is_core_ns(seq.namespace.as_deref()) {
            continue;
        }
        for (idx, r) in seq.resources.iter().enumerate() {
            let Some((ns, local)) = &r.xsi_type else {
                continue;
            };
            if *ns == cpl_ns && local != "TrackFileResourceType" {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::TimedTextResourceNotTrackFile,
                        spec_ed,
                        format!(
                            "A timed text Resource in segment {} does not reference a track file.",
                            seq.segment + 1
                        ),
                    )
                    .with_detail(format!(
                        "{} Resource {} is a {local}, not a TrackFileResourceType",
                        seq.name,
                        idx + 1
                    ))
                    .with_location(resource_location(cpl, seq, r, idx)),
                );
            }
        }
    }
}

/// §6.3.5 (2016, 2020): ParentTrackID names a timed text Virtual Track, and
/// each track of captions for the hearing impaired has at most one CDP
/// Virtual Track.
fn validate_cdp_tracks(
    cpl: &CompositionPlaylist,
    seqs: &[RawSequence],
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    if !st2067_2::CDPParentTrackIdNotTimedText.in_edition(spec_ed) {
        return;
    }
    let is_core = |s: &RawSequence| is_core_ns(s.namespace.as_deref());
    let timed_text: HashSet<String> = seqs
        .iter()
        .filter(|s| is_core(s) && is_timed_text_sequence(&s.name, spec_ed))
        .filter_map(|s| s.field("TrackId"))
        .collect();
    let captions: HashSet<String> = seqs
        .iter()
        .filter(|s| is_core(s) && s.name == "HearingImpairedCaptionsSequence")
        .filter_map(|s| s.field("TrackId"))
        .collect();
    let loc = Location::new().with_cpl(cpl.id);
    let mut reported: HashSet<String> = HashSet::new();
    // CDP TrackIds per parent caption track, first seen first.
    let mut per_parent: Vec<(String, Vec<String>)> = Vec::new();
    // The first Sequence of each CDP Virtual Track (its segment and Id).
    let mut first_sequence: HashMap<String, Location> = HashMap::new();
    for seq in seqs
        .iter()
        .filter(|s| is_core(s) && s.name == "CDPSequence")
    {
        let Some(parent) = seq.field("ParentTrackID") else {
            continue;
        };
        let track = seq.field("TrackId").unwrap_or_default();
        let at = {
            let l = loc.clone().with_segment(seq.segment);
            match seq.fields.get("Id").map(|v| v.trim()) {
                Some(id) if !id.is_empty() => l.with_sequence(id.to_string()),
                _ => l,
            }
        };
        first_sequence
            .entry(track.clone())
            .or_insert_with(|| at.clone());
        if !timed_text.contains(&parent) {
            if reported.insert(track.clone()) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::CDPParentTrackIdNotTimedText,
                        spec_ed,
                        "A caption data Virtual Track does not point to a timed text Virtual Track.",
                    )
                    .with_detail(format!(
                        "CDPSequence TrackId urn:uuid:{track}: ParentTrackID urn:uuid:{parent} is \
                         not the TrackId of a timed text Virtual Track"
                    ))
                    .with_location(at),
                );
            }
            continue;
        }
        if !captions.contains(&parent) {
            continue;
        }
        match per_parent.iter_mut().find(|(p, _)| *p == parent) {
            Some((_, tracks)) => {
                if !tracks.contains(&track) {
                    tracks.push(track);
                }
            }
            None => per_parent.push((parent, vec![track])),
        }
    }
    for (parent, tracks) in per_parent.into_iter().filter(|(_, t)| t.len() > 1) {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::CDPVirtualTrackCount,
                spec_ed,
                format!(
                    "A caption Virtual Track has {} caption data Virtual Tracks; at most one is allowed.",
                    tracks.len()
                ),
            )
            .with_detail(format!(
                "Timed text track urn:uuid:{parent}; CDP TrackIds {}",
                tracks
                    .iter()
                    .map(|t| format!("urn:uuid:{t}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
            // The CDP Virtual Track one too many.
            .with_location(
                tracks
                    .last()
                    .and_then(|t| first_sequence.get(t))
                    .cloned()
                    .unwrap_or_else(|| loc.clone()),
            ),
        );
    }
}

/// Annex D (2013, 2016) / Annex C (2020): a stereoscopic Resource is two
/// Track Files; it and its eyes share SourceDuration (2013) / SourceDuration
/// and EditRate (2016, 2020), and each eye has a RepeatCount of 1 (2016,
/// 2020).
fn validate_stereo_resources(
    cpl: &CompositionPlaylist,
    seqs: &[RawSequence],
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cer = cpl.edit_rate;
    let duration = |f: &Fields| -> Option<i128> {
        let num = |k: &str| f.get(k).and_then(|v| v.trim().parse::<i128>().ok());
        num("SourceDuration")
            .or_else(|| Some(num("IntrinsicDuration")? - num("EntryPoint").unwrap_or(0)))
    };
    let rate = |f: &Fields| -> Option<EditRate> {
        match f.get("EditRate") {
            Some(v) => EditRate::parse(v).ok(),
            None => cer,
        }
    };
    let since_2016 = spec_ed != St2067_2Edition::V2013;
    // The eye each Track File is first used as, and by which Resource; and
    // the Track Files already reported as used as both eyes.
    let mut eye_of: HashMap<String, (&'static str, String)> = HashMap::new();
    let mut both_eyes: HashSet<String> = HashSet::new();
    for seq in seqs {
        for (idx, r) in seq.resources.iter().enumerate() {
            let (Some(left), Some(right)) = (&r.left, &r.right) else {
                continue;
            };
            let loc = resource_location(cpl, seq, r, idx);
            let id = r.fields.get("Id").cloned().unwrap_or_default();
            let mut problems: Vec<String> = Vec::new();
            // The first eye that does not match, where it is reported.
            let mut first_off: Option<&Fields> = None;
            for (eye, f) in [("LeftEye", left), ("RightEye", right)] {
                let before = problems.len();
                let (d, de) = (duration(&r.fields), duration(f));
                if d.is_some() && de.is_some() && d != de {
                    problems.push(format!(
                        "{eye} SourceDuration {} differs from the Resource's {}",
                        de.unwrap_or_default(),
                        d.unwrap_or_default()
                    ));
                }
                if since_2016 {
                    if let (Some(a), Some(b)) = (rate(&r.fields), rate(f)) {
                        if !a.same_rate(b) {
                            problems.push(format!(
                                "{eye} EditRate {b} differs from the Resource's {a}"
                            ));
                        }
                    }
                    if let Some(rc) = f.get("RepeatCount") {
                        if rc.trim() != "1" {
                            problems.push(format!("{eye} RepeatCount is {}", rc.trim()));
                        }
                    }
                }
                if problems.len() > before && first_off.is_none() {
                    first_off = Some(f);
                }
            }
            let eye_loc = first_off
                .and_then(|f| f.get("Id"))
                .map(|id| id.trim())
                .filter(|id| !id.is_empty())
                .map_or_else(
                    || loc.clone(),
                    |id| {
                        Location::new()
                            .with_cpl(cpl.id)
                            .with_segment(seq.segment)
                            .with_resource_id(id)
                    },
                );
            if !problems.is_empty() {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::StereoResourceTiming,
                        spec_ed,
                        format!(
                            "The left and right eye of a stereoscopic Resource in segment {} do not \
                             match its timing.",
                            seq.segment + 1
                        ),
                    )
                    .with_detail(format!("Resource {id}: {}", problems.join("; ")))
                    .with_location(eye_loc),
                );
            }
            let tf = |f: &Fields| f.get("TrackFileId").map(|v| normalise_uuid(v));
            // Annex D / C: the Track File of LeftEye holds the left eye's
            // views and that of RightEye the right eye's, so a Track File
            // is one eye throughout the Composition. Both eyes of one
            // Resource on one Track File is StereoEyesSameTrackFile.
            let same = tf(left).is_some() && tf(left) == tf(right);
            for (eye, f) in [("LeftEye", left), ("RightEye", right)] {
                let Some(t) = tf(f) else {
                    continue;
                };
                if same && eye == "RightEye" {
                    continue;
                }
                match eye_of.get(&t) {
                    None => {
                        eye_of.insert(t, (eye, id.clone()));
                    }
                    Some((first_eye, first_res)) if *first_eye != eye => {
                        if both_eyes.insert(t.clone()) {
                            issues.push(
                                ValidationIssue::from_rule(
                                    &st2067_2::StereoTrackFileBothEyes,
                                    spec_ed,
                                    format!(
                                        "A track file is the {} of one stereoscopic Resource and \
                                         the {eye} of another (segment {}).",
                                        if *first_eye == "LeftEye" {
                                            "left eye"
                                        } else {
                                            "right eye"
                                        },
                                        seq.segment + 1
                                    ),
                                )
                                .with_detail(format!(
                                    "TrackFileId urn:uuid:{t}: {first_eye} of Resource {first_res}, \
                                     {eye} of Resource {id}"
                                ))
                                .with_location(loc.clone()),
                            );
                        }
                    }
                    Some(_) => {}
                }
            }
            if let (Some(l), Some(rt)) = (tf(left), tf(right)) {
                if l == rt {
                    issues.push(
                        ValidationIssue::from_rule(
                            &st2067_2::StereoEyesSameTrackFile,
                            spec_ed,
                            format!(
                                "Both eyes of a stereoscopic Resource in segment {} use the same \
                                 track file.",
                                seq.segment + 1
                            ),
                        )
                        .with_detail(format!(
                            "Resource {id}: LeftEye and RightEye TrackFileId urn:uuid:{l}"
                        ))
                        .with_location(loc),
                    );
                }
            }
        }
    }

    // §6.3.1: when the image of the Composition is stereoscopic, each
    // MainImageSequence plays StereoImageTrackFileResourceType Resources.
    // Reported: a segment whose MainImageSequence plays only plain
    // Resources while another segment's plays stereoscopic ones (a
    // Sequence that mixes the two is ST 2067-3 ResourceTypeMixed).
    let is_stereo = |r: &RawResource| r.left.is_some() || r.right.is_some();
    let main: Vec<&RawSequence> = seqs
        .iter()
        .filter(|s| s.name == "MainImageSequence")
        .collect();
    let stereo_segments: Vec<usize> = main
        .iter()
        .filter(|s| s.resources.iter().any(is_stereo))
        .map(|s| s.segment + 1)
        .collect();
    if stereo_segments.is_empty() {
        return;
    }
    let segments = stereo_segments
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    for seq in main {
        if seq.resources.is_empty() || seq.resources.iter().any(is_stereo) {
            continue;
        }
        let eyes: Vec<String> = seq
            .resources
            .iter()
            .filter_map(|r| r.fields.get("TrackFileId").map(|v| normalise_uuid(v)))
            .filter(|t| eye_of.contains_key(t))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|t| format!("urn:uuid:{t}"))
            .collect();
        let also_eye = if eyes.is_empty() {
            String::new()
        } else {
            format!(
                "; {} also an eye of a stereoscopic Resource",
                if eyes.len() == 1 {
                    format!("Track File {} is", eyes[0])
                } else {
                    format!("Track Files {} are", eyes.join(", "))
                }
            )
        };
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::MonoscopicResourceInStereoscopicComposition,
                spec_ed,
                format!(
                    "Segment {} plays plain image Resources, but the image of the Composition is \
                     stereoscopic elsewhere.",
                    seq.segment + 1
                ),
            )
            .with_detail(format!(
                "MainImageSequence of segment {}: {} TrackFileResourceType Resource(s); \
                 StereoImageTrackFileResourceType Resources in segment {segments}{also_eye}",
                seq.segment + 1,
                seq.resources.len()
            ))
            .with_location(resource_location(cpl, seq, &seq.resources[0], 0)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_narrative_is_a_timed_text_sequence_in_2020_only() {
        for ed in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
            assert!(!is_timed_text_sequence("ForcedNarrativeSequence", ed));
            assert!(is_timed_text_sequence("SubtitlesSequence", ed));
        }
        assert!(is_timed_text_sequence(
            "ForcedNarrativeSequence",
            St2067_2Edition::V2020
        ));
    }
}
