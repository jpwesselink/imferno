//! ST 2067-5 (IMF Essence Component) constraints on the header metadata of
//! a Track File, read from the RegXML of `mxf::metadata`:
//!
//! - **§5.1.3** and the §5.3 Material Package constraint: one essence track
//!   in the file package and in the material package.
//! - **§5.1.7** / §5.1.1 item 3: picture essence is frame wrapped.
//! - **§5.1.1 item 13**: the primary package is the top-level file package.
//! - **§5.3** header metadata constraints: one material package and one
//!   top-level file package in the Content Storage, one Essence Container
//!   Data entry with BodySID and IndexSID, a material package compliant
//!   with OP1a (one Source Clip as long as the file package, ST 377-1
//!   §8.3.1), the edit rate of the essence tracks, the essence descriptor,
//!   the Multiple Descriptor, Network and Text Locators.
//! - **§5.2.2**: one essence container label in the Preface.
//!
//! [`check_header_sets`] applies ST 377-1 §9.1, §9.5.1, Annex A.2 and
//! Annex B.6 to the local sets of the header metadata.
//!
//! In RegXML (AAF names) BodySID is `EssenceStreamID`, IndexSID
//! `IndexStreamID`, a track's data definition the `ComponentDataDefinition`
//! of its Sequence.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use quick_xml::events::Event;
use regxml_dict::{ClassDefinition, Definition, DefinitionResolver, MetaDictionary};
use smpte_klv::{KlvStream, LocalSet};
use smpte_mxf::{is_fill_item, PartitionPack, PrimerPack};
use smpte_types::Auid;

use crate::catalogue::st2067_5::{self, St2067_5Edition};
use crate::catalogue::st377_1::{self, St377_1Edition};
use crate::diagnostics::rule::Rule;
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::partitions::Wrapping;

/// Longest element text kept; the values read here are ULs, UMIDs and
/// numbers.
const MAX_TEXT: usize = 256;

/// What a track's data definition says it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Picture,
    Sound,
    Data,
    Other,
}

/// From a data definition UL: 060e2b34.0401010x.01030202.0x for picture
/// (01), sound (02) and data (03).
fn kind_of(data_def: &str) -> Kind {
    crate::mxf::audio_mca::parse_ul_bytes(data_def).map_or(Kind::Other, |ul| kind_of_ul(&ul))
}

/// [`kind_of`] on the bytes of the data definition UL.
fn kind_of_ul(ul: &[u8; 16]) -> Kind {
    if ul[8..12] == [0x01, 0x03, 0x02, 0x02] {
        match ul[12] {
            0x01 => Kind::Picture,
            0x02 => Kind::Sound,
            0x03 => Kind::Data,
            _ => Kind::Other,
        }
    } else {
        Kind::Other
    }
}

#[derive(Debug, Default, Clone)]
struct Track {
    /// The set's class (its element name) and InstanceID.
    class: String,
    instance: Option<String>,
    /// InstanceID of the Sequence (or Source Clip) that is its segment.
    sequence: Option<String>,
    /// InstanceID of the first Source Clip of that Sequence.
    clip: Option<String>,
    timeline: bool,
    data_def: Option<String>,
    edit_rate: Option<String>,
    /// Duration of the Sequence on the track.
    duration: Option<String>,
    /// Source Clips in the Sequence on the track (or the Source Clip that
    /// is the track segment itself).
    clips: usize,
    /// Duration of the first of those Source Clips.
    clip_duration: Option<String>,
    /// SourcePackageID of the Source Clips on the track.
    sources: Vec<String>,
    /// A Static Track.
    is_static: bool,
    /// A DM Segment on the track has the Cryptographic Framework.
    crypto_framework: bool,
}

impl Track {
    fn kind(&self) -> Kind {
        self.data_def.as_deref().map_or(Kind::Other, kind_of)
    }

    fn is_essence(&self) -> bool {
        self.timeline && self.kind() != Kind::Other
    }
}

#[derive(Debug, Default, Clone)]
struct Descriptor {
    /// The set's class (its element name) and InstanceID.
    class: String,
    instance: Option<String>,
    sample_rate: Option<String>,
    audio_sample_rate: Option<String>,
    container: Option<String>,
    /// ContainerDuration (RegXML EssenceLength).
    container_duration: Option<String>,
    /// FrameLayout is SeparateFields: two fields per content package.
    separate_fields: bool,
}

#[derive(Debug, Default, Clone)]
struct Package {
    instance: Option<String>,
    material: bool,
    id: Option<String>,
    tracks: Vec<Track>,
    descriptor: Option<Descriptor>,
}

#[derive(Debug, Default, Clone)]
struct EssenceData {
    instance: Option<String>,
    body_sid: Option<String>,
    index_sid: Option<String>,
    /// Linked Package UID.
    linked: Option<String>,
}

/// What the walk found in the header metadata.
#[derive(Debug, Default)]
pub struct HeaderFacts {
    primary_package: Option<String>,
    packages: Vec<Package>,
    /// SourcePackageID of the Source Clips on the essence tracks of the
    /// material package (not the DM Source Clips of its DM tracks).
    referenced: Vec<String>,
    essence_data: Vec<EssenceData>,
    multiple_descriptor: bool,
    vbi: bool,
    anc: bool,
    locators: Vec<String>,
    /// Sets on Timeline Tracks whose Duration is -1 (element names and
    /// InstanceIDs).
    unknown_durations: Vec<(String, Option<String>)>,
    /// Identification sets found.
    identifications: usize,
    /// This Generation UID of each Identification set.
    generations: Vec<String>,
    /// (set, value) of each Generation UID of a set.
    linked_generations: Vec<(String, String)>,
    /// InstanceID of the Preface and of the Content Storage.
    preface: Option<String>,
    content_storage: Option<String>,
    /// The items of each MPEG Video Descriptor (element names).
    mpeg: Vec<Vec<String>>,
    /// The essence container labels: the Preface EssenceContainers and
    /// the Essence Container of every descriptor.
    labels: Vec<String>,
    /// The Preface EssenceContainers alone.
    preface_labels: Vec<String>,
    /// Static Tracks found.
    static_tracks: usize,
    /// An ISXD Data Essence Descriptor is present.
    isxd: bool,
    /// The DM Framework of each DM Segment: the element name of its set, or
    /// `None` when the set is not in the SMPTE registers imferno reads the
    /// header metadata with (RegXML leaves the element empty).
    dm_frameworks: Vec<Option<String>>,
    /// The Preface DescriptiveSchemes labels.
    dm_schemes: Vec<String>,
}

impl HeaderFacts {
    fn top_level(&self) -> impl Iterator<Item = &Package> {
        self.packages.iter().filter(|p| {
            !p.material
                && p.id.as_ref().is_some_and(|id| {
                    self.referenced
                        .iter()
                        .any(|r| r.trim().eq_ignore_ascii_case(id.trim()))
                })
        })
    }
}

/// Walk the RegXML once. Unknown or malformed parts end the walk early
/// with what was collected.
pub fn analyse(regxml: &str) -> HeaderFacts {
    let mut out = HeaderFacts::default();
    let mut stack: Vec<String> = Vec::new();
    // The InstanceID of each open element, once read (a set's InstanceID
    // comes before its other items).
    let mut ids: Vec<Option<String>> = Vec::new();
    let mut text = String::new();
    let mut package: Option<Package> = None;
    let mut track: Option<Track> = None;
    let mut essence_data: Option<EssenceData> = None;
    let mut reader = quick_xml::Reader::from_str(regxml);

    // Name of the element `n` levels above the current one (0: itself).
    fn up(stack: &[String], n: usize) -> &str {
        stack
            .len()
            .checked_sub(n + 1)
            .and_then(|i| stack.get(i))
            .map_or("", String::as_str)
    }

    let start = |name: &str,
                 stack: &Vec<String>,
                 package: &mut Option<Package>,
                 track: &mut Option<Track>,
                 essence_data: &mut Option<EssenceData>,
                 out: &mut HeaderFacts| {
        let parent = stack.last().map_or("", String::as_str);
        match name {
            "MaterialPackage" | "SourcePackage" if parent == "Packages" => {
                *package = Some(Package {
                    material: name == "MaterialPackage",
                    ..Package::default()
                });
            }
            "TimelineTrack" | "EventTrack" | "StaticTrack" if parent == "PackageTracks" => {
                if name == "StaticTrack" {
                    out.static_tracks += 1;
                }
                *track = Some(Track {
                    class: name.to_string(),
                    timeline: name == "TimelineTrack",
                    is_static: name == "StaticTrack",
                    ..Track::default()
                });
            }
            "EssenceData" => *essence_data = Some(EssenceData::default()),
            "SourceClip"
                if parent == "TrackSegment"
                    || (parent == "ComponentObjects"
                        && up(stack, 1) == "Sequence"
                        && up(stack, 2) == "TrackSegment") =>
            {
                if let Some(t) = track.as_mut() {
                    t.clips += 1;
                }
            }
            "MultipleDescriptor" => out.multiple_descriptor = true,
            "VBIDataDescriptor" => out.vbi = true,
            "ANCDataDescriptor" => out.anc = true,
            "NetworkLocator" | "TextLocator" => out.locators.push(name.to_string()),
            "Identification" if parent == "IdentificationList" => out.identifications += 1,
            "MPEGVideoDescriptor" => out.mpeg.push(Vec::new()),
            "ISXDDataEssenceDescriptor" => out.isxd = true,
            "DescriptiveFrameworkObject" if parent == "DescriptiveMarker" => {
                out.dm_frameworks.push(None);
            }
            _ => {}
        }
        if parent == "DescriptiveFrameworkObject" {
            if let Some(f) = out.dm_frameworks.last_mut() {
                f.get_or_insert_with(|| name.to_string());
            }
            if name == "CryptographicFramework" {
                if let Some(t) = track.as_mut() {
                    t.crypto_framework = true;
                }
            }
        }
        if parent == "MPEGVideoDescriptor" {
            if let Some(items) = out.mpeg.last_mut() {
                items.push(name.to_string());
            }
        }
        if parent == "EssenceDescription" {
            if let Some(p) = package.as_mut() {
                p.descriptor.get_or_insert_with(|| Descriptor {
                    class: name.to_string(),
                    ..Descriptor::default()
                });
            }
        }
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().into_inner().to_string();
                start(
                    &name,
                    &stack,
                    &mut package,
                    &mut track,
                    &mut essence_data,
                    &mut out,
                );
                stack.push(name);
                ids.push(None);
                text.clear();
            }
            Ok(Event::Empty(e)) => {
                let name = e.local_name().into_inner().to_string();
                start(
                    &name,
                    &stack,
                    &mut package,
                    &mut track,
                    &mut essence_data,
                    &mut out,
                );
            }
            Ok(Event::Text(t)) => {
                if text.len() < MAX_TEXT {
                    let s: &str = &t;
                    text.extend(s.chars().take(MAX_TEXT - text.len()));
                }
            }
            Ok(Event::End(_)) => {
                let name = stack.pop().unwrap_or_default();
                ids.pop();
                let value = text.trim().to_string();
                text.clear();
                let parent = up(&stack, 0);
                // The InstanceID of the set this item is of.
                let parent_id = ids.last().cloned().flatten();
                match name.as_str() {
                    "InstanceID" => {
                        let id = value.to_ascii_lowercase();
                        if let Some(slot) = ids.last_mut() {
                            *slot = Some(id.clone());
                        }
                        let id = Some(id);
                        match parent {
                            "Preface" if stack.len() == 1 => out.preface = id,
                            "ContentStorage" => out.content_storage = id,
                            "MaterialPackage" | "SourcePackage" if up(&stack, 1) == "Packages" => {
                                if let Some(p) = package.as_mut() {
                                    p.instance = id;
                                }
                            }
                            "TimelineTrack" | "EventTrack" | "StaticTrack"
                                if up(&stack, 1) == "PackageTracks" =>
                            {
                                if let Some(t) = track.as_mut() {
                                    t.instance = id;
                                }
                            }
                            "EssenceData" => {
                                if let Some(d) = essence_data.as_mut() {
                                    d.instance = id;
                                }
                            }
                            _ if up(&stack, 1) == "EssenceDescription" => {
                                if let Some(d) =
                                    package.as_mut().and_then(|p| p.descriptor.as_mut())
                                {
                                    if d.instance.is_none() {
                                        d.instance = id;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    "PrimaryPackage" if parent == "Preface" => out.primary_package = Some(value),
                    "PackageID" if matches!(parent, "MaterialPackage" | "SourcePackage") => {
                        if let Some(p) = package.as_mut() {
                            p.id = Some(value);
                        }
                    }
                    "SourcePackageID" if parent == "SourceClip" => {
                        if let Some(t) = track.as_mut() {
                            t.sources.push(value);
                        }
                    }
                    "ComponentDataDefinition" if up(&stack, 1) == "TrackSegment" => {
                        if let Some(t) = track.as_mut() {
                            t.data_def.get_or_insert(value);
                            if t.sequence.is_none() {
                                t.sequence = parent_id.clone();
                            }
                        }
                    }
                    "ComponentLength" if matches!(parent, "Sequence" | "SourceClip") => {
                        if let Some(t) = track.as_mut() {
                            if parent == "Sequence" && up(&stack, 1) == "TrackSegment" {
                                t.duration = Some(value.clone());
                            }
                            let in_track_sequence = up(&stack, 1) == "TrackSegment"
                                || (up(&stack, 1) == "ComponentObjects"
                                    && up(&stack, 3) == "TrackSegment");
                            if parent == "SourceClip" && in_track_sequence {
                                t.clip_duration.get_or_insert_with(|| value.clone());
                                if t.clip.is_none() {
                                    t.clip = parent_id.clone();
                                }
                            }
                            if t.timeline && value == "-1" {
                                out.unknown_durations
                                    .push((parent.to_string(), parent_id.clone()));
                            }
                        }
                    }
                    "GenerationID" if parent == "Identification" => out.generations.push(value),
                    "LinkedGenerationID" => {
                        out.linked_generations.push((parent.to_string(), value));
                    }
                    "AUID" if parent == "EssenceContainers" && up(&stack, 1) == "Preface" => {
                        out.preface_labels.push(value.clone());
                        out.labels.push(value);
                    }
                    "AUID" if parent == "DescriptiveSchemes" && up(&stack, 1) == "Preface" => {
                        out.dm_schemes.push(value);
                    }
                    // A reference to a set the file does not hold is written
                    // as the UUID: not a framework of an unknown scheme.
                    "DescriptiveFrameworkObject"
                        if parent == "DescriptiveMarker" && !value.is_empty() =>
                    {
                        if out.dm_frameworks.last().is_some_and(Option::is_none) {
                            out.dm_frameworks.pop();
                        }
                    }
                    "EditRate" if parent.ends_with("Track") => {
                        if let Some(t) = track.as_mut() {
                            t.edit_rate = Some(value);
                        }
                    }
                    "FrameLayout" if up(&stack, 1) == "EssenceDescription" => {
                        if let Some(d) = package.as_mut().and_then(|p| p.descriptor.as_mut()) {
                            d.separate_fields = value.trim() == "SeparateFields";
                        }
                    }
                    "SampleRate" | "AudioSampleRate" | "ContainerFormat" | "EssenceLength"
                        if up(&stack, 1) == "EssenceDescription" =>
                    {
                        if let Some(d) = package.as_mut().and_then(|p| p.descriptor.as_mut()) {
                            match name.as_str() {
                                "SampleRate" => d.sample_rate = Some(value),
                                "EssenceLength" => d.container_duration = Some(value),
                                "ContainerFormat" => {
                                    out.labels.push(value.clone());
                                    d.container = Some(value);
                                }
                                _ => d.audio_sample_rate = Some(value),
                            }
                        }
                    }
                    "ContainerFormat" => out.labels.push(value),
                    "LinkedPackageID" if parent == "EssenceData" => {
                        if let Some(d) = essence_data.as_mut() {
                            d.linked = Some(value);
                        }
                    }
                    "EssenceStreamID" | "IndexStreamID" if parent == "EssenceData" => {
                        if let Some(d) = essence_data.as_mut() {
                            if name == "EssenceStreamID" {
                                d.body_sid = Some(value);
                            } else {
                                d.index_sid = Some(value);
                            }
                        }
                    }
                    "TimelineTrack" | "EventTrack" | "StaticTrack" if parent == "PackageTracks" => {
                        if let (Some(p), Some(mut t)) = (package.as_mut(), track.take()) {
                            if p.material && t.is_essence() {
                                out.referenced.append(&mut t.sources);
                            }
                            p.tracks.push(t);
                        }
                    }
                    "MaterialPackage" | "SourcePackage" if parent == "Packages" => {
                        if let Some(p) = package.take() {
                            out.packages.push(p);
                        }
                    }
                    "EssenceData" => {
                        if let Some(d) = essence_data.take() {
                            out.essence_data.push(d);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    out
}

/// A set by its class and, when known, its InstanceID (see
/// `Location::mxf_set`).
fn named(class: &str, instance: Option<&str>) -> String {
    match instance {
        Some(id) => format!("{class}[InstanceID={id}]"),
        None => class.to_string(),
    }
}

/// Two package IDs (UMID URNs) name the same package.
fn same_id(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// The zero UMID a Source Clip uses for "no source".
fn is_zero_umid(id: &str) -> bool {
    let hex = id.trim().trim_start_matches("urn:smpte:umid:");
    !hex.is_empty() && hex.chars().all(|c| c == '0' || c == '.')
}

/// The Generic Container multiple-wrappings label
/// (060e2b34.0401010x.0d010301.027f01xx), which names no essence container
/// of its own.
pub(crate) fn is_multiple_wrappings(label: &str) -> bool {
    crate::mxf::audio_mca::parse_ul_bytes(label).is_some_and(|ul| {
        ul[..4] == [0x06, 0x0e, 0x2b, 0x34] && ul[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x7f]
    })
}

/// A Duration that is a count of edit units (not -1, absent or malformed).
fn count(s: Option<&str>) -> Option<i128> {
    s.and_then(|v| v.trim().parse::<i128>().ok())
        .filter(|v| *v >= 0)
}

/// An edit rate `n/d` with `n` above zero, reduced.
fn positive_rate(s: Option<&str>) -> Option<(i128, i128)> {
    s.and_then(rational)
        .filter(|(n, _)| *n > 0)
        .map(|(n, d)| (i128::from(n), i128::from(d)))
}

/// A rational `n/d` reduced, for comparing edit rates.
fn rational(s: &str) -> Option<(u64, u64)> {
    let (n, d) = s.trim().split_once('/')?;
    let (n, d): (u64, u64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    if d == 0 {
        return None;
    }
    let mut a = n;
    let mut b = d;
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let g = a.max(1);
    Some((n / g, d / g))
}

/// The wrapping an essence container label names, per mapping (see
/// [`crate::mxf::partitions::wrapping`]); `None` for the encrypted and
/// multiple wrappings labels and for labels that do not give it.
fn wrapping(container: &str) -> Option<Wrapping> {
    crate::mxf::partitions::wrapping(&crate::mxf::audio_mca::parse_ul_bytes(container)?)
}

/// DM Framework sets of the public SMPTE schemes §5.4.1 leaves out: DMS-1
/// (ST 380), the cryptographic framework (ST 429-6), the text-based
/// framework (RP 2057) and the EIDR framework. Any other framework is of a
/// private or application-defined scheme.
const PUBLIC_FRAMEWORKS: &[&str] = &[
    "DescriptiveFramework",
    "ProductionFramework",
    "ClipFramework",
    "SceneFramework",
    "DMS1Framework",
    "ProductionClipFramework",
    "CryptographicFramework",
    "TextBasedFramework",
    "EIDRFramework",
];

/// A DM scheme label of one of [`PUBLIC_FRAMEWORKS`]: DMS-1
/// (060e2b34.0401010x.0d010401.01), cryptographic (.02), text-based (.04)
/// and EIDR (.05).
fn is_public_scheme(label: &str) -> bool {
    crate::mxf::audio_mca::parse_ul_bytes(label).is_some_and(|ul| {
        ul[..4] == [0x06, 0x0e, 0x2b, 0x34]
            && ul[8..12] == [0x0d, 0x01, 0x04, 0x01]
            && matches!(ul[12], 0x01 | 0x02 | 0x04 | 0x05)
    })
}

/// The Broadcast Wave or AES3 Generic Container mapping (0206, ST 382):
/// uncompressed PCM audio.
fn is_pcm(container: &str) -> bool {
    crate::mxf::audio_mca::parse_ul_bytes(container)
        .is_some_and(|ul| crate::mxf::partitions::is_pcm_mapping(&ul))
}

/// §5.3 Sequence and SourceClip: the Durations of the Timeline Tracks of
/// the top-level file package against the edit units the index tables of
/// the Track File index (`indexed`: their number and the index edit rate,
/// see [`crate::mxf::partitions::indexed_edit_units`]). Tracks at another
/// edit rate are not compared. The material package is left out: it may
/// play a part of the file package, so its duration need not equal the
/// indexed edit units for "known duration values shall be accurately
/// signaled" to hold.
pub fn check_durations(
    regxml: &str,
    indexed: Option<(i64, (i64, i64))>,
    path: &Path,
    ed: St2067_5Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let Some((count, (rn, rd))) = indexed else {
        return issues;
    };
    if rn <= 0 || rd <= 0 {
        return issues;
    }
    let index_rate = rational(&format!("{rn}/{rd}"));
    let facts = analyse(regxml);
    let mut wrong = Vec::new();
    let mut at = None;
    if let Some(p) = facts.top_level().next() {
        for t in p.tracks.iter().filter(|t| t.timeline) {
            let Some(duration) = t
                .duration
                .as_deref()
                .and_then(|d| d.trim().parse::<i64>().ok())
                .filter(|d| *d != -1)
            else {
                continue;
            };
            if t.edit_rate.as_deref().and_then(rational) == index_rate && duration != count {
                let kind = match t.kind() {
                    Kind::Picture => "picture",
                    Kind::Sound => "sound",
                    Kind::Data => "data",
                    Kind::Other => "timecode or other",
                };
                // The Source Clip, whose Duration is that of the essence;
                // else the Sequence.
                at.get_or_insert_with(|| match &t.clip {
                    Some(clip) => named("SourceClip", Some(clip)),
                    None => named("Sequence", t.sequence.as_deref()),
                });
                wrong.push(format!(
                    "top-level file package {kind} track Sequence Duration {duration}"
                ));
            }
        }
    }
    if !wrong.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_5::DurationNotAccurate,
                ed,
                format!(
                    "The track durations of this MXF file do not match the {count} edit units its index tables index."
                ),
            )
            .with_detail(format!(
                "MXF file at {}: {}; the index tables index {count} edit units at {rn}/{rd}",
                path.display(),
                wrong.join(", ")
            ))
            .with_location(Location::mxf_set(
                path,
                at.unwrap_or_else(|| "Sequence".to_string()),
            )),
        );
    }
    issues
}

/// ST 377-1 §9.5.5: the Container Duration of the File Descriptor of the
/// top-level File Package counts the edit units of its essence, compared
/// with the edit units the index tables index (`indexed`: count and
/// index edit rate, see [`crate::mxf::partitions::indexed_edit_units`])
/// when the essence track runs at the index edit rate. A count in units
/// of the descriptor's Sample Rate is accepted too. When the track's
/// Sequence Duration gives the same value, ST 2067-5 DurationNotAccurate
/// ([`check_durations`]) reports the index tables instead.
pub fn check_container_duration(
    regxml: &str,
    indexed: Option<(i64, (i64, i64))>,
    path: &Path,
    ed: St377_1Edition,
) -> Vec<ValidationIssue> {
    let Some((count, (rn, rd))) = indexed else {
        return Vec::new();
    };
    if rn <= 0 || rd <= 0 || count < 0 {
        return Vec::new();
    }
    let index_rate = rational(&format!("{rn}/{rd}"));
    let facts = analyse(regxml);
    let Some(p) = facts.top_level().next() else {
        return Vec::new();
    };
    let Some(d) = p
        .descriptor
        .as_ref()
        .filter(|d| d.class != "MultipleDescriptor")
    else {
        return Vec::new();
    };
    let Some(duration) = d
        .container_duration
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok())
    else {
        return Vec::new();
    };
    let Some(track) = p
        .tracks
        .iter()
        .find(|t| t.is_essence() && t.edit_rate.as_deref().and_then(rational) == index_rate)
    else {
        return Vec::new();
    };
    if duration == count {
        return Vec::new();
    }
    // The same count in units of the Sample Rate.
    if let (Some((sn, sd)), Some((en, ed_))) = (
        d.sample_rate.as_deref().and_then(rational),
        track.edit_rate.as_deref().and_then(rational),
    ) {
        // Rates too large to scale by are not checked.
        let Some(scaled) = u128::from(count as u64)
            .checked_mul(u128::from(sn))
            .and_then(|v| v.checked_mul(u128::from(ed_)))
        else {
            return Vec::new();
        };
        let unit = u128::from(sd) * u128::from(en);
        if unit > 0 && scaled % unit == 0 && u128::try_from(duration).ok() == Some(scaled / unit) {
            return Vec::new();
        }
    }
    // The track says the same: the index tables are what differ.
    if track
        .duration
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok())
        == Some(duration)
    {
        return Vec::new();
    }
    vec![ValidationIssue::from_rule(
        &st377_1::ContainerDurationMismatch,
        ed,
        format!(
            "The essence descriptor of this MXF file gives a duration of {duration}, but its index tables index {count} edit units."
        ),
    )
    .with_detail(format!(
        "MXF file at {}: {} ContainerDuration {duration}; the index tables index {count} edit units at {rn}/{rd}; §9.5.5: Container Duration counts the edit units from the first to the last non-empty essence element",
        path.display(),
        d.class
    ))
    .with_location(Location::mxf_set(path, named(&d.class, d.instance.as_deref())))]
}

/// The (BodySID, IndexSID) of every Essence Container Data set of the
/// RegXML, `None` for a value absent or not a number.
pub fn essence_container_data_sids(regxml: &str) -> Vec<(Option<u32>, Option<u32>)> {
    let sid = |s: &Option<String>| s.as_deref().and_then(|v| v.trim().parse::<u32>().ok());
    analyse(regxml)
        .essence_data
        .iter()
        .map(|d| (sid(&d.body_sid), sid(&d.index_sid)))
        .collect()
}

/// Apply the header metadata rules of ST 2067-5 `ed` to the RegXML of the
/// Track File at `path`.
pub fn check_header_metadata(
    regxml: &str,
    raw: Option<&RawSets>,
    path: &Path,
    ed: St2067_5Edition,
) -> Vec<ValidationIssue> {
    check(&analyse(regxml), raw, path, ed)
}

/// ST 2067-5 §5.2.3 sys_item_tc (set true by ST 2067-2 Table 2): a system
/// item that carries a timecode (`found`, from
/// [`crate::mxf::partitions::system_item_timecode`]) in a Track File whose
/// top-level File Package (from the RegXML of its header metadata) has no
/// timecode track. Nothing is reported when no top-level File Package is
/// found.
pub fn check_system_item_timecode(
    regxml: &str,
    found: Option<&crate::mxf::partitions::SystemItemTimecode>,
    path: &Path,
    ed: St2067_5Edition,
) -> Option<ValidationIssue> {
    let found = found?;
    let (at, stamp) = found.first?;
    let facts = analyse(regxml);
    let top: Vec<&Package> = facts.top_level().collect();
    let timecode = |t: &Track| {
        let ul = t
            .data_def
            .as_deref()
            .and_then(crate::mxf::audio_mca::parse_ul_bytes);
        role_of(ul.as_ref()) == TrackRole::Timecode
    };
    if top.is_empty() || top.iter().any(|p| p.tracks.iter().any(timecode)) {
        return None;
    }
    let package = top
        .first()
        .and_then(|p| p.id.as_deref())
        .unwrap_or("the top-level File Package");
    Some(
        ValidationIssue::from_rule(
            &st2067_5::SystemItemTimecodeNotInFilePackage,
            ed,
            "This track file's system items carry a timecode, but its file package has no timecode track.",
        )
        .with_suggestion("Copy the system item timecode to a timecode track of the file package.")
        .with_detail(format!(
            "MXF {}: the System Metadata Pack at byte {at} has a {stamp} date/time stamp of type \
             81h (ST 12-1 timecode); the File Package {package} has no track with a timecode data \
             definition. {} of the {} essence partitions start with a System Metadata Pack; only \
             the first content package of a partition is read, up to the first that carries a \
             timecode ({} of {} read). The timecode values are not compared with any track",
            path.display(),
            found.packs,
            found.partitions,
            found.read,
            found.packs,
        ))
        .with_location(Location::at_offset(path, at)),
    )
}

/// What the local sets of the header metadata show that the RegXML leaves
/// out: items and sets the registers do not know are not in it, and a
/// missing item is easier to see on the sets themselves.
#[derive(Debug, Default, Clone)]
pub struct RawSets {
    /// The sets without a Generation UID, by class (Identification sets
    /// left out).
    pub without_generation: Vec<String>,
    /// Items and sets in DMS-1 frameworks that ST 380 does not define.
    pub dms1_extensions: Vec<String>,
    /// Material Package sets.
    pub material_packages: usize,
    /// Essence Container Data sets.
    pub essence_data_sets: usize,
    /// The most ConformsToSpecifications items one Preface set carries
    /// (the RegXML keeps only the first).
    pub preface_conforms_to: usize,
    /// The IABMaxObjectCount item of the first IAB Essence Descriptor that
    /// has one (ST 2067-201:2026 §5.8 Table 3; the registers do not list
    /// it, so the RegXML leaves it out).
    pub iab_max_object_count: Option<u16>,
    /// The IAB Channel SubDescriptor sets (ST 2067-201:2026 Annex E; the
    /// registers do not list them, so the RegXML leaves them out), in the
    /// order of the header metadata.
    pub iab_channels: Vec<IabChannelSub>,
}

/// The items of an IAB Channel SubDescriptor set (ST 2067-201:2026 Annex E
/// Table E.1); `None` for an item the set lacks or that is not of its type.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct IabChannelSub {
    pub bed_meta_id: Option<u32>,
    pub channel_id: Option<u32>,
    pub audio_description: Option<u8>,
    /// IABAudioDescriptionText, UTF-16 decoded, without trailing NULs.
    pub audio_description_text: Option<String>,
}

/// The items of the IAB Channel SubDescriptor (ST 2067-201:2026 Table
/// E.1): 060e2b34.0101010x.0402030c.0n000000, n = 1 (IABBedMetaID), 2
/// (IABChannelID), 3 (IABAudioDescription), 4 (IABAudioDescriptionText).
fn iab_channel_item(n: u8) -> [u8; 16] {
    [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x04, 0x02, 0x03, 0x0c, n, 0x00, 0x00, 0x00,
    ]
}

/// The IAB Channel SubDescriptor set (ST 2067-201:2026 Table E.2):
/// 060e2b34.02xx01xx.0d010101.01018115.
fn is_iab_channel_sub_descriptor(key: &[u8; 16]) -> bool {
    key[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && key[8..] == [0x0d, 0x01, 0x01, 0x01, 0x01, 0x01, 0x81, 0x15]
}

/// The IAB Channel SubDescriptor items of `set`.
fn iab_channel_sub(set: &LocalSet) -> IabChannelSub {
    let item = |n: u8| {
        set.items.iter().find_map(|i| {
            let k = auid_bytes(&i.key)?;
            (unversioned(&k) == iab_channel_item(n)).then_some(&i.value[..])
        })
    };
    let u32_of = |n| item(n).and_then(|v| <[u8; 4]>::try_from(v).ok().map(u32::from_be_bytes));
    let text = item(4).and_then(|v| {
        let units: Vec<u16> = v
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        String::from_utf16(&units)
            .ok()
            .map(|s| s.trim_end_matches('\0').to_string())
    });
    IabChannelSub {
        bed_meta_id: u32_of(1),
        channel_id: u32_of(2),
        audio_description: item(3).and_then(|v| match v {
            [b] => Some(*b),
            _ => None,
        }),
        audio_description_text: text,
    }
}

/// The IABMaxObjectCount item (ST 2067-201:2026 Table 3):
/// 060e2b34.0101010x.0402030c.05000000.
const IAB_MAX_OBJECT_COUNT: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x04, 0x02, 0x03, 0x0c, 0x05, 0x00, 0x00, 0x00,
];

/// The IAB Essence Descriptor set (ST 2067-201 §5.8 Table 4):
/// 060e2b34.02xx01xx.0d010101.01017b00.
fn is_iab_essence_descriptor(key: &[u8; 16]) -> bool {
    key[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && key[8..] == [0x0d, 0x01, 0x01, 0x01, 0x01, 0x01, 0x7b, 0x00]
}

/// The ConformsToSpecifications item: 060e2b34.0101010x.01020210.02040000.
const CONFORMS_TO_SPECIFICATIONS: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x01, 0x02, 0x02, 0x10, 0x02, 0x04, 0x00, 0x00,
];

/// Most local sets read from one header metadata.
const MAX_SETS: usize = 200_000;
/// Longest local set read.
const MAX_SET_LEN: u64 = 16 * 1024 * 1024;

/// The class UL of a local set key (byte 5 7Fh, as the registers write it).
fn class_key(key: &[u8; 16]) -> Auid {
    let mut k = *key;
    k[5] = 0x7f;
    Auid::from_bytes(k)
}

/// A UL with its version byte (7) zeroed, for comparing item keys.
fn unversioned(key: &[u8; 16]) -> [u8; 16] {
    let mut k = *key;
    k[7] = 0;
    k
}

fn ul_text(b: &[u8; 16]) -> String {
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}.{}.{}.{}", &h[..8], &h[8..16], &h[16..24], &h[24..])
}

fn auid_bytes(a: &Auid) -> Option<[u8; 16]> {
    a.as_ul().map(|u| *u.as_bytes())
}

/// The class definition of a set key, if the registers know it.
fn class_of<'a>(dict: &'a MetaDictionary, key: &[u8; 16]) -> Option<&'a ClassDefinition> {
    match dict
        .get_definition(&Auid::from_bytes(*key))
        .or_else(|| dict.get_definition(&class_key(key)))
    {
        Some(Definition::Class(c)) => Some(c),
        _ => None,
    }
}

/// The items of a class and of the classes it derives from, unversioned.
fn members_of(dict: &MetaDictionary, class: &ClassDefinition) -> Vec<[u8; 16]> {
    let mut out = Vec::new();
    let mut class = Some(class);
    // The class hierarchy is a few levels deep; the bound guards a cycle.
    for _ in 0..32 {
        let Some(c) = class else { break };
        out.extend(
            dict.get_members_of(c)
                .iter()
                .filter_map(auid_bytes)
                .map(|k| unversioned(&k)),
        );
        class = match c.parent_class.as_ref().and_then(|p| dict.get_definition(p)) {
            Some(Definition::Class(parent)) => Some(parent),
            _ => None,
        };
    }
    out
}

/// A set of the DMS-1 classes (ST 380): 060e2b34.027f0101.0d010401.01.
fn is_dms1(key: &[u8; 16]) -> bool {
    key[..4] == [0x06, 0x0e, 0x2b, 0x34] && key[8..13] == [0x0d, 0x01, 0x04, 0x01, 0x01]
}

/// The Generation UID item: 060e2b34.0101010x.05200701.08000000.
const GENERATION_UID: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x05, 0x20, 0x07, 0x01, 0x08, 0x00, 0x00, 0x00,
];
/// The Instance UID item: 060e2b34.0101010x.01011502.00000000.
const INSTANCE_UID: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x01, 0x01, 0x15, 0x02, 0x00, 0x00, 0x00, 0x00,
];

