//! ST 2067-5 (IMF Essence Component) constraints on the header metadata of
//! a Track File, read from the RegXML of `mxf::metadata`:
//!
//! - **§5.1.3** and the §5.3 Material Package constraint: one essence track
//!   in the file package and in the material package.
//! - **§5.1.7** / §5.1.1 item 3: picture essence is frame wrapped.
//! - **§5.1.1 item 13**: the primary package is the top-level file package.
//! - **§5.3** header metadata constraints: BodySID and IndexSID of the
//!   Essence Container Data, the edit rate of the essence track, the
//!   Multiple Descriptor, Network and Text Locators.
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
    match crate::mxf::audio_mca::parse_ul_bytes(data_def) {
        Some(ul) if ul[8..12] == [0x01, 0x03, 0x02, 0x02] => match ul[12] {
            0x01 => Kind::Picture,
            0x02 => Kind::Sound,
            0x03 => Kind::Data,
            _ => Kind::Other,
        },
        _ => Kind::Other,
    }
}

#[derive(Debug, Default, Clone)]
struct Track {
    timeline: bool,
    data_def: Option<String>,
    edit_rate: Option<String>,
    /// Duration of the Sequence on the track.
    duration: Option<String>,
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
    /// The set's class (its element name).
    class: String,
    sample_rate: Option<String>,
    audio_sample_rate: Option<String>,
    container: Option<String>,
}

#[derive(Debug, Default, Clone)]
struct Package {
    material: bool,
    id: Option<String>,
    tracks: Vec<Track>,
    descriptor: Option<Descriptor>,
}

#[derive(Debug, Default, Clone)]
struct EssenceData {
    body_sid: Option<String>,
    index_sid: Option<String>,
}

/// What the walk found in the header metadata.
#[derive(Debug, Default)]
pub struct HeaderFacts {
    primary_package: Option<String>,
    packages: Vec<Package>,
    /// SourcePackageID of the Source Clips of the material package.
    referenced: Vec<String>,
    essence_data: Vec<EssenceData>,
    multiple_descriptor: bool,
    vbi: bool,
    anc: bool,
    locators: Vec<String>,
    /// Sets on Timeline Tracks whose Duration is -1 (element names).
    unknown_durations: Vec<String>,
    /// Identification sets found.
    identifications: usize,
    /// This Generation UID of each Identification set.
    generations: Vec<String>,
    /// (set, value) of each Generation UID of a set.
    linked_generations: Vec<(String, String)>,
    /// The items of each MPEG Video Descriptor (element names).
    mpeg: Vec<Vec<String>>,
    /// The essence container labels: the Preface EssenceContainers and
    /// the Essence Container of every descriptor.
    labels: Vec<String>,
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
                    timeline: name == "TimelineTrack",
                    ..Track::default()
                });
            }
            "EssenceData" => *essence_data = Some(EssenceData::default()),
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
                let value = text.trim().to_string();
                text.clear();
                let parent = up(&stack, 0);
                match name.as_str() {
                    "PrimaryPackage" if parent == "Preface" => out.primary_package = Some(value),
                    "PackageID" if matches!(parent, "MaterialPackage" | "SourcePackage") => {
                        if let Some(p) = package.as_mut() {
                            p.id = Some(value);
                        }
                    }
                    "SourcePackageID" => {
                        if package.as_ref().is_some_and(|p| p.material) {
                            out.referenced.push(value);
                        }
                    }
                    "ComponentDataDefinition" if up(&stack, 1) == "TrackSegment" => {
                        if let Some(t) = track.as_mut() {
                            t.data_def.get_or_insert(value);
                        }
                    }
                    "ComponentLength" if matches!(parent, "Sequence" | "SourceClip") => {
                        if let Some(t) = track.as_mut() {
                            if parent == "Sequence" && up(&stack, 1) == "TrackSegment" {
                                t.duration = Some(value.clone());
                            }
                            if t.timeline && value == "-1" {
                                out.unknown_durations.push(parent.to_string());
                            }
                        }
                    }
                    "GenerationID" if parent == "Identification" => out.generations.push(value),
                    "LinkedGenerationID" => {
                        out.linked_generations.push((parent.to_string(), value));
                    }
                    "AUID" if parent == "EssenceContainers" && up(&stack, 1) == "Preface" => {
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
                    "SampleRate" | "AudioSampleRate" | "ContainerFormat"
                        if up(&stack, 1) == "EssenceDescription" =>
                    {
                        if let Some(d) = package.as_mut().and_then(|p| p.descriptor.as_mut()) {
                            match name.as_str() {
                                "SampleRate" => d.sample_rate = Some(value),
                                "ContainerFormat" => {
                                    out.labels.push(value.clone());
                                    d.container = Some(value);
                                }
                                _ => d.audio_sample_rate = Some(value),
                            }
                        }
                    }
                    "ContainerFormat" => out.labels.push(value),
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
                        if let (Some(p), Some(t)) = (package.as_mut(), track.take()) {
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

/// The Broadcast Wave (0206) or AES3 (0207) Generic Container mapping:
/// uncompressed PCM audio.
fn is_pcm(container: &str) -> bool {
    crate::mxf::audio_mca::parse_ul_bytes(container).is_some_and(|ul| {
        ul[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02] && matches!(ul[13], 0x06 | 0x07)
    })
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
            .with_location(Location::new().with_file(path.to_path_buf())),
        );
    }
    issues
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
}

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
    key[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && key[8..16] == [0x0d, 0x01, 0x01, 0x01, 0x01, 0x01, 0x30, 0x00]
}

/// Whether the essence container batch of a partition pack value holds the
/// labels it claims. A partition pack parser reserves room for the claimed
/// count, so a pack that claims more is refused before it is parsed.
fn batch_fits(v: &[u8]) -> bool {
    v.get(80..84)
        .map(|b| u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])))
        .and_then(|n| n.checked_mul(16))
        .is_some_and(|n| n <= (v.len() as u64).saturating_sub(88))
}

/// The local sets of the header metadata of the partition `r` is at.
/// `None` when it has none or cannot be read.
fn local_sets<R: Read + Seek>(r: &mut R) -> Option<Vec<LocalSet>> {
    let mut klv = KlvStream::new(&mut *r).with_max_value_len(MAX_SET_LEN);
    let t = klv.read_triplet().ok()??;
    if !batch_fits(&t.value) {
        return None;
    }
    let pp = PartitionPack::from_triplet(&t).ok()??;
    if pp.header_byte_count == 0 {
        return None;
    }
    let start = klv.position();
    let mut primer = None;
    for _ in 0..32 {
        let t = klv.read_triplet().ok()??;
        if is_fill_item(&t) {
            continue;
        }
        // The primer reserves room for the item count it claims: a count
        // its value cannot hold is refused before it is parsed.
        if auid_bytes(&t.key)
            .is_some_and(|k| k[8..16] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x05, 0x01, 0x00])
        {
            let v = &t.value;
            let count = v
                .get(..4)
                .map(|b| u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])))?;
            if count.checked_mul(18)? > (v.len() as u64).saturating_sub(8) {
                return None;
            }
        }
        primer = PrimerPack::from_triplet(&t).ok()?;
        if primer.is_some() {
            break;
        }
    }
    let primer = primer?;
    let mut sets = Vec::new();
    while klv.position() - start < pp.header_byte_count && sets.len() < MAX_SETS {
        let Ok(Some(t)) = klv.read_triplet() else {
            break;
        };
        let Some(key) = auid_bytes(&t.key) else {
            continue;
        };
        // Local sets with 2-byte tags and lengths (byte 5 53h).
        if is_fill_item(&t) || key[4] != 0x02 || key[5] != 0x53 {
            continue;
        }
        if let Ok(set) = LocalSet::from_triplet(&t, &primer.local_tag_register) {
            sets.push(set);
        }
    }
    Some(sets)
}