/// The Identification set: 060e2b34.02530101.0d010101.01013000.
fn is_identification(key: &[u8; 16]) -> bool {
    is_structural(key, 0x30)
}

/// A structural metadata set of ST 377-1: 060e2b34.02xx01xx.0d010101.0101`kind`00
/// (Preface 2Fh, Content Storage 18h, Essence Container Data 23h, Material
/// Package 36h, Identification 30h, the tracks 39h to 3Bh).
pub(crate) fn is_structural(key: &[u8; 16], kind: u8) -> bool {
    key[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && key[8..14] == [0x0d, 0x01, 0x01, 0x01, 0x01, 0x01]
        && key[14] == kind
        && key[15] == 0x00
}

/// One KLV triplet at the position of `r`, which then stands after it.
fn next_triplet<R: Read + Seek>(
    r: &mut R,
) -> Result<Option<smpte_klv::MemoryTriplet>, smpte_klv::KlvError> {
    KlvStream::new(&mut *r)
        .with_max_value_len(MAX_SET_LEN)
        .read_triplet()
}

/// The local sets of the header metadata of the partition `r` is at.
/// `None` when it has none or cannot be read. Positions are those of `r`,
/// so a length field wider than the shortest BER encoding counts in full.
fn local_sets<R: Read + Seek>(r: &mut R) -> Option<Vec<LocalSet>> {
    header_sets(r).map(|h| h.sets)
}

/// What [`header_sets`] read of the header metadata of a partition.
struct HeaderSets {
    /// The local sets that could be parsed.
    sets: Vec<LocalSet>,
    /// The InstanceUIDs of every set of the header metadata, read from the
    /// raw value of each set, whether or not it could be parsed (a local
    /// tag the Primer Pack does not list leaves a set unparsed).
    instances: Vec<[u8; 16]>,
    /// Whether every set was read for its InstanceUID: false when a set of
    /// another form than 2-byte tags and lengths, a set whose items cannot
    /// be walked before its InstanceUID, or more sets than [`MAX_SETS`].
    complete: bool,
    /// The entries of the Primer Pack as written, in order, duplicates
    /// kept; empty when its Item Length is not 18.
    primer: Vec<(u16, [u8; 16])>,
    /// The local tags of the Primer Pack as the sets are read with them
    /// (18-byte entries, whatever the Item Length says).
    listed: std::collections::HashSet<u16>,
    /// A Material or Source Package set could not be parsed (a local tag
    /// the Primer Pack does not list): which packages the copy has is not
    /// known.
    packages_dropped: bool,
    /// The local tags the sets with 2-byte tags and lengths use, with the
    /// key of the first set that uses each (the items of a set are read
    /// up to the first that runs past the set).
    used_tags: Vec<(u16, [u8; 16])>,
}

/// The entries of a Primer Pack value (ST 377-1 §9.2 Table 15): a batch of
/// a 2-byte local tag and a 16-byte UL or UUID. `None` when the Item Length
/// is not 18 or the count runs past the value.
fn primer_entries(value: &[u8]) -> Option<Vec<(u16, [u8; 16])>> {
    let count = usize::try_from(u32::from_be_bytes(value.get(0..4)?.try_into().ok()?)).ok()?;
    if value.get(4..8)? != [0, 0, 0, 18] {
        return None;
    }
    let body = value.get(8..8usize.checked_add(count.checked_mul(18)?)?)?;
    Some(
        body.as_chunks::<18>()
            .0
            .iter()
            .map(|e| {
                let mut ul = [0u8; 16];
                ul.copy_from_slice(&e[2..]);
                (u16::from_be_bytes([e[0], e[1]]), ul)
            })
            .collect(),
    )
}

/// The local tags of the items of a local set with 2-byte tags and
/// lengths, up to the first item that runs past the value.
fn raw_tags(value: &[u8]) -> Vec<u16> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(head) = value.get(at..at.saturating_add(4)) {
        let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
        let Some(next) = at.checked_add(4 + len).filter(|n| *n <= value.len()) else {
            break;
        };
        out.push(u16::from_be_bytes([head[0], head[1]]));
        at = next;
    }
    out
}

/// The local tag of the InstanceUID item (ST 377-1 Annex B.1, 3C.0A).
const INSTANCE_UID_TAG: u16 = 0x3c0a;

/// The InstanceUID in the raw value of a local set with 2-byte tags and
/// lengths: the item of local tag 3C0A, or of a tag `is_uid_tag` says the
/// Primer Pack maps to the InstanceUID. `Ok(None)` when the items end with
/// none; `Err` when an item runs past the value before one is found.
fn raw_instance_uid(
    value: &[u8],
    is_uid_tag: impl Fn(u16) -> bool,
) -> Result<Option<[u8; 16]>, ()> {
    let mut at = 0usize;
    while at < value.len() {
        let head = value.get(at..at + 4).ok_or(())?;
        let tag = u16::from_be_bytes([head[0], head[1]]);
        let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
        let item = value.get(at + 4..at + 4 + len).ok_or(())?;
        if (tag == INSTANCE_UID_TAG || is_uid_tag(tag)) && len == 16 {
            return Ok(<[u8; 16]>::try_from(item).ok());
        }
        at += 4 + len;
    }
    Ok(None)
}

/// [`local_sets`], with the InstanceUIDs of the sets that could not be
/// parsed.
fn header_sets<R: Read + Seek>(r: &mut R) -> Option<HeaderSets> {
    let t = next_triplet(r).ok()??;
    let pp = PartitionPack::from_triplet(&t).ok()??;
    if pp.header_byte_count == 0 {
        return None;
    }
    // HeaderByteCount counts from the first byte of the Primer Pack key
    // (ST 377-1 §7.1), not from a KLV Fill item before it.
    let mut start = r.stream_position().ok()?;
    let mut primer = None;
    let mut entries = Vec::new();
    for _ in 0..32 {
        start = r.stream_position().ok()?;
        let t = next_triplet(r).ok()??;
        if is_fill_item(&t) {
            continue;
        }
        primer = PrimerPack::from_triplet(&t).ok()?;
        if primer.is_some() {
            entries = primer_entries(&t.value).unwrap_or_default();
            break;
        }
    }
    let primer = primer?;
    let end = start.checked_add(pp.header_byte_count)?;
    let uid_tags: Vec<u16> = primer
        .local_tag_register
        .iter()
        .filter(|(_, ul)| unversioned(ul.as_bytes()) == INSTANCE_UID)
        .map(|(tag, _)| *tag)
        .collect();
    let mut sets = Vec::new();
    let mut instances = Vec::new();
    let mut complete = true;
    let mut read = 0usize;
    let mut used_tags: Vec<(u16, [u8; 16])> = Vec::new();
    let mut seen_tags = std::collections::HashSet::new();
    let mut packages_dropped = false;
    while r.stream_position().ok()? < end {
        if read >= MAX_SETS {
            complete = false;
            break;
        }
        // An item that cannot be read (a length past the end of the file,
        // the file ending) leaves the sets unknown: no finding on what was
        // read so far.
        let Ok(Some(t)) = next_triplet(r) else {
            return None;
        };
        let Some(key) = auid_bytes(&t.key) else {
            continue;
        };
        if is_fill_item(&t) || key[4] != 0x02 {
            continue;
        }
        read += 1;
        // Local sets with 2-byte tags and lengths (byte 5 53h). A set of
        // another form is not read: its InstanceUID is not known.
        if key[5] != 0x53 {
            complete = false;
            continue;
        }
        for tag in raw_tags(&t.value) {
            if seen_tags.insert(tag) {
                used_tags.push((tag, key));
            }
        }
        match raw_instance_uid(&t.value, |tag| uid_tags.contains(&tag)) {
            Ok(Some(uid)) => instances.push(uid),
            Ok(None) => {}
            Err(()) => complete = false,
        }
        match LocalSet::from_triplet(&t, &primer.local_tag_register) {
            Ok(set) => sets.push(set),
            Err(_) => packages_dropped |= is_structural(&key, 0x36) || is_structural(&key, 0x37),
        }
    }
    Some(HeaderSets {
        sets,
        instances,
        complete,
        primer: entries,
        listed: primer.local_tag_register.keys().copied().collect(),
        packages_dropped,
        used_tags,
    })
}

/// Read the local sets of the header metadata of the Track File `r` (the
/// footer partition's copy when it has one, as the RegXML does, otherwise
/// the header partition's) for [`RawSets`]. `None` when they cannot be
/// read.
pub fn raw_sets<R: Read + Seek>(r: &mut R) -> Option<RawSets> {
    let dict = crate::mxf::metadata::dictionaries()?;
    let footer = smpte_mxf::seek_footer_partition(r)
        .ok()
        .and_then(|_| local_sets(r));
    let sets = match footer {
        Some(s) => s,
        None => {
            r.seek(SeekFrom::Start(0)).ok()?;
            smpte_mxf::seek_header_partition(r).ok()?;
            local_sets(r)?
        }
    };
    Some(raw_sets_of(dict, &sets))
}

/// The Primary Package item of the Preface: 060e2b34.0101010x.06010104.01080000,
/// an In-file Weak Reference to a Package (ST 377-1 Annex A.2).
const PRIMARY_PACKAGE_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x04, 0x01, 0x08, 0x00, 0x00,
];
/// The Content Storage item of the Preface: 060e2b34.0101010x.06010104.02010000.
const CONTENT_STORAGE_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x04, 0x02, 0x01, 0x00, 0x00,
];
/// The Descriptor item of a Source Package: 060e2b34.0101010x.06010104.02030000.
const DESCRIPTOR_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x04, 0x02, 0x03, 0x00, 0x00,
];

/// The Sequence item of a Track: 060e2b34.0101010x.06010104.02040000.
const SEQUENCE_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x04, 0x02, 0x04, 0x00, 0x00,
];

/// The Package ID item of a Generic Package: 060e2b34.0101010x.01011510.00000000.
const PACKAGE_ID_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x01, 0x01, 0x15, 0x10, 0x00, 0x00, 0x00, 0x00,
];
/// The Tracks item of a Generic Package: 060e2b34.0101010x.06010104.06050000.
const TRACKS_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x04, 0x06, 0x05, 0x00, 0x00,
];
/// The Track ID item of a Track: 060e2b34.0101010x.01070101.00000000.
const TRACK_ID_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x01, 0x07, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
];
/// The Track Number item of a Track: 060e2b34.0101010x.01040103.00000000.
const TRACK_NUMBER_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x01, 0x04, 0x01, 0x03, 0x00, 0x00, 0x00, 0x00,
];
/// The Origin item of a Timeline Track: 060e2b34.0101010x.07020103.01030000.
const ORIGIN_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x07, 0x02, 0x01, 0x03, 0x01, 0x03, 0x00, 0x00,
];
/// The Data Definition item of a Structural Component: 060e2b34.0101010x.04070100.00000000.
const DATA_DEFINITION_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x04, 0x07, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
];
/// The Structural Components item of a Sequence: 060e2b34.0101010x.06010104.06090000.
const COMPONENTS_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x04, 0x06, 0x09, 0x00, 0x00,
];
/// The SourcePackageID item of a Source Clip: 060e2b34.0101010x.06010103.01000000.
const SOURCE_PACKAGE_ID_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x03, 0x01, 0x00, 0x00, 0x00,
];
/// The SourceTrackID item of a Source Clip: 060e2b34.0101010x.06010103.02000000.
const SOURCE_TRACK_ID_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x03, 0x02, 0x00, 0x00, 0x00,
];

/// What a track's data definition (060e2b34.0401010x.01030201/02.xx)
/// says, for the Material Package and Track Number rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackRole {
    /// Picture, sound or data essence.
    Essence(Kind),
    /// A timecode track (01.03.02.01.01 to .03).
    Timecode,
    /// A descriptive metadata track (01.03.02.01.10).
    Descriptive,
    /// Another data definition, or none.
    Other,
}

fn role_of(data_def: Option<&[u8; 16]>) -> TrackRole {
    let Some(ul) = data_def else {
        return TrackRole::Other;
    };
    match kind_of_ul(ul) {
        Kind::Other if ul[8..12] == [0x01, 0x03, 0x02, 0x01] => match ul[12] {
            0x01..=0x03 => TrackRole::Timecode,
            0x10 => TrackRole::Descriptive,
            _ => TrackRole::Other,
        },
        Kind::Other => TrackRole::Other,
        k => TrackRole::Essence(k),
    }
}

/// The Mono Source Track IDs item of a Source Clip (ST 377-1 Amendment
/// 1:2012, Annex B.23): 060e2b34.0101010x.06010103.08000000.
const MONO_SOURCE_TRACK_IDS_ITEM: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x00, 0x06, 0x01, 0x01, 0x03, 0x08, 0x00, 0x00, 0x00,
];

/// A Source Clip on a track: its SourcePackageID (a UMID) and
/// SourceTrackID, `None` when absent or not of their size.
#[derive(Debug, Clone)]
struct RawClip {
    uid: Option<[u8; 16]>,
    package: Option<[u8; 32]>,
    track: Option<u32>,
    /// The clip carries Mono Source Track IDs.
    mono: bool,
}

/// A track of a package, read from the local sets.
#[derive(Debug, Clone)]
struct RawTrack {
    uid: Option<[u8; 16]>,
    /// Set kind byte: 39h Event, 3Ah Static, 3Bh Timeline Track.
    kind: u8,
    /// `None`: no Track ID item; `Some(None)`: one not 4 bytes long.
    id: Option<Option<u32>>,
    number: Option<u32>,
    origin: Option<i64>,
    role: TrackRole,
    clips: Vec<RawClip>,
    /// The track's segment was read: its Sequence item names a set of the
    /// copy. When not, `role` is not known.
    segment_known: bool,
    /// Every Structural Component the Sequence lists was read.
    clips_known: bool,
}

impl RawTrack {
    fn class(&self) -> &'static str {
        track_class(self.kind)
    }

    fn is_essence(&self) -> bool {
        self.kind == 0x3b && matches!(self.role, TrackRole::Essence(_))
    }

    /// The set, as a finding's location names it.
    fn set(&self) -> String {
        set_name(self.class(), self.uid)
    }

    /// Track ID, as findings name a track.
    fn label(&self) -> String {
        match self.id {
            Some(Some(id)) => format!("{} (Track ID {id})", self.class()),
            _ => self.class().to_string(),
        }
    }
}

/// A set by its class and InstanceUID, as `Location::mxf_set` takes it.
fn set_name(class: &str, uid: Option<[u8; 16]>) -> String {
    match uid {
        Some(u) => format!("{class}[InstanceID={}]", uuid::Uuid::from_bytes(u).urn()),
        None => class.to_string(),
    }
}

fn track_class(kind: u8) -> &'static str {
    match kind {
        0x39 => "EventTrack",
        0x3a => "StaticTrack",
        _ => "TimelineTrack",
    }
}

/// A Material or Source Package, read from the local sets.
#[derive(Debug, Clone)]
struct RawPackage {
    uid: Option<[u8; 16]>,
    material: bool,
    id: Option<[u8; 32]>,
    tracks: Vec<RawTrack>,
    has_descriptor: bool,
    /// Every track the Tracks item lists was read.
    tracks_known: bool,
}

impl RawPackage {
    fn class(&self) -> &'static str {
        if self.material {
            "MaterialPackage"
        } else {
            "SourcePackage"
        }
    }

    /// Every track, the segment of every track and every component of
    /// each Sequence was read: what the package's tracks are is known.
    fn resolved(&self) -> bool {
        self.tracks_known && self.tracks.iter().all(|t| t.segment_known && t.clips_known)
    }

    fn essence_tracks(&self) -> usize {
        self.tracks.iter().filter(|t| t.is_essence()).count()
    }
}

/// The value of item `item` (unversioned) of `set`.
fn item_of<'a>(set: &'a LocalSet, item: &[u8; 16]) -> Option<&'a [u8]> {
    set.items
        .iter()
        .find(|i| auid_bytes(&i.key).is_some_and(|k| unversioned(&k) == *item))
        .map(|i| i.value.as_slice())
}