/// Read the local sets of the header metadata of the Track File `r` (the
/// footer partition's copy when it has one, as the RegXML does, otherwise
/// the header partition's) for [`RawSets`]. `None` when they cannot be
/// read.
pub fn raw_sets<R: Read + Seek>(r: &mut R) -> Option<RawSets> {
    let dict = crate::mxf::metadata::dictionaries()?;
    // Finding the footer parses the header partition pack: check it first.
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let header = KlvStream::new(&mut *r)
        .with_max_value_len(MAX_SET_LEN)
        .read_triplet()
        .ok()??;
    if !batch_fits(&header.value) {
        return None;
    }
    r.seek(SeekFrom::Start(header_at)).ok()?;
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

fn raw_sets_of(dict: &MetaDictionary, sets: &[LocalSet]) -> RawSets {
    let mut out = RawSets::default();
    let name = |key: &[u8; 16]| {
        class_of(dict, key).map_or_else(|| format!("set {}", ul_text(key)), |c| c.symbol.clone())
    };
    let instance = |set: &LocalSet| {
        set.items
            .iter()
            .find(|i| auid_bytes(&i.key).is_some_and(|k| unversioned(&k) == INSTANCE_UID))
            .and_then(|i| <[u8; 16]>::try_from(&i.value[..]).ok())
    };
    // Strong references of the DMS-1 sets: a 16-byte value, or a batch or
    // array of 16-byte values (count and size first).
    let mut dms1_refs: Vec<([u8; 16], String)> = Vec::new();
    for set in sets {
        let Some(key) = auid_bytes(&set.key) else {
            continue;
        };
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
            instance(set).and_then(|id| dms1_refs.iter().find(|(r, _)| *r == id))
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
    let mut add = |rule: &'static Rule<St2067_5Edition>, message: String, detail: String| {
        issues.push(
            ValidationIssue::from_rule(rule, ed, message)
                .with_detail(format!("MXF file at {}: {detail}", path.display()))
                .with_location(Location::new().with_file(path.to_path_buf())),
        );
    };
    let file_package: Option<&Package> = facts.top_level().next();

    // §5.1.3 and the §5.3 Material Package constraint.
    let material = facts.packages.iter().find(|p| p.material);
    for (which, p) in [
        ("material package", material),
        ("file package", file_package),
    ] {
        let Some(p) = p else { continue };
        let n = p.tracks.iter().filter(|t| t.is_essence()).count();
        if n > 1 {
            add(
                &st2067_5::EssenceTrackNotSingle,
                format!("The {which} of this MXF file has {n} essence tracks; IMF allows one."),
                format!("the {which} has {n} timeline tracks with a picture, sound or data data definition"),
            );
        }
    }

    // §5.1.1 item 13.
    if let Some(fp) = file_package.and_then(|p| p.id.as_deref()) {
        let primary = facts.primary_package.as_deref().unwrap_or("");
        if !primary.trim().eq_ignore_ascii_case(fp.trim()) {
            add(
                &st2067_5::PrimaryPackageNotFilePackage,
                "The primary package of this MXF file is not its top-level file package.".into(),
                format!(
                    "Preface PrimaryPackage is {}; the top-level file package is {fp}",
                    if primary.is_empty() {
                        "absent"
                    } else {
                        primary
                    }
                ),
            );
        }
    }

    if let Some(p) = file_package {
        let container = p.descriptor.as_ref().and_then(|d| d.container.as_deref());
        let wrap = container.and_then(wrapping);
        for t in p.tracks.iter().filter(|t| t.is_essence()) {
            // §5.1.7.
            if t.kind() == Kind::Picture && wrap == Some(Wrapping::Clip) {
                add(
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
                    if a != b {
                        add(
                            &st2067_5::TrackEditRate,
                            format!(
                                "The essence track of this MXF file has edit rate {rate}, not the {} {expected}.",
                                what.to_lowercase()
                            ),
                            format!("file package essence track EditRate {rate}; descriptor {what} {expected}"),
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
            .is_some_and(|ul| {
                ul[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02] && matches!(ul[13], 0x06 | 0x07)
            });
        if pcm && !matches!(d.class.as_str(), "WAVEPCMDescriptor" | "AES3PCMDescriptor") {
            add(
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
    if !facts.unknown_durations.is_empty() {
        let mut sets = facts.unknown_durations.clone();
        sets.sort();
        sets.dedup();
        add(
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
    for items in &facts.mpeg {
        let missing: Vec<&str> = MPEG_ITEMS
            .iter()
            .filter(|(name, _)| !items.iter().any(|i| i == name))
            .map(|(_, label)| *label)
            .collect();
        if !missing.is_empty() {
            add(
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
            &st2067_5::VbiDescriptorMissing,
            "This VBI data MXF file has no VBI Data Descriptor.".into(),
            "the header metadata names the ST 436 VBI Line mapping as an essence container but has no VBI Data Descriptor".into(),
        );
    }
    if st436(0x0e) && !facts.anc {
        add(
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
            &st2067_5::GenerationIdNotResolved,
            "This MXF file has no Identification set for its metadata to refer to.".into(),
            "the header metadata has no Identification set".into(),
        );
    } else if !unresolved.is_empty() {
        let n = unresolved.len();
        add(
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

    // §5.3 Static Track.
    if facts.static_tracks > 0 && !facts.isxd {
        add(
            &st2067_5::StaticTrackMetadata,
            "This MXF file carries metadata on a static track; IMF prefers an event track.".into(),
            format!(
                "{} Static Track(s) in the header metadata; static metadata should be on an \
                 Event Track lasting the whole file",
                facts.static_tracks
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

    struct Doc {
        primary: String,
        /// Preface items after PrimaryPackage.
        preface: String,
        mp_tracks: String,
        fp_tracks: String,
        descriptor: String,
        essence_data: String,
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
                essence_data: "<r0:EssenceData><r1:IndexStreamID>129</r1:IndexStreamID>\
                    <r1:EssenceStreamID>1</r1:EssenceStreamID></r0:EssenceData>"
                    .into(),
            }
        }
    }

    impl Doc {
        fn xml(&self) -> String {
            format!(
                "<r0:Preface><r1:PrimaryPackage>{}</r1:PrimaryPackage>{}<r1:ContentStorageObject><r0:ContentStorage>\
                 <r1:Packages><r0:MaterialPackage><r1:PackageID>{MP}</r1:PackageID><r1:PackageTracks>{}</r1:PackageTracks></r0:MaterialPackage>\
                 <r0:SourcePackage><r1:PackageID>{FP}</r1:PackageID><r1:PackageTracks>{}</r1:PackageTracks>\
                 <r1:EssenceDescription>{}</r1:EssenceDescription></r0:SourcePackage></r1:Packages>\
                 <r1:EssenceDataObjects>{}</r1:EssenceDataObjects></r0:ContentStorage></r1:ContentStorageObject></r0:Preface>",
                self.primary,
                self.preface,
                self.mp_tracks,
                self.fp_tracks,
                self.descriptor,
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

    fn raw_codes(raw: &RawSets, ed: St2067_5Edition) -> Vec<String> {
        check_header_metadata(&Doc::default().xml(), Some(raw), Path::new("a.mxf"), ed)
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
        assert_eq!(audio("24/1").codes(), ["ST2067-5:2020:5.3/TrackEditRate"]);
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
            essence_data: "<r0:EssenceData><r1:IndexStreamID>1</r1:IndexStreamID>\
                <r1:EssenceStreamID>1</r1:EssenceStreamID></r0:EssenceData>"
                .into(),
            ..Doc::default()
        };
        assert_eq!(
            d.codes(),
            ["ST2067-5:2020:5.3/EssenceContainerDataStreamIds"]
        );
        let d = Doc {
            essence_data:
                "<r0:EssenceData><r1:EssenceStreamID>1</r1:EssenceStreamID></r0:EssenceData>".into(),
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
}