/// The 16-byte references of a batch or array value (a count, an element
/// size of 16, then the references), or of a single 16-byte value; each
/// reference once, in order. `None` when the value is of neither form.
fn references_of(v: &[u8]) -> Option<Vec<[u8; 16]>> {
    if v.len() == 16 {
        return v.try_into().ok().map(|r| vec![r]);
    }
    let head = v.get(..8)?;
    let n = usize::try_from(u32::from_be_bytes([head[0], head[1], head[2], head[3]])).ok()?;
    if head[4..8] != [0, 0, 0, 16] || n.checked_mul(16) != Some(v.len() - 8) {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    Some(
        v[8..]
            .as_chunks::<16>()
            .0
            .iter()
            .filter(|r| seen.insert(**r))
            .copied()
            .collect(),
    )
}

/// The packages of one copy of the header metadata, with their tracks
/// and the Source Clips of each track's Sequence (or the Source Clip that
/// is the track's segment). Each Source Clip set is read once, for the
/// first track that reaches it, so that sets referenced many times cost
/// no more than the file holds.
fn raw_packages(sets: &[LocalSet]) -> Vec<RawPackage> {
    let by_uid: std::collections::HashMap<[u8; 16], &LocalSet> = sets
        .iter()
        .filter_map(|s| Some((instance_uid(s)?, s)))
        .collect();
    let key = |s: &LocalSet| auid_bytes(&s.key).unwrap_or_default();
    let u32_of = |v: &[u8]| <[u8; 4]>::try_from(v).ok().map(u32::from_be_bytes);
    let clip_of = |s: &LocalSet| RawClip {
        uid: instance_uid(s),
        package: item_of(s, &SOURCE_PACKAGE_ID_ITEM).and_then(|v| v.try_into().ok()),
        track: item_of(s, &SOURCE_TRACK_ID_ITEM).and_then(u32_of),
        mono: item_of(s, &MONO_SOURCE_TRACK_IDS_ITEM).is_some(),
    };
    let seen_clips = std::cell::RefCell::new(std::collections::HashSet::new());
    let track_of = |s: &LocalSet, kind: u8| {
        let segment = item_of(s, &SEQUENCE_ITEM)
            .and_then(|v| <[u8; 16]>::try_from(v).ok())
            .and_then(|uid| by_uid.get(&uid).copied());
        let data_def = segment
            .and_then(|seg| item_of(seg, &DATA_DEFINITION_ITEM))
            .and_then(|v| <[u8; 16]>::try_from(v).ok());
        let mut clips_known = segment.is_some();
        let components: Vec<&LocalSet> = match segment {
            Some(seg) if is_structural(&key(seg), 0x11) => vec![seg],
            Some(seg) => match item_of(seg, &COMPONENTS_ITEM).map(references_of) {
                Some(Some(uids)) => uids
                    .iter()
                    .filter_map(|uid| {
                        let c = by_uid.get(uid).copied();
                        clips_known &= c.is_some();
                        c
                    })
                    .collect(),
                Some(None) => {
                    clips_known = false;
                    Vec::new()
                }
                None => Vec::new(),
            },
            None => Vec::new(),
        };
        let clips = components
            .into_iter()
            .filter(|c| is_structural(&key(c), 0x11))
            .filter(|c| instance_uid(c).is_none_or(|u| seen_clips.borrow_mut().insert(u)))
            .map(clip_of)
            .collect();
        RawTrack {
            uid: instance_uid(s),
            kind,
            id: item_of(s, &TRACK_ID_ITEM).map(u32_of),
            number: item_of(s, &TRACK_NUMBER_ITEM).and_then(u32_of),
            origin: item_of(s, &ORIGIN_ITEM)
                .and_then(|v| <[u8; 8]>::try_from(v).ok())
                .map(i64::from_be_bytes),
            role: role_of(data_def.as_ref()),
            clips,
            segment_known: segment.is_some(),
            clips_known,
        }
    };
    sets.iter()
        .filter_map(|s| {
            let k = key(s);
            let material = is_structural(&k, 0x36);
            if !material && !is_structural(&k, 0x37) {
                return None;
            }
            let (uids, mut tracks_known) = match item_of(s, &TRACKS_ITEM).map(references_of) {
                Some(Some(uids)) => (uids, true),
                Some(None) => (Vec::new(), false),
                None => (Vec::new(), true),
            };
            let tracks = uids
                .iter()
                .filter_map(|uid| {
                    let t = by_uid.get(uid);
                    tracks_known &= t.is_some();
                    t
                })
                .filter_map(|t| {
                    let tk = key(t);
                    [0x39, 0x3a, 0x3b]
                        .into_iter()
                        .find(|kind| is_structural(&tk, *kind))
                        .map(|kind| track_of(t, kind))
                })
                .collect();
            Some(RawPackage {
                uid: instance_uid(s),
                material,
                id: item_of(s, &PACKAGE_ID_ITEM).and_then(|v| v.try_into().ok()),
                tracks,
                has_descriptor: item_of(s, &DESCRIPTOR_ITEM).is_some(),
                tracks_known,
            })
        })
        .collect()
}

/// The SourcePackageIDs the Source Clips of the essence tracks of the
/// Material Packages name: the top-level Source Packages.
fn top_level_ids(packages: &[RawPackage]) -> std::collections::HashSet<[u8; 32]> {
    packages
        .iter()
        .filter(|p| p.material)
        .flat_map(|p| &p.tracks)
        .filter(|t| t.is_essence())
        .flat_map(|t| &t.clips)
        .filter_map(|c| c.package)
        .filter(|id| *id != [0; 32])
        .collect()
}

fn umid_text(id: &[u8; 32]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

/// One thing a rule finds: the set it is about (see `Location::mxf_set`)
/// and the detail.
type Found = (String, String);

/// Most details a rule's finding lists; the others are counted.
const MAX_DETAILS: usize = 5;

/// What one rule finds: the first [`MAX_DETAILS`] things, and how many in
/// all.
#[derive(Debug, Default)]
struct Findings {
    first: Vec<Found>,
    total: usize,
}

impl Findings {
    /// One more thing found; `f` gives it, called only while there is
    /// room for its detail.
    fn push(&mut self, f: impl FnOnce() -> Found) {
        self.total += 1;
        if self.first.len() < MAX_DETAILS {
            self.first.push(f());
        }
    }

    fn add(&mut self, o: Findings) {
        self.total += o.total;
        let room = MAX_DETAILS.saturating_sub(self.first.len());
        self.first.extend(o.first.into_iter().take(room));
    }

    /// The set of the first thing found, and the details, with a count of
    /// the rest.
    fn split(self) -> (String, Vec<String>) {
        let set = self
            .first
            .first()
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        let shown = self.first.len();
        let mut details: Vec<String> = self.first.into_iter().map(|(_, d)| d).collect();
        if self.total > shown {
            details.push(format!("and {} more", self.total - shown));
        }
        (set, details)
    }
}

/// What the ST 377-1 track and package rules find in one copy of the
/// header metadata.
#[derive(Debug, Default)]
struct PackageFindings {
    track_id_missing: Findings,
    track_id_zero: Findings,
    track_id_twice: Findings,
    clip_unresolved: Findings,
    clip_not_essence: Findings,
    /// MaterialPackageClipNotEssence where the track named is a Timeline
    /// Track of a package with no essence track: what ST 2067-5
    /// EssenceTrackNotSingle reports of the File Package.
    clip_not_essence_none: Findings,
    chain_end: Findings,
    origin: Findings,
    descriptor: Findings,
    track_number: Findings,
    mp_track_number: Findings,
}

impl PackageFindings {
    /// The findings of another copy added to these.
    fn add(&mut self, o: PackageFindings) {
        self.track_id_missing.add(o.track_id_missing);
        self.track_id_zero.add(o.track_id_zero);
        self.track_id_twice.add(o.track_id_twice);
        self.clip_unresolved.add(o.clip_unresolved);
        self.clip_not_essence.add(o.clip_not_essence);
        self.clip_not_essence_none.add(o.clip_not_essence_none);
        self.chain_end.add(o.chain_end);
        self.origin.add(o.origin);
        self.descriptor.add(o.descriptor);
        self.track_number.add(o.track_number);
        self.mp_track_number.add(o.mp_track_number);
    }
}

/// ST 377-1 §9.5.3, §9.5.7, Annex B.6, B.7, B.23 and E.1 on the packages
/// of one copy of the header metadata (`which`: the partition it is in).
/// `complete`: every set of the copy was read, so a package, track or
/// component the copy lacks is known to be absent; when not, the rules
/// that look for one are not applied.
fn package_findings(
    sets: &[LocalSet],
    packages: &[RawPackage],
    which: &str,
    complete: bool,
    ed: St377_1Edition,
) -> PackageFindings {
    use std::collections::HashMap;
    let mut out = PackageFindings::default();
    // B.7: every Track set of the copy, in a package or not.
    for s in sets {
        let Some(k) = auid_bytes(&s.key) else {
            continue;
        };
        let Some(kind) = [0x39, 0x3a, 0x3b]
            .into_iter()
            .find(|t| is_structural(&k, *t))
        else {
            continue;
        };
        let set = || set_name(track_class(kind), instance_uid(s));
        match item_of(s, &TRACK_ID_ITEM) {
            None => out.track_id_missing.push(|| {
                (
                    set(),
                    format!(
                        "{which} partition: a {} without a Track ID item",
                        track_class(kind)
                    ),
                )
            }),
            Some([0, 0, 0, 0]) => out.track_id_zero.push(|| {
                (
                    set(),
                    format!("{which} partition: a {} with Track ID 0", track_class(kind)),
                )
            }),
            Some(_) => {}
        }
    }
    let top = top_level_ids(packages);
    // The packages by Package ID (the first of an ID), each with its
    // tracks by Track ID (the first of an ID).
    let mut by_id: HashMap<[u8; 32], (&RawPackage, HashMap<u32, &RawTrack>)> = HashMap::new();
    for p in packages {
        let Some(id) = p.id else { continue };
        by_id.entry(id).or_insert_with(|| {
            let mut tracks = HashMap::new();
            for t in &p.tracks {
                if let Some(Some(n)) = t.id {
                    tracks.entry(n).or_insert(t);
                }
            }
            (p, tracks)
        });
    }
    let clip_set = |c: &RawClip| set_name("SourceClip", c.uid);
    // Which Source Packages are lower-level is known when every set was
    // read, the Material Packages were read in full, their essence tracks
    // name packages and every one is in the copy.
    let lower_known = complete
        && packages
            .iter()
            .filter(|p| p.material)
            .all(RawPackage::resolved)
        && !top.is_empty()
        && top.iter().all(|id| by_id.contains_key(id));
    // B.23.2 (Amendment 1:2012, and the 2019 edition): the SourceTrackID
    // of a Source Clip with Mono Source Track IDs is ignored.
    let mono_ignores_track = ed != St377_1Edition::V2011;
    for p in packages {
        let name = || match &p.id {
            Some(id) => format!("{} {}", p.class(), umid_text(id)),
            None => p.class().to_string(),
        };
        // B.7: unique within the package.
        let mut ids: Vec<u32> = p.tracks.iter().filter_map(|t| t.id.flatten()).collect();
        ids.sort_unstable();
        let mut twice: Vec<u32> = ids
            .windows(2)
            .filter(|w| w[0] == w[1])
            .map(|w| w[0])
            .collect();
        twice.dedup();
        for id in twice {
            out.track_id_twice.push(|| {
                // At the last track of the package with that Track ID.
                let set = p
                    .tracks
                    .iter()
                    .rfind(|t| t.id == Some(Some(id)))
                    .map_or_else(|| p.class().to_string(), RawTrack::set);
                (
                    set,
                    format!(
                        "{which} partition: {} has more than one track with Track ID {id}",
                        name()
                    ),
                )
            });
        }
        let top_level = !p.material && p.id.is_some_and(|id| top.contains(&id));
        let timecode_tracks = p
            .tracks
            .iter()
            .filter(|t| t.role == TrackRole::Timecode)
            .count();
        for t in &p.tracks {
            // §9.5.7: SourceTrackID names a track of the package named.
            for c in &t.clips {
                if c.mono && mono_ignores_track {
                    continue;
                }
                let zero_package = c.package == Some([0; 32]);
                match (c.package, c.track) {
                    // §9.5.7: the chain ends with both zero.
                    (Some(_), Some(track)) if zero_package && track != 0 => {
                        out.chain_end.push(|| (clip_set(c), format!(
                            "{which} partition: a Source Clip on {} of {} has a zero SourcePackageID and SourceTrackID {track}",
                            t.label(),
                            name()
                        )));
                    }
                    (Some(id), Some(track)) if !zero_package => match by_id.get(&id) {
                        Some((target, tracks)) => match tracks.get(&track) {
                            // The track may be one of a set not read.
                            None if !complete || !target.tracks_known => {}
                            None => out.clip_unresolved.push(|| (clip_set(c), format!(
                                "{which} partition: a Source Clip on {} of {} names SourceTrackID {track}, which {} {} does not have",
                                t.label(),
                                name(),
                                target.class(),
                                umid_text(&id)
                            ))),
                            // §9.5.3 item 4: a Material Package essence
                            // track links to an essence track. Not judged
                            // when the segment of the track named was not
                            // read.
                            Some(x) if p.material && t.is_essence() && x.segment_known && !x.is_essence() => {
                                let found = || (clip_set(c), format!(
                                    "{which} partition: a Source Clip on {} of {} names {} of {} {}, which is not an essence track",
                                    t.label(),
                                    name(),
                                    x.label(),
                                    target.class(),
                                    umid_text(&id)
                                ));
                                if x.kind == 0x3b && target.essence_tracks() == 0 {
                                    out.clip_not_essence_none.push(found);
                                } else {
                                    out.clip_not_essence.push(found);
                                }
                            }
                            Some(_) => {}
                        },
                        // A Material Package Source Clip naming a package
                        // the file does not have is ST 2067-5
                        // ContentStoragePackages. A package of a set not
                        // read may be the one named.
                        None if track == 0 && !p.material && complete => out.chain_end.push(|| (clip_set(c), format!(
                            "{which} partition: a Source Clip on {} of {} has SourceTrackID 0 and a SourcePackageID no package of the file has",
                            t.label(),
                            name()
                        ))),
                        None => {}
                    },
                    _ => {}
                }
            }
            if p.material {
                // §9.5.3 item 7.
                if t.kind == 0x3b && matches!(t.role, TrackRole::Essence(_) | TrackRole::Timecode) {
                    if let Some(origin) = t.origin.filter(|o| *o != 0) {
                        out.origin.push(|| {
                            (
                                t.set(),
                                format!(
                                    "{which} partition: {} of {} has Origin {origin}",
                                    t.label(),
                                    name()
                                ),
                            )
                        });
                    }
                }
            }
            let Some(n) = t.number.filter(|n| *n != 0) else {
                continue;
            };
            let found = || {
                (
                    t.set(),
                    format!(
                        "{which} partition: {} of {} has Track Number {n:08x}h",
                        t.label(),
                        name()
                    ),
                )
            };
            // B.6: Track Number zero on the essence tracks of the Material
            // Package and of lower-level Source Packages, and on every DM
            // track.
            let essence = matches!(t.role, TrackRole::Essence(_));
            if t.role == TrackRole::Descriptive
                || (essence && (p.material || (lower_known && !top_level)))
            {
                out.track_number.push(found);
            } else if p.material && t.segment_known {
                // E.1: every other Material Package track. B.15 has one
                // of several timecode tracks carry Track Number 1.
                let default_timecode =
                    t.role == TrackRole::Timecode && n == 1 && timecode_tracks > 1;
                if !default_timecode {
                    out.mp_track_number.push(found);
                }
            }
        }
        // §9.5.3 item 8.
        if p.material && p.has_descriptor {
            out.descriptor.push(|| {
                (
                    set_name(p.class(), p.uid),
                    format!("{which} partition: {} carries a Descriptor item", name()),
                )
            });
        }
    }
    out
}

/// ST 377-1 §9.2, §9.2.1, §9.2.2 and Annex H on the Primer Pack of one
/// copy of the header metadata: (unlisted, listed twice, two dynamic
/// tags, tag zero, static tag not in Table H.1, static tag mapped to
/// another UL).
#[derive(Debug, Default)]
struct PrimerFindings {
    unlisted: Vec<String>,
    twice: Vec<String>,
    dynamic_twice: Vec<String>,
    zero: Vec<String>,
    static_unknown: Vec<String>,
    static_mismatch: Vec<String>,
}

impl PrimerFindings {
    /// The findings of another copy added to these.
    fn add(&mut self, o: PrimerFindings) {
        self.unlisted.extend(o.unlisted);
        self.twice.extend(o.twice);
        self.dynamic_twice.extend(o.dynamic_twice);
        self.zero.extend(o.zero);
        self.static_unknown.extend(o.static_unknown);
        self.static_mismatch.extend(o.static_mismatch);
    }
}

/// `primer`: the entries as written (empty when the Item Length is not
/// 18); `listed`: the tags the Primer Pack gives, as the sets are read
/// with them; `used`: the tags the sets use, with the key of the first
/// set of each.
fn primer_findings(
    primer: &[(u16, [u8; 16])],
    listed: &std::collections::HashSet<u16>,
    used: &[(u16, [u8; 16])],
    which: &str,
    ed: St377_1Edition,
    dict: Option<&MetaDictionary>,
) -> PrimerFindings {
    let mut out = PrimerFindings::default();
    let name = |key: &[u8; 16]| {
        dict.and_then(|d| class_of(d, key))
            .map_or_else(|| format!("set {}", ul_text(key)), |c| c.symbol.clone())
    };
    let list = |v: &[String], sep: &str| {
        let n = v.len();
        format!(
            "{}{}",
            v.iter()
                .take(MAX_DETAILS)
                .cloned()
                .collect::<Vec<_>>()
                .join(sep),
            if n > MAX_DETAILS {
                format!("{sep}and {} more", n - MAX_DETAILS)
            } else {
                String::new()
            }
        )
    };
    let unlisted: Vec<String> = used
        .iter()
        .filter(|(t, _)| !listed.contains(t))
        .map(|(t, key)| format!("{t:04x}h (first in {})", name(key)))
        .collect();
    if !unlisted.is_empty() {
        out.unlisted.push(format!(
            "{which} partition: local tag(s) {} used in sets but not in the Primer Pack",
            list(&unlisted, ", ")
        ));
    }
    let mut sorted: Vec<(u16, [u8; 16])> = primer.to_vec();
    sorted.sort_unstable();
    let mut twice: Vec<String> = sorted
        .windows(2)
        .filter(|w| w[0].0 == w[1].0)
        .map(|w| format!("{:04x}h", w[0].0))
        .collect();
    twice.dedup();
    if !twice.is_empty() {
        out.twice.push(format!(
            "{which} partition: local tag(s) {} listed more than once",
            list(&twice, ", ")
        ));
    }
    let mut dynamic: Vec<([u8; 16], u16)> = primer
        .iter()
        .filter(|(t, _)| *t >= 0x8000)
        .map(|(t, ul)| (*ul, *t))
        .collect();
    dynamic.sort_unstable();
    dynamic.dedup();
    let mut seen: Vec<String> = dynamic
        .windows(2)
        .filter(|w| w[0].0 == w[1].0)
        .map(|w| ul_text(&w[0].0))
        .collect();
    seen.dedup();
    if !seen.is_empty() {
        out.dynamic_twice.push(format!(
            "{which} partition: more than one dynamic local tag for {}",
            list(&seen, ", ")
        ));
    }
    if listed.contains(&0)
        || primer.iter().any(|(t, _)| *t == 0)
        || used.iter().any(|(t, _)| *t == 0)
    {
        out.zero.push(format!(
            "{which} partition: local tag 0000h in the Primer Pack or a set"
        ));
    }
    // Annex H is on the tags of the items of local sets: a Primer Pack
    // entry no set uses is not judged (§9.2.1 allows such entries).
    let in_use: std::collections::HashSet<u16> = used.iter().map(|(t, _)| *t).collect();
    let mut unknown = Vec::new();
    let mut mismatch = Vec::new();
    for (tag, ul) in primer
        .iter()
        .filter(|(t, _)| (1..0x8000).contains(t) && in_use.contains(t))
    {
        match crate::mxf::static_tags::static_tag_ul(*tag, ed) {
            None => unknown.push(format!("{tag:04x}h ({})", ul_text(ul))),
            Some(want) if unversioned(&want) != unversioned(ul) => mismatch.push(format!(
                "{tag:04x}h mapped to {}, Table H.1 gives {}",
                ul_text(ul),
                ul_text(&want)
            )),
            Some(_) => {}
        }
    }
    unknown.dedup();
    mismatch.dedup();
    if !unknown.is_empty() {
        out.static_unknown.push(format!(
            "{which} partition: static local tag(s) {}",
            list(&unknown, "; ")
        ));
    }
    if !mismatch.is_empty() {
        out.static_mismatch.push(format!(
            "{which} partition: static local tag(s) {}",
            list(&mismatch, "; ")
        ));
    }
    out
}

/// Whether `key` is an essence element key of the MXF Generic Container
/// (ST 379-1: 060e2b34.0102010x.0d010301.iiccttnn) and not a System Item
/// element (item type 04h or 14h).
fn is_gc_element(key: &[u8; 16]) -> bool {
    key[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && key[4..7] == [0x01, 0x02, 0x01]
        && key[8..12] == [0x0d, 0x01, 0x03, 0x01]
        && !matches!(key[12], 0x04 | 0x14)
}

/// The kind of track a Generic Container element needs (ST 377-1 §9.5.5
/// item 3), by its item type (key byte 13); `None` for a compound element
/// (any essence kind) or an item type of another kind.
fn element_kind(key: &[u8; 16]) -> Option<Kind> {
    match key[12] {
        0x05 | 0x15 => Some(Kind::Picture),
        0x06 | 0x16 => Some(Kind::Sound),
        0x07 | 0x17 => Some(Kind::Data),
        _ => None,
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Picture => "picture",
        Kind::Sound => "sound",
        Kind::Data => "data",
        Kind::Other => "other",
    }
}

/// What [`essence_track_findings`] finds, by what else may explain it.
#[derive(Debug, Default)]
struct ElementFindings {
    /// Findings no other rule explains.
    other: Findings,
    /// An element whose track is not a sound track: what ST 2067-201
    /// EssenceTrackNotSound reports of an IAB Track File.
    kind_not_sound: Findings,
    /// A track whose number no element carries, in a top-level File
    /// Package with more than one essence track: what ST 2067-5
    /// EssenceTrackNotSingle reports.
    extra_track: Findings,
}

impl ElementFindings {
    fn add(&mut self, o: ElementFindings) {
        self.other.add(o.other);
        self.kind_not_sound.add(o.kind_not_sound);
        self.extra_track.add(o.extra_track);
    }
}

/// ST 377-1 §9.5.5 item 3 and §9.5.7, with ST 379-1 §7.3: the essence
/// elements `keys` (Generic Container keys only) against the essence
/// tracks of the top-level File Packages of one copy of the header
/// metadata. Each element has a track of its kind whose Track Number is
/// bytes 13 to 16 of its key, and, when every element of the file was
/// read, each such track's Track Number is that of an element found. Not
/// checked when a set of the copy, or a part of the Material Package or
/// top-level File Packages, was not read (`complete`, and see
/// [`RawPackage::resolved`]).
fn essence_track_findings(
    packages: &[RawPackage],
    elements: &crate::mxf::partitions::ElementKeys,
    which: &str,
    complete: bool,
) -> ElementFindings {
    let mut out = ElementFindings::default();
    let keys: Vec<&[u8; 16]> = elements.keys.iter().filter(|k| is_gc_element(k)).collect();
    let top = top_level_ids(packages);
    let top_packages: Vec<&RawPackage> = packages
        .iter()
        .filter(|p| !p.material && p.id.is_some_and(|id| top.contains(&id)))
        .collect();
    let read = complete
        && packages
            .iter()
            .filter(|p| p.material)
            .chain(top_packages.iter().copied())
            .all(RawPackage::resolved);
    let tracks: Vec<(&RawTrack, &RawPackage)> = top_packages
        .iter()
        .flat_map(|p| p.tracks.iter().map(move |t| (t, *p)))
        .filter(|(t, _)| t.is_essence())
        .collect();
    if !read || keys.is_empty() || tracks.is_empty() {
        return out;
    }
    let number = |k: &[u8; 16]| u32::from_be_bytes([k[12], k[13], k[14], k[15]]);
    for k in &keys {
        let n = number(k);
        let same: Vec<&RawTrack> = tracks
            .iter()
            .filter(|(t, _)| t.number == Some(n))
            .map(|(t, _)| *t)
            .collect();
        if same.is_empty() {
            out.other.push(|| (tracks[0].0.set(), format!(
                "{which} partition: essence element {} has no top-level File Package track with Track Number {n:08x}h",
                ul_text(k)
            )));
        } else if let Some(want) = element_kind(k) {
            if !same.iter().any(|t| t.role == TrackRole::Essence(want)) {
                let have = match same[0].role {
                    TrackRole::Essence(h) => kind_name(h),
                    _ => "other",
                };
                let found = || {
                    (same[0].set(), format!(
                    "{which} partition: essence element {} is {} essence, but {} with its Track Number {n:08x}h is a {have} track",
                    ul_text(k),
                    kind_name(want),
                    same[0].label()
                ))
                };
                if same
                    .iter()
                    .all(|t| t.role != TrackRole::Essence(Kind::Sound))
                {
                    out.kind_not_sound.push(found);
                } else {
                    out.other.push(found);
                }
            }
        }
    }
    // The other way round only when every element of the file was read: a
    // number not among those sampled may be on a later element.
    if !elements.exhaustive {
        return out;
    }
    for (t, p) in &tracks {
        let Some(n) = t.number else { continue };
        if !keys.iter().any(|k| number(k) == n) {
            let found = || {
                (t.set(), format!(
                "{which} partition: {} of the top-level File Package has Track Number {n:08x}h, which no essence element key found carries",
                t.label()
            ))
            };
            if p.essence_tracks() > 1 {
                out.extra_track.push(found);
            } else {
                out.other.push(found);
            }
        }
    }
    out
}

/// What other rules, checked before [`check_header_sets_with`], reported
/// of the Track File: findings they explain are not reported again.
#[derive(Debug, Clone, Copy, Default)]
pub struct ReportedElsewhere {
    /// ST 2067-5 EssenceTrackNotSingle.
    pub essence_track_not_single: bool,
    /// ST 2067-201 EssenceTrackNotSound.
    pub essence_track_not_sound: bool,
}

/// Primer pack key (ST 377-1 Table 13), byte 7 (the version) not compared,
/// as `smpte-mxf` does.
const PRIMER_KEY: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x05, 0x01, 0x00,
];

/// Whether `key` is a primer pack key, compared as `smpte-mxf` does.
fn is_primer_key(key: &[u8; 16]) -> bool {
    key.iter()
        .zip(&PRIMER_KEY)
        .enumerate()
        .all(|(i, (a, b))| i == 7 || a == b)
}

/// Whether the header metadata of the partition `r` is at starts with the
/// Primer Pack, after at most one KLV Fill item (ST 377-1 §9.1). `None`
/// when the partition has no header metadata or cannot be read.
fn primer_first<R: Read + Seek>(r: &mut R) -> Option<bool> {
    let mut klv = KlvStream::new(&mut *r).with_max_value_len(MAX_SET_LEN);
    let t = klv.read_triplet().ok()??;
    let pp = PartitionPack::from_triplet(&t).ok()??;
    if pp.header_byte_count == 0 {
        return None;
    }
    // Any version byte of the KLV Fill key (`is_fill_item` compares it).
    let fill = |t: &smpte_klv::MemoryTriplet| {
        auid_bytes(&t.key).is_some_and(|k| crate::mxf::partitions::is_fill_key(&k))
    };
    let mut t = klv.read_triplet().ok()??;
    if fill(&t) {
        t = klv.read_triplet().ok()??;
    }
    Some(auid_bytes(&t.key).is_some_and(|k| is_primer_key(&k)))
}

/// ST 377-1 §9.1, §9.5.1, Annex A.2 and Annex B.6 on the local sets of the
/// header metadata of the header partition and, when it has some, the
/// footer partition: the Primer Pack comes first, then the Preface (the
/// first structural metadata set), the only one; the Preface references a
/// Content Storage set, the only one; every Track carries its Sequence;
/// every Source Package carries its Descriptor (§9.5.4); every Strong
/// Reference names a set of the file (§4.1).
pub fn check_header_sets<R: Read + Seek>(
    r: &mut R,
    path: &Path,
    ed: St377_1Edition,
) -> Vec<ValidationIssue> {
    check_header_sets_with(r, path, ed, ReportedElsewhere::default())
}

/// [`check_header_sets`], leaving out the findings that what `reported`
/// says other rules found already explains.
pub fn check_header_sets_with<R: Read + Seek>(
    r: &mut R,
    path: &Path,
    ed: St377_1Edition,
    reported: ReportedElsewhere,
) -> Vec<ValidationIssue> {
    let mut primer = Vec::new();
    let mut preface = Vec::new();
    let mut storage_missing = Vec::new();
    let mut storage = Vec::new();
    let mut tracks = Vec::new();
    let mut no_descriptor = Vec::new();
    // The class of the first Track without a Sequence.
    let mut bare_track: Option<&str> = None;
    // Strong references of each header metadata copy read, and the
    // InstanceUIDs of the sets of every copy (§4.1: the target of a Strong
    // Reference is in the same file).
    let mut strong: Vec<StrongRef> = Vec::new();
    let mut instances: std::collections::HashSet<[u8; 16]> = std::collections::HashSet::new();
    // §4.1 In-File Weak References: the Primary Package each copy's
    // Preface names, and the key of every set by its InstanceUID.
    let mut primary: Vec<(&'static str, [u8; 16])> = Vec::new();
    let mut set_keys: std::collections::HashMap<[u8; 16], [u8; 16]> =
        std::collections::HashMap::new();
    // §9.5.1: sets no Strong Reference from the Preface reaches: where
    // (class and InstanceID), and the finding's text.
    let mut unreached: Vec<(String, String)> = Vec::new();
    // §4.3 and the Len column of the set tables: items whose length does
    // not fit their type, with the partitions that have them.
    let mut lengths: Vec<(crate::mxf::item_lengths::ItemLength, Vec<&'static str>)> = Vec::new();
    // Whether every set of every copy was read for its InstanceUID.
    let mut targets_known = true;
    // The packages of each copy (§9.5.5 and §9.5.7 against the essence
    // elements, after the loop), and the findings of the track, package
    // and Primer Pack rules of every copy.
    let mut copies: Vec<(&'static str, Vec<RawPackage>, bool)> = Vec::new();
    let mut found = PackageFindings::default();
    let mut primed = PrimerFindings::default();
    let dict = crate::mxf::metadata::dictionaries();
    for which in ["header", "footer"] {
        let at = if which == "header" {
            r.seek(SeekFrom::Start(0))
                .ok()
                .and_then(|_| smpte_mxf::seek_header_partition(r).ok())
        } else {
            smpte_mxf::seek_footer_partition(r).ok()
        };
        let Some(at) = at else { continue };
        if r.seek(SeekFrom::Start(at)).is_err() {
            continue;
        }
        match primer_first(r) {
            None => continue,
            Some(false) => primer.push(format!("{which} partition")),
            Some(true) => {}
        }
        if r.seek(SeekFrom::Start(at)).is_err() {
            continue;
        }
        let Some(HeaderSets {
            sets,
            instances: uids,
            complete,
            primer: entries,
            listed,
            packages_dropped,
            used_tags,
        }) = header_sets(r)
        else {
            continue;
        };
        let packages = raw_packages(&sets);
        // Whether a package, track or component the copy lacks is known
        // to be absent: every set was read, and parsed.
        let known = complete && !packages_dropped;
        found.add(package_findings(&sets, &packages, which, known, ed));
        copies.push((which, packages, known));
        primed.add(primer_findings(
            &entries, &listed, &used_tags, which, ed, dict,
        ));
        // KLV packets may come between the Primer Pack and the first
        // Header Metadata Set (§9.1): only the structural metadata sets
        // count, not dark, private or descriptive ones.
        let keys: Vec<[u8; 16]> = sets
            .iter()
            .filter_map(|s| auid_bytes(&s.key))
            .filter(|k| is_structural(k, k[14]))
            .collect();
        let count = |kind: u8| keys.iter().filter(|k| is_structural(k, kind)).count();
        let has = |set: &LocalSet, item: &[u8; 16]| {
            set.items
                .iter()
                .any(|i| auid_bytes(&i.key).is_some_and(|k| unversioned(&k) == *item))
        };
        let prefaces = count(0x2f);
        let first = keys.first().map_or_else(|| "none".to_string(), ul_text);
        if !keys.first().is_some_and(|k| is_structural(k, 0x2f)) || prefaces != 1 {
            preface.push(format!(
                "{which} partition: first set after the Primer Pack {first}, {prefaces} Preface set(s)"
            ));
        }
        let storages = count(0x18);
        let referenced = sets.iter().any(|s| {
            auid_bytes(&s.key).is_some_and(|k| is_structural(&k, 0x2f))
                && has(s, &CONTENT_STORAGE_ITEM)
        });
        if prefaces > 0 && (storages == 0 || !referenced) {
            storage_missing.push(format!(
                "{which} partition: {storages} Content Storage set(s), Preface Content Storage item {}",
                if referenced { "present" } else { "absent" }
            ));
        }
        if storages > 1 {
            storage.push(format!(
                "{which} partition: {storages} Content Storage sets"
            ));
        }
        let bare: Vec<[u8; 16]> = sets
            .iter()
            .filter(|s| !has(s, &SEQUENCE_ITEM))
            .filter_map(|s| auid_bytes(&s.key))
            .filter(|k| [0x39, 0x3a, 0x3b].iter().any(|t| is_structural(k, *t)))
            .collect();
        if let Some(k) = bare.first() {
            bare_track.get_or_insert(match k[14] {
                0x39 => "EventTrack",
                0x3a => "StaticTrack",
                _ => "TimelineTrack",
            });
        }
        let bare = bare.len();
        if bare > 0 {
            tracks.push(format!(
                "{which} partition: {bare} Track set(s) without a Sequence"
            ));
        }
        let undescribed = sets
            .iter()
            .filter(|s| auid_bytes(&s.key).is_some_and(|k| is_structural(&k, 0x37)))
            .filter(|s| !has(s, &DESCRIPTOR_ITEM))
            .count();
        if undescribed > 0 {
            no_descriptor.push(format!(
                "{which} partition: {undescribed} Source Package set(s) without a Descriptor item"
            ));
        }
        instances.extend(sets.iter().filter_map(instance_uid));
        instances.extend(uids);
        targets_known &= complete;
        for s in &sets {
            if let (Some(uid), Some(k)) = (instance_uid(s), auid_bytes(&s.key)) {
                set_keys.entry(uid).or_insert(k);
            }
        }
        if let Some(target) = sets
            .iter()
            .filter(|s| auid_bytes(&s.key).is_some_and(|k| is_structural(&k, 0x2f)))
            .flat_map(|s| &s.items)
            .find(|i| auid_bytes(&i.key).is_some_and(|k| unversioned(&k) == PRIMARY_PACKAGE_ITEM))
            .and_then(|i| <[u8; 16]>::try_from(&i.value[..]).ok())
        {
            primary.push((which, target));
        }
        if let Some(dict) = dict {
            let refs = strong_refs(dict, &sets, which);
            // Only when every set was read and its class is known: the
            // references of a dark set are not read, so what it would
            // reach is not known.
            let all_known = sets
                .iter()
                .all(|s| auid_bytes(&s.key).is_some_and(|k| class_of(dict, &k).is_some()));
            // A copy without its Content Storage reaches no package:
            // ContentStorageMissing says so.
            if complete && prefaces == 1 && storages >= 1 && referenced && all_known {
                unreached.extend(unreached_sets(dict, &sets, &refs, which));
            }
            strong.extend(refs);
            for f in crate::mxf::item_lengths::item_lengths(dict, &sets, ed) {
                // The footer's copy repeats the header's: one finding.
                match lengths.iter_mut().find(|(g, _)| *g == f) {
                    Some((_, at)) => at.push(which),
                    None => lengths.push((f, vec![which])),
                }
            }
        }
    }
    // §4.1 is not checked when a set of either copy was not read for its
    // InstanceUID: it may be the target.
    // §9.5.5 item 3 and §9.5.7: the essence elements against the
    // top-level File Package tracks of each copy; the essence is read only
    // when a copy has packages.
    let mut element_tracks = ElementFindings::default();
    if copies.iter().any(|(_, p, _)| !p.is_empty()) {
        let keys = r
            .seek(SeekFrom::Start(0))
            .ok()
            .and_then(|_| crate::mxf::partitions::essence_element_keys(r))
            .unwrap_or_default();
        for (which, packages, known) in &copies {
            element_tracks.add(essence_track_findings(packages, &keys, which, *known));
        }
    }
    // What ST 2067-5 and ST 2067-201 already reported of this file.
    if !reported.essence_track_not_single {
        found
            .clip_not_essence
            .add(std::mem::take(&mut found.clip_not_essence_none));
        element_tracks
            .other
            .add(std::mem::take(&mut element_tracks.extra_track));
    }
    if !reported.essence_track_not_sound {
        element_tracks
            .other
            .add(std::mem::take(&mut element_tracks.kind_not_sound));
    }
    let dangling: Vec<&StrongRef> = strong
        .iter()
        .filter(|r| targets_known && !instances.contains(&r.target))
        .collect();
    // §4.1: a Strong Reference is one-to-one. Each copy of the header
    // metadata on its own: the footer's repeats the header's.
    let mut seen: std::collections::HashMap<(&str, [u8; 16]), &StrongRef> =
        std::collections::HashMap::new();
    let shared: Vec<(&StrongRef, &StrongRef)> = strong
        .iter()
        .filter_map(|r| match seen.entry((r.partition, r.target)) {
            // A set written twice with one InstanceUID repeats its
            // references too: one object, not two owners.
            std::collections::hash_map::Entry::Occupied(first)
                if first.get().set.0 != r.set.0
                    && first.get().set.1.is_some()
                    && first.get().set.1 == r.set.1 =>
            {
                None
            }
            std::collections::hash_map::Entry::Occupied(first) => Some((*first.get(), r)),
            std::collections::hash_map::Entry::Vacant(v) => {
                v.insert(r);
                None
            }
        })
        .collect();
    // §4.1: the target of an In-File Weak Reference is in the file, and is
    // of the type the reference names (Primary Package: a Package).
    let weak_missing: Vec<String> = primary
        .iter()
        .filter(|(_, t)| targets_known && !instances.contains(t))
        .map(|(which, t)| {
            format!(
                "{which} partition: Preface PrimaryPackage names {}, which no set of the file has as its InstanceUID",
                uuid::Uuid::from_bytes(*t)
            )
        })
        .collect();
    let weak_type: Vec<String> = primary
        .iter()
        .filter_map(|(which, t)| {
            let k = set_keys.get(t)?;
            (!is_structural(k, 0x36) && !is_structural(k, 0x37)).then(|| {
                let class = dict
                    .and_then(|d| class_of(d, k))
                    .map_or_else(|| format!("set {}", ul_text(k)), |c| c.symbol.clone());
                format!(
                    "{which} partition: Preface PrimaryPackage names {}, a {class} set, not a Package",
                    uuid::Uuid::from_bytes(*t)
                )
            })
        })
        .collect();
    let mut issues = Vec::new();
    // `set`: the header metadata set the finding is about (see
    // `Location::mxf_set`); the Primer Pack, not a set, gives the start of
    // the header metadata.
    let mut add =
        |set: &str, rule: &'static Rule<St377_1Edition>, message: &str, found: Vec<String>| {
            if found.is_empty() {
                return;
            }
            issues.push(
                ValidationIssue::from_rule(rule, ed, message)
                    .with_detail(format!(
                        "MXF file at {}: {}",
                        path.display(),
                        found.join("; ")
                    ))
                    .with_location(Location::mxf_set(path, set)),
            );
        };
    let split = Findings::split;
    add(
        "PrimerPack",
        &st377_1::PrimerPackNotFirst,
        "The header metadata of this MXF file does not start with the Primer Pack.",
        primer,
    );
    add(
        "Preface",
        &st377_1::PrefaceNotRoot,
        "The header metadata of this MXF file does not have one Preface, first after the Primer Pack.",
        preface,
    );
    add(
        "Preface",
        &st377_1::ContentStorageMissing,
        "The Preface of this MXF file does not reference a Content Storage set.",
        storage_missing,
    );
    add(
        "ContentStorage",
        &st377_1::ContentStorageNotSingle,
        "The header metadata of this MXF file has more than one Content Storage set.",
        storage,
    );
    add(
        bare_track.unwrap_or("TimelineTrack"),
        &st377_1::TrackSequenceMissing,
        "A track in the header metadata of this MXF file has no Sequence.",
        tracks,
    );
    add(
        "SourcePackage",
        &st377_1::SourcePackageDescriptorMissing,
        "A Source Package in the header metadata of this MXF file has no Descriptor.",
        no_descriptor,
    );
    let (set, details) = split(found.track_id_missing);
    add(
        &set,
        &st377_1::TrackIdMissing,
        "A track in the header metadata of this MXF file has no Track ID.",
        details,
    );
    let (set, details) = split(found.track_id_zero);
    add(
        &set,
        &st377_1::TrackIdZero,
        "A track in the header metadata of this MXF file has Track ID 0.",
        details,
    );
    let (set, details) = split(found.track_id_twice);
    add(
        &set,
        &st377_1::PackageTrackIdNotUnique,
        "Two tracks of one package in this MXF file have the same Track ID.",
        details,
    );
    let (set, details) = split(found.clip_unresolved);
    add(
        &set,
        &st377_1::SourceClipTrackUnresolved,
        "A Source Clip in this MXF file names a track that its package does not have.",
        details,
    );
    let (set, details) = split(found.clip_not_essence);
    add(
        &set,
        &st377_1::MaterialPackageClipNotEssence,
        "A Source Clip on an essence track of the Material Package of this MXF file links to a track that is not an essence track.",
        details,
    );
    let (set, details) = split(found.chain_end);
    add(
        &set,
        &st377_1::SourceClipChainEnd,
        "A Source Clip in this MXF file ends its chain of references with one ID zero and the other not.",
        details,
    );
    let (set, details) = split(found.origin);
    add(
        &set,
        &st377_1::MaterialPackageOriginNotZero,
        "A track of the Material Package of this MXF file has an Origin other than zero.",
        details,
    );
    let (set, details) = split(found.descriptor);
    add(
        &set,
        &st377_1::MaterialPackageDescriptor,
        "The Material Package of this MXF file has a Descriptor.",
        details,
    );
    let (set, details) = split(found.track_number);
    add(
        &set,
        &st377_1::TrackNumberNotZero,
        "A track of this MXF file that should have Track Number 0 has another.",
        details,
    );
    let (set, details) = split(found.mp_track_number);
    add(
        &set,
        &st377_1::MaterialPackageTrackNumberNotZero,
        "A track of the Material Package of this MXF file has a Track Number other than 0.",
        details,
    );
    let (set, details) = split(element_tracks.other);
    add(
        &set,
        &st377_1::EssenceTrackNumberMismatch,
        "The essence elements of this MXF file do not match the Track Numbers of its File Package tracks.",
        details,
    );
    add(
        "PrimerPack",
        &st377_1::LocalTagNotInPrimer,
        "A set in this MXF file uses a local tag that the Primer Pack does not list.",
        primed.unlisted,
    );
    add(
        "PrimerPack",
        &st377_1::LocalTagListedTwice,
        "The Primer Pack of this MXF file lists a local tag more than once.",
        primed.twice,
    );
    add(
        "PrimerPack",
        &st377_1::DynamicLocalTagNotSingle,
        "The Primer Pack of this MXF file gives one item more than one dynamic local tag.",
        primed.dynamic_twice,
    );
    add(
        "PrimerPack",
        &st377_1::LocalTagZero,
        "This MXF file uses local tag 0000h, which no item may have.",
        primed.zero,
    );
    add(
        "PrimerPack",
        &st377_1::StaticLocalTagUnknown,
        "The Primer Pack of this MXF file uses a static local tag that Annex H does not assign.",
        primed.static_unknown,
    );
    add(
        "PrimerPack",
        &st377_1::StaticLocalTagMismatch,
        "The Primer Pack of this MXF file maps a static local tag to another item than Annex H gives it.",
        primed.static_mismatch,
    );
    add(
        "Preface",
        &st377_1::InFileWeakReferenceTargetMissing,
        "The Primary Package of this MXF file names a set the file does not have.",
        weak_missing,
    );
    add(
        "Preface",
        &st377_1::InFileWeakReferenceTargetType,
        "The Primary Package of this MXF file names a set that is not a Package.",
        weak_type,
    );
    let n = unreached.len();
    add(
        unreached.first().map_or("Preface", |(class, _)| class.as_str()),
        &st377_1::SetNotReachedFromPreface,
        "A set in the header metadata of this MXF file is not reached from the Preface by strong references.",
        unreached
            .iter()
            .take(5)
            .map(|(_, text)| text.clone())
            .chain((n > 5).then(|| format!("and {} more", n - 5)))
            .collect(),
    );
    let n = dangling.len();
    add(
        dangling.first().map_or("Preface", |r| r.class.as_str()),
        &st377_1::StrongReferenceTargetMissing,
        "A strong reference in the header metadata of this MXF file names a set the file does not have.",
        dangling
            .iter()
            .take(5)
            .map(|r| {
                format!(
                    "{} partition: {} {} references {}, which no set of the file has as its InstanceUID",
                    r.partition,
                    r.class,
                    r.property,
                    uuid::Uuid::from_bytes(r.target)
                )
            })
            .chain((n > 5).then(|| format!("and {} more", n - 5)))
            .collect(),
    );
    let n = shared.len();
    add(
        shared.first().map_or("Preface", |(_, r)| r.class.as_str()),
        &st377_1::StrongReferenceTargetShared,
        "A set in the header metadata of this MXF file is the target of more than one strong reference.",
        shared
            .iter()
            .take(5)
            .map(|(a, b)| {
                format!(
                    "{} partition: {} {} and {} {} both reference {}",
                    a.partition,
                    a.class,
                    a.property,
                    b.class,
                    b.property,
                    uuid::Uuid::from_bytes(a.target)
                )
            })
            .chain((n > 5).then(|| format!("and {} more", n - 5)))
            .collect(),
    );
    for (f, at) in &lengths {
        use crate::mxf::item_lengths::Mismatch;
        let rule = match f.mismatch {
            Mismatch::Fixed { .. } => &st377_1::ItemLengthMismatch,
            _ => &st377_1::ArrayLengthMismatch,
        };
        let uid = f.instance.map(uuid::Uuid::from_bytes);
        let set = uid.map_or_else(
            || f.class.clone(),
            |u| format!("{}[InstanceID=urn:uuid:{u}]", f.class),
        );
        issues.push(
            ValidationIssue::from_rule(rule, ed, crate::mxf::item_lengths::describe(f))
                .with_detail(format!(
                    "MXF file at {}: {} partition{}: the {} item of {}{}",
                    path.display(),
                    at.join(" and "),
                    if at.len() > 1 { "s" } else { "" },
                    f.item,
                    f.class,
                    uid.map_or_else(String::new, |u| format!(" {u}")),
                ))
                .with_location(Location::mxf_set(path, set)),
        );
    }
    issues
}

/// The sets of one copy of the header metadata that no chain of Strong
/// References from its Preface reaches (§9.5.1), by class and InstanceUID.
/// Sets without an InstanceUID are left out: nothing can reference them.
fn unreached_sets(
    dict: &MetaDictionary,
    sets: &[LocalSet],
    refs: &[StrongRef],
    which: &str,
) -> Vec<(String, String)> {
    let Some(root) = sets
        .iter()
        .find(|s| auid_bytes(&s.key).is_some_and(|k| is_structural(&k, 0x2f)))
        .and_then(instance_uid)
    else {
        return Vec::new();
    };
    let mut edges: std::collections::HashMap<[u8; 16], Vec<[u8; 16]>> =
        std::collections::HashMap::new();
    for r in refs {
        if let Some(holder) = r.set.1 {
            edges.entry(holder).or_default().push(r.target);
        }
    }
    let mut reached = std::collections::HashSet::from([root]);
    let mut todo = vec![root];
    while let Some(uid) = todo.pop() {
        for t in edges.get(&uid).into_iter().flatten() {
            if reached.insert(*t) {
                todo.push(*t);
            }
        }
    }
    sets.iter()
        .filter_map(|s| {
            let uid = instance_uid(s)?;
            if reached.contains(&uid) {
                return None;
            }
            let k = auid_bytes(&s.key)?;
            let class = class_of(dict, &k).map_or_else(|| ul_text(&k), |c| c.symbol.clone());
            let uid = uuid::Uuid::from_bytes(uid);
            let text = format!("{which} partition: {class} {uid} is not reached from the Preface");
            Some((format!("{class}[InstanceID=urn:uuid:{uid}]"), text))
        })
        .collect()
}

/// A Strong Reference of a header metadata set (ST 377-1 §4.1).
struct StrongRef {
    /// `header` or `footer`: the partition whose header metadata has it.
    partition: &'static str,
    /// The class of the set that holds it.
    class: String,
    /// The property.
    property: String,
    /// The InstanceUID it names.
    target: [u8; 16],
    /// The set that holds it: its place in the header metadata, and its
    /// InstanceUID.
    set: (usize, Option<[u8; 16]>),
}

/// A set of the header metadata, for the outline of a Track File whose
/// header metadata the RegXML conversion refuses.
pub(super) struct RawNode {
    /// The class, by its register symbol (its key when the registers do
    /// not know it).
    pub class: String,
    pub instance: [u8; 16],
    /// The InstanceUIDs it references strongly, in order.
    pub targets: Vec<[u8; 16]>,
}

/// The sets of the header metadata of the partition at `at` that have an
/// InstanceUID, with their Strong References. `None` when they cannot be
/// read.
pub(super) fn raw_nodes<R: Read + Seek>(r: &mut R, at: u64) -> Option<Vec<RawNode>> {
    let dict = crate::mxf::metadata::dictionaries()?;
    r.seek(SeekFrom::Start(at)).ok()?;
    let sets = local_sets(r)?;
    let mut targets: std::collections::HashMap<usize, Vec<[u8; 16]>> =
        std::collections::HashMap::new();
    for r in strong_refs(dict, &sets, "header") {
        targets.entry(r.set.0).or_default().push(r.target);
    }
    Some(
        sets.iter()
            .enumerate()
            .filter_map(|(i, set)| {
                let key = auid_bytes(&set.key)?;
                Some(RawNode {
                    class: class_of(dict, &key).map_or_else(|| ul_text(&key), |c| c.symbol.clone()),
                    instance: instance_uid(set)?,
                    targets: targets.remove(&i).unwrap_or_default(),
                })
            })
            .collect(),
    )
}

/// The InstanceUID of a set.
pub(super) fn set_instance_uid(set: &LocalSet) -> Option<[u8; 16]> {
    instance_uid(set)
}

/// The InstanceUID of a set.
fn instance_uid(set: &LocalSet) -> Option<[u8; 16]> {
    set.items
        .iter()
        .find(|i| auid_bytes(&i.key).is_some_and(|k| unversioned(&k) == INSTANCE_UID))
        .and_then(|i| <[u8; 16]>::try_from(&i.value[..]).ok())
}

/// The Strong References of the sets whose class the registers know: the
/// values of their properties of a strong reference type, or of a set or
/// array of one (a batch or array: a count and an element size of 16, then
/// the references). Sets of classes the registers do not know are not read.
fn strong_refs(
    dict: &MetaDictionary,
    sets: &[LocalSet],
    partition: &'static str,
) -> Vec<StrongRef> {
    let is_strong = |t: &Auid| {
        matches!(
            dict.get_definition(t),
            Some(Definition::Type(
                regxml_dict::TypeDefinition::StrongReference(_)
            ))
        )
    };
    // The properties of each class read and of the classes it derives
    // from, by their key without the version byte.
    type Props<'d> = std::collections::HashMap<[u8; 16], &'d regxml_dict::PropertyDefinition>;
    let mut by_class: std::collections::HashMap<String, Props> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for (at, set) in sets.iter().enumerate() {
        let Some(class) = auid_bytes(&set.key).and_then(|k| class_of(dict, &k)) else {
            continue;
        };
        let props = by_class.entry(class.symbol.clone()).or_insert_with(|| {
            let mut props = Props::new();
            let mut c = Some(class);
            for _ in 0..32 {
                let Some(cd) = c else { break };
                for m in dict.get_members_of(cd) {
                    if let (Some(k), Some(Definition::Property(p))) =
                        (auid_bytes(&m), dict.get_definition(&m))
                    {
                        props.entry(unversioned(&k)).or_insert(p);
                    }
                }
                c = match cd
                    .parent_class
                    .as_ref()
                    .and_then(|p| dict.get_definition(p))
                {
                    Some(Definition::Class(parent)) => Some(parent),
                    _ => None,
                };
            }
            props
        });
        for item in &set.items {
            let Some(k) = auid_bytes(&item.key) else {
                continue;
            };
            let Some(p) = props.get(&unversioned(&k)) else {
                continue;
            };
            let v = &item.value;
            let targets: Vec<[u8; 16]> = match dict.get_definition(&p.property_type) {
                Some(Definition::Type(regxml_dict::TypeDefinition::StrongReference(_)))
                    if v.len() == 16 =>
                {
                    vec![<[u8; 16]>::try_from(&v[..]).unwrap_or_default()]
                }
                Some(Definition::Type(
                    regxml_dict::TypeDefinition::Set(regxml_dict::definition::SetTypeDef {
                        element_type,
                        ..
                    })
                    | regxml_dict::TypeDefinition::VariableArray(
                        regxml_dict::definition::VariableArrayTypeDef { element_type, .. },
                    ),
                )) if is_strong(element_type)
                    && v.len() >= 8
                    && v[4..8] == [0, 0, 0, 16]
                    && u32::from_be_bytes([v[0], v[1], v[2], v[3]]) as usize * 16
                        == v.len() - 8 =>
                {
                    v[8..].as_chunks::<16>().0.to_vec()
                }
                _ => Vec::new(),
            };
            out.extend(targets.into_iter().map(|target| StrongRef {
                partition,
                class: class.symbol.clone(),
                property: p.symbol.clone(),
                target,
                set: (at, instance_uid(set)),
            }));
        }
    }
    out
}

fn raw_sets_of(dict: &MetaDictionary, sets: &[LocalSet]) -> RawSets {
    let mut out = RawSets::default();
    let name = |key: &[u8; 16]| {
        class_of(dict, key).map_or_else(|| format!("set {}", ul_text(key)), |c| c.symbol.clone())
    };
    // Strong references of the DMS-1 sets: a 16-byte value, or a batch or
    // array of 16-byte values (count and size first).
    let mut dms1_refs: Vec<([u8; 16], String)> = Vec::new();
    for set in sets {
        let Some(key) = auid_bytes(&set.key) else {
            continue;
        };
        out.material_packages += usize::from(is_structural(&key, 0x36));
        out.essence_data_sets += usize::from(is_structural(&key, 0x23));
        if is_structural(&key, 0x2f) {
            let n = set
                .items
                .iter()
                .filter(|i| {
                    auid_bytes(&i.key)
                        .is_some_and(|k| unversioned(&k) == CONFORMS_TO_SPECIFICATIONS)
                })
                .count();
            out.preface_conforms_to = out.preface_conforms_to.max(n);
        }
        if is_iab_essence_descriptor(&key) && out.iab_max_object_count.is_none() {
            out.iab_max_object_count = set.items.iter().find_map(|i| {
                let k = auid_bytes(&i.key)?;
                let v = <[u8; 2]>::try_from(&i.value[..]).ok()?;
                (unversioned(&k) == IAB_MAX_OBJECT_COUNT).then(|| u16::from_be_bytes(v))
            });
        }
        if is_iab_channel_sub_descriptor(&key) {
            out.iab_channels.push(iab_channel_sub(set));
        }
        let has_generation = set
            .items
            .iter()
            .any(|i| auid_bytes(&i.key).is_some_and(|k| unversioned(&k) == GENERATION_UID));
        if !has_generation && !is_identification(&key) {
            out.without_generation.push(name(&key));
        }
        if !is_dms1(&key) {
            continue;
        }
        let Some(class) = class_of(dict, &key) else {
            out.dms1_extensions
                .push(format!("set {} of no ST 380 class", ul_text(&key)));
            continue;
        };
        let members = members_of(dict, class);
        for item in &set.items {
            let Some(k) = auid_bytes(&item.key) else {
                continue;
            };
            if !members.contains(&unversioned(&k)) {
                out.dms1_extensions
                    .push(format!("item {} in {}", ul_text(&k), class.symbol));
            }
            let v = &item.value;
            let refs: Vec<[u8; 16]> = if v.len() == 16 {
                vec![<[u8; 16]>::try_from(&v[..]).unwrap_or_default()]
            } else if v.len() >= 8
                && v[4..8] == [0, 0, 0, 16]
                && u32::from_be_bytes([v[0], v[1], v[2], v[3]]) as usize * 16 == v.len() - 8
            {
                v[8..].as_chunks::<16>().0.to_vec()
            } else {
                Vec::new()
            };
            dms1_refs.extend(refs.into_iter().map(|r| (r, class.symbol.clone())));
        }
    }
    for set in sets {
        let Some(key) = auid_bytes(&set.key) else {
            continue;
        };
        if class_of(dict, &key).is_some() {
            continue;
        }
        if let Some((_, from)) =
            instance_uid(set).and_then(|id| dms1_refs.iter().find(|(r, _)| *r == id))
        {
            out.dms1_extensions
                .push(format!("set {} referenced from {from}", ul_text(&key)));
        }
    }
    out.dms1_extensions.sort();
    out.dms1_extensions.dedup();
    out
}

fn check(
    facts: &HeaderFacts,
    raw: Option<&RawSets>,
    path: &Path,
    ed: St2067_5Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    // `set`: the header metadata set the finding is about (see
    // `Location::mxf_set`).
    let mut add =
        |set: String, rule: &'static Rule<St2067_5Edition>, message: String, detail: String| {
            issues.push(
                ValidationIssue::from_rule(rule, ed, message)
                    .with_detail(format!("MXF file at {}: {detail}", path.display()))
                    .with_location(Location::mxf_set(path, set)),
            );
        };
    let file_package: Option<&Package> = facts.top_level().next();
    let material = facts.packages.iter().find(|p| p.material);
    let storage = || named("ContentStorage", facts.content_storage.as_deref());
    let preface = || named("Preface", facts.preface.as_deref());
    let descriptor = |p: &Package| match &p.descriptor {
        Some(d) => named(&d.class, d.instance.as_deref()),
        None => named("SourcePackage", p.instance.as_deref()),
    };

    // §5.3 Content Storage: 1 material package, 1 top-level file package.
    let materials = facts
        .packages
        .iter()
        .filter(|p| p.material)
        .count()
        .max(raw.map_or(0, |r| r.material_packages));
    let mut referenced: Vec<String> = facts
        .referenced
        .iter()
        .map(|r| r.trim().to_ascii_lowercase())
        .filter(|r| !is_zero_umid(r))
        .collect();
    referenced.sort();
    referenced.dedup();
    let absent: Vec<&str> = referenced
        .iter()
        .filter(|r| {
            !facts
                .packages
                .iter()
                .any(|p| !p.material && p.id.as_deref().is_some_and(|id| same_id(id, r)))
        })
        .map(String::as_str)
        .collect();
    if materials != 1 || referenced.len() != 1 || !absent.is_empty() {
        add(
            storage(),
            &st2067_5::ContentStoragePackages,
            "This MXF file does not hold one material package playing one file package of the file."
                .into(),
            format!(
                "{materials} material package(s); the material package Source Clips reference {} package(s){}{}",
                referenced.len(),
                if referenced.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", referenced.join(", "))
                },
                if absent.is_empty() {
                    String::new()
                } else {
                    format!("; not a Source Package of the Content Storage: {}", absent.join(", "))
                }
            ),
        );
    }

    // §5.3 Essence Container Data: one entry, for the top-level file package.
    let essence_sets = raw.map_or(facts.essence_data.len(), |r| r.essence_data_sets);
    let linked_elsewhere = match (facts.essence_data.as_slice(), file_package) {
        ([d], Some(fp)) if referenced.len() == 1 => {
            let fp_id = fp.id.as_deref().unwrap_or("");
            (!d.linked.as_deref().is_some_and(|l| same_id(l, fp_id)))
                .then(|| d.linked.clone().unwrap_or_else(|| "absent".into()))
        }
        _ => None,
    };
    if facts.essence_data.len() != 1 || essence_sets != 1 || linked_elsewhere.is_some() {
        add(
            storage(),
            &st2067_5::EssenceContainerDataNotSingle,
            "This MXF file does not have one Essence Container Data entry for its file package."
                .into(),
            match &linked_elsewhere {
                Some(linked) => format!(
                    "the Essence Container Data Linked Package UID is {linked}; the top-level file package is {}",
                    file_package.and_then(|p| p.id.as_deref()).unwrap_or("")
                ),
                None => format!(
                    "the Content Storage references {} Essence Container Data set(s); the header metadata holds {essence_sets}",
                    facts.essence_data.len()
                ),
            },
        );
    }

    // §5.1.1, §5.1.3 and the §5.3 Material Package constraint.
    for (which, p) in [
        ("material package", material),
        ("file package", file_package),
    ] {
        let Some(p) = p else { continue };
        let n = p.tracks.iter().filter(|t| t.is_essence()).count();
        // The Sequence of the second essence track; without one, of the
        // first timeline track (whose data definition is not an essence
        // kind); else the package.
        let at = match p
            .tracks
            .iter()
            .filter(|t| t.is_essence())
            .nth(1)
            .or_else(|| {
                (n == 0)
                    .then(|| p.tracks.iter().find(|t| t.timeline))
                    .flatten()
            }) {
            Some(t) => named("Sequence", t.sequence.as_deref()),
            None if p.material => named("MaterialPackage", p.instance.as_deref()),
            None => named("SourcePackage", p.instance.as_deref()),
        };
        if n != 1 {
            add(
                at,
                &st2067_5::EssenceTrackNotSingle,
                format!("The {which} of this MXF file has {n} essence tracks; IMF requires one."),
                format!("the {which} has {n} timeline tracks with a picture, sound or data data definition"),
            );
        }
    }

    // §5.3 Material Package: compliant with OP1a, a single item (ST 377-1
    // §8.3.1): one Source Clip, as long as the top-level file package.
    if let Some(mp) = material {
        let fp_track = file_package.and_then(|p| p.tracks.iter().find(|t| t.is_essence()));
        for t in mp.tracks.iter().filter(|t| t.is_essence()) {
            if t.clips != 1 {
                add(
                    named("Sequence", t.sequence.as_deref()),
                    &st2067_5::MaterialPackageSourceClipNotSingle,
                    format!(
                        "The material package essence track of this MXF file has {} Source Clips; OP1a allows one.",
                        t.clips
                    ),
                    format!(
                        "material package essence track Sequence with {} Source Clip(s)",
                        t.clips
                    ),
                );
                continue;
            }
            let Some(fp_track) = fp_track else { continue };
            if let (Some(d1), Some((n1, e1)), Some(d2), Some((n2, e2))) = (
                count(t.clip_duration.as_deref()),
                positive_rate(t.edit_rate.as_deref()),
                count(fp_track.duration.as_deref()),
                positive_rate(fp_track.edit_rate.as_deref()),
            ) {
                // Durations as time: d1·e1/n1 and d2·e2/n2, scaled by n1·n2;
                // one material package edit unit is e1·n2 on that scale.
                // count() parses any i128: skip the comparison on overflow.
                let scaled = |d: i128, e: i128, n: i128| d.checked_mul(e)?.checked_mul(n);
                let gap = scaled(d1, e1, n2)
                    .zip(scaled(d2, e2, n1))
                    .and_then(|(a, b)| a.checked_sub(b))
                    .and_then(i128::checked_abs);
                let unit = e1.checked_mul(n2);
                if gap.zip(unit).is_some_and(|(g, u)| g >= u) {
                    add(
                        named("SourceClip", t.clip.as_deref()),
                        &st2067_5::MaterialPackageDurationMismatch,
                        "The material package of this MXF file does not last as long as its file package."
                            .into(),
                        format!(
                            "material package Source Clip Duration {d1} at {}; top-level file package essence Sequence Duration {d2} at {}",
                            t.edit_rate.as_deref().unwrap_or(""),
                            fp_track.edit_rate.as_deref().unwrap_or("")
                        ),
                    );
                }
            }
        }
    }

    // §5.3 Source Package: a single essence descriptor.
    if let Some(fp) = file_package.filter(|p| p.descriptor.is_none()) {
        add(
            named("SourcePackage", fp.instance.as_deref()),
            &st2067_5::EssenceDescriptorMissing,
            "The file package of this MXF file has no essence descriptor.".into(),
            format!(
                "top-level file package {} has no Descriptor",
                fp.id.as_deref().unwrap_or("")
            ),
        );
    }

    // §5.2.2: one essence container label, in the Preface too.
    let preface_labels: Vec<&str> = facts
        .preface_labels
        .iter()
        .map(String::as_str)
        .filter(|l| !is_multiple_wrappings(l))
        .collect();
    if preface_labels.len() != 1 {
        add(
            preface(),
            &st2067_5::EssenceContainerLabelNotSingle,
            format!(
                "The Preface of this MXF file lists {} essence container labels; IMF requires one.",
                preface_labels.len()
            ),
            format!(
                "Preface EssenceContainers: {}",
                if preface_labels.is_empty() {
                    "empty or absent".to_string()
                } else {
                    preface_labels.join(", ")
                }
            ),
        );
    }

    // §5.1.1 item 13.
    if let Some(fp) = file_package.and_then(|p| p.id.as_deref()) {
        let primary = facts.primary_package.as_deref().unwrap_or("");
        if !primary.trim().eq_ignore_ascii_case(fp.trim()) {
            add(
                preface(),
                &st2067_5::PrimaryPackageNotFilePackage,
                "The primary package of this MXF file is not its top-level file package.".into(),
                format!(
                    "Preface PrimaryPackage is {}; the top-level file package is {fp}",
                    match facts.primary_package.as_deref() {
                        None => "absent",
                        // The RegXML leaves the value out when no package of
                        // the file has the InstanceUID it names (ST 377-1
                        // InFileWeakReferenceTargetMissing says which).
                        Some(p) if p.trim().is_empty() => "a reference to no package of the file",
                        Some(p) => p,
                    }
                ),
            );
        }
    }

    if let Some(p) = file_package {
        let container = p.descriptor.as_ref().and_then(|d| d.container.as_deref());
        let wrap = container.and_then(wrapping);
        let tracks = p
            .tracks
            .iter()
            .filter(|t| t.is_essence())
            .map(|t| ("file", t))
            .chain(
                material
                    .into_iter()
                    .flat_map(|m| m.tracks.iter().filter(|t| t.is_essence()))
                    .map(|t| ("material", t)),
            );
        for (which, t) in tracks {
            // §5.1.7.
            if which == "file" && t.kind() == Kind::Picture && wrap == Some(Wrapping::Clip) {
                add(
                    descriptor(p),
                    &st2067_5::PictureNotFrameWrapped,
                    "The picture essence of this MXF file is clip wrapped; IMF requires frame wrapping.".into(),
                    format!("the File Descriptor's Essence Container is {}", container.unwrap_or("")),
                );
            }
            // §5.3 Track (Timeline).
            let d = p.descriptor.as_ref();
            let (expected, what) = match wrap {
                Some(Wrapping::Frame) => (d.and_then(|d| d.sample_rate.as_deref()), "Sample Rate"),
                Some(Wrapping::Clip)
                    if t.kind() == Kind::Sound && container.is_some_and(is_pcm) =>
                {
                    (
                        d.and_then(|d| d.audio_sample_rate.as_deref()),
                        "Audio Sampling Rate",
                    )
                }
                _ => (None, ""),
            };
            if let (Some(rate), Some(expected)) = (t.edit_rate.as_deref(), expected) {
                if let (Some(a), Some(b)) = (rational(rate), rational(expected)) {
                    // Interlaced (SeparateFields): each content package
                    // holds two fields, so the edit rate is the frame rate
                    // while the Sample Rate is the rate of the stored
                    // rectangles, the fields (ST 377-1 G.2.2; ST 422 Table
                    // A.1 gives the field rate for I1 and I2). Either is
                    // accepted, as for the CPL frame rate.
                    let field_rate = d.is_some_and(|d| d.separate_fields)
                        && rational(&format!("{}/{}", a.0 * 2, a.1)) == Some(b);
                    if a != b && !field_rate {
                        add(
                            named(&t.class, t.instance.as_deref()),
                            &st2067_5::TrackEditRate,
                            format!(
                                "The {which} package essence track of this MXF file has edit rate {rate}, not the {} {expected}.",
                                what.to_lowercase()
                            ),
                            format!("{which} package essence track EditRate {rate}; descriptor {what} {expected}"),
                        );
                    }
                }
            }
        }
    }

    // §5.3 Essence Container Data.
    for d in &facts.essence_data {
        let sid = |s: &Option<String>| {
            s.as_deref()
                .and_then(|v| v.trim().parse::<u32>().ok())
                .filter(|v| *v != 0)
        };
        let (body, index) = (sid(&d.body_sid), sid(&d.index_sid));
        if body.is_none() || index.is_none() || body == index {
            let show = |v: Option<u32>| v.map_or_else(|| "absent".to_string(), |v| v.to_string());
            add(
                named("EssenceData", d.instance.as_deref()),
                &st2067_5::EssenceContainerDataStreamIds,
                "The Essence Container Data of this MXF file does not give a BodySID and a different IndexSID.".into(),
                format!("EssenceContainerData BodySID {}, IndexSID {}", show(body), show(index)),
            );
        }
    }

    // §5.3 Wave Audio Essence Descriptor for uncompressed PCM audio (the
    // Broadcast Wave and AES3 mappings).
    for d in facts.top_level().filter_map(|p| p.descriptor.as_ref()) {
        let pcm = d
            .container
            .as_deref()
            .and_then(crate::mxf::audio_mca::parse_ul_bytes)
            .is_some_and(|ul| crate::mxf::partitions::is_pcm_mapping(&ul));
        if pcm && !matches!(d.class.as_str(), "WAVEPCMDescriptor" | "AES3PCMDescriptor") {
            add(
                named(&d.class, d.instance.as_deref()),
                &st2067_5::WaveDescriptorMissing,
                "This PCM audio MXF file has no Wave Audio Essence Descriptor.".into(),
                format!(
                    "the top-level file package descriptor is a {} with essence container {}",
                    d.class,
                    d.container.as_deref().unwrap_or("")
                ),
            );
        }
    }

    // §5.3 Multiple Descriptor.
    if facts.multiple_descriptor && !(facts.vbi && facts.anc) {
        add(
            "MultipleDescriptor".to_string(),
            &st2067_5::MultipleDescriptorNotAllowed,
            "This MXF file uses a Multiple Descriptor without carrying both VBI and ANC data."
                .into(),
            format!(
                "MultipleDescriptor present; VBI Data Descriptor {}, ANC Data Descriptor {}",
                if facts.vbi { "present" } else { "absent" },
                if facts.anc { "present" } else { "absent" }
            ),
        );
    }

    // §5.3 Sequence and SourceClip: durations updated when writing ends.
    // A Source Clip, where an unknown duration of the essence starts (its
    // Sequence then has one too); else the first.
    if let Some((class, id)) = facts
        .unknown_durations
        .iter()
        .find(|(c, _)| c == "SourceClip")
        .or(facts.unknown_durations.first())
    {
        let at = named(class, id.as_deref());
        let mut sets: Vec<String> = facts
            .unknown_durations
            .iter()
            .map(|(s, _)| s.clone())
            .collect();
        sets.sort();
        sets.dedup();
        add(
            at,
            &st2067_5::DurationUnknown,
            "This MXF file still gives an unknown duration (-1) in its header metadata.".into(),
            format!(
                "{} on a Timeline Track with Duration -1 in the header metadata read (the \
                 footer copy when there is one)",
                sets.join(", ")
            ),
        );
    }

    // §5.3 MPEG Descriptor.
    const MPEG_ITEMS: &[(&str, &str)] = &[
        ("PictureCompression", "Picture Essence Coding"),
        ("DisplayWidth", "Display Width"),
        ("DisplayHeight", "Display Height"),
        ("ImageAspectRatio", "Aspect Ratio"),
        ("ConstantBPictureCount", "Constant B Frames"),
        ("MaxGOP", "Max GOP"),
        ("MaxBPictureCount", "B Picture Count"),
        ("BitRate", "Bit Rate"),
        ("ProfileAndLevel", "Profile And Level"),
        ("VerticalSubsampling", "Vertical Subsampling"),
    ];
    // "When present for MPEG video component files": a file whose essence
    // container is MPEG video, by its label: an MPEG elementary stream of a
    // video stream ID (ST 381-1: 0204, byte 15 60h to 6Fh) or AVC (ST
    // 381-3: 020f, 0210).
    let mpeg_video = facts.labels.iter().any(|l| {
        crate::mxf::audio_mca::parse_ul_bytes(l).is_some_and(|ul| {
            ul[..4] == [0x06, 0x0e, 0x2b, 0x34]
                && ul[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02]
                && (matches!(ul[13], 0x0f | 0x10)
                    || (ul[13] == 0x04 && (0x60..=0x6f).contains(&ul[14])))
        })
    });
    for (k, items) in facts.mpeg.iter().enumerate().filter(|_| mpeg_video) {
        let missing: Vec<&str> = MPEG_ITEMS
            .iter()
            .filter(|(name, _)| !items.iter().any(|i| i == name))
            .map(|(_, label)| *label)
            .collect();
        if !missing.is_empty() {
            add(
                format!("MPEGVideoDescriptor[{}]", k + 1),
                &st2067_5::MpegDescriptorItemMissing,
                "The MPEG video descriptor of this MXF file leaves out items IMF requires.".into(),
                format!("MPEG Video Descriptor without {}", missing.join(", ")),
            );
        }
    }

    // §5.3 VBI Data Descriptor, ANC Data Descriptor.
    let st436 = |mapping: u8| {
        facts.labels.iter().any(|l| {
            crate::mxf::audio_mca::parse_ul_bytes(l).is_some_and(|ul| {
                ul[..4] == [0x06, 0x0e, 0x2b, 0x34]
                    && ul[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02]
                    && ul[13] == mapping
            })
        })
    };
    if st436(0x0d) && !facts.vbi {
        add(
            file_package.map_or_else(preface, descriptor),
            &st2067_5::VbiDescriptorMissing,
            "This VBI data MXF file has no VBI Data Descriptor.".into(),
            "the header metadata names the ST 436 VBI Line mapping as an essence container but has no VBI Data Descriptor".into(),
        );
    }
    if st436(0x0e) && !facts.anc {
        add(
            file_package.map_or_else(preface, descriptor),
            &st2067_5::AncDescriptorMissing,
            "This ANC data MXF file has no ANC Data Descriptor.".into(),
            "the header metadata names the ST 436 ANC Packet mapping as an essence container but has no ANC Data Descriptor".into(),
        );
    }

    // §5.3.1 Generation IDs.
    let unresolved: Vec<String> = facts
        .linked_generations
        .iter()
        .filter(|(_, v)| {
            !facts
                .generations
                .iter()
                .any(|g| g.trim().eq_ignore_ascii_case(v.trim()))
        })
        .map(|(set, v)| format!("{set} {v}"))
        .collect();
    if facts.identifications == 0 {
        add(
            "Identification".to_string(),
            &st2067_5::GenerationIdNotResolved,
            "This MXF file has no Identification set for its metadata to refer to.".into(),
            "the header metadata has no Identification set".into(),
        );
    } else if !unresolved.is_empty() {
        let n = unresolved.len();
        add(
            "Identification".to_string(),
            &st2067_5::GenerationIdNotResolved,
            "A Generation ID in this MXF file refers to no Identification set of the file.".into(),
            format!(
                "{n} Generation UID(s) match no This Generation UID of an Identification set: {}{}",
                unresolved[..n.min(5)].join("; "),
                if n > 5 { "; …" } else { "" }
            ),
        );
    }

    // §5.3.1: every data set has a Generation ID.
    if let Some(raw) = raw.filter(|r| !r.without_generation.is_empty()) {
        let mut classes: Vec<(String, usize)> = Vec::new();
        for c in &raw.without_generation {
            match classes.iter_mut().find(|(n, _)| n == c) {
                Some((_, k)) => *k += 1,
                None => classes.push((c.clone(), 1)),
            }
        }
        let n = raw.without_generation.len();
        add(
            classes[0].0.clone(),
            &st2067_5::GenerationIdMissing,
            "Sets of this MXF file's header metadata have no Generation ID.".into(),
            format!(
                "{n} set(s) without a Generation UID: {}{}",
                classes
                    .iter()
                    .take(8)
                    .map(|(c, k)| if *k > 1 {
                        format!("{c} ({k})")
                    } else {
                        c.clone()
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                if classes.len() > 8 { ", …" } else { "" }
            ),
        );
    }

    // §5.3 Static Track. ST 429-6:2006 §8.2 requires the Cryptographic
    // Framework of an encrypted Track File on a Static DM Track of the
    // top-level File Package: that track is not counted.
    let crypto = facts
        .top_level()
        .flat_map(|p| &p.tracks)
        .filter(|t| t.is_static && t.crypto_framework)
        .count();
    if facts.static_tracks > crypto && !facts.isxd {
        add(
            "StaticTrack".to_string(),
            &st2067_5::StaticTrackMetadata,
            "This MXF file carries metadata on a static track; IMF prefers an event track.".into(),
            format!(
                "{} Static Track(s) in the header metadata; static metadata should be on an \
                 Event Track lasting the whole file",
                facts.static_tracks - crypto
            ),
        );
    }

    // §5.4.1 Private and application-defined descriptive metadata schemes.
    let mut private: Vec<&str> = facts
        .dm_frameworks
        .iter()
        .filter_map(|f| match f.as_deref() {
            None => Some("a set not in the SMPTE registers"),
            Some(name) if !PUBLIC_FRAMEWORKS.contains(&name) => Some(name),
            Some(_) => None,
        })
        .collect();
    private.sort_unstable();
    private.dedup();
    let extensions: Vec<&str> = raw
        .map(|r| r.dms1_extensions.iter().map(String::as_str).collect())
        .unwrap_or_default();
    if !extensions.is_empty() {
        private.push("DMS-1 with an extension");
    }
    let listed = facts.dm_schemes.iter().any(|s| !is_public_scheme(s));
    if !private.is_empty() && !listed {
        add(
            preface(),
            &st2067_5::DescriptiveSchemeNotListed,
            "This MXF file carries descriptive metadata of a private or application-defined scheme, or a DMS-1 extension, that its Preface does not list.".into(),
            format!(
                "DM Segment framework(s): {}{}; Preface DescriptiveSchemes: {}",
                private.join(", "),
                if extensions.is_empty() {
                    String::new()
                } else {
                    format!(
                        " (not defined by ST 380: {}{})",
                        extensions[..extensions.len().min(5)].join("; "),
                        if extensions.len() > 5 { "; …" } else { "" }
                    )
                },
                if facts.dm_schemes.is_empty() {
                    "empty or absent".to_string()
                } else {
                    format!(
                        "{} (labels of the public SMPTE schemes only)",
                        facts.dm_schemes.join(", ")
                    )
                }
            ),
        );
    }

    // §5.3 Network Locator, Text Locator.
    if !facts.locators.is_empty() {
        let mut names = facts.locators.clone();
        names.dedup();
        add(
            names[0].clone(),
            &st2067_5::LocatorPresent,
            format!(
                "This MXF file has a {}; IMF essence components should not.",
                names.join(" and a ")
            ),
            format!("{} set(s) in the header metadata", names.join(", ")),
        );
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    const ED: St2067_5Edition = St2067_5Edition::V2020;
    const FP: &str =
        "urn:smpte:umid:060a2b34.01010105.01010f20.13000000.b7078739.8e494c3b.b5f91154.4799ff54";
    const MP: &str =
        "urn:smpte:umid:060a2b34.01010105.01010f20.13000000.2d720cd9.83814bd0.ba221370.6c4207a9";
    const PICTURE: &str = "urn:smpte:ul:060e2b34.04010101.01030202.01000000";
    const SOUND: &str = "urn:smpte:ul:060e2b34.04010101.01030202.02000000";
    const TIMECODE: &str = "urn:smpte:ul:060e2b34.04010101.01030201.01000000";

    const IDENTIFICATION: &str = "<r1:IdentificationList><r0:Identification>\
        <r1:GenerationID>urn:uuid:c945bb98-41df-45ca-8781-b2cacd45396c</r1:GenerationID>\
        </r0:Identification></r1:IdentificationList>";

    fn track(def: &str, rate: &str) -> String {
        track_of_length(def, rate, "24")
    }

    fn track_of_length(def: &str, rate: &str, length: &str) -> String {
        format!(
            "<r0:TimelineTrack><r1:TrackID>2</r1:TrackID><r1:TrackSegment><r0:Sequence>\
             <r1:ComponentDataDefinition>{def}</r1:ComponentDataDefinition>\
             <r1:ComponentLength>{length}</r1:ComponentLength>\
             <r1:ComponentObjects><r0:SourceClip><r1:ComponentDataDefinition>{def}</r1:ComponentDataDefinition>\
             <r1:ComponentLength>{length}</r1:ComponentLength>\
             <r1:SourcePackageID>{FP}</r1:SourcePackageID></r0:SourceClip></r1:ComponentObjects>\
             </r0:Sequence></r1:TrackSegment><r1:EditRate>{rate}</r1:EditRate></r0:TimelineTrack>"
        )
    }

    const RGBA_FRAME: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.02190100";

    /// An Essence Container Data set with IndexSID `index`, BodySID `body`
    /// linked to the package `linked`.
    fn essence_data(index: &str, body: &str, linked: &str) -> String {
        format!(
            "<r0:EssenceData><r1:LinkedPackageID>{linked}</r1:LinkedPackageID>\
             <r1:IndexStreamID>{index}</r1:IndexStreamID>\
             <r1:EssenceStreamID>{body}</r1:EssenceStreamID></r0:EssenceData>"
        )
    }

    struct Doc {
        primary: String,
        /// Preface items after PrimaryPackage.
        preface: String,
        mp_tracks: String,
        fp_tracks: String,
        descriptor: String,
        essence_data: String,
        /// The Preface EssenceContainers labels.
        labels: Vec<String>,
        /// Packages after the material and file package.
        more_packages: String,
    }

    impl Default for Doc {
        fn default() -> Self {
            Doc {
                primary: FP.into(),
                preface: IDENTIFICATION.into(),
                mp_tracks: track(TIMECODE, "24/1") + &track(PICTURE, "24/1"),
                fp_tracks: track(TIMECODE, "24/1") + &track(PICTURE, "24/1"),
                descriptor: "<r0:RGBADescriptor><r1:SampleRate>24/1</r1:SampleRate>\
                    <r1:ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.02190100</r1:ContainerFormat>\
                    </r0:RGBADescriptor>"
                    .into(),
                essence_data: essence_data("129", "1", FP),
                labels: vec![RGBA_FRAME.into()],
                more_packages: String::new(),
            }
        }
    }

    impl Doc {
        fn xml(&self) -> String {
            let labels: String = self
                .labels
                .iter()
                .map(|l| format!("<r2:AUID>{l}</r2:AUID>"))
                .collect();
            format!(
                "<r0:Preface><r1:PrimaryPackage>{}</r1:PrimaryPackage>{}\
                 <r1:EssenceContainers>{labels}</r1:EssenceContainers><r1:ContentStorageObject><r0:ContentStorage>\
                 <r1:Packages><r0:MaterialPackage><r1:PackageID>{MP}</r1:PackageID><r1:PackageTracks>{}</r1:PackageTracks></r0:MaterialPackage>\
                 <r0:SourcePackage><r1:PackageID>{FP}</r1:PackageID><r1:PackageTracks>{}</r1:PackageTracks>\
                 <r1:EssenceDescription>{}</r1:EssenceDescription></r0:SourcePackage>{}</r1:Packages>\
                 <r1:EssenceDataObjects>{}</r1:EssenceDataObjects></r0:ContentStorage></r1:ContentStorageObject></r0:Preface>",
                self.primary,
                self.preface,
                self.mp_tracks,
                self.fp_tracks,
                self.descriptor,
                self.more_packages,
                self.essence_data
            )
        }

        fn codes(&self) -> Vec<String> {
            self.codes_of(ED)
        }

        fn codes_of(&self, ed: St2067_5Edition) -> Vec<String> {
            check_header_metadata(&self.xml(), None, Path::new("a.mxf"), ed)
                .into_iter()
                .map(|i| i.code)
                .collect()
        }
    }

    /// The header metadata rules added for §5.3 and §5.3.1 apply with the
    /// same clauses in the 2013 edition.
    #[test]
    fn the_2013_edition_reports_the_same_rules() {
        const DATA: &str = "urn:smpte:ul:060e2b34.04010101.01030202.03000000";
        let v2013 = St2067_5Edition::V2013;
        let unknown = Doc {
            fp_tracks: track_of_length(PICTURE, "24/1", "-1"),
            ..Doc::default()
        };
        assert_eq!(
            unknown.codes_of(v2013),
            ["ST2067-5:2013:5.3/DurationUnknown"]
        );
        let mpeg = Doc {
            descriptor: "<r0:MPEGVideoDescriptor><r1:SampleRate>24/1</r1:SampleRate>\
                <r1:ContainerFormat>urn:smpte:ul:060e2b34.04010102.0d010301.02046001</r1:ContainerFormat>\
                </r0:MPEGVideoDescriptor>"
                .into(),
            ..Doc::default()
        };
        assert_eq!(
            mpeg.codes_of(v2013),
            ["ST2067-5:2013:5.3/MpegDescriptorItemMissing"]
        );
        let data = |mapping: &str| {
            Doc {
            mp_tracks: track(DATA, "24/1"),
            fp_tracks: track(DATA, "24/1"),
            descriptor: format!(
                "<r0:DataEssenceDescriptor><r1:SampleRate>24/1</r1:SampleRate>\
                 <r1:ContainerFormat>urn:smpte:ul:060e2b34.04010109.0d010301.02{mapping}0000</r1:ContainerFormat>\
                 </r0:DataEssenceDescriptor>"
            ),
            ..Doc::default()
        }
        };
        assert_eq!(
            data("0d").codes_of(v2013),
            ["ST2067-5:2013:5.3/VbiDescriptorMissing"]
        );
        assert_eq!(
            data("0e").codes_of(v2013),
            ["ST2067-5:2013:5.3/AncDescriptorMissing"]
        );
        let generation = Doc {
            preface: String::new(),
            ..Doc::default()
        };
        assert_eq!(
            generation.codes_of(v2013),
            ["ST2067-5:2013:5.3.1/GenerationIdNotResolved"]
        );
        let static_track = Doc {
            fp_tracks: track(PICTURE, "24/1")
                + "<r0:StaticTrack><r1:TrackID>3</r1:TrackID></r0:StaticTrack>",
            ..Doc::default()
        };
        assert_eq!(
            static_track.codes_of(v2013),
            ["ST2067-5:2013:5.3/StaticTrackMetadata"]
        );
    }

    /// A local set with `key` and the items given as (UL, value).
    fn set(key: [u8; 16], items: &[([u8; 16], Vec<u8>)]) -> LocalSet {
        LocalSet {
            key: Auid::from_bytes(key),
            items: items
                .iter()
                .map(|(k, v)| smpte_klv::MemoryTriplet::new(Auid::from_bytes(*k), v.clone()))
                .collect(),
        }
    }

    fn ul(hex: &str) -> [u8; 16] {
        let h: String = hex.chars().filter(|c| *c != '.').collect();
        let mut out = [0u8; 16];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap();
        }
        out
    }

    /// The sets these tests build model part of the header metadata only:
    /// the material package and the Essence Container Data are those of
    /// the default [`Doc`].
    fn raw_codes(raw: &RawSets, ed: St2067_5Edition) -> Vec<String> {
        let raw = RawSets {
            material_packages: raw.material_packages.max(1),
            essence_data_sets: raw.essence_data_sets.max(1),
            ..raw.clone()
        };
        check_header_metadata(&Doc::default().xml(), Some(&raw), Path::new("a.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    /// A partition pack whose batch claims more labels than its value
    /// holds is refused before it is parsed (it would reserve room for them).
    #[test]
    fn a_partition_pack_claiming_too_many_labels_is_refused() {
        let mut pack = vec![0u8; 88];
        pack[32..40].copy_from_slice(&100u64.to_be_bytes());
        pack[80..88].copy_from_slice(&[0xff, 0xff, 0xff, 0xff, 0, 0, 0, 16]);
        let mut f = ul("060e2b34.02050101.0d010201.01020400").to_vec();
        f.push(0x83);
        f.extend_from_slice(&(pack.len() as u32).to_be_bytes()[1..]);
        f.extend_from_slice(&pack);
        assert!(local_sets(&mut std::io::Cursor::new(f.clone())).is_none());
        assert!(raw_sets(&mut std::io::Cursor::new(f)).is_none());
    }

    /// A primer pack that claims more items than its value holds is
    /// refused before it is parsed (it would reserve room for them).
    #[test]
    fn a_primer_claiming_too_many_items_is_refused() {
        let mut f = Vec::new();
        let mut klv = |key: [u8; 16], v: &[u8]| {
            f.extend_from_slice(&key);
            f.push(0x83);
            f.extend_from_slice(&(v.len() as u32).to_be_bytes()[1..]);
            f.extend_from_slice(v);
        };
        let mut pack = vec![0u8; 88];
        pack[32..40].copy_from_slice(&100u64.to_be_bytes());
        klv(ul("060e2b34.02050101.0d010201.01020400"), &pack);
        let mut primer = vec![0xff, 0xff, 0xff, 0xff, 0, 0, 0, 18];
        primer.extend_from_slice(&[0; 18]);
        klv(ul("060e2b34.02050101.0d010201.01050100"), &primer);
        let mut r = std::io::Cursor::new(f);
        assert!(local_sets(&mut r).is_none());
    }

    /// §5.3.1: every data set has a Generation ID; the Identification set
    /// does not carry one (ST 377-1). Both editions.
    #[test]
    fn sets_without_a_generation_id_are_reported() {
        let dict = crate::mxf::metadata::dictionaries().unwrap();
        let generation = (ul("060e2b34.01010102.05200701.08000000"), vec![1; 16]);
        let sets = [
            set(ul("060e2b34.02530101.0d010101.01013000"), &[]),
            set(
                ul("060e2b34.02530101.0d010101.01011100"),
                std::slice::from_ref(&generation),
            ),
            set(ul("060e2b34.02530101.0d010101.01011100"), &[]),
        ];
        let raw = raw_sets_of(dict, &sets);
        assert_eq!(raw.without_generation, ["SourceClip"]);
        assert_eq!(
            raw_codes(&raw, St2067_5Edition::V2013),
            ["ST2067-5:2013:5.3.1/GenerationIdMissing"]
        );
        assert_eq!(
            raw_codes(&raw, St2067_5Edition::V2020),
            ["ST2067-5:2020:5.3.1/GenerationIdMissing"]
        );
        let all = raw_sets_of(dict, &sets[..2]);
        assert!(raw_codes(&all, ED).is_empty());
    }

    /// §5.4.1: a DMS-1 framework with an item or a set ST 380 does not
    /// define is an extension, to be listed in the Preface. Both editions.
    #[test]
    fn dms1_extensions_need_a_preface_label() {
        let dict = crate::mxf::metadata::dictionaries().unwrap();
        let generation = (ul("060e2b34.01010102.05200701.08000000"), vec![1; 16]);
        let framework = ul("060e2b34.02530101.0d010401.01010100");
        let known = (ul("060e2b34.01010104.05010101.01000000"), vec![0; 4]);
        let plain = [set(framework, &[generation.clone(), known.clone()])];
        assert!(raw_sets_of(dict, &plain).dms1_extensions.is_empty());
        // An item the register does not list for the Production Framework.
        let item = (ul("060e2b34.01010101.0e7f0101.01000000"), vec![0; 4]);
        let extended = [set(framework, &[generation.clone(), item])];
        let raw = raw_sets_of(dict, &extended);
        assert_eq!(raw.dms1_extensions.len(), 1, "{:?}", raw.dms1_extensions);
        for (ed, code) in [
            (
                St2067_5Edition::V2013,
                "ST2067-5:2013:5.4.1/DescriptiveSchemeNotListed",
            ),
            (
                St2067_5Edition::V2020,
                "ST2067-5:2020:5.4.1/DescriptiveSchemeNotListed",
            ),
        ] {
            assert_eq!(raw_codes(&raw, ed), [code]);
        }
        // A set of a class the registers do not know, referenced from it.
        let instance = ul("060e2b34.01010101.01011502.00000000");
        let private = ul("060e2b34.02530101.0e7f0101.01000000");
        let id = [9u8; 16];
        let reference = (ul("060e2b34.01010104.05010101.01000000"), id.to_vec());
        let sets = [
            set(framework, &[generation.clone(), reference]),
            set(private, &[generation, (instance, id.to_vec())]),
        ];
        let raw = raw_sets_of(dict, &sets);
        assert!(
            raw.dms1_extensions
                .iter()
                .any(|e| e.contains("referenced from")),
            "{:?}",
            raw.dms1_extensions
        );
    }

    #[test]
    fn a_conformant_file_passes() {
        assert_eq!(Doc::default().codes(), Vec::<String>::new());
    }

    #[test]
    fn two_essence_tracks_are_reported_per_package() {
        let d = Doc {
            fp_tracks: track(PICTURE, "24/1") + &track(SOUND, "24/1"),
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.1.3/EssenceTrackNotSingle"]);
    }

    #[test]
    fn the_primary_package_is_the_file_package() {
        let d = Doc {
            primary: MP.into(),
            ..Doc::default()
        };
        assert_eq!(
            d.codes(),
            ["ST2067-5:2020:5.1.1/PrimaryPackageNotFilePackage"]
        );
        let d = Doc {
            primary: String::new(),
            ..Doc::default()
        };
        assert_eq!(
            d.codes(),
            ["ST2067-5:2020:5.1.1/PrimaryPackageNotFilePackage"]
        );
    }

    #[test]
    fn clip_wrapped_picture_is_reported() {
        let d = Doc {
            descriptor: "<r0:CDCIDescriptor><r1:SampleRate>24/1</r1:SampleRate>\
                <r1:ContainerFormat>urn:smpte:ul:060e2b34.04010107.0d010301.020c0200</r1:ContainerFormat>\
                </r0:CDCIDescriptor>"
                .into(),
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.1.7/PictureNotFrameWrapped"]);
    }

    /// An interlaced picture: content packages of two fields at the frame
    /// rate, a Sample Rate at the field rate (ST 377-1 G.2.2).
    #[test]
    fn interlaced_picture_edit_rate_may_be_half_the_sample_rate() {
        let interlaced = |layout: &str| {
            Doc {
            mp_tracks: track(PICTURE, "24/1"),
            fp_tracks: track(PICTURE, "24/1"),
            descriptor: format!(
                "<r0:RGBADescriptor><r1:SampleRate>48/1</r1:SampleRate>\
                <r1:FrameLayout>{layout}</r1:FrameLayout>\
                <r1:ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.02190100</r1:ContainerFormat>\
                </r0:RGBADescriptor>"
            ),
            ..Doc::default()
        }
        };
        assert_eq!(interlaced("SeparateFields").codes(), Vec::<String>::new());
        assert_eq!(
            interlaced("FullFrame").codes(),
            [
                "ST2067-5:2020:5.3/TrackEditRate",
                "ST2067-5:2020:5.3/TrackEditRate"
            ]
        );
    }

    #[test]
    fn edit_rates_follow_the_essence() {
        let d = Doc {
            fp_tracks: track(PICTURE, "25/1"),
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.3/TrackEditRate"]);
        let audio = |rate: &str| {
            Doc {
            mp_tracks: track(SOUND, rate),
            fp_tracks: track(SOUND, rate),
            descriptor: "<r0:WAVEPCMDescriptor><r1:SampleRate>48000/1</r1:SampleRate>\
                <r1:ContainerFormat>urn:smpte:ul:060e2b34.04010101.0d010301.02060200</r1:ContainerFormat>\
                <r1:AudioSampleRate>48000/1</r1:AudioSampleRate></r0:WAVEPCMDescriptor>"
                .into(),
            ..Doc::default()
        }
        };
        assert_eq!(audio("48000/1").codes(), Vec::<String>::new());
        // Both the file package and the material package track.
        assert_eq!(
            audio("24/1").codes(),
            [
                "ST2067-5:2020:5.3/TrackEditRate",
                "ST2067-5:2020:5.3/TrackEditRate"
            ]
        );
    }

    /// §5.3 Track (Timeline): the material package essence track too,
    /// including an edit rate of zero.
    #[test]
    fn material_package_edit_rates_follow_the_essence() {
        let d = Doc {
            mp_tracks: track(TIMECODE, "24/1") + &track(PICTURE, "0/1"),
            ..Doc::default()
        };
        let issues = check_header_metadata(&d.xml(), None, Path::new("a.mxf"), ED);
        assert_eq!(
            issues.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
            ["ST2067-5:2020:5.3/TrackEditRate"]
        );
        assert!(issues[0].message.contains("material package"));
        assert_eq!(
            d.codes_of(St2067_5Edition::V2013),
            ["ST2067-5:2013:5.3/TrackEditRate"]
        );
        // At 25/1 the 24 edit units also last less than the file package.
        let d = Doc {
            mp_tracks: track(TIMECODE, "24/1") + &track(PICTURE, "25/1"),
            ..Doc::default()
        };
        assert!(has(&d, "/TrackEditRate"));
        let d = Doc {
            fp_tracks: track(TIMECODE, "24/1") + &track(PICTURE, "0/1"),
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.3/TrackEditRate"]);
    }

    /// A picture track whose Sequence references `id` with `clips` Source
    /// Clips of `length` each.
    fn track_to(def: &str, rate: &str, id: &str, clips: usize, length: &str) -> String {
        let clip = format!(
            "<r0:SourceClip><r1:ComponentDataDefinition>{def}</r1:ComponentDataDefinition>\
             <r1:ComponentLength>{length}</r1:ComponentLength>\
             <r1:SourcePackageID>{id}</r1:SourcePackageID></r0:SourceClip>"
        );
        format!(
            "<r0:TimelineTrack><r1:TrackID>2</r1:TrackID><r1:TrackSegment><r0:Sequence>\
             <r1:ComponentDataDefinition>{def}</r1:ComponentDataDefinition>\
             <r1:ComponentLength>{length}</r1:ComponentLength>\
             <r1:ComponentObjects>{}</r1:ComponentObjects>\
             </r0:Sequence></r1:TrackSegment><r1:EditRate>{rate}</r1:EditRate></r0:TimelineTrack>",
            clip.repeat(clips)
        )
    }

    const OTHER: &str =
        "urn:smpte:umid:060a2b34.01010105.01010f20.13000000.11111111.22224333.84444555.55555555";

    /// A second file package, of the same essence.
    fn other_package() -> String {
        format!(
            "<r0:SourcePackage><r1:PackageID>{OTHER}</r1:PackageID><r1:PackageTracks>{}</r1:PackageTracks>\
             <r1:EssenceDescription><r0:RGBADescriptor><r1:SampleRate>24/1</r1:SampleRate>\
             <r1:ContainerFormat>{RGBA_FRAME}</r1:ContainerFormat></r0:RGBADescriptor>\
             </r1:EssenceDescription></r0:SourcePackage>",
            track(PICTURE, "24/1")
        )
    }

    fn has(d: &Doc, rule: &str) -> bool {
        d.codes().iter().any(|c| c.ends_with(rule))
    }

    /// §5.3 Content Storage: 1 material package and 1 top-level file
    /// package. Both editions.
    #[test]
    fn content_storage_holds_one_material_and_one_file_package() {
        const CODE: &str = "ST2067-5:2020:5.3/ContentStoragePackages";
        // A second material package.
        let d = Doc {
            more_packages: format!(
                "<r0:MaterialPackage><r1:PackageID>{OTHER}</r1:PackageID>\
                 <r1:PackageTracks>{}</r1:PackageTracks></r0:MaterialPackage>",
                track(PICTURE, "24/1")
            ),
            ..Doc::default()
        };
        assert_eq!(d.codes(), [CODE]);
        // A Material Package set the Content Storage does not reference.
        let raw = RawSets {
            material_packages: 2,
            essence_data_sets: 1,
            ..RawSets::default()
        };
        let issues =
            check_header_metadata(&Doc::default().xml(), Some(&raw), Path::new("a.mxf"), ED);
        assert_eq!(
            issues.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
            [CODE]
        );
        // Material package tracks playing two file packages.
        let d = Doc {
            mp_tracks: track(PICTURE, "24/1") + &track_to(SOUND, "24/1", OTHER, 1, "24"),
            more_packages: other_package(),
            ..Doc::default()
        };
        assert!(has(&d, "/ContentStoragePackages"), "{:?}", d.codes());
        // A Source Clip naming a package the file does not hold.
        let d = Doc {
            mp_tracks: track(TIMECODE, "24/1") + &track_to(PICTURE, "24/1", OTHER, 1, "24"),
            ..Doc::default()
        };
        assert!(has(&d, "/ContentStoragePackages"), "{:?}", d.codes());
        // A DM Source Clip on a DM track of the material package names
        // another package: only the essence tracks count.
        const DM: &str = "urn:smpte:ul:060e2b34.04010101.01030201.10000000";
        let d = Doc {
            mp_tracks: Doc::default().mp_tracks
                + &format!(
                    "<r0:EventTrack><r1:TrackID>3</r1:TrackID><r1:TrackSegment><r0:Sequence>\
                     <r1:ComponentDataDefinition>{DM}</r1:ComponentDataDefinition>\
                     <r1:ComponentObjects><r0:DescriptiveClip>\
                     <r1:ComponentDataDefinition>{DM}</r1:ComponentDataDefinition>\
                     <r1:SourcePackageID>{OTHER}</r1:SourcePackageID></r0:DescriptiveClip>\
                     </r1:ComponentObjects></r0:Sequence></r1:TrackSegment>\
                     <r1:EventEditRate>24/1</r1:EventEditRate></r0:EventTrack>"
                ),
            ..Doc::default()
        };
        assert_eq!(d.codes(), Vec::<String>::new());
        // No Source Clip, so no top-level file package.
        let d = Doc {
            mp_tracks: track_to(PICTURE, "24/1", FP, 0, "24"),
            ..Doc::default()
        };
        assert!(has(&d, "/ContentStoragePackages"), "{:?}", d.codes());
        let d = Doc {
            more_packages: format!(
                "<r0:MaterialPackage><r1:PackageID>{OTHER}</r1:PackageID></r0:MaterialPackage>"
            ),
            ..Doc::default()
        };
        assert_eq!(
            d.codes_of(St2067_5Edition::V2013),
            ["ST2067-5:2013:5.3/ContentStoragePackages"]
        );
    }

    /// §5.3 Essence Container Data: one entry, linked to the top-level file
    /// package. Both editions.
    #[test]
    fn one_essence_container_data_for_the_file_package() {
        const CODE: &str = "ST2067-5:2020:5.3/EssenceContainerDataNotSingle";
        let two = Doc {
            essence_data: essence_data("129", "1", FP) + &essence_data("130", "2", FP),
            ..Doc::default()
        };
        assert_eq!(two.codes(), [CODE]);
        let none = Doc {
            essence_data: String::new(),
            ..Doc::default()
        };
        assert_eq!(none.codes(), [CODE]);
        // Linked to another package than the one the material package plays.
        let elsewhere = Doc {
            essence_data: essence_data("129", "1", OTHER),
            ..Doc::default()
        };
        assert_eq!(elsewhere.codes(), [CODE]);
        // An Essence Container Data set the Content Storage does not reference.
        let raw = RawSets {
            material_packages: 1,
            essence_data_sets: 2,
            ..RawSets::default()
        };
        let issues =
            check_header_metadata(&Doc::default().xml(), Some(&raw), Path::new("a.mxf"), ED);
        assert_eq!(
            issues.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
            [CODE]
        );
        assert_eq!(
            two.codes_of(St2067_5Edition::V2013),
            ["ST2067-5:2013:5.3/EssenceContainerDataNotSingle"]
        );
    }

    /// A local set: the kind byte of its key and its items as (tag, value).
    type TestSet = (u8, Vec<(u16, Vec<u8>)>);

    /// A header partition: partition pack, a KLV Fill item of `fill` bytes
    /// when above 0, an optional Primer Pack giving the tags used, and the
    /// local sets as (set kind byte, items as (tag, value)).
    fn header_partition(fill: usize, primer: bool, sets: &[TestSet]) -> Vec<u8> {
        header_partition_with(fill, primer.then(|| primer_of(sets)), sets)
    }

    /// The Primer Pack entries of `sets`: InstanceUID, Content Storage,
    /// Sequence and Descriptor, then every other tag the sets use, mapped
    /// as Table H.1 maps a static tag, or to a made-up UL for a dynamic
    /// tag; tags from FF00h up are left out, for the tests of a tag the
    /// Primer Pack does not list.
    fn primer_of(sets: &[TestSet]) -> Vec<(u16, [u8; 16])> {
        let mut tags: Vec<(u16, [u8; 16])> = [
            (0x3c0a, "060e2b34.01010101.01011502.00000000"),
            (0x3b03, "060e2b34.01010102.06010104.02010000"),
            (0x4803, "060e2b34.01010102.06010104.02040000"),
            (0x4701, "060e2b34.01010102.06010104.02030000"),
        ]
        .into_iter()
        .map(|(t, u)| (t, ul(u)))
        .collect();
        for (_, items) in sets {
            for (tag, _) in items {
                if *tag >= 0xff00 || tags.iter().any(|(t, _)| t == tag) {
                    continue;
                }
                let item = crate::mxf::static_tags::static_tag_ul(*tag, St377_1Edition::V2019)
                    .unwrap_or_else(|| {
                        let mut u = ul("060e2b34.0101010e.0f000000.00000000");
                        u[14..].copy_from_slice(&tag.to_be_bytes());
                        u
                    });
                tags.push((*tag, item));
            }
        }
        tags
    }

    /// [`header_partition`] with the Primer Pack entries given (none: no
    /// Primer Pack).
    fn header_partition_with(
        fill: usize,
        primer: Option<Vec<(u16, [u8; 16])>>,
        sets: &[TestSet],
    ) -> Vec<u8> {
        let klv = |out: &mut Vec<u8>, key: [u8; 16], v: &[u8]| {
            out.extend_from_slice(&key);
            out.push(0x83);
            out.extend_from_slice(&(v.len() as u32).to_be_bytes()[1..]);
            out.extend_from_slice(v);
        };
        let mut metadata = Vec::new();
        if let Some(tags) = primer {
            let mut v = Vec::new();
            v.extend_from_slice(&(tags.len() as u32).to_be_bytes());
            v.extend_from_slice(&18u32.to_be_bytes());
            for (tag, item) in tags {
                v.extend_from_slice(&tag.to_be_bytes());
                v.extend_from_slice(&item);
            }
            klv(&mut metadata, ul("060e2b34.02050101.0d010201.01050100"), &v);
        }
        for (kind, items) in sets {
            let mut key = ul("060e2b34.02530101.0d010101.01010000");
            key[14] = *kind;
            let mut v = Vec::new();
            for (tag, value) in items {
                v.extend_from_slice(&tag.to_be_bytes());
                v.extend_from_slice(&(value.len() as u16).to_be_bytes());
                v.extend_from_slice(value);
            }
            klv(&mut metadata, key, &v);
        }
        let mut pack = vec![0u8; 88];
        pack[0..4].copy_from_slice(&[0, 1, 0, 3]);
        pack[32..40].copy_from_slice(&(metadata.len() as u64).to_be_bytes());
        pack[64..80].copy_from_slice(&ul("060e2b34.04010101.0d010201.01010100"));
        let mut f = Vec::new();
        klv(&mut f, ul("060e2b34.02050101.0d010201.01020400"), &pack);
        if fill > 0 {
            klv(
                &mut f,
                ul("060e2b34.01010102.03010210.01000000"),
                &vec![0; fill],
            );
        }
        f.extend_from_slice(&metadata);
        f
    }

    /// check_header_sets without SetNotReachedFromPreface (see `set_codes`).
    fn loose_sets_checked<R: Read + Seek>(
        r: &mut R,
        path: &Path,
        ed: St377_1Edition,
    ) -> Vec<ValidationIssue> {
        check_header_sets(r, path, ed)
            .into_iter()
            .filter(|i| !i.code.ends_with("/SetNotReachedFromPreface"))
            .collect()
    }

    /// The codes of the findings, but SetNotReachedFromPreface: the test
    /// fixtures leave sets out of the Preface's tree to stay small, and
    /// that rule has tests of its own (`all_codes`).
    fn set_codes(f: Vec<u8>, ed: St377_1Edition) -> Vec<String> {
        all_codes(f, ed)
            .into_iter()
            .filter(|c| !c.ends_with("/SetNotReachedFromPreface"))
            .collect()
    }

    fn all_codes(f: Vec<u8>, ed: St377_1Edition) -> Vec<String> {
        check_header_sets(&mut std::io::Cursor::new(f), Path::new("a.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    /// A Preface (1) whose Content Storage (2) lists a Source Package (5)
    /// with a Timeline Track (3) and its Sequence (4): every set reached.
    fn tree_sets() -> Vec<TestSet> {
        vec![
            (0x2f, vec![(0x3c0a, vec![1; 16]), (0x3b03, vec![2; 16])]),
            (0x18, vec![(0x3c0a, vec![2; 16]), (0x1901, batch(&[5]))]),
            (0x37, vec![(0x3c0a, vec![5; 16]), (0x4403, batch(&[3]))]),
            (
                0x3b,
                vec![
                    (0x3c0a, vec![3; 16]),
                    (0x4801, vec![0, 0, 0, 1]),
                    (0x4803, vec![4; 16]),
                ],
            ),
            (0x0f, vec![(0x3c0a, vec![4; 16])]),
        ]
    }

    const NOT_REACHED: &str = "9.5.1/SetNotReachedFromPreface";

    /// ST 377-1 §9.5.1: every set is reached from the Preface.
    #[test]
    fn every_set_is_reached_from_the_preface() {
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            let tree = tree_sets();
            let codes = all_codes(header_partition(0, true, &tree), ed);
            assert!(
                !codes.iter().any(|c| c.ends_with(NOT_REACHED)),
                "{ed:?}: {codes:?}"
            );
            // The Content Storage no longer lists the package: the package,
            // its track and the track's Sequence are not reached.
            let mut loose = tree_sets();
            loose[1].1.pop();
            let codes = all_codes(header_partition(0, true, &loose), ed);
            assert_eq!(
                codes.iter().filter(|c| c.ends_with(NOT_REACHED)).count(),
                1,
                "{ed:?}: {codes:?}"
            );
            // A set of a class the registers do not know: its references
            // are not read, so the copy is not checked.
            let mut dark = loose.clone();
            dark.push((0xee, vec![(0x3c0a, vec![9; 16])]));
            let codes = all_codes(header_partition(0, true, &dark), ed);
            assert!(
                !codes.iter().any(|c| c.ends_with(NOT_REACHED)),
                "{ed:?}: {codes:?}"
            );
        }
    }

    /// ST 377-1 §4.3 and the Len column: an item is as long as its type,
    /// an Array or Batch as its header says. One finding per item, at its
    /// set, the header and footer copies together.
    #[test]
    fn an_item_is_as_long_as_its_type() {
        let issues = |sets: &[TestSet], ed| {
            check_header_sets(
                &mut std::io::Cursor::new(header_partition(0, true, sets)),
                Path::new("a.mxf"),
                ed,
            )
            .into_iter()
            .filter(|i| i.code.contains("LengthMismatch"))
            .collect::<Vec<_>>()
        };
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            let mut sets = tree_sets();
            // Version (Version Type) 2 bytes, DM Schemes an empty batch of
            // ULs, the Track ID 4 bytes: as their types ask.
            sets[0].1.push((0x3b05, vec![1, 3]));
            sets[0].1.push((0x3b0b, vec![0; 8]));
            assert!(issues(&sets, ed).is_empty(), "{ed:?}");

            let mut short = tree_sets();
            short[0].1.push((0x3b05, vec![1]));
            let found = issues(&short, ed);
            assert_eq!(found.len(), 1, "{ed:?}: {found:?}");
            assert!(found[0].code.ends_with(":4.4/ItemLengthMismatch"));
            assert_eq!(
                found[0].message,
                "The FormatVersion item of a Preface set is 1 byte; its type VersionType needs 2 bytes."
            );
            assert_eq!(
                found[0].location.path.as_deref(),
                Some("Preface[InstanceID=urn:uuid:01010101-0101-0101-0101-010101010101]")
            );

            // A batch of ULs that says it holds one and holds none, one of
            // elements of 8 bytes.
            for batch in [
                [0, 0, 0, 1, 0, 0, 0, 16].to_vec(),
                [0, 0, 0, 1, 0, 0, 0, 8, 1, 2, 3, 4, 5, 6, 7, 8].to_vec(),
            ] {
                let mut sets = tree_sets();
                sets[0].1.push((0x3b0b, batch));
                let found = issues(&sets, ed);
                assert_eq!(found.len(), 1, "{ed:?}: {found:?}");
                assert!(found[0].code.ends_with(":4.3/ArrayLengthMismatch"));
            }

            // A Track ID of 2 bytes, in a set of a class Table 17 derives
            // from (Generic Track).
            let mut track = tree_sets();
            track[3].1[1].1 = vec![0, 1];
            let found = issues(&track, ed);
            assert_eq!(found.len(), 1, "{ed:?}: {found:?}");
            assert!(found[0]
                .message
                .starts_with("The TrackID item of a TimelineTrack set"));
        }
    }

    /// ST 377-1 §4.1: the Preface's Primary Package, an In-file Weak
    /// Reference to a Package, names a Package of the file.
    #[test]
    fn the_primary_package_names_a_package_of_the_file() {
        let with_primary = |target: u8| {
            let mut sets = tree_sets();
            sets[0].1.push((0x3b08, vec![target; 16]));
            sets
        };
        for (ed, missing, wrong_type) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:4.1/InFileWeakReferenceTargetMissing",
                "ST377-1:2011:4.1/InFileWeakReferenceTargetType",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:4.1/InFileWeakReferenceTargetMissing",
                "ST377-1:2019:4.1/InFileWeakReferenceTargetType",
            ),
        ] {
            let codes = |sets: &[TestSet]| -> Vec<String> {
                all_codes(header_partition(0, true, sets), ed)
                    .into_iter()
                    .filter(|c| c.contains("InFileWeakReference"))
                    .collect()
            };
            assert!(codes(&with_primary(5)).is_empty(), "{ed:?}");
            assert_eq!(codes(&with_primary(8)), [missing], "{ed:?}");
            assert_eq!(codes(&with_primary(3)), [wrong_type], "{ed:?}");
        }
    }

    /// Preface (2Fh) with its Content Storage, the Content Storage (18h)
    /// and a Timeline Track (3Bh) with its Sequence (0Fh).
    fn root_sets() -> Vec<TestSet> {
        vec![
            (0x2f, vec![(0x3c0a, vec![1; 16]), (0x3b03, vec![2; 16])]),
            (0x18, vec![(0x3c0a, vec![2; 16])]),
            (
                0x3b,
                vec![
                    (0x3c0a, vec![3; 16]),
                    (0x4801, vec![0, 0, 0, 1]),
                    (0x4803, vec![4; 16]),
                ],
            ),
            (0x0f, vec![(0x3c0a, vec![4; 16])]),
        ]
    }

    /// ST 377-1 §4.1: the target of a Strong Reference is in the file.
    #[test]
    fn strong_references_name_sets_of_the_file() {
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:4.1/StrongReferenceTargetMissing",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:4.1/StrongReferenceTargetMissing",
            ),
        ] {
            // The Sequence the Track names is not there.
            let mut sets = root_sets();
            sets.pop();
            assert_eq!(set_codes(header_partition(0, true, &sets), ed), [code]);
            // A set of a class the registers do not know is a target too.
            let mut dark = root_sets();
            dark[3].0 = 0x7e;
            assert!(set_codes(header_partition(0, true, &dark), ed).is_empty());
            // A target with an item whose local tag the Primer Pack does
            // not list cannot be parsed, but its InstanceUID is read from
            // its raw items: no finding but the unlisted tag (§9.2.1).
            let unlisted_code = code.replace(
                "4.1/StrongReferenceTargetMissing",
                "9.2.1/LocalTagNotInPrimer",
            );
            let mut unlisted = root_sets();
            unlisted[3].1.push((0xffe0, vec![9; 4]));
            assert_eq!(
                set_codes(header_partition(0, true, &unlisted), ed),
                [unlisted_code.as_str()]
            );
            // The same with the unlisted item before the InstanceUID.
            let mut unlisted = root_sets();
            unlisted[3].1.insert(0, (0xffe0, vec![9; 4]));
            assert_eq!(
                set_codes(header_partition(0, true, &unlisted), ed),
                [unlisted_code]
            );
            // A set whose items run past its value before an InstanceUID:
            // whether it is the target is not known, so the missing
            // Sequence is not reported.
            let mut truncated = root_sets();
            truncated[3].1 = vec![(0xffe0, vec![9; 4])];
            let mut f = header_partition(0, true, &truncated);
            // The item's length, the last 2 bytes before its 4-byte value,
            // claims more bytes than the set holds.
            let n = f.len();
            f[n - 6..n - 4].copy_from_slice(&40u16.to_be_bytes());
            assert!(set_codes(f, ed).is_empty());
        }
    }

    /// The outline of header metadata the RegXML conversion refuses: its
    /// sets from the raw bytes, each once, at their offsets.
    #[test]
    fn a_refused_conversion_still_outlines_the_sets() {
        // A second Track that names the same Sequence.
        let mut sets = root_sets();
        let mut track = sets[2].clone();
        track.1[0].1 = vec![5; 16];
        sets.push(track);
        // The Preface lists both Tracks (as its Identifications: any
        // property of a strong reference type is followed).
        sets[0].1.push((0x3b06, batch(&[3, 5])));
        let f = header_partition(0, true, &sets);
        let o = crate::mxf::outline::build(
            &mut std::io::Cursor::new(&f),
            Some(Err("refused".to_string())),
            None,
            false,
        );
        assert_eq!(o.header_metadata_state, crate::mxf::outline::Presence::Read);
        assert_eq!(o.header_metadata_error.as_deref(), Some("refused"));
        let root = o.header_metadata.expect("a tree");
        assert_eq!(root.class, "Preface");
        assert!(root.offset.is_some());
        let classes = |s: &crate::mxf::outline::MetadataSet| {
            s.children
                .iter()
                .map(|c| c.class.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            classes(&root),
            ["ContentStorage", "TimelineTrack", "TimelineTrack"]
        );
        // The Sequence under the first Track only.
        assert_eq!(classes(&root.children[1]), ["Sequence"]);
        assert!(root.children[2].children.is_empty());
    }

    /// ST 377-1 §4.1: a Strong Reference is one-to-one.
    #[test]
    fn a_set_has_one_strong_reference() {
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:4.1/StrongReferenceTargetShared",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:4.1/StrongReferenceTargetShared",
            ),
        ] {
            // A second Track that names the same Sequence.
            let mut sets = root_sets();
            let mut track = sets[2].clone();
            track.1[0].1 = vec![5; 16];
            sets.push(track);
            assert_eq!(set_codes(header_partition(0, true, &sets), ed), [code]);
            // The Track written twice with its InstanceUID: one object.
            let mut sets = root_sets();
            sets.push(sets[2].clone());
            assert!(!set_codes(header_partition(0, true, &sets), ed)
                .iter()
                .any(|c| *c == code));
        }
    }

    /// ST 377-1 §9.5.4: a Source Package carries its Descriptor item. Both
    /// editions.
    #[test]
    fn a_source_package_has_a_descriptor() {
        let mut sets = root_sets();
        sets.push((0x37, vec![(0x3c0a, vec![5; 16]), (0x4701, vec![6; 16])]));
        sets.push((0x7e, vec![(0x3c0a, vec![6; 16])]));
        for ed in [St377_1Edition::V2011, St377_1Edition::V2019] {
            assert!(set_codes(header_partition(0, true, &sets), ed).is_empty());
        }
        let mut bare = sets.clone();
        bare[4].1.truncate(1);
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:9.5.4/SourcePackageDescriptorMissing",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:9.5.4/SourcePackageDescriptorMissing",
            ),
        ] {
            assert_eq!(set_codes(header_partition(0, true, &bare), ed), [code]);
        }
    }

    /// A set the strong-reference check cannot read for its InstanceUID
    /// (another local set form than 2-byte tags and lengths) leaves §4.1
    /// unchecked.
    #[test]
    fn strong_references_are_not_checked_when_a_set_cannot_be_read() {
        let mut f = header_partition(0, true, &root_sets());
        assert!(set_codes(f.clone(), St377_1Edition::V2019).is_empty());
        // The Sequence the Track references (the last set) written as a
        // set of byte 6 13h: it is not read, so whether it is the target
        // is not known.
        let sequence = f.len() - (16 + 4 + 4 + 16);
        assert_eq!(f[sequence + 5], 0x53);
        f[sequence + 5] = 0x13;
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
    }

    #[test]
    fn conformant_header_sets_pass() {
        assert_eq!(
            set_codes(
                header_partition(0, true, &root_sets()),
                St377_1Edition::V2019
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            set_codes(
                header_partition(8, true, &root_sets()),
                St377_1Edition::V2011
            ),
            Vec::<String>::new()
        );
    }

    /// ST 377-1 §9.1: the header metadata starts with the Primer Pack.
    /// Both editions.
    #[test]
    fn the_header_metadata_starts_with_the_primer_pack() {
        // Two fill items before the primer.
        let mut f = header_partition(8, false, &[]);
        f.extend_from_slice(&header_partition(8, true, &root_sets())[20 + 88..]);
        let hbc = (f.len() - 20 - 88) as u64;
        f[20 + 32..20 + 40].copy_from_slice(&hbc.to_be_bytes());
        for (ed, code) in [
            (St377_1Edition::V2011, "ST377-1:2011:9.1/PrimerPackNotFirst"),
            (St377_1Edition::V2019, "ST377-1:2019:9.1/PrimerPackNotFirst"),
        ] {
            assert_eq!(set_codes(f.clone(), ed), [code]);
        }
        // No primer at all.
        let f = header_partition(0, false, &root_sets());
        assert!(set_codes(f, St377_1Edition::V2019)
            .contains(&"ST377-1:2019:9.1/PrimerPackNotFirst".to_string()));
    }

    /// ST 377-1 §9.5.1: the first set is the Preface, the only one. Both
    /// editions.
    #[test]
    fn the_preface_is_the_first_and_only_root() {
        let mut first_not_preface = root_sets();
        first_not_preface.rotate_left(1);
        let mut two = root_sets();
        two.push(two[0].clone());
        let none: Vec<_> = root_sets().into_iter().skip(1).collect();
        for sets in [first_not_preface, two, none] {
            for (ed, code) in [
                (St377_1Edition::V2011, "ST377-1:2011:9.5.1/PrefaceNotRoot"),
                (St377_1Edition::V2019, "ST377-1:2019:9.5.1/PrefaceNotRoot"),
            ] {
                assert_eq!(set_codes(header_partition(0, true, &sets), ed), [code]);
            }
        }
    }

    /// ST 377-1 Annex A.2 and §9.5.1: one Content Storage, referenced by
    /// the Preface. Both editions.
    #[test]
    fn one_content_storage_referenced_by_the_preface() {
        let mut two = root_sets();
        two.push(two[1].clone());
        let mut unreferenced = root_sets();
        unreferenced[0].1.truncate(1);
        let mut none = root_sets();
        none.remove(1);
        for (sets, dangling) in [(unreferenced, false), (none, true)] {
            for (ed, code, strong) in [
                (
                    St377_1Edition::V2011,
                    "ST377-1:2011:A.2/ContentStorageMissing",
                    "ST377-1:2011:4.1/StrongReferenceTargetMissing",
                ),
                (
                    St377_1Edition::V2019,
                    "ST377-1:2019:A.2/ContentStorageMissing",
                    "ST377-1:2019:4.1/StrongReferenceTargetMissing",
                ),
            ] {
                // Without the set, the Preface's reference to it names
                // nothing (§4.1) too.
                let want: Vec<&str> = if dangling {
                    vec![code, strong]
                } else {
                    vec![code]
                };
                assert_eq!(set_codes(header_partition(0, true, &sets), ed), want);
            }
        }
        // A second Content Storage set the Preface cannot reference (§9.5.1).
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:9.5.1/ContentStorageNotSingle",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:9.5.1/ContentStorageNotSingle",
            ),
        ] {
            assert_eq!(set_codes(header_partition(0, true, &two), ed), [code]);
        }
    }

    /// ST 377-1 §9.1: KLV packets may come between the Primer Pack and the
    /// first Header Metadata Set. A private set there is not the first set.
    #[test]
    fn a_private_set_before_the_preface_is_passed_over() {
        let f = header_partition(0, true, &root_sets());
        // Partition pack (20 + 88), then the Primer Pack (key, 4-byte
        // length, value).
        let primer_len = u32::from_be_bytes([0, f[108 + 17], f[108 + 18], f[108 + 19]]) as usize;
        let at = 20 + 88 + 20 + primer_len;
        let mut private = ul("060e2b34.02530101.0e0b0101.01010100").to_vec();
        private.extend_from_slice(&[0x83, 0, 0, 4, 0x3c, 0x0a, 0, 0]);
        let mut g = f[..at].to_vec();
        g.extend_from_slice(&private);
        g.extend_from_slice(&f[at..]);
        let hbc = (g.len() - 20 - 88) as u64;
        g[20 + 32..20 + 40].copy_from_slice(&hbc.to_be_bytes());
        assert_eq!(set_codes(g, St377_1Edition::V2019), Vec::<String>::new());
    }

    /// ST 377-1 §7.1: HeaderByteCount counts from the first byte of the
    /// Primer Pack key, so a KLV Fill item before the Primer Pack is not
    /// counted. A Track without its Sequence as the last set is still read.
    #[test]
    fn header_byte_count_starts_at_the_primer_pack() {
        let mut sets = root_sets();
        sets.push((
            0x3b,
            vec![(0x3c0a, vec![5; 16]), (0x4801, vec![0, 0, 0, 2])],
        ));
        let f = header_partition(512, true, &sets);
        let hbc = u64::from_be_bytes(f[20 + 32..20 + 40].try_into().unwrap()) as usize;
        // Counted from the end of the partition pack, the 532-byte fill item
        // would use up the count before the last set.
        // The last set: key, 4-byte length, a 20-byte and an 8-byte item.
        let last = f.len() - (16 + 4 + 20 + 8);
        assert!(20 + 88 + hbc <= last);
        assert_eq!(
            set_codes(f, St377_1Edition::V2019),
            ["ST377-1:2019:B.6/TrackSequenceMissing"]
        );
    }

    /// ST 377-1 Annex B.6: a Track carries its Sequence. Both editions.
    #[test]
    fn every_track_has_a_sequence() {
        let mut sets = root_sets();
        sets.push((
            0x3b,
            vec![(0x3c0a, vec![5; 16]), (0x4801, vec![0, 0, 0, 2])],
        ));
        sets.push((
            0x3a,
            vec![(0x3c0a, vec![6; 16]), (0x4801, vec![0, 0, 0, 3])],
        ));
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:B.6/TrackSequenceMissing",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:B.6/TrackSequenceMissing",
            ),
        ] {
            let issues = loose_sets_checked(
                &mut std::io::Cursor::new(header_partition(0, true, &sets)),
                Path::new("a.mxf"),
                ed,
            );
            assert_eq!(
                issues.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
                [code]
            );
            assert!(issues[0]
                .detail
                .as_deref()
                .unwrap_or("")
                .contains("2 Track set(s)"));
        }
    }

    /// The local sets of the header metadata count the Material Package and
    /// Essence Container Data sets.
    #[test]
    fn raw_sets_count_material_packages_and_essence_data() {
        let dict = crate::mxf::metadata::dictionaries().unwrap();
        let sets = [
            set(ul("060e2b34.02530101.0d010101.01013600"), &[]),
            set(ul("060e2b34.02530101.0d010101.01013600"), &[]),
            set(ul("060e2b34.02530101.0d010101.01012300"), &[]),
        ];
        let raw = raw_sets_of(dict, &sets);
        assert_eq!((raw.material_packages, raw.essence_data_sets), (2, 1));
    }

    /// §5.3 Material Package: OP1a, a single item: one Source Clip on the
    /// essence track, as long as the top-level file package. Both editions.
    #[test]
    fn the_material_package_plays_the_file_package_once() {
        let two_clips = Doc {
            mp_tracks: track(TIMECODE, "24/1") + &track_to(PICTURE, "24/1", FP, 2, "12"),
            ..Doc::default()
        };
        assert_eq!(
            two_clips.codes(),
            ["ST2067-5:2020:5.3/MaterialPackageSourceClipNotSingle"]
        );
        assert_eq!(
            two_clips.codes_of(St2067_5Edition::V2013),
            ["ST2067-5:2013:5.3/MaterialPackageSourceClipNotSingle"]
        );
        let shorter = Doc {
            mp_tracks: track(TIMECODE, "24/1") + &track_of_length(PICTURE, "24/1", "22"),
            ..Doc::default()
        };
        assert_eq!(
            shorter.codes(),
            ["ST2067-5:2020:5.3/MaterialPackageDurationMismatch"]
        );
        assert_eq!(
            shorter.codes_of(St2067_5Edition::V2013),
            ["ST2067-5:2013:5.3/MaterialPackageDurationMismatch"]
        );
        // The same time at another edit rate: 24 frames at 24/1 is
        // 48 000 samples at 48000/1.
        let audio = |mp_length: &str| {
            Doc {
            mp_tracks: track_of_length(SOUND, "24/1", mp_length),
            fp_tracks: track_of_length(SOUND, "48000/1", "48000"),
            descriptor: "<r0:WAVEPCMDescriptor><r1:SampleRate>48000/1</r1:SampleRate>\
                <r1:ContainerFormat>urn:smpte:ul:060e2b34.04010101.0d010301.02060200</r1:ContainerFormat>\
                <r1:AudioSampleRate>48000/1</r1:AudioSampleRate></r0:WAVEPCMDescriptor>"
                .into(),
            labels: vec!["urn:smpte:ul:060e2b34.04010101.0d010301.02060200".into()],
            ..Doc::default()
        }
        };
        assert!(!has(&audio("24"), "/MaterialPackageDurationMismatch"));
        assert!(has(&audio("25"), "/MaterialPackageDurationMismatch"));
        // A Duration too large to scale is not compared (and does not
        // overflow).
        let huge = Doc {
            mp_tracks: track(TIMECODE, "24/1")
                + &track_of_length(PICTURE, "24/1", &i128::MAX.to_string()),
            ..Doc::default()
        };
        assert!(!has(&huge, "/MaterialPackageDurationMismatch"));
    }

    /// §5.3 Source Package: the top-level file package has an essence
    /// descriptor. Both editions.
    #[test]
    fn the_file_package_has_an_essence_descriptor() {
        let d = Doc {
            descriptor: String::new(),
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.3/EssenceDescriptorMissing"]);
        assert_eq!(
            d.codes_of(St2067_5Edition::V2013),
            ["ST2067-5:2013:5.3/EssenceDescriptorMissing"]
        );
    }

    /// §5.1.1 and §5.1.3: a package without an essence track.
    #[test]
    fn a_package_without_an_essence_track_is_reported() {
        let d = Doc {
            fp_tracks: track(TIMECODE, "24/1"),
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.1.3/EssenceTrackNotSingle"]);
        // Without an essence track the material package plays no file
        // package either.
        let d = Doc {
            mp_tracks: track(TIMECODE, "24/1"),
            ..Doc::default()
        };
        assert_eq!(
            d.codes(),
            [
                "ST2067-5:2020:5.3/ContentStoragePackages",
                "ST2067-5:2020:5.1.3/EssenceTrackNotSingle"
            ]
        );
    }

    /// §5.2.2: the Preface lists one essence container label too.
    #[test]
    fn the_preface_lists_one_essence_container_label() {
        for labels in [
            vec![],
            vec![
                RGBA_FRAME,
                "urn:smpte:ul:060e2b34.04010101.0d010301.02060200",
            ],
        ] {
            let d = Doc {
                labels: labels.iter().map(|l| l.to_string()).collect(),
                ..Doc::default()
            };
            assert_eq!(
                d.codes(),
                ["ST2067-5:2020:5.2.2/EssenceContainerLabelNotSingle"]
            );
        }
        // The multiple-wrappings label is not counted.
        let d = Doc {
            labels: vec![
                RGBA_FRAME.into(),
                "urn:smpte:ul:060e2b34.04010103.0d010301.027f0100".into(),
            ],
            ..Doc::default()
        };
        assert_eq!(d.codes(), Vec::<String>::new());
    }

    /// §5.3: uncompressed PCM audio comes with a Wave Audio Essence
    /// Descriptor.
    #[test]
    fn pcm_audio_has_a_wave_descriptor() {
        let doc = |class: &str| {
            Doc {
            mp_tracks: track(SOUND, "48000/1"),
            fp_tracks: track(SOUND, "48000/1"),
            descriptor: format!(
                "<r0:{class}><r1:SampleRate>48000/1</r1:SampleRate>\
                 <r1:ContainerFormat>urn:smpte:ul:060e2b34.04010101.0d010301.02060200</r1:ContainerFormat>\
                 <r1:AudioSampleRate>48000/1</r1:AudioSampleRate></r0:{class}>"
            ),
            ..Doc::default()
        }
        };
        assert_eq!(doc("WAVEPCMDescriptor").codes(), Vec::<String>::new());
        assert_eq!(doc("AES3PCMDescriptor").codes(), Vec::<String>::new());
        assert_eq!(
            doc("GenericSoundEssenceDescriptor").codes(),
            ["ST2067-5:2020:5.3/WaveDescriptorMissing"]
        );
    }

    #[test]
    fn body_and_index_sids_are_present_and_differ() {
        let d = Doc {
            essence_data: essence_data("1", "1", FP),
            ..Doc::default()
        };
        assert_eq!(
            d.codes(),
            ["ST2067-5:2020:5.3/EssenceContainerDataStreamIds"]
        );
        let d = Doc {
            essence_data: format!(
                "<r0:EssenceData><r1:LinkedPackageID>{FP}</r1:LinkedPackageID>\
                 <r1:EssenceStreamID>1</r1:EssenceStreamID></r0:EssenceData>"
            ),
            ..Doc::default()
        };
        assert_eq!(
            d.codes(),
            ["ST2067-5:2020:5.3/EssenceContainerDataStreamIds"]
        );
    }

    #[test]
    fn multiple_descriptor_and_locators() {
        let d = Doc {
            descriptor: "<r0:MultipleDescriptor><r1:SampleRate>24/1</r1:SampleRate>\
                <r1:Locators><r0:NetworkLocator><r1:URL>file:///a</r1:URL></r0:NetworkLocator></r1:Locators>\
                </r0:MultipleDescriptor>"
                .into(),
            ..Doc::default()
        };
        assert_eq!(
            d.codes(),
            [
                "ST2067-5:2020:5.3/MultipleDescriptorNotAllowed",
                "ST2067-5:2020:5.3/LocatorPresent"
            ]
        );
    }

    /// §5.3 Sequence (all cases): durations are updated when writing ends.
    #[test]
    fn unknown_durations_are_reported() {
        let d = Doc {
            fp_tracks: track_of_length(PICTURE, "24/1", "-1"),
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.3/DurationUnknown"]);
        // Only Timeline Tracks.
        let d = Doc {
            fp_tracks: track(PICTURE, "24/1")
                + &track_of_length(TIMECODE, "24/1", "-1").replace("TimelineTrack", "EventTrack"),
            ..Doc::default()
        };
        assert_eq!(d.codes(), Vec::<String>::new());
    }

    /// ST 377-1 §9.5.5: the Container Duration of the File Descriptor
    /// counts the edit units the index tables index. Every edition.
    #[test]
    fn st377_1_container_duration_matches_the_index_tables() {
        let doc = |rate: &str, duration: &str| Doc {
            descriptor: format!(
                "<r0:RGBADescriptor><r1:SampleRate>{rate}</r1:SampleRate>\
                 <r1:EssenceLength>{duration}</r1:EssenceLength>\
                 <r1:ContainerFormat>{RGBA_FRAME}</r1:ContainerFormat></r0:RGBADescriptor>"
            ),
            ..Doc::default()
        };
        let codes = |d: &Doc, indexed, ed| {
            check_container_duration(&d.xml(), indexed, Path::new("a.mxf"), ed)
                .into_iter()
                .map(|i| i.code)
                .collect::<Vec<_>>()
        };
        // The track's Sequence Duration is 24.
        let index = Some((24, (24, 1)));
        assert!(codes(&doc("24/1", "24"), index, St377_1Edition::V2011).is_empty());
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:9.5.5/ContainerDurationMismatch",
            ),
            (
                St377_1Edition::V2011Am1Am2,
                "ST377-1:2011-Am1-Am2:9.5.5/ContainerDurationMismatch",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:9.5.5/ContainerDurationMismatch",
            ),
        ] {
            assert_eq!(codes(&doc("24/1", "25"), index, ed), [code]);
        }
        // The index tables disagree with the Sequence Duration too: that
        // is ST 2067-5 DurationNotAccurate.
        assert!(codes(
            &doc("24/1", "24"),
            Some((23, (24, 1))),
            St377_1Edition::V2019
        )
        .is_empty());
        // A count in units of the Sample Rate (two fields per frame).
        assert!(codes(&doc("48/1", "48"), index, St377_1Edition::V2019).is_empty());
        // Rates whose product overflows are not checked.
        let huge = "9223372036854775807/9223372036854775806";
        let d = Doc {
            fp_tracks: track(PICTURE, huge),
            ..doc("18446744073709551615/1", "25")
        };
        assert!(codes(
            &d,
            Some((i64::MAX, (i64::MAX, i64::MAX - 1))),
            St377_1Edition::V2019
        )
        .is_empty());
        // No ContainerDuration, or an index at another edit rate.
        let none = Doc::default();
        assert!(codes(&none, index, St377_1Edition::V2019).is_empty());
        assert!(codes(
            &doc("24/1", "25"),
            Some((24, (25, 1))),
            St377_1Edition::V2019
        )
        .is_empty());
    }

    /// §5.3 Sequence and SourceClip: known durations are accurate.
    #[test]
    fn durations_match_the_index_tables() {
        let check_of = |doc: &Doc, indexed, ed| {
            check_durations(&doc.xml(), indexed, Path::new("a.mxf"), ed)
                .into_iter()
                .map(|i| i.code)
                .collect::<Vec<_>>()
        };
        let check = |indexed| check_of(&Doc::default(), indexed, ED);
        assert_eq!(check(Some((24, (24, 1)))), Vec::<String>::new());
        assert_eq!(check(Some((24, (48, 2)))), Vec::<String>::new());
        assert_eq!(
            check(Some((23, (24, 1)))),
            ["ST2067-5:2020:5.3/DurationNotAccurate"]
        );
        assert_eq!(
            check_of(&Doc::default(), Some((23, (24, 1))), St2067_5Edition::V2013),
            ["ST2067-5:2013:5.3/DurationNotAccurate"]
        );
        // Another index edit rate, or nothing indexed: not compared.
        assert_eq!(check(Some((23, (25, 1)))), Vec::<String>::new());
        assert_eq!(check(None), Vec::<String>::new());
        // The material package may play a part of the file: only the file
        // package is compared.
        let part = Doc {
            mp_tracks: track_of_length(PICTURE, "24/1", "12"),
            ..Doc::default()
        };
        assert_eq!(
            check_of(&part, Some((24, (24, 1))), ED),
            Vec::<String>::new()
        );
    }

    /// §5.3 MPEG Descriptor.
    #[test]
    fn mpeg_descriptors_carry_the_listed_items() {
        let items = [
            "PictureCompression",
            "DisplayWidth",
            "DisplayHeight",
            "ImageAspectRatio",
            "ConstantBPictureCount",
            "MaxGOP",
            "MaxBPictureCount",
            "BitRate",
            "ProfileAndLevel",
            "VerticalSubsampling",
        ];
        let doc = |items: &[&str]| {
            Doc {
            descriptor: format!(
                "<r0:MPEGVideoDescriptor><r1:SampleRate>24/1</r1:SampleRate>{}\
                 <r1:ContainerFormat>urn:smpte:ul:060e2b34.04010102.0d010301.02046001</r1:ContainerFormat>\
                 </r0:MPEGVideoDescriptor>",
                items
                    .iter()
                    .map(|i| format!("<r1:{i}>1</r1:{i}>"))
                    .collect::<String>()
            ),
            ..Doc::default()
        }
        };
        assert_eq!(doc(&items).codes(), Vec::<String>::new());
        assert_eq!(
            doc(&items[1..]).codes(),
            ["ST2067-5:2020:5.3/MpegDescriptorItemMissing"]
        );
        // Only for MPEG video component files: an MPEG Video Descriptor
        // over JPEG 2000 essence is not one.
        let mut j2k = doc(&items[1..]);
        j2k.descriptor = j2k.descriptor.replace("02046001", "020c0100");
        assert_eq!(j2k.codes(), Vec::<String>::new());
    }

    /// §5.3 VBI Data Descriptor, ANC Data Descriptor.
    #[test]
    fn vbi_and_anc_components_have_their_descriptors() {
        const DATA: &str = "urn:smpte:ul:060e2b34.04010101.01030202.03000000";
        let doc = |class: &str, mapping: &str| {
            Doc {
            mp_tracks: track(DATA, "24/1"),
            fp_tracks: track(DATA, "24/1"),
            descriptor: format!(
                "<r0:{class}><r1:SampleRate>24/1</r1:SampleRate>\
                 <r1:ContainerFormat>urn:smpte:ul:060e2b34.04010109.0d010301.02{mapping}0000</r1:ContainerFormat>\
                 </r0:{class}>"
            ),
            ..Doc::default()
        }
        };
        assert_eq!(doc("VBIDataDescriptor", "0d").codes(), Vec::<String>::new());
        assert_eq!(doc("ANCDataDescriptor", "0e").codes(), Vec::<String>::new());
        assert_eq!(
            doc("DataEssenceDescriptor", "0d").codes(),
            ["ST2067-5:2020:5.3/VbiDescriptorMissing"]
        );
        assert_eq!(
            doc("DataEssenceDescriptor", "0e").codes(),
            ["ST2067-5:2020:5.3/AncDescriptorMissing"]
        );
    }

    /// §5.3.1: Generation IDs name an Identification set of the file.
    #[test]
    fn generation_ids_reference_an_identification_set() {
        let linked = |id: &str| Doc {
            preface: format!("{IDENTIFICATION}<r1:LinkedGenerationID>{id}</r1:LinkedGenerationID>"),
            ..Doc::default()
        };
        // The Preface (a set) refers to the one Identification set.
        let ok = linked("urn:uuid:c945bb98-41df-45ca-8781-b2cacd45396c");
        assert_eq!(ok.codes(), Vec::<String>::new());
        assert_eq!(
            linked("urn:uuid:00000000-0000-0000-0000-000000000001").codes(),
            ["ST2067-5:2020:5.3.1/GenerationIdNotResolved"]
        );
        let none = Doc {
            preface: String::new(),
            ..Doc::default()
        };
        assert_eq!(
            none.codes(),
            ["ST2067-5:2020:5.3.1/GenerationIdNotResolved"]
        );
    }

    /// §5.3 Static Track: static metadata should be on an event track.
    #[test]
    fn static_tracks_are_reported_outside_isxd() {
        let static_track = "<r0:StaticTrack><r1:TrackID>3</r1:TrackID></r0:StaticTrack>";
        let d = Doc {
            fp_tracks: track(PICTURE, "24/1") + static_track,
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.3/StaticTrackMetadata"]);
        let d = Doc {
            fp_tracks: track(PICTURE, "24/1") + static_track,
            descriptor: "<r0:ISXDDataEssenceDescriptor><r1:SampleRate>24/1</r1:SampleRate>\
                </r0:ISXDDataEssenceDescriptor>"
                .into(),
            ..Doc::default()
        };
        assert_eq!(d.codes(), Vec::<String>::new());
    }

    /// ST 429-6:2006 §8.2 puts the Cryptographic Framework on a Static DM
    /// Track: that track is not reported, another static track is.
    #[test]
    fn the_static_track_of_the_cryptographic_framework_is_not_reported() {
        let crypto = "<r0:StaticTrack><r1:TrackID>3</r1:TrackID><r1:TrackSegment><r0:Sequence>\
            <r1:ComponentObjects><r0:DescriptiveMarker><r1:DescriptiveFrameworkObject>\
            <r0:CryptographicFramework><r1:InstanceID>urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c6d</r1:InstanceID>\
            </r0:CryptographicFramework></r1:DescriptiveFrameworkObject></r0:DescriptiveMarker>\
            </r1:ComponentObjects></r0:Sequence></r1:TrackSegment></r0:StaticTrack>";
        let other = "<r0:StaticTrack><r1:TrackID>4</r1:TrackID></r0:StaticTrack>";
        let d = Doc {
            fp_tracks: track(PICTURE, "24/1") + crypto,
            ..Doc::default()
        };
        assert_eq!(d.codes(), Vec::<String>::new());
        let d = Doc {
            fp_tracks: track(PICTURE, "24/1") + crypto + other,
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.3/StaticTrackMetadata"]);
        // The framework on an Event Track exempts no static track.
        let event = crypto
            .replace("r0:StaticTrack", "r0:EventTrack")
            .replace("<r1:TrackID>3", "<r1:TrackID>5");
        let d = Doc {
            fp_tracks: track(PICTURE, "24/1") + &event + other,
            ..Doc::default()
        };
        assert_eq!(d.codes(), ["ST2067-5:2020:5.3/StaticTrackMetadata"]);
    }

    /// §5.4.1: a DM Segment on an event track of the file package with the
    /// given framework, and the Preface DescriptiveSchemes `schemes`.
    fn dm_doc(framework: &str, schemes: &[&str]) -> Doc {
        let auids: String = schemes
            .iter()
            .map(|s| format!("<r2:AUID>{s}</r2:AUID>"))
            .collect();
        let dm = "urn:smpte:ul:060e2b34.04010101.01030201.10000000";
        Doc {
            preface: format!(
                "{IDENTIFICATION}<r1:DescriptiveSchemes>{auids}</r1:DescriptiveSchemes>"
            ),
            fp_tracks: track(PICTURE, "24/1")
                + &format!(
                    "<r0:EventTrack><r1:TrackID>3</r1:TrackID><r1:TrackSegment><r0:Sequence>\
                     <r1:ComponentDataDefinition>{dm}</r1:ComponentDataDefinition>\
                     <r1:ComponentObjects><r0:DescriptiveMarker>\
                     <r1:ComponentDataDefinition>{dm}</r1:ComponentDataDefinition>\
                     <r1:DescriptiveFrameworkObject>{framework}</r1:DescriptiveFrameworkObject>\
                     </r0:DescriptiveMarker></r1:ComponentObjects></r0:Sequence></r1:TrackSegment>\
                     <r1:EventTrackEditRate>24/1</r1:EventTrackEditRate></r0:EventTrack>"
                ),
            ..Doc::default()
        }
    }

    /// §5.4.1: a private scheme (a framework set the registers do not
    /// know, which RegXML leaves empty) or an application-defined one has
    /// to be listed in the Preface; DMS-1 and the other public SMPTE
    /// schemes are left out. Both editions.
    #[test]
    fn private_descriptive_schemes_are_listed_in_the_preface() {
        const DMS1: &str = "urn:smpte:ul:060e2b34.04010101.0d010401.01010100";
        const PRIVATE: &str = "urn:smpte:ul:060e2b34.0401010c.0e0b0101.01000000";
        for (ed, code) in [
            (
                St2067_5Edition::V2013,
                "ST2067-5:2013:5.4.1/DescriptiveSchemeNotListed",
            ),
            (
                St2067_5Edition::V2020,
                "ST2067-5:2020:5.4.1/DescriptiveSchemeNotListed",
            ),
        ] {
            assert_eq!(dm_doc("", &[]).codes_of(ed), [code]);
            assert_eq!(
                dm_doc("<r0:DM_AS_11_Core_Framework/>", &[DMS1]).codes_of(ed),
                [code]
            );
            assert!(dm_doc("", &[PRIVATE]).codes_of(ed).is_empty());
            assert!(dm_doc("", &[DMS1, PRIVATE]).codes_of(ed).is_empty());
            assert!(dm_doc("<r0:ProductionFramework/>", &[])
                .codes_of(ed)
                .is_empty());
            assert!(dm_doc("<r0:CryptographicFramework/>", &[])
                .codes_of(ed)
                .is_empty());
            // A reference to a set the file does not hold is no framework.
            assert!(dm_doc("urn:uuid:6c4ee1b4-4dc7-4b62-9c1d-6b2d3a6a0c11", &[])
                .codes_of(ed)
                .is_empty());
        }
    }

    #[test]
    fn rationals_compare_reduced() {
        assert_eq!(rational("48000/1"), rational("96000/2"));
        assert_eq!(rational("x"), None);
        assert_eq!(rational("1/0"), None);
    }

    // ── ST 377-1 track, package and Primer Pack rules ──

    const PICTURE_DEF: &str = "060e2b34.04010101.01030202.01000000";
    const TIMECODE_DEF: &str = "060e2b34.04010101.01030201.01000000";
    const DM_DEF: &str = "060e2b34.04010101.01030201.10000000";

    /// A batch of strong references to the sets of these InstanceUID
    /// bytes.
    fn batch(uids: &[u8]) -> Vec<u8> {
        let mut v = (uids.len() as u32).to_be_bytes().to_vec();
        v.extend_from_slice(&16u32.to_be_bytes());
        for u in uids {
            v.extend_from_slice(&[*u; 16]);
        }
        v
    }

    /// A track (Timeline 3Bh unless `kind` says otherwise), its Sequence
    /// and one Source Clip, as test sets: the track's InstanceUID bytes
    /// `uid`, the Sequence's `uid + 1` and the clip's `uid + 2`.
    #[allow(clippy::too_many_arguments)]
    fn track_sets(
        kind: u8,
        uid: u8,
        id: Option<u32>,
        number: u32,
        origin: i64,
        data_def: &str,
        source: Option<([u8; 32], u32)>,
    ) -> Vec<TestSet> {
        let mut track = vec![(0x3c0a, vec![uid; 16])];
        if let Some(id) = id {
            track.push((0x4801, id.to_be_bytes().to_vec()));
        }
        track.push((0x4804, number.to_be_bytes().to_vec()));
        if kind == 0x3b {
            track.push((0x4b02, origin.to_be_bytes().to_vec()));
        }
        track.push((0x4803, vec![uid + 1; 16]));
        let mut sequence = vec![(0x3c0a, vec![uid + 1; 16]), (0x0201, ul(data_def).to_vec())];
        let mut out = vec![(kind, track)];
        match source {
            Some((package, track_id)) => {
                sequence.push((0x1001, batch(&[uid + 2])));
                out.push((0x0f, sequence));
                out.push((
                    0x11,
                    vec![
                        (0x3c0a, vec![uid + 2; 16]),
                        (0x0201, ul(data_def).to_vec()),
                        (0x1101, package.to_vec()),
                        (0x1102, track_id.to_be_bytes().to_vec()),
                    ],
                ));
            }
            None => {
                sequence.push((0x1001, batch(&[])));
                out.push((0x0f, sequence));
            }
        }
        out
    }

    const MP_ID: [u8; 32] = [0xaa; 32];
    const FP_ID: [u8; 32] = [0xbb; 32];

    /// The parts of a Track File's packages the tests change.
    struct Packages {
        /// The Material Package tracks.
        mp: Vec<Vec<TestSet>>,
        /// The File Package tracks.
        fp: Vec<Vec<TestSet>>,
        /// The Material Package carries a Descriptor item.
        mp_descriptor: bool,
        /// More items of the Material Package set.
        mp_extra: Vec<(u16, Vec<u8>)>,
    }

    impl Default for Packages {
        /// A Material Package with a timecode track (Track ID 1) and a
        /// picture track (2) playing track 2 of the File Package, whose
        /// picture track has Track Number 15010501h and ends the chain.
        fn default() -> Self {
            Packages {
                mp: vec![
                    track_sets(0x3b, 0x10, Some(1), 0, 0, TIMECODE_DEF, None),
                    track_sets(0x3b, 0x20, Some(2), 0, 0, PICTURE_DEF, Some((FP_ID, 2))),
                ],
                fp: vec![track_sets(
                    0x3b,
                    0x30,
                    Some(2),
                    0x1501_0501,
                    0,
                    PICTURE_DEF,
                    Some(([0; 32], 0)),
                )],
                mp_descriptor: false,
                mp_extra: Vec::new(),
            }
        }
    }

    impl Packages {
        fn sets(&self) -> Vec<TestSet> {
            let mut sets = root_sets();
            let uids = |tracks: &[Vec<TestSet>]| -> Vec<u8> {
                tracks.iter().map(|t| t[0].1[0].1[0]).collect()
            };
            let mut mp = vec![
                (0x3c0a, vec![0x50; 16]),
                (0x4401, MP_ID.to_vec()),
                (0x4403, batch(&uids(&self.mp))),
            ];
            if self.mp_descriptor {
                mp.push((0x4701, vec![0x52; 16]));
            }
            mp.extend(self.mp_extra.iter().cloned());
            sets.push((0x36, mp));
            sets.push((
                0x37,
                vec![
                    (0x3c0a, vec![0x51; 16]),
                    (0x4401, FP_ID.to_vec()),
                    (0x4403, batch(&uids(&self.fp))),
                    (0x4701, vec![0x52; 16]),
                ],
            ));
            // The File Descriptor, of a class the registers do not know.
            sets.push((0x7e, vec![(0x3c0a, vec![0x52; 16])]));
            sets.extend(self.mp.iter().flatten().cloned());
            sets.extend(self.fp.iter().flatten().cloned());
            sets
        }

        fn file(&self) -> Vec<u8> {
            header_partition(0, true, &self.sets())
        }
    }

    /// `f` gives `codes[i]` alone under edition i (2011, 2011-Am1-Am2,
    /// 2019).
    fn in_every_edition(f: &[u8], codes: [&str; 3]) {
        for (ed, code) in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ]
        .into_iter()
        .zip(codes)
        {
            assert_eq!(set_codes(f.to_vec(), ed), [code], "{ed:?}");
        }
    }

    #[test]
    fn well_formed_packages_pass() {
        let f = Packages::default().file();
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            assert_eq!(set_codes(f.clone(), ed), Vec::<String>::new());
        }
    }

    /// ST 377-1 Annex B.7: every track has a Track ID.
    #[test]
    fn a_track_without_a_track_id_is_reported() {
        let mut p = Packages::default();
        p.mp[0] = track_sets(0x3b, 0x10, None, 0, 0, TIMECODE_DEF, None);
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:B.7/TrackIdMissing",
                "ST377-1:2011-Am1-Am2:B.7/TrackIdMissing",
                "ST377-1:2019:B.7/TrackIdMissing",
            ],
        );
    }

    /// ST 377-1 Annex B.7: no track has Track ID 0.
    #[test]
    fn a_track_with_track_id_zero_is_reported() {
        let mut p = Packages::default();
        p.mp[0] = track_sets(0x3b, 0x10, Some(0), 0, 0, TIMECODE_DEF, None);
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:B.7/TrackIdZero",
                "ST377-1:2011-Am1-Am2:B.7/TrackIdZero",
                "ST377-1:2019:B.7/TrackIdZero",
            ],
        );
    }

    /// ST 377-1 Annex B.7: Track IDs are unique within a package, and only
    /// there (§9.5.9).
    #[test]
    fn two_tracks_of_a_package_with_one_track_id_are_reported() {
        let mut p = Packages::default();
        p.mp[0] = track_sets(0x3b, 0x10, Some(2), 0, 0, TIMECODE_DEF, None);
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:B.7/PackageTrackIdNotUnique",
                "ST377-1:2011-Am1-Am2:B.7/PackageTrackIdNotUnique",
                "ST377-1:2019:B.7/PackageTrackIdNotUnique",
            ],
        );
        // The Material and File Package picture tracks both have Track ID
        // 2 in the default: allowed.
        assert!(set_codes(Packages::default().file(), St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §9.5.7: SourceTrackID names a track of the package named.
    #[test]
    fn a_source_clip_naming_a_missing_track_is_reported() {
        let mut p = Packages::default();
        p.mp[1] = track_sets(0x3b, 0x20, Some(2), 0, 0, PICTURE_DEF, Some((FP_ID, 9)));
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:9.5.7/SourceClipTrackUnresolved",
                "ST377-1:2011-Am1-Am2:9.5.7/SourceClipTrackUnresolved",
                "ST377-1:2019:9.5.7/SourceClipTrackUnresolved",
            ],
        );
        // A package the file does not have is left to ST 2067-5
        // ContentStoragePackages.
        let mut p = Packages::default();
        p.mp[1] = track_sets(
            0x3b,
            0x20,
            Some(2),
            0,
            0,
            PICTURE_DEF,
            Some(([0xcc; 32], 9)),
        );
        assert!(set_codes(p.file(), St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §9.5.3 item 4: a Material Package essence track links to
    /// an essence track.
    #[test]
    fn a_material_package_clip_naming_a_timecode_track_is_reported() {
        let mut p = Packages::default();
        p.fp.push(track_sets(0x3b, 0x40, Some(1), 0, 0, TIMECODE_DEF, None));
        p.mp[1] = track_sets(0x3b, 0x20, Some(2), 0, 0, PICTURE_DEF, Some((FP_ID, 1)));
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:9.5.3/MaterialPackageClipNotEssence",
                "ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageClipNotEssence",
                "ST377-1:2019:9.5.3/MaterialPackageClipNotEssence",
            ],
        );
    }

    /// ST 377-1 §9.5.7: the chain ends with both IDs zero.
    #[test]
    fn a_chain_ending_with_one_zero_id_is_reported() {
        let mut p = Packages::default();
        p.fp[0] = track_sets(
            0x3b,
            0x30,
            Some(2),
            0x1501_0501,
            0,
            PICTURE_DEF,
            Some(([0; 32], 1)),
        );
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:9.5.7/SourceClipChainEnd",
                "ST377-1:2011-Am1-Am2:9.5.7/SourceClipChainEnd",
                "ST377-1:2019:9.5.7/SourceClipChainEnd",
            ],
        );
        // SourceTrackID 0 with a package the file does not have.
        p.fp[0] = track_sets(
            0x3b,
            0x30,
            Some(2),
            0x1501_0501,
            0,
            PICTURE_DEF,
            Some(([0xcc; 32], 0)),
        );
        assert_eq!(
            set_codes(p.file(), St377_1Edition::V2019),
            ["ST377-1:2019:9.5.7/SourceClipChainEnd"]
        );
        // A lower-level package kept elsewhere, named with a track: not
        // reported.
        p.fp[0] = track_sets(
            0x3b,
            0x30,
            Some(2),
            0x1501_0501,
            0,
            PICTURE_DEF,
            Some(([0xcc; 32], 3)),
        );
        assert!(set_codes(p.file(), St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §9.5.3 item 7: Origin zero on the Material Package essence
    /// and timecode tracks.
    #[test]
    fn a_material_package_origin_is_reported() {
        let mut p = Packages::default();
        p.mp[0] = track_sets(0x3b, 0x10, Some(1), 0, 5, TIMECODE_DEF, None);
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:9.5.3/MaterialPackageOriginNotZero",
                "ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageOriginNotZero",
                "ST377-1:2019:9.5.3/MaterialPackageOriginNotZero",
            ],
        );
        // A File Package Origin is ST 2067-2's.
        let mut p = Packages::default();
        p.fp[0] = track_sets(
            0x3b,
            0x30,
            Some(2),
            0x1501_0501,
            5,
            PICTURE_DEF,
            Some(([0; 32], 0)),
        );
        assert!(set_codes(p.file(), St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §9.5.3 item 8: no Descriptor on the Material Package.
    #[test]
    fn a_material_package_descriptor_is_reported() {
        let p = Packages {
            mp_descriptor: true,
            ..Packages::default()
        };
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:9.5.3/MaterialPackageDescriptor",
                "ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageDescriptor",
                "ST377-1:2019:9.5.3/MaterialPackageDescriptor",
            ],
        );
    }

    /// ST 377-1 Annex B.6 and E.1: Track Number zero on Material Package
    /// tracks and DM tracks; a warning.
    #[test]
    fn a_material_package_track_number_is_a_warning() {
        let mut p = Packages::default();
        p.mp[1] = track_sets(
            0x3b,
            0x20,
            Some(2),
            0x1501_0501,
            0,
            PICTURE_DEF,
            Some((FP_ID, 2)),
        );
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:B.6/TrackNumberNotZero",
                "ST377-1:2011-Am1-Am2:B.6/TrackNumberNotZero",
                "ST377-1:2019:B.6/TrackNumberNotZero",
            ],
        );
        let issues = loose_sets_checked(
            &mut std::io::Cursor::new(p.file()),
            Path::new("a.mxf"),
            St377_1Edition::V2019,
        );
        assert_eq!(issues[0].severity, crate::diagnostics::Severity::Warning);
        // A DM Static Track of the File Package.
        let mut p = Packages::default();
        p.fp.push(track_sets(0x3a, 0x40, Some(3), 7, 0, DM_DEF, None));
        assert_eq!(
            set_codes(p.file(), St377_1Edition::V2019),
            ["ST377-1:2019:B.6/TrackNumberNotZero"]
        );
    }

    /// An essence element after the header metadata of `f`, in the header
    /// partition, then a footer partition pack (no header metadata) that
    /// the header partition pack points to.
    fn with_element(mut f: Vec<u8>, key: &str) -> Vec<u8> {
        f.extend_from_slice(&ul(key));
        f.extend_from_slice(&[0x83, 0, 0, 4, 1, 2, 3, 4]);
        let footer = f.len() as u64;
        let mut pack = vec![0u8; 88];
        pack[0..4].copy_from_slice(&[0, 1, 0, 3]);
        pack[8..16].copy_from_slice(&footer.to_be_bytes());
        pack[24..32].copy_from_slice(&footer.to_be_bytes());
        pack[64..80].copy_from_slice(&ul("060e2b34.04010101.0d010201.01010100"));
        f.extend_from_slice(&ul("060e2b34.02050101.0d010201.01040400"));
        f.extend_from_slice(&[0x83, 0, 0, 88]);
        f.extend_from_slice(&pack);
        f[20 + 24..20 + 32].copy_from_slice(&footer.to_be_bytes());
        f
    }

    /// ST 377-1 §9.5.7 and §9.5.5 item 3, with ST 379-1 §7.3: the element
    /// key gives the File Package track's Track Number and kind.
    #[test]
    fn essence_elements_match_the_file_package_tracks() {
        const ELEMENT: &str = "060e2b34.01020101.0d010301.15010501";
        let f = with_element(Packages::default().file(), ELEMENT);
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
        // Another element number.
        in_every_edition(
            &with_element(
                Packages::default().file(),
                "060e2b34.01020101.0d010301.15010601",
            ),
            [
                "ST377-1:2011:9.5.7/EssenceTrackNumberMismatch",
                "ST377-1:2011-Am1-Am2:9.5.7/EssenceTrackNumberMismatch",
                "ST377-1:2019:9.5.7/EssenceTrackNumberMismatch",
            ],
        );
        // A sound element whose number the picture track carries.
        let mut p = Packages::default();
        p.fp[0] = track_sets(
            0x3b,
            0x30,
            Some(2),
            0x1601_0501,
            0,
            PICTURE_DEF,
            Some(([0; 32], 0)),
        );
        let issues = loose_sets_checked(
            &mut std::io::Cursor::new(with_element(
                p.file(),
                "060e2b34.01020101.0d010301.16010501",
            )),
            Path::new("a.mxf"),
            St377_1Edition::V2019,
        );
        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].code,
            "ST377-1:2019:9.5.7/EssenceTrackNumberMismatch"
        );
        assert!(issues[0]
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("sound essence"));
        // Elements outside the Generic Container and System Items are not
        // compared.
        let f = with_element(
            Packages::default().file(),
            "060e2b34.01020105.0e090502.01000101",
        );
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
    }

    /// The Primer Pack of the default packages, changed by `edit`.
    fn primer_file(edit: impl FnOnce(&mut Vec<(u16, [u8; 16])>)) -> Vec<u8> {
        let sets = Packages::default().sets();
        let mut primer = primer_of(&sets);
        edit(&mut primer);
        header_partition_with(0, Some(primer), &sets)
    }

    /// ST 377-1 §9.2.1: every local tag a set uses is in the Primer Pack.
    #[test]
    fn a_local_tag_missing_from_the_primer_is_reported() {
        in_every_edition(
            &primer_file(|p| p.retain(|(t, _)| *t != 0x4804)),
            [
                "ST377-1:2011:9.2.1/LocalTagNotInPrimer",
                "ST377-1:2011-Am1-Am2:9.2.1/LocalTagNotInPrimer",
                "ST377-1:2019:9.2.1/LocalTagNotInPrimer",
            ],
        );
        // A tag listed but not used is allowed.
        let f = primer_file(|p| p.push((0x8100, ul("060e2b34.0101010e.0f000000.00008100"))));
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §9.2: one entry per local tag.
    #[test]
    fn a_local_tag_listed_twice_is_reported() {
        in_every_edition(
            &primer_file(|p| {
                let first = p[0];
                p.push(first);
            }),
            [
                "ST377-1:2011:9.2/LocalTagListedTwice",
                "ST377-1:2011-Am1-Am2:9.2/LocalTagListedTwice",
                "ST377-1:2019:9.2/LocalTagListedTwice",
            ],
        );
    }

    /// ST 377-1 §9.2: at most one dynamic tag per AUID; a static tag next
    /// to a dynamic one is allowed.
    #[test]
    fn two_dynamic_tags_for_one_item_are_reported() {
        let item = ul("060e2b34.0101010e.0f000000.00008100");
        in_every_edition(
            &primer_file(|p| {
                p.push((0x8100, item));
                p.push((0x8101, item));
            }),
            [
                "ST377-1:2011:9.2/DynamicLocalTagNotSingle",
                "ST377-1:2011-Am1-Am2:9.2/DynamicLocalTagNotSingle",
                "ST377-1:2019:9.2/DynamicLocalTagNotSingle",
            ],
        );
        let f = primer_file(|p| {
            let (_, iid) = p[0];
            p.push((0x8100, iid));
        });
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §9.2.2: local tag 0000h is not used.
    #[test]
    fn local_tag_zero_is_reported() {
        in_every_edition(
            &primer_file(|p| p.push((0x0000, ul("060e2b34.0101010e.0f000000.00000000")))),
            [
                "ST377-1:2011:9.2.2/LocalTagZero",
                "ST377-1:2011-Am1-Am2:9.2.2/LocalTagZero",
                "ST377-1:2019:9.2.2/LocalTagZero",
            ],
        );
    }

    /// ST 377-1 Annex H: only the static tags of Table H.1; the 2011
    /// edition without Amendment 2 lacks 3F.11h to 3F.13h.
    #[test]
    fn a_static_tag_outside_table_h1_is_reported() {
        let using = |tag: u16| {
            Packages {
                mp_extra: vec![(tag, vec![0; 4])],
                ..Packages::default()
            }
            .file()
        };
        in_every_edition(
            &using(0x7f00),
            [
                "ST377-1:2011:H/StaticLocalTagUnknown",
                "ST377-1:2011-Am1-Am2:H/StaticLocalTagUnknown",
                "ST377-1:2019:H/StaticLocalTagUnknown",
            ],
        );
        // An entry no set uses is not judged (§9.2.1 allows it).
        let unused = primer_file(|p| p.push((0x7f00, ul("060e2b34.0101010e.0f000000.00007f00"))));
        assert!(set_codes(unused, St377_1Edition::V2011).is_empty());
        let am2 = using(0x3f11);
        assert_eq!(
            set_codes(am2.clone(), St377_1Edition::V2011),
            ["ST377-1:2011:H/StaticLocalTagUnknown"]
        );
        assert!(set_codes(am2.clone(), St377_1Edition::V2011Am1Am2).is_empty());
        assert!(set_codes(am2, St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 Annex H: a static tag maps to the UL of the table, the
    /// version byte aside.
    #[test]
    fn a_static_tag_mapped_to_another_item_is_reported() {
        in_every_edition(
            &primer_file(|p| {
                if let Some(e) = p.iter_mut().find(|(t, _)| *t == 0x4804) {
                    e.1 = ul("060e2b34.01010102.01070102.01000000");
                }
            }),
            [
                "ST377-1:2011:H/StaticLocalTagMismatch",
                "ST377-1:2011-Am1-Am2:H/StaticLocalTagMismatch",
                "ST377-1:2019:H/StaticLocalTagMismatch",
            ],
        );
        let f = primer_file(|p| {
            if let Some(e) = p.iter_mut().find(|(t, _)| *t == 0x4804) {
                e.1[7] = 0x0e;
            }
        });
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
        // A static tag no set uses, mapped to another item: not judged.
        let f = primer_file(|p| p.push((0x3c01, ul("060e2b34.0101010e.0f000000.00000001"))));
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
    }

    /// Malformed values do not panic: a Primer Pack whose count runs past
    /// its value, and track items of the wrong size.
    #[test]
    fn malformed_primer_and_track_items_do_not_panic() {
        assert!(primer_entries(&[0xff, 0xff, 0xff, 0xff, 0, 0, 0, 18]).is_none());
        assert!(primer_entries(&[0, 0, 0, 1, 0, 0, 0, 17]).is_none());
        assert!(primer_entries(&[0, 0]).is_none());
        assert_eq!(raw_tags(&[0x3c, 0x0a, 0xff, 0xff, 1]), Vec::<u16>::new());
        assert!(references_of(&[0xff, 0xff, 0xff, 0xff, 0, 0, 0, 16]).is_none());
        let mut p = Packages::default();
        p.mp[0] = vec![(0x3b, vec![(0x3c0a, vec![0x10; 16]), (0x4801, vec![1, 2])])];
        let _ = set_codes(p.file(), St377_1Edition::V2019);
    }

    /// The sets of the header partition `f`, as [`header_sets`] reads them.
    fn sets_of(f: &[u8]) -> Vec<LocalSet> {
        header_sets(&mut std::io::Cursor::new(f.to_vec()))
            .expect("header metadata")
            .sets
    }

    /// The default packages with the set of InstanceUID bytes `uid`
    /// changed by `edit`.
    fn edited(uid: u8, edit: impl FnOnce(&mut Vec<(u16, Vec<u8>)>)) -> Vec<TestSet> {
        let mut sets = Packages::default().sets();
        let set = sets
            .iter_mut()
            .find(|(_, items)| items.first() == Some(&(0x3c0a, vec![uid; 16])))
            .expect("set");
        edit(&mut set.1);
        sets
    }

    /// A strong reference batch listing the same sets many times is read
    /// as listing each once: the work and the findings stay bounded.
    #[test]
    fn repeated_strong_references_stay_bounded() {
        // The Material Package lists its picture track 2000 times, whose
        // Sequence lists its Source Clip 2000 times; the clip names a
        // track the File Package does not have.
        let mut sets = edited(0x50, |items| {
            let mut uids = vec![0x10];
            uids.extend(std::iter::repeat_n(0x20, 2000));
            items.retain(|(t, _)| *t != 0x4403);
            items.push((0x4403, batch(&uids)));
        });
        for (_, items) in sets.iter_mut() {
            if items.first() == Some(&(0x3c0a, vec![0x21; 16])) {
                items.retain(|(t, _)| *t != 0x1001);
                items.push((0x1001, batch(&[0x22; 2000])));
            }
            if items.first() == Some(&(0x3c0a, vec![0x22; 16])) {
                items.retain(|(t, _)| *t != 0x1102);
                items.push((0x1102, 9u32.to_be_bytes().to_vec()));
            }
        }
        let f = header_partition(0, true, &sets);
        let packages = raw_packages(&sets_of(&f));
        let mp = packages.iter().find(|p| p.material).expect("material");
        assert_eq!(mp.tracks.len(), 2);
        assert_eq!(mp.tracks[1].clips.len(), 1);
        let issues = loose_sets_checked(
            &mut std::io::Cursor::new(f),
            Path::new("a.mxf"),
            St377_1Edition::V2019,
        );
        let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
        // Each repeated reference names its target a second time (§4.1).
        assert_eq!(
            codes,
            [
                "ST377-1:2019:9.5.7/SourceClipTrackUnresolved",
                "ST377-1:2019:4.1/StrongReferenceTargetShared"
            ]
        );
        for i in &issues {
            assert!(i.detail.as_deref().unwrap_or("").len() < 1000);
        }

        // 300 Material Packages share one track: its Source Clip is read
        // once, and the details of a rule are capped.
        let mut sets = Packages::default().sets();
        let tracks = sets
            .iter()
            .find(|(k, _)| *k == 0x36)
            .and_then(|(_, items)| items.iter().find(|(t, _)| *t == 0x4403))
            .map(|(_, v)| v.clone())
            .expect("tracks");
        for i in 0..300u16 {
            let mut uid = vec![0x99; 16];
            uid[..2].copy_from_slice(&i.to_be_bytes());
            sets.push((
                0x36,
                vec![
                    (0x3c0a, uid),
                    (0x4401, MP_ID.to_vec()),
                    (0x4403, tracks.clone()),
                    (0x4701, vec![0x52; 16]),
                ],
            ));
        }
        let f = header_partition(0, true, &sets);
        let packages = raw_packages(&sets_of(&f));
        let clips: usize = packages
            .iter()
            .flat_map(|p| &p.tracks)
            .map(|t| t.clips.len())
            .sum();
        assert_eq!(clips, 2);
        let issues = loose_sets_checked(
            &mut std::io::Cursor::new(f),
            Path::new("a.mxf"),
            St377_1Edition::V2019,
        );
        let descriptor = issues
            .iter()
            .find(|i| i.code == "ST377-1:2019:9.5.3/MaterialPackageDescriptor")
            .expect("descriptor finding");
        let detail = descriptor.detail.as_deref().unwrap_or("");
        assert!(detail.ends_with("and 295 more"), "{detail}");
        assert!(detail.len() < 2000);
    }

    /// ST 377-1 Annex B.7: a track its package lists twice is one track,
    /// not two tracks with one Track ID. Listing it twice breaks §4.1 (a
    /// Strong Reference is one-to-one), and only that.
    #[test]
    fn a_track_listed_twice_is_one_track() {
        let sets = edited(0x51, |items| {
            items.retain(|(t, _)| *t != 0x4403);
            items.push((0x4403, batch(&[0x30, 0x30])));
        });
        let f = header_partition(0, true, &sets);
        assert_eq!(
            set_codes(f, St377_1Edition::V2019),
            ["ST377-1:2019:4.1/StrongReferenceTargetShared"]
        );
    }

    /// A set with a local tag the Primer Pack does not list cannot be
    /// read; the rules that would find it missing are not applied.
    #[test]
    fn a_set_not_read_is_not_reported_missing() {
        // On the File Package track: the Material Package clip's track is
        // that one.
        let f = header_partition(
            0,
            true,
            &edited(0x30, |items| items.push((0xff10, vec![0; 4]))),
        );
        assert_eq!(
            set_codes(f.clone(), St377_1Edition::V2019),
            ["ST377-1:2019:9.2.1/LocalTagNotInPrimer"]
        );
        // With its essence element, whose track is not read.
        const ELEMENT: &str = "060e2b34.01020101.0d010301.15010501";
        assert_eq!(
            set_codes(with_element(f, ELEMENT), St377_1Edition::V2019),
            ["ST377-1:2019:9.2.1/LocalTagNotInPrimer"]
        );
        // On the File Package Sequence: the track's kind is not known.
        let f = header_partition(
            0,
            true,
            &edited(0x31, |items| items.push((0xff10, vec![0; 4]))),
        );
        assert_eq!(
            set_codes(f.clone(), St377_1Edition::V2019),
            ["ST377-1:2019:9.2.1/LocalTagNotInPrimer"]
        );
        assert_eq!(
            set_codes(with_element(f, ELEMENT), St377_1Edition::V2019),
            ["ST377-1:2019:9.2.1/LocalTagNotInPrimer"]
        );
        // On the File Package: a File Package clip ending its chain with
        // SourceTrackID 0 and an unknown package may name it.
        let mut p = Packages::default();
        p.fp[0] = track_sets(
            0x3b,
            0x30,
            Some(2),
            0x1501_0501,
            0,
            PICTURE_DEF,
            Some((FP_ID, 0)),
        );
        let mut sets = p.sets();
        for (_, items) in sets.iter_mut() {
            if items.first() == Some(&(0x3c0a, vec![0x51; 16])) {
                items.push((0xff10, vec![0; 4]));
            }
        }
        assert_eq!(
            set_codes(header_partition(0, true, &sets), St377_1Edition::V2019),
            ["ST377-1:2019:9.2.1/LocalTagNotInPrimer"]
        );
    }

    /// ST 377-1 Amendment 1:2012 Annex B.23.2: with Mono Source Track IDs
    /// the SourceTrackID is ignored; the 2011 text without the amendment
    /// has no such item.
    #[test]
    fn mono_source_track_ids_set_aside_the_source_track_id() {
        let mono = |source: ([u8; 32], u32)| {
            let mut p = Packages::default();
            p.mp[1] = track_sets(0x3b, 0x20, Some(2), 0, 0, PICTURE_DEF, Some(source));
            let mut sets = p.sets();
            for (_, items) in sets.iter_mut() {
                if items.first() == Some(&(0x3c0a, vec![0x22; 16])) {
                    let mut ids = 1u32.to_be_bytes().to_vec();
                    ids.extend_from_slice(&4u32.to_be_bytes());
                    ids.extend_from_slice(&2u32.to_be_bytes());
                    items.push((0x1104, ids));
                }
            }
            header_partition(0, true, &sets)
        };
        let f = mono((FP_ID, 9));
        assert_eq!(
            set_codes(f.clone(), St377_1Edition::V2011),
            ["ST377-1:2011:9.5.7/SourceClipTrackUnresolved"]
        );
        assert!(set_codes(f.clone(), St377_1Edition::V2011Am1Am2).is_empty());
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
        let f = mono(([0; 32], 2));
        assert_eq!(
            set_codes(f.clone(), St377_1Edition::V2011),
            ["ST377-1:2011:9.5.7/SourceClipChainEnd"]
        );
        assert!(set_codes(f.clone(), St377_1Edition::V2011Am1Am2).is_empty());
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
    }

    fn codes_with(f: Vec<u8>, reported: ReportedElsewhere) -> Vec<String> {
        check_header_sets_with(
            &mut std::io::Cursor::new(f),
            Path::new("a.mxf"),
            St377_1Edition::V2019,
            reported,
        )
        .into_iter()
        .map(|i| i.code)
        .filter(|c| !c.ends_with("/SetNotReachedFromPreface"))
        .collect()
    }

    /// What ST 2067-5 EssenceTrackNotSingle and ST 2067-201
    /// EssenceTrackNotSound report is not reported again; the rest is.
    #[test]
    fn findings_other_rules_explain_are_left_out() {
        let single = ReportedElsewhere {
            essence_track_not_single: true,
            ..ReportedElsewhere::default()
        };
        let sound = ReportedElsewhere {
            essence_track_not_sound: true,
            ..ReportedElsewhere::default()
        };
        // The File Package's one track is a timecode track: no essence
        // track, which EssenceTrackNotSingle says.
        let mut p = Packages::default();
        p.fp[0] = track_sets(
            0x3b,
            0x30,
            Some(2),
            0x1501_0501,
            0,
            TIMECODE_DEF,
            Some(([0; 32], 0)),
        );
        assert_eq!(
            codes_with(p.file(), ReportedElsewhere::default()),
            ["ST377-1:2019:9.5.3/MaterialPackageClipNotEssence"]
        );
        assert!(codes_with(p.file(), single).is_empty());
        assert_eq!(
            codes_with(p.file(), sound),
            ["ST377-1:2019:9.5.3/MaterialPackageClipNotEssence"]
        );
        // The File Package has its picture track, and the clip names its
        // timecode track: not what EssenceTrackNotSingle says.
        let mut p = Packages::default();
        p.fp.push(track_sets(0x3b, 0x40, Some(1), 0, 0, TIMECODE_DEF, None));
        p.mp[1] = track_sets(0x3b, 0x20, Some(2), 0, 0, PICTURE_DEF, Some((FP_ID, 1)));
        assert_eq!(
            codes_with(p.file(), single),
            ["ST377-1:2019:9.5.3/MaterialPackageClipNotEssence"]
        );
        // A sound element whose track is a picture track: EssenceTrackNotSound.
        let mut p = Packages::default();
        p.fp[0] = track_sets(
            0x3b,
            0x30,
            Some(2),
            0x1601_0501,
            0,
            PICTURE_DEF,
            Some(([0; 32], 0)),
        );
        let f = with_element(p.file(), "060e2b34.01020101.0d010301.16010501");
        assert_eq!(
            codes_with(f.clone(), single),
            ["ST377-1:2019:9.5.7/EssenceTrackNumberMismatch"]
        );
        assert!(codes_with(f, sound).is_empty());
        // An element with no track of its number: neither rule says so.
        let f = with_element(
            Packages::default().file(),
            "060e2b34.01020101.0d010301.15010601",
        );
        assert_eq!(
            codes_with(
                f,
                ReportedElsewhere {
                    essence_track_not_single: true,
                    essence_track_not_sound: true,
                }
            ),
            ["ST377-1:2019:9.5.7/EssenceTrackNumberMismatch"]
        );
    }

    /// `n` essence elements of key `key` after the header metadata of
    /// `f`, in the header partition, then a footer partition pack.
    fn with_elements(f: Vec<u8>, key: &str, n: usize) -> Vec<u8> {
        let mut f = with_element(f, key);
        let footer = u64::from_be_bytes(f[20 + 24..20 + 32].try_into().expect("8 bytes")) as usize;
        let element = f[footer - 24..footer].to_vec();
        for _ in 1..n {
            f.splice(footer..footer, element.iter().copied());
        }
        let at = (footer + 24 * (n - 1)) as u64;
        f[20 + 24..20 + 32].copy_from_slice(&at.to_be_bytes());
        let pack = at as usize + 20;
        f[pack + 8..pack + 16].copy_from_slice(&at.to_be_bytes());
        f[pack + 24..pack + 32].copy_from_slice(&at.to_be_bytes());
        f
    }

    /// ST 377-1 §9.5.7: a track whose number is on no element is reported
    /// only when every element was read.
    #[test]
    fn a_track_without_an_element_needs_every_element_read() {
        const ELEMENT: &str = "060e2b34.01020101.0d010301.15010501";
        // A second picture track, 15010601h, that no element carries.
        let mut p = Packages::default();
        p.fp.push(track_sets(
            0x3b,
            0x40,
            Some(3),
            0x1501_0601,
            0,
            PICTURE_DEF,
            Some(([0; 32], 0)),
        ));
        let f = with_elements(p.file(), ELEMENT, 3);
        assert_eq!(
            set_codes(f.clone(), St377_1Edition::V2019),
            ["ST377-1:2019:9.5.7/EssenceTrackNumberMismatch"]
        );
        // Two essence tracks are what EssenceTrackNotSingle says.
        assert!(codes_with(
            f,
            ReportedElsewhere {
                essence_track_not_single: true,
                ..ReportedElsewhere::default()
            }
        )
        .is_empty());
        // More elements than are read: a later one may carry 15010601h.
        let f = with_elements(p.file(), ELEMENT, 9);
        assert!(set_codes(f, St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 Annex E.1: Track Number zero on every Material Package
    /// track, the essence ones being Annex B.6's; Annex B.15 has one of
    /// several timecode tracks carry 1.
    #[test]
    fn a_material_package_timecode_track_number_is_a_warning() {
        let mut p = Packages::default();
        p.mp[0] = track_sets(0x3b, 0x10, Some(1), 2, 0, TIMECODE_DEF, None);
        in_every_edition(
            &p.file(),
            [
                "ST377-1:2011:E.1/MaterialPackageTrackNumberNotZero",
                "ST377-1:2011-Am1-Am2:E.1/MaterialPackageTrackNumberNotZero",
                "ST377-1:2019:E.1/MaterialPackageTrackNumberNotZero",
            ],
        );
        let issues = loose_sets_checked(
            &mut std::io::Cursor::new(p.file()),
            Path::new("a.mxf"),
            St377_1Edition::V2019,
        );
        assert_eq!(issues[0].severity, crate::diagnostics::Severity::Warning);
        // One timecode track: Track Number 1 is still not zero.
        p.mp[0] = track_sets(0x3b, 0x10, Some(1), 1, 0, TIMECODE_DEF, None);
        assert_eq!(
            set_codes(p.file(), St377_1Edition::V2019),
            ["ST377-1:2019:E.1/MaterialPackageTrackNumberNotZero"]
        );
        // Two timecode tracks, the default one with Track Number 1.
        p.mp.push(track_sets(0x3b, 0x40, Some(3), 0, 0, TIMECODE_DEF, None));
        assert!(set_codes(p.file(), St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §9.2.1: a Primer Pack that lists no tags lists none of the
    /// tags the sets use.
    #[test]
    fn an_empty_primer_lists_no_tag() {
        let f = header_partition_with(0, Some(Vec::new()), &Packages::default().sets());
        assert!(set_codes(f, St377_1Edition::V2019)
            .contains(&"ST377-1:2019:9.2.1/LocalTagNotInPrimer".to_string()));
    }

    /// §5.2.3 sys_item_tc: a system item timecode with no timecode track
    /// in the File Package is a Warning in both editions (2013: a
    /// recommendation; 2020: contested against ST 2067-2 Table 2).
    #[test]
    fn system_item_timecode_without_a_file_package_timecode_track() {
        use crate::diagnostics::Severity;
        use crate::mxf::partitions::SystemItemTimecode;
        let found = SystemItemTimecode {
            packs: 3,
            read: 1,
            partitions: 3,
            first: Some((4096, "creation")),
        };
        let without = Doc {
            fp_tracks: track(PICTURE, "24/1"),
            ..Doc::default()
        };
        for (ed, code) in [
            (
                St2067_5Edition::V2013,
                "ST2067-5:2013:5.2.3/SystemItemTimecodeNotInFilePackage",
            ),
            (
                St2067_5Edition::V2020,
                "ST2067-5:2020:5.2.3/SystemItemTimecodeNotInFilePackage",
            ),
        ] {
            let issue =
                check_system_item_timecode(&without.xml(), Some(&found), Path::new("a.mxf"), ed)
                    .expect("reported");
            assert_eq!(issue.code, code);
            assert_eq!(issue.severity, Severity::Warning);
            assert!(issue.message.len() < 140);
            assert!(issue
                .detail
                .as_deref()
                .is_some_and(|d| d.contains("type 81h") && d.contains("(1 of 3 read)")));
            // A timecode track in the File Package (the default fixture
            // has one) meets it.
            assert!(check_system_item_timecode(
                &Doc::default().xml(),
                Some(&found),
                Path::new("a.mxf"),
                ed
            )
            .is_none());
        }
        // No timecode in the system items, or nothing read: no finding.
        let none = SystemItemTimecode {
            first: None,
            ..found.clone()
        };
        for f in [Some(&none), None] {
            assert!(check_system_item_timecode(
                &without.xml(),
                f,
                Path::new("a.mxf"),
                St2067_5Edition::V2020
            )
            .is_none());
        }
    }
}
