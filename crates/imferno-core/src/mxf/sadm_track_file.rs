//! Track File rules of SMPTE ST 2067-203:2023 (MGA S-ADM audio) and ST
//! 2067-204:2026-05 (ADM audio), evaluated against the RegXML produced by
//! `mxf::metadata` (issue #117, layer 2).
//!
//! A Track File is checked as an MGA S-ADM (or ADM Audio) Track File when a
//! Resource of an `MGASADMSignalSequence` (or `ADMAudioSequence`) references
//! it. Read from the File Descriptor of its top-level File Package:
//!
//! - ST 2067-203 §4.2 (as the MGA Audio Metadata SubDescriptors show the
//!   sections, ST 2127-1:2022 §8.1), §5.1 (ST 2127-10:2022 §8, ST
//!   2127-1:2022 §4.2 with ST 379-2:2010 §7), §5.4, §5.5.1, §5.5.2, §5.6.1,
//!   §5.6.2 and §7.2.2 Table 8;
//! - with the CPL: §6.3.2 Resource EditRate, §6.3.3 audio sampling rate,
//!   §6.3.5.3 soundfield group links, and ST 2067-2 §6.8 (the CPL
//!   EssenceDescriptor carries the File Descriptor);
//! - ST 2067-204 §5.1 (Wave Audio Essence Descriptor, Channel Assignment),
//!   §5.4.1, §6.3.2 and §6.3.3. Its ST 2131 SubDescriptors are not in the
//!   SMPTE registers imferno embeds, so RegXML does not carry them.
//!
//! The RegXML is read into a small tree, bounded in depth and node count;
//! a document beyond those bounds, or malformed, is not read (`None`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use quick_xml::events::Event;

use crate::assetmap::ImfUuid;
use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st2067_203::{self, St2067_203Edition};
use crate::catalogue::st2067_204::{self, St2067_204Edition};
use crate::cpl::{CompositionPlaylist, EditRate};
use crate::diagnostics::rule::{Edition, Rule};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::parse_ul_bytes;
use crate::mxf::identification::{top_level_file_package, TopLevelPackage, Umid};
use crate::validation::sadm::{TrackFileUse, SADM_MODE_A};

/// Elements read into one tree at most (all subtrees of a document together).
const MAX_NODES: usize = 200_000;
/// Element nesting read at most.
const MAX_DEPTH: usize = 128;

/// ST 2127-10:2022 Table 1: Serial Audio Definition Model Metadata Payload.
const SADM_PAYLOAD_UL: &str = "urn:smpte:ul:060e2b34.0401010d.04040212.00000000";
/// ST 2127-1:2022 Table 13: MGA Soundfield.
const MGA_SOUNDFIELD_UL: &str = "urn:smpte:ul:060e2b34.0401010d.03020222.00000000";
/// ST 2127-1:2022 Table 4: MXF-GC Clip-wrapped MGA.
const CLIP_WRAPPED_MGA_UL: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.02250200";
/// ST 2127-1:2022 Table 5: MGAAudioEssenceUncompressedSoundCoding.
const MGA_UNCOMPRESSED_UL: &str = "urn:smpte:ul:060e2b34.0401010d.04020201.02010000";
/// ST 2131:2026-05: AudioLabelingFrameworkADMContent.
const ADM_CONTENT_FRAMEWORK_UL: &str = "urn:smpte:ul:060e2b34.0401010d.04020210.05010000";

const FORBIDDEN_LABELS: [&str; 3] = [
    "AudioChannelLabelSubDescriptor",
    "SoundfieldGroupLabelSubDescriptor",
    "GroupOfSoundfieldGroupsLabelSubDescriptor",
];

// ── A bounded element tree ───────────────────────────────────────────────────

/// One element: local name, its text, its child elements.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub name: String,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub(crate) fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    /// The trimmed text of child `name`.
    pub(crate) fn value(&self, name: &str) -> Option<&str> {
        self.child(name).map(|c| c.text.trim())
    }

    /// The SubDescriptors of a descriptor.
    pub(crate) fn subs(&self) -> &[Node] {
        self.child("SubDescriptors")
            .map(|s| s.children.as_slice())
            .unwrap_or(&[])
    }

    pub(crate) fn subs_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.subs().iter().filter(move |s| s.name == name)
    }

    /// The texts of the items of array or batch child `name`.
    fn items(&self, name: &str) -> Vec<&str> {
        self.child(name)
            .map(|c| c.children.iter().map(|a| a.text.trim()).collect())
            .unwrap_or_default()
    }
}

/// The subtrees rooted at elements with local name `root`, in document
/// order (a `root` inside another is part of the outer one). `None` when
/// the XML is malformed or exceeds [`MAX_DEPTH`] / [`MAX_NODES`].
pub fn subtrees(xml: &str, root: &str) -> Option<Vec<Node>> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut out = Vec::new();
    let mut stack: Vec<Node> = Vec::new();
    let mut depth = 0usize;
    let mut nodes = 0usize;
    let close = |stack: &mut Vec<Node>, out: &mut Vec<Node>| {
        if let Some(n) = stack.pop() {
            match stack.last_mut() {
                Some(parent) => parent.children.push(n),
                None => out.push(n),
            }
        }
    };
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return None;
                }
                let name = e.local_name().as_ref().to_string();
                if !stack.is_empty() || name == root {
                    nodes += 1;
                    if nodes > MAX_NODES {
                        return None;
                    }
                    stack.push(Node {
                        name,
                        ..Default::default()
                    });
                }
            }
            Event::Empty(e) => {
                let name = e.local_name().as_ref().to_string();
                if !stack.is_empty() || name == root {
                    nodes += 1;
                    if nodes > MAX_NODES {
                        return None;
                    }
                    stack.push(Node {
                        name,
                        ..Default::default()
                    });
                    close(&mut stack, &mut out);
                }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1)?;
                if !stack.is_empty() {
                    close(&mut stack, &mut out);
                }
            }
            Event::Text(t) => {
                if let Some(n) = stack.last_mut() {
                    n.text.push_str(&quick_xml::escape::unescape(&t).ok()?);
                }
            }
            Event::GeneralRef(r) => {
                if let Some(n) = stack.last_mut() {
                    let name: &str = &r;
                    let entity = format!("&{name};");
                    let resolved = quick_xml::escape::unescape(&entity).ok()?;
                    n.text.push_str(&resolved);
                }
            }
            Event::CData(t) => {
                if let Some(n) = stack.last_mut() {
                    let value: &str = &t;
                    n.text.push_str(value);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    (depth == 0 && stack.is_empty()).then_some(out)
}

// ── The File Descriptor of a Track File ─────────────────────────────────────

/// What the checks read of one Track File's header metadata.
#[derive(Debug, Clone)]
pub struct TrackFileHeader {
    /// The File Descriptor the top-level File Package references.
    pub top: Node,
    /// The essence descriptor: `top`, or the one File Descriptor of a
    /// Multiple Descriptor.
    pub descriptor: Node,
    /// EditRate of the Essence Track the descriptor's LinkedTrackID names
    /// (the only Timeline Track without one).
    pub edit_rate: Option<String>,
    /// The Data Definition of that track's Sequence (or of its single
    /// segment when that is not a Sequence).
    pub data_definition: Option<String>,
    /// What the index table segments of the file say; `None` when they
    /// were not read.
    pub index: Option<crate::mxf::partitions::IndexSummary>,
}

/// The essence descriptor of `top`: `top` itself, or the single File
/// Descriptor of a Multiple Descriptor.
fn essence_descriptor(top: &Node) -> Node {
    if top.name == "MultipleDescriptor" {
        if let Some([one]) = top.child("FileDescriptors").map(|f| f.children.as_slice()) {
            return one.clone();
        }
    }
    top.clone()
}

/// Read the File Descriptor of the top-level File Package from `regxml`:
/// the File Package the Material Package's Source Clips reference, or,
/// when no reference names one, the only Source Package with an
/// EssenceDescription. `None` when it cannot be told.
pub fn read_header(regxml: &str) -> Option<TrackFileHeader> {
    let packages = subtrees(regxml, "SourcePackage")?;
    let sp = match top_level_file_package(regxml) {
        TopLevelPackage::One(umid) => packages
            .iter()
            .find(|p| p.value("PackageID").and_then(Umid::parse) == Some(umid))?,
        TopLevelPackage::NotFound => {
            let mut described = packages
                .iter()
                .filter(|p| p.child("EssenceDescription").is_some());
            match (described.next(), described.next()) {
                (Some(one), None) => one,
                _ => return None,
            }
        }
        TopLevelPackage::Several(_) => return None,
    };
    let top = sp.child("EssenceDescription")?.children.first()?.clone();
    let descriptor = essence_descriptor(&top);
    let tracks: Vec<&Node> = sp
        .child("PackageTracks")
        .map(|t| {
            t.children
                .iter()
                .filter(|c| c.name == "TimelineTrack")
                .collect()
        })
        .unwrap_or_default();
    let track = match descriptor.value("LinkedTrackID") {
        Some(id) => tracks.iter().find(|t| t.value("TrackID") == Some(id)),
        None if tracks.len() == 1 => tracks.first(),
        None => None,
    };
    let data_definition = track
        .and_then(|t| t.child("TrackSegment"))
        .and_then(|s| s.children.first())
        .and_then(|seq| seq.value("ComponentDataDefinition"))
        .map(str::to_string);
    Some(TrackFileHeader {
        edit_rate: track.and_then(|t| t.value("EditRate")).map(str::to_string),
        data_definition,
        index: None,
        top,
        descriptor,
    })
}

/// The descriptor of each EssenceDescriptor of a CPL, by normalised Id.
pub(crate) fn cpl_descriptors(cpl_xml: &str) -> Option<HashMap<String, Node>> {
    let mut out = HashMap::new();
    for ed in subtrees(cpl_xml, "EssenceDescriptor")? {
        let Some(id) = ed.value("Id") else { continue };
        if let Some(d) = ed.children.iter().find(|c| c.name != "Id") {
            out.insert(norm_uuid(id), d.clone());
        }
    }
    Some(out)
}

// ── Small helpers ────────────────────────────────────────────────────────────

/// UL equality ignoring byte 8, the version byte (ST 377-1 §6.3).
fn same_ul(a: &str, b: &str) -> bool {
    match (parse_ul_bytes(a), parse_ul_bytes(b)) {
        (Some(mut a), Some(mut b)) => {
            a[7] = 0;
            b[7] = 0;
            a == b
        }
        _ => false,
    }
}

fn norm_uuid(s: &str) -> String {
    let s = s.trim().to_ascii_lowercase();
    s.strip_prefix("urn:uuid:").unwrap_or(&s).to_string()
}

/// A RegXML rational `n/d` (or an integer), as (n, d) with d > 0.
pub(crate) fn rational(s: &str) -> Option<(u64, u64)> {
    let s = s.trim();
    let (n, d) = s.split_once('/').unwrap_or((s, "1"));
    let (n, d) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    (d > 0).then_some((n, d))
}

pub(crate) fn same_rate(a: (u64, u64), b: (u64, u64)) -> bool {
    u128::from(a.0) * u128::from(b.1) == u128::from(b.0) * u128::from(a.1)
}

fn edit_rate_pair(e: EditRate) -> (u64, u64) {
    (u64::from(e.numerator), u64::from(e.denominator))
}

/// "MCATagName" or "MCATagName and MCATitle" or "A, B and C".
fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_string(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// "1 of 4 soundfield group labels" / "all 4 soundfield group labels".
fn of_labels(n: usize, total: usize) -> String {
    match (n, total) {
        (1, 1) => "The soundfield group label".to_string(),
        (n, t) if n == t => format!("All {t} soundfield group labels"),
        (n, t) => format!("{n} of {t} soundfield group labels"),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn issue<E: Edition>(
    rule: &'static Rule<E>,
    ed: E,
    path: &Path,
    message: String,
    suggestion: &str,
    detail: String,
) -> ValidationIssue {
    ValidationIssue::from_rule(rule, ed, message)
        .with_suggestion(suggestion)
        .with_detail(detail)
        .with_location(Location::new().with_file(path.to_path_buf()))
}

// ── ST 2067-203: the MGA S-ADM Track File on its own ────────────────────────

/// The MGA S-ADM Track File rules that need no CPL (§4.2, §5).
pub fn check_sadm_track_file(h: &TrackFileHeader, path: &Path) -> Vec<ValidationIssue> {
    let ed = St2067_203Edition::V2023;
    let mut out = Vec::new();
    let d = &h.descriptor;
    let name = file_name(path);
    let push = |out: &mut Vec<ValidationIssue>,
                rule: &'static Rule<St2067_203Edition>,
                message: String,
                suggestion: &str,
                detail: String| {
        out.push(issue(rule, ed, path, message, suggestion, detail));
    };

    if !sadm_checks_ran(h) {
        push(
            &mut out,
            &st2067_203::TrackFileNotMGA,
            "An S-ADM audio track references a track file that is not MGA audio.".into(),
            "Reference MGA S-ADM track files (ST 2127-10) from the S-ADM audio track.",
            format!(
                "MXF {name}: the top-level File Package references a {}, not an \
                 MGASoundEssenceDescriptor (ST 2067-203:2023 §5.1, ST 2127-1:2022 §8.1).",
                d.name
            ),
        );
        return out;
    }

    // §5.5.1 Table 1.
    let rate = d.value("AudioSampleRate");
    let rate_ok = rate
        .and_then(rational)
        .is_some_and(|r| same_rate(r, (48000, 1)) || same_rate(r, (96000, 1)));
    if !rate_ok {
        push(
            &mut out,
            &st2067_203::TrackFileAudioSampleRate,
            format!(
                "This S-ADM track file has a sample rate of {}; 48 kHz or 96 kHz is required.",
                rate.unwrap_or("none")
            ),
            "Use 48000 Hz or 96000 Hz audio.",
            format!(
                "MXF {name}: MGASoundEssenceDescriptor AudioSampleRate = {}; ST 2067-203:2023 \
                 §5.5.1 Table 1: \"shall be set either to 48000 or 96000\".",
                rate.unwrap_or("(absent)")
            ),
        );
    }
    let bits = d.value("QuantizationBits");
    if bits != Some("24") {
        push(
            &mut out,
            &st2067_203::TrackFileQuantizationBits,
            match bits {
                Some(b) => format!("This S-ADM track file is {b}-bit; 24-bit audio is required."),
                None => {
                    "This S-ADM track file gives no bit depth; 24-bit audio is required.".into()
                }
            },
            "Use 24-bit audio samples.",
            format!(
                "MXF {name}: MGASoundEssenceDescriptor QuantizationBits = {}; ST 2067-203:2023 \
                 §5.5.1 Table 1: \"Shall be set to 24\".",
                bits.unwrap_or("(absent)")
            ),
        );
    }
    let coding = d.value("SoundCompression");
    if !coding.is_some_and(|c| same_ul(c, MGA_UNCOMPRESSED_UL)) {
        push(
            &mut out,
            &st2067_203::TrackFileSoundCompression,
            "This S-ADM track file does not declare uncompressed MGA audio coding.".into(),
            "Set SoundCompression to MGAAudioEssenceUncompressedSoundCoding.",
            format!(
                "MXF {name}: MGASoundEssenceDescriptor SoundCompression = {}; ST 2067-203:2023 \
                 §5.5.1 Table 1 refers to ST 2127-1:2022 §6.2, and ST 2127-10:2022 §6 \
                 constrains it to MGAAudioEssenceUncompressedSoundCoding {MGA_UNCOMPRESSED_UL}.",
                coding.unwrap_or("(absent)")
            ),
        );
    }
    let missing_ref: Vec<&str> = ["ReferenceAudioAlignmentLevel", "ReferenceImageEditRate"]
        .into_iter()
        .filter(|i| d.child(i).is_none())
        .collect();
    if !missing_ref.is_empty() {
        push(
            &mut out,
            &st2067_203::TrackFileReferenceItemMissing,
            format!(
                "This S-ADM track file has no {}, which it should have.",
                and_list(&missing_ref)
            ),
            "Add the reference items of ST 2067-2 Annex E to the MGA Sound Essence Descriptor.",
            format!(
                "MXF {name}: the MGASoundEssenceDescriptor has no {}; ST 2067-203:2023 §5.5.1 \
                 Table 1: the Reference Audio Alignment Level (ST 2067-2:2020 E.3) and Reference \
                 Image Edit Rate (E.2) items \"should be present\".",
                and_list(&missing_ref)
            ),
        );
    }
    // §5.5.1 Table 1: Electro-Spatial Formulation, if present, is 15.
    if let Some(esf) = d.value("ElectrospatialFormulation") {
        if esf != "15" && esf != "ElectroSpatialFormulation_MultiChannelMode" {
            push(
                &mut out,
                &st2067_203::TrackFileElectrospatialFormulation,
                format!("This S-ADM track file's electro-spatial formulation is {esf}, not multi-channel mode (15)."),
                "Set ElectrospatialFormulation to 15 (multi-channel mode default), or leave it out.",
                format!(
                    "MXF {name}: MGASoundEssenceDescriptor ElectrospatialFormulation = {esf}; \
                     ST 2067-203:2023 §5.5.1 Table 1: if present, it shall be 15 (multi-channel \
                     mode default)."
                ),
            );
        }
    }
    // §5.2: the index table is present and every Edit Unit is a random
    // access point.
    if let Some(index) = &h.index {
        let problem = if index.segments == 0 {
            Some("has no index table".to_string())
        } else if index.without_entries > 0 {
            Some(format!(
                "has {} index table segment(s) without an Index Entry Array",
                index.without_entries
            ))
        } else if index.not_random_access > 0 {
            Some(format!(
                "has {} of {} Index Entries without the Random Access flag",
                index.not_random_access, index.entries
            ))
        } else {
            None
        };
        if let Some(problem) = problem {
            push(
                &mut out,
                &st2067_203::IndexTableRandomAccess,
                format!("This S-ADM track file {problem}."),
                "Index every Edit Unit and set the Random Access flag (bit 7 of Flags) of each Index Entry.",
                format!(
                    "MXF {name}: the Track File {problem}; ST 2067-203:2023 §5.2: the Index Table \
                     shall be present and the Random Access flag of the Index Entry Array shall be \
                     1 for all Edit Units."
                ),
            );
        }
    }

    // §5.4: clip-wrapped.
    let container = d.value("ContainerFormat");
    if !container.is_some_and(|c| same_ul(c, CLIP_WRAPPED_MGA_UL)) {
        push(
            &mut out,
            &st2067_203::TrackFileNotClipWrapped,
            "This S-ADM track file is not clip-wrapped MGA audio.".into(),
            "Clip-wrap the MGA S-ADM signal.",
            format!(
                "MXF {name}: MGASoundEssenceDescriptor ContainerFormat = {}, not MXF-GC \
                 Clip-wrapped MGA {CLIP_WRAPPED_MGA_UL}; ST 2067-203:2023 §5.4: \"The MGA S-ADM \
                 Signal shall be clip-wrapped\".",
                container.unwrap_or("(absent)")
            ),
        );
    }

    // §5.1 → ST 2127-1:2022 §4.2 → ST 379-2:2010 §7.
    if h.top
        .subs_named("ContainerConstraintsSubDescriptor")
        .next()
        .is_none()
    {
        push(
            &mut out,
            &st2067_203::ContainerConstraintsSubDescriptorMissing,
            "This S-ADM track file has no container constraints sub-descriptor.".into(),
            "Add a ContainerConstraintsSubDescriptor to the MGA Sound Essence Descriptor.",
            format!(
                "MXF {name}: the SubDescriptors of the top-most File Descriptor ({}) hold no \
                 ContainerConstraintsSubDescriptor; ST 2067-203:2023 §5.1 (ST 2127-10), ST \
                 2127-1:2022 §4.2 (Constrained MXF Generic Container) and ST 379-2:2010 §7: \
                 encoders \"shall add a ContainerConstraintSubDescriptor\".",
                h.top.name
            ),
        );
    }

    // §4.2: the Audio Metadata sections, as the MGA Audio Metadata
    // SubDescriptors show them.
    let sections: Vec<&Node> = d.subs_named("MGAAudioMetadataSubDescriptor").collect();
    let sadm_uls = |s: &Node| {
        s.items("MGAAudioMetadataPayloadULArray")
            .iter()
            .filter(|u| same_ul(u, SADM_PAYLOAD_UL))
            .count()
    };
    let sadm_sections: Vec<&Node> = sections
        .iter()
        .copied()
        .filter(|s| sadm_uls(s) > 0)
        .collect();
    match sadm_sections.as_slice() {
        [s] => {
            let identifier = s.value("MGAAudioMetadataIdentifier");
            if identifier != Some("2") {
                push(
                    &mut out,
                    &st2067_203::SADMSectionIdentifier,
                    "The S-ADM metadata section of this track file is not an audio metadata payload section.".into(),
                    "Carry the S-ADM metadata with identifier 0x02 (Audio Metadata Payload).",
                    format!(
                        "MXF {name}: the MGAAudioMetadataSubDescriptor listing the S-ADM payload UL \
                         has MGAAudioMetadataIdentifier {}; ST 2067-203:2023 §4.2: it \"shall use \
                         Identifier Value 0x02 (Audio Metadata Payload)\".",
                        identifier.unwrap_or("(absent)")
                    ),
                );
            }
            let index = s.value("MGAAudioMetadataIndex");
            if index != Some("1") {
                push(
                    &mut out,
                    &st2067_203::SADMSectionNotFirst,
                    "The S-ADM metadata section of this track file is not the first metadata section.".into(),
                    "Put the S-ADM metadata section right after the audio essence section (index 1).",
                    format!(
                        "MXF {name}: the MGAAudioMetadataSubDescriptor listing the S-ADM payload UL \
                         has MGAAudioMetadataIndex {}; ST 2067-203:2023 §4.2: the section \"shall \
                         follow the MGA Audio Essence section\", so its index value is 1.",
                        index.unwrap_or("(absent)")
                    ),
                );
            }
        }
        other => push(
            &mut out,
            &st2067_203::SADMSectionCount,
            format!(
                "This S-ADM track file has {} S-ADM metadata sections instead of one.",
                other.len()
            ),
            "Carry the S-ADM metadata in exactly one MGA audio metadata section.",
            format!(
                "MXF {name}: {} of {} MGAAudioMetadataSubDescriptors list the S-ADM payload UL \
                 {SADM_PAYLOAD_UL}; ST 2067-203:2023 §4.2: the MGA S-ADM Signal \"shall contain \
                 exactly one MGA Audio Metadata section carrying S-ADM metadata\".",
                other.len(),
                sections.len()
            ),
        ),
    }
    let packs = sections
        .iter()
        .filter(|s| s.value("MGAAudioMetadataIdentifier") == Some("1"))
        .count();
    if packs > 0 {
        push(
            &mut out,
            &st2067_203::AudioMetadataPackUsed,
            format!("This S-ADM track file has {packs} audio metadata pack sections, which are not allowed."),
            "Carry audio metadata as payloads (identifier 0x02), not packs (0x01).",
            format!(
                "MXF {name}: {packs} MGAAudioMetadataSubDescriptor(s) have \
                 MGAAudioMetadataIdentifier 1; ST 2067-203:2023 §4.2: sections \"shall not use \
                 Identifier Value 0x01 (Audio Metadata Pack)\".",
            ),
        );
    }

    // §5.1 → ST 2127-10:2022 §8 and Table 3.
    let ul_count: usize = sections.iter().map(|s| sadm_uls(s)).sum();
    let sadm_subs: Vec<&Node> = d.subs_named("SADMAudioMetadataSubDescriptor").collect();
    let sadm_links: HashSet<String> = sadm_sections
        .iter()
        .filter_map(|s| s.value("MGALinkID"))
        .map(norm_uuid)
        .collect();
    let unlinked = sadm_subs
        .iter()
        .filter(|s| {
            !s.value("SADMMetadataSectionLinkID")
                .is_some_and(|l| sadm_links.contains(&norm_uuid(l)))
        })
        .count();
    if sadm_subs.len() != ul_count || unlinked > 0 {
        let message = if sadm_subs.len() != ul_count {
            format!(
                "This S-ADM track file has {} S-ADM sub-descriptors for {ul_count} S-ADM metadata payloads.",
                sadm_subs.len()
            )
        } else {
            format!("{unlinked} S-ADM sub-descriptors of this track file point at no S-ADM metadata section.")
        };
        push(
            &mut out,
            &st2067_203::SADMSubDescriptorMismatch,
            message,
            "Give each S-ADM metadata payload one S-ADM Audio Metadata SubDescriptor linked to its section.",
            format!(
                "MXF {name}: {} SADMAudioMetadataSubDescriptor(s), {ul_count} S-ADM payload UL(s) \
                 in the MGAAudioMetadataPayloadULArrays, {unlinked} SADMMetadataSectionLinkID(s) \
                 naming no section that carries the S-ADM payload UL; ST 2127-10:2022 §8: \
                 \"Exactly one S-ADM Audio Metadata SubDescriptor shall be present for each UL in \
                 MGAAudioMetadataPayloadULArray that is equal to the \
                 SerialAudioDefinitionModelMetadataPayload UL\" (ST 2067-203:2023 §5.1).",
                sadm_subs.len()
            ),
        );
    }
    let no_batch = sadm_subs
        .iter()
        .filter(|s| s.child("SADMProfileLevelULBatch").is_none())
        .count();
    if no_batch > 0 {
        push(
            &mut out,
            &st2067_203::SADMProfileLevelULBatchMissing,
            "This S-ADM track file does not say which S-ADM profile and level it uses.".into(),
            "Add SADMProfileLevelULBatch to the S-ADM Audio Metadata SubDescriptor.",
            format!(
                "MXF {name}: {no_batch} SADMAudioMetadataSubDescriptor(s) without \
                 SADMProfileLevelULBatch; ST 2067-203:2023 §5.5.2 Table 2: it \"Should be \
                 present\"."
            ),
        );
    }

    // §5.6.1: forbidden label kinds.
    for forbidden in FORBIDDEN_LABELS {
        let n = d.subs_named(forbidden).count()
            + if h.top.name == d.name {
                0
            } else {
                h.top.subs_named(forbidden).count()
            };
        if n > 0 {
            push(
                &mut out,
                &st2067_203::ForbiddenMCASubDescriptor,
                format!("This S-ADM track file has {n} {forbidden} labels, which are not allowed."),
                "Label S-ADM audio only with MGA Soundfield Group Label SubDescriptors.",
                format!(
                    "MXF {name}: {n} {forbidden} instance(s); ST 2067-203:2023 §5.6.1: an MGA \
                     S-ADM Track File \"shall not contain instances of \
                     AudioChannelLabelSubDescriptor, SoundfieldGroupLabelSubDescriptor, or \
                     GroupOfSoundfieldGroupsLabelSubDescriptor\"."
                ),
            );
        }
    }

    // §5.6.1 / §5.6.2: MGA Soundfield Group Label SubDescriptors.
    let labels: Vec<&Node> = d
        .subs_named("MGASoundfieldGroupLabelSubDescriptor")
        .collect();
    let total = labels.len();
    let index_of_link: HashMap<String, &str> = sections
        .iter()
        .filter_map(|s| {
            Some((
                norm_uuid(s.value("MGALinkID")?),
                s.value("MGAAudioMetadataIndex")?,
            ))
        })
        .collect();
    let supplemental = labels
        .iter()
        .filter(|l| {
            l.value("MGAMetadataSectionLinkID")
                .and_then(|id| index_of_link.get(&norm_uuid(id)))
                .and_then(|i| i.parse::<u32>().ok())
                .is_some_and(|i| i >= 2)
        })
        .count();
    if supplemental > 0 {
        push(
            &mut out,
            &st2067_203::SoundfieldGroupLabelForSupplementalSection,
            format!(
                "{} of this S-ADM track file describe a supplemental metadata section.",
                of_labels(supplemental, total)
            ),
            "Label only the soundfield groups of the S-ADM metadata section (index 1).",
            format!(
                "MXF {name}: {supplemental} MGASoundfieldGroupLabelSubDescriptor(s) have an \
                 MGAMetadataSectionLinkID naming an MGAAudioMetadataSubDescriptor with \
                 MGAAudioMetadataIndex 2 or higher; ST 2067-203:2023 §5.6.1 forbids labels for \
                 soundfield groups of such sections."
            ),
        );
    }
    let mut bad_values: Vec<String> = Vec::new();
    let mut no_dictionary: Vec<&str> = Vec::new();
    let mut no_name = 0;
    let mut channel_id = 0;
    let mut should_missing: Vec<&str> = Vec::new();
    let mut should_count = 0;
    for l in &labels {
        let symbol = l.value("MCATagSymbol");
        let tag_name = l.value("MCATagName");
        let ok = match l.value("MCALabelDictionaryID") {
            // Without it, which values apply cannot be told.
            None => {
                no_dictionary.push(l.value("MCALinkID").unwrap_or("(absent)"));
                true
            }
            Some(u) if same_ul(u, MGA_SOUNDFIELD_UL) => {
                symbol == Some("MGASf") && tag_name.is_none_or(|n| n == "MGA Soundfield")
            }
            Some(_) => symbol.is_some_and(|s| s.starts_with("sg")),
        };
        if !ok {
            bad_values.push(format!(
                "MCALinkID {} (MCALabelDictionaryID {}, MCATagSymbol '{}', MCATagName '{}')",
                l.value("MCALinkID").unwrap_or("(absent)"),
                l.value("MCALabelDictionaryID").unwrap_or("(absent)"),
                symbol.unwrap_or("(absent)"),
                tag_name.unwrap_or("(absent)")
            ));
        }
        if tag_name.is_none() {
            no_name += 1;
        }
        if l.child("MCAChannelID").is_some() {
            channel_id += 1;
        }
        let missing: Vec<&str> = ["MCAContent", "MCAUseClass", "MCATitle", "MCATitleVersion"]
            .into_iter()
            .filter(|i| l.child(i).is_none())
            .collect();
        if !missing.is_empty() {
            should_count += 1;
            for m in missing {
                if !should_missing.contains(&m) {
                    should_missing.push(m);
                }
            }
        }
    }
    if !bad_values.is_empty() {
        push(
            &mut out,
            &st2067_203::SoundfieldGroupLabelValue,
            format!(
                "{} of this S-ADM track file are not labelled as MGA soundfields.",
                of_labels(bad_values.len(), total)
            ),
            "Use MCATagSymbol 'MGASf' and MCATagName 'MGA Soundfield' with the MGA Soundfield UL.",
            format!(
                "MXF {name}: {}; ST 2067-203:2023 §5.6.2 Table 3: MCALabelDictionaryID the MGA \
                 Soundfield UL {MGA_SOUNDFIELD_UL}, MCATagSymbol 'MGASf', MCATagName 'MGA \
                 Soundfield' (ST 2127-1:2022 Table 12), or for a channel-based configuration ST \
                 377-42 values, a symbol \"prepended with the string 'sg'\".",
                bad_values.join("; ")
            ),
        );
    }
    if !no_dictionary.is_empty() {
        push(
            &mut out,
            &st2067_203::SoundfieldGroupLabelValue,
            format!(
                "{} of this S-ADM track file have no label dictionary ID.",
                of_labels(no_dictionary.len(), total)
            ),
            "Set MCALabelDictionaryID to the MGA Soundfield UL.",
            format!(
                "MXF {name}: MGASoundfieldGroupLabelSubDescriptor(s) with MCALinkID {} have no \
                 MCALabelDictionaryID, so their MCATagSymbol and MCATagName were not checked; ST \
                 2067-203:2023 §5.6.2 Table 3: MCALabelDictionaryID the MGA Soundfield UL \
                 {MGA_SOUNDFIELD_UL} (or, for a channel-based configuration, an ST 377-42 \
                 value).",
                no_dictionary.join(", ")
            ),
        );
    }
    if no_name > 0 {
        push(
            &mut out,
            &st2067_203::MCATagNameMissing,
            format!(
                "{} of this S-ADM track file have no tag name.",
                of_labels(no_name, total)
            ),
            "Give each MGA Soundfield Group Label SubDescriptor an MCATagName.",
            format!(
                "MXF {name}: {no_name} MGASoundfieldGroupLabelSubDescriptor(s) without MCATagName; \
                 ST 2067-203:2023 §5.6.2 Table 3: MCATagName \"Shall be present\"."
            ),
        );
    }
    if channel_id > 0 {
        push(
            &mut out,
            &st2067_203::MCAChannelIDPresent,
            format!(
                "{} of this S-ADM track file have a channel ID, which is not allowed.",
                of_labels(channel_id, total)
            ),
            "Remove MCAChannelID from the MGA Soundfield Group Label SubDescriptors.",
            format!(
                "MXF {name}: {channel_id} MGASoundfieldGroupLabelSubDescriptor(s) carry \
                 MCAChannelID; ST 2067-203:2023 §5.6.2 Table 3: MCAChannelID \"Shall not be \
                 present\"."
            ),
        );
    }
    if should_count > 0 {
        push(
            &mut out,
            &st2067_203::SoundfieldGroupLabelItemMissing,
            format!(
                "{} of this S-ADM track file have no {}, which they should have.",
                of_labels(should_count, total),
                and_list(&should_missing)
            ),
            "Add MCAContent, MCAUseClass, MCATitle and MCATitleVersion to each label.",
            format!(
                "MXF {name}: {should_count} MGASoundfieldGroupLabelSubDescriptor(s) lack one of \
                 {}; ST 2067-203:2023 §5.6.2 Table 3: MCAContent, MCAUseClass, MCATitle and \
                 MCATitleVersion \"Should be present\".",
                and_list(&should_missing)
            ),
        );
    }
    out
}

/// §7.2.2 Table 8: the label items of a Track File in Operational Mode A.
fn check_sadm_mode_a(h: &TrackFileHeader, path: &Path) -> Option<ValidationIssue> {
    let labels: Vec<&Node> = h
        .descriptor
        .subs_named("MGASoundfieldGroupLabelSubDescriptor")
        .collect();
    let no_programme = labels
        .iter()
        .filter(|l| l.child("ADMAudioProgrammeID").is_none())
        .count();
    let extra = labels
        .iter()
        .filter(|l| l.child("ADMAudioContentID").is_some() || l.child("ADMAudioObjectID").is_some())
        .count();
    if no_programme + extra == 0 {
        return None;
    }
    let total = labels.len();
    let message = if no_programme > 0 {
        format!(
            "{} of this S-ADM track file have no audio programme ID, which Operational Mode A requires.",
            of_labels(no_programme, total)
        )
    } else {
        format!(
            "{} of this S-ADM track file have a content or object ID, which Operational Mode A forbids.",
            of_labels(extra, total)
        )
    };
    Some(issue(
        &st2067_203::OperationalModeALabelItems,
        St2067_203Edition::V2023,
        path,
        message,
        "Give each label an ADMAudioProgrammeID and no ADMAudioContentID or ADMAudioObjectID.",
        format!(
            "MXF {}: {no_programme} MGASoundfieldGroupLabelSubDescriptor(s) without \
             ADMAudioProgrammeID, {extra} with ADMAudioContentID or ADMAudioObjectID; the Track \
             File is used by an MGA S-ADM Virtual Track in Operational Mode A; ST 2067-203:2023 \
             §7.2.2 Table 8: ADMAudioProgrammeID \"Shall be present\", ADMAudioContentID and \
             ADMAudioObjectID \"Shall not be present\".",
            file_name(path)
        ),
    ))
}

// ── ST 2067-204: the ADM Audio Track File on its own ─────────────────────────

/// The ADM Audio Track File rules that need no CPL (§5.1, §5.4.1).
pub fn check_adm_track_file(h: &TrackFileHeader, path: &Path) -> Vec<ValidationIssue> {
    let ed = St2067_204Edition::V2026_05;
    let d = &h.descriptor;
    let name = file_name(path);
    if !adm_checks_ran(h) {
        return vec![issue(
            &st2067_204::TrackFileNotWAVEPCM,
            ed,
            path,
            "An ADM audio track references a track file that is not WAVE PCM audio.".into(),
            "Reference ADM Audio Track Files (WAVE PCM with ST 2131 ADM metadata) from the ADM audio track.",
            format!(
                "MXF {name}: the top-level File Package references a {}, not a \
                 WAVEPCMDescriptor; ST 2067-204:2026-05 §5.1 requires compliance with ST \
                 2067-2:2020 §5.3.4 (Wave Audio Essence Descriptor).",
                d.name
            ),
        )];
    }
    let mut out = Vec::new();
    let assignment = d.value("ChannelAssignment");
    if !assignment.is_some_and(|a| same_ul(a, ADM_CONTENT_FRAMEWORK_UL)) {
        out.push(issue(
            &st2067_204::TrackFileChannelAssignment,
            ed,
            path,
            "This ADM audio track file does not declare the ADM labeling framework.".into(),
            "Set ChannelAssignment to the ST 2131 AudioLabelingFrameworkADMContent label.",
            format!(
                "MXF {name}: WAVEPCMDescriptor ChannelAssignment = {}; ST 2067-204:2026-05 \
                 §5.1: \"the Channel Assignment element shall be equal to the \
                 AudioLabelingFrameworkADMContent label defined in SMPTE ST 2131\" \
                 ({ADM_CONTENT_FRAMEWORK_UL}).",
                assignment.unwrap_or("(absent)")
            ),
        ));
    }
    for forbidden in FORBIDDEN_LABELS {
        let n = d.subs_named(forbidden).count();
        if n > 0 {
            out.push(issue(
                &st2067_204::ForbiddenMCASubDescriptor,
                ed,
                path,
                format!(
                    "This ADM audio track file has {n} {forbidden} labels, which are not allowed."
                ),
                "Label ADM audio only with ADMSoundfieldGroupLabelSubDescriptors (ST 2131).",
                format!(
                    "MXF {name}: {n} {forbidden} instance(s); ST 2067-204:2026-05 §5.4.1: an ADM \
                     Audio Track File \"shall not contain instances of \
                     AudioChannelLabelSubDescriptor, SoundfieldGroupLabelSubDescriptor, or \
                     GroupOfSoundfieldGroupsLabelSubDescriptor\"."
                ),
            ));
        }
    }
    out
}

// ── With the CPL ─────────────────────────────────────────────────────────────

/// The rules of one plug-in that compare a CPL with its Track Files.
struct CplRules<E: Edition + 'static> {
    ed: E,
    label: &'static str,
    virtual_track: &'static str,
    edit_rate: &'static Rule<E>,
    sample_rate: &'static Rule<E>,
}

const SADM_RULES: CplRules<St2067_203Edition> = CplRules {
    ed: St2067_203Edition::V2023,
    label: "S-ADM",
    virtual_track: "MGA S-ADM Virtual Track",
    edit_rate: &st2067_203::ResourceEditRateNotTrackFile,
    sample_rate: &st2067_203::AudioSampleRateNotHomogeneous,
};

const ADM_RULES: CplRules<St2067_204Edition> = CplRules {
    ed: St2067_204Edition::V2026_05,
    label: "ADM",
    virtual_track: "ADM Audio Virtual Track",
    edit_rate: &st2067_204::ResourceEditRateNotTrackFile,
    sample_rate: &st2067_204::AudioSampleRateNotHomogeneous,
};

/// §6.3.2 Resource EditRate and §6.3.3 audio sampling rate, shared by both
/// plug-ins.
fn check_rates<E: Edition>(
    cpl: &CompositionPlaylist,
    uses: &[TrackFileUse],
    files: &HashMap<ImfUuid, (PathBuf, TrackFileHeader)>,
    r: &CplRules<E>,
    out: &mut Vec<ValidationIssue>,
) {
    let loc = |u: &TrackFileUse| {
        Location::new()
            .with_cpl(cpl.id)
            .with_segment(u.segment)
            .with_sequence(u.sequence_id.clone())
            .with_resource(u.resource_index)
    };
    // (track id) → (first rate, its track file).
    let mut first_rate: HashMap<&str, ((u64, u64), String)> = HashMap::new();
    for u in uses {
        let Some((path, h)) = files.get(&u.track_file_id) else {
            continue;
        };
        if let (Some(er), Some(file_rate)) = (u.edit_rate, h.edit_rate.as_deref()) {
            if rational(file_rate).is_some_and(|f| !same_rate(f, edit_rate_pair(er))) {
                out.push(
                    ValidationIssue::from_rule(
                        r.edit_rate,
                        r.ed,
                        format!(
                            "An {} audio resource has edit rate {}/{}, but its track file runs at {file_rate}.",
                            r.label, er.numerator, er.denominator
                        ),
                    )
                    .with_suggestion("Set the Resource EditRate to the Edit Rate of the track file's essence track.")
                    .with_detail(format!(
                        "Resource {} (TrackFileId {}) has EditRate {}/{}; the Essence Track of MXF {} \
                         has EditRate {file_rate}; §6.3.2: the EditRate of each Resource \"shall be \
                         set to a value equal to the Edit Rate of the Essence Track in the \
                         referenced MXF file\".",
                        u.resource_id,
                        u.track_file_id,
                        er.numerator,
                        er.denominator,
                        file_name(path)
                    ))
                    .with_location(loc(u)),
                );
            }
        }
        let Some(rate) = h.descriptor.value("AudioSampleRate") else {
            continue;
        };
        let Some(pair) = rational(rate) else { continue };
        match first_rate.get(u.track_id.as_str()) {
            None => {
                first_rate.insert(&u.track_id, (pair, rate.to_string()));
            }
            Some((first, first_text)) if !same_rate(*first, pair) => {
                out.push(
                    ValidationIssue::from_rule(
                        r.sample_rate,
                        r.ed,
                        format!(
                            "The audio sample rate changes from {first_text} to {rate} within an {} audio track.",
                            r.label
                        ),
                    )
                    .with_suggestion("Use one audio sample rate for every track file of the track.")
                    .with_detail(format!(
                        "{} urn:uuid:{}: the Track File {} of Resource {} has AudioSampleRate \
                         {rate}, earlier Track Files {first_text}; §6.3.3: the audio sampling rate \
                         \"shall remain constant\".",
                        r.virtual_track,
                        u.track_id,
                        file_name(path),
                        u.resource_id
                    ))
                    .with_location(loc(u)),
                );
            }
            Some(_) => {}
        }
    }
}

/// Whether the Clause 5 checks of [`check_sadm_track_file`] ran on `h`
/// (its descriptor is an MGA Sound Essence Descriptor).
pub(crate) fn sadm_checks_ran(h: &TrackFileHeader) -> bool {
    h.descriptor.name == "MGASoundEssenceDescriptor"
}

/// Whether the checks of [`check_adm_track_file`] ran on `h` (its
/// descriptor is a Wave Audio Essence Descriptor).
pub(crate) fn adm_checks_ran(h: &TrackFileHeader) -> bool {
    h.descriptor.name == "WAVEPCMDescriptor"
}

/// The outcome of comparing a CPL EssenceDescriptor with a File Descriptor.
#[derive(Debug, Default)]
struct Comparison {
    /// Differences found.
    diffs: Vec<String>,
    /// What could not be compared, and why.
    not_compared: Vec<String>,
}

const NOT_IN_REGISTERS: &str = "not named in the SMPTE registers imferno embeds";

/// Whether the SMPTE registers imferno embeds define `symbol`. RegXML
/// carries names only: a name they define stands for the one UL they give
/// it; a name they do not define may be another register version's name
/// for an item, so what it might stand for is not compared.
pub(crate) fn in_register(symbol: &str) -> bool {
    crate::mxf::metadata::dictionaries()
        .is_some_and(|d| d.get_definition_by_symbol(symbol).is_some())
}

/// The names of the children of `d` the registers do not define.
fn unknown_names(d: &Node) -> Vec<&str> {
    d.children
        .iter()
        .map(|c| c.name.as_str())
        .filter(|n| !in_register(n))
        .collect()
}

/// Compare `items` of `cpl` and `file`. An item absent from `cpl` while
/// `cpl` has children the registers do not name is not compared.
fn compare_items(cpl: &Node, file: &Node, items: &[&str], what: &str, c: &mut Comparison) {
    let unknown = unknown_names(cpl);
    for item in items {
        let (a, b) = (cpl.value(item), file.value(item));
        if a == b {
            continue;
        }
        if a.is_none() && !unknown.is_empty() {
            c.not_compared.push(format!(
                "{what}{item} (the CPL has {}, {NOT_IN_REGISTERS})",
                unknown.join(", ")
            ));
        } else {
            c.diffs.push(format!(
                "{what}{item} {} in the CPL, {} in the Track File",
                a.unwrap_or("(absent)"),
                b.unwrap_or("(absent)")
            ));
        }
    }
}

/// ST 2067-2 §6.8: the CPL EssenceDescriptor against the File Descriptor
/// the top-level File Package references (a Multiple Descriptor together
/// with its File Descriptors), items matched by register name.
fn descriptor_differences(cpl_d: &Node, file_d: &Node) -> Comparison {
    let mut c = Comparison::default();
    compare_descriptor(cpl_d, file_d, "", &mut c);
    c
}

fn compare_descriptor(cpl_d: &Node, file_d: &Node, what: &str, c: &mut Comparison) {
    if cpl_d.name != file_d.name {
        if in_register(&cpl_d.name) {
            c.diffs.push(format!(
                "{what}descriptor {} in the CPL, {} in the Track File",
                cpl_d.name, file_d.name
            ));
        } else {
            c.not_compared.push(format!(
                "{what}the descriptor (the CPL names it {}, {NOT_IN_REGISTERS})",
                cpl_d.name
            ));
        }
        return;
    }
    compare_items(
        cpl_d,
        file_d,
        &["AudioSampleRate", "ChannelCount", "QuantizationBits"],
        what,
        c,
    );
    let kinds = |d: &Node| {
        let mut k: Vec<String> = d.subs().iter().map(|s| s.name.clone()).collect();
        k.sort();
        k
    };
    let (ka, kb) = (kinds(cpl_d), kinds(file_d));
    let unknown_kinds: Vec<&str> = ka
        .iter()
        .map(String::as_str)
        .filter(|k| !in_register(k))
        .collect();
    if !unknown_kinds.is_empty() {
        c.not_compared.push(format!(
            "{what}the SubDescriptors (the CPL has {}, {NOT_IN_REGISTERS})",
            unknown_kinds.join(", ")
        ));
    } else if ka != kb {
        c.diffs.push(format!(
            "{what}SubDescriptors [{}] in the CPL, [{}] in the Track File",
            ka.join(", "),
            kb.join(", ")
        ));
    }
    let labels = |d: &Node| -> HashMap<String, Node> {
        d.subs_named("MGASoundfieldGroupLabelSubDescriptor")
            .filter_map(|l| Some((norm_uuid(l.value("MCALinkID")?), l.clone())))
            .collect()
    };
    let (la, lb) = (labels(cpl_d), labels(file_d));
    let mut ids: Vec<&String> = lb.keys().collect();
    ids.sort();
    for id in ids {
        let Some(a) = la.get(id) else { continue };
        compare_items(
            a,
            &lb[id],
            &[
                "MCATagSymbol",
                "MCATagName",
                "MCATitle",
                "MCATitleVersion",
                "MCAContent",
                "MCAUseClass",
                "ADMAudioProgrammeID",
            ],
            &format!("{what}label {id} "),
            c,
        );
    }
    // A Multiple Descriptor: its File Descriptors, in order.
    fn inner(d: &Node) -> Option<&[Node]> {
        d.child("FileDescriptors").map(|f| f.children.as_slice())
    }
    match (inner(cpl_d), inner(file_d)) {
        (None, None) => {}
        (Some(a), Some(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                compare_descriptor(x, y, &format!("{what}File Descriptor {} ", i + 1), c);
            }
        }
        (None, Some(_)) if !unknown_names(cpl_d).is_empty() => {
            c.not_compared.push(format!(
                "{what}FileDescriptors (the CPL has {}, {NOT_IN_REGISTERS})",
                unknown_names(cpl_d).join(", ")
            ));
        }
        (a, b) => c.diffs.push(format!(
            "{what}{} File Descriptors in the CPL, {} in the Track File",
            a.map_or(0, <[Node]>::len),
            b.map_or(0, <[Node]>::len)
        )),
    }
}

/// The Track File checks of one CPL's MGA S-ADM Virtual Tracks that need
/// the CPL: §6.3.2, §6.3.3, §6.3.5.3, §7.2.2 Table 8 and ST 2067-2 §6.8.
/// `mode_a_done` holds the Track Files already checked for Operational
/// Mode A (by another CPL). Also returns what of ST 2067-2 §6.8 was not
/// compared, and why.
pub(crate) fn check_composition_sadm(
    cpl: &CompositionPlaylist,
    uses: &[TrackFileUse],
    files: &HashMap<ImfUuid, (PathBuf, TrackFileHeader)>,
    core_ed: St2067_2Edition,
    mode_a_done: &mut HashSet<ImfUuid>,
) -> (Vec<ValidationIssue>, Vec<String>) {
    let mut out = Vec::new();
    let mut not_compared = Vec::new();
    check_rates(cpl, uses, files, &SADM_RULES, &mut out);
    let descriptors = cpl.source_xml.as_deref().and_then(cpl_descriptors);
    let mut compared: HashSet<(String, ImfUuid)> = HashSet::new();
    for u in uses {
        let Some((path, h)) = files.get(&u.track_file_id) else {
            continue;
        };
        if !sadm_checks_ran(h) {
            continue;
        }
        let loc = Location::new()
            .with_cpl(cpl.id)
            .with_segment(u.segment)
            .with_sequence(u.sequence_id.clone())
            .with_resource(u.resource_index);
        // §6.3.5.3.
        let link_ids: HashSet<String> = h
            .descriptor
            .subs_named("MGASoundfieldGroupLabelSubDescriptor")
            .filter_map(|l| l.value("MCALinkID"))
            .map(norm_uuid)
            .collect();
        let unknown: Vec<&String> = u
            .selected_link_ids
            .iter()
            .filter(|l| !link_ids.contains(&norm_uuid(l)))
            .collect();
        if !unknown.is_empty() {
            out.push(
                ValidationIssue::from_rule(
                    &st2067_203::SoundfieldGroupLinkIdNotInTrackFile,
                    St2067_203Edition::V2023,
                    format!(
                        "{} selected soundfield groups are not in the S-ADM track file of their resource.",
                        unknown.len()
                    ),
                    )
                .with_suggestion("Select soundfield groups by the MCALinkID of a label in the track file.")
                .with_detail(format!(
                    "Resource {} selects MGASoundfieldGroupLinkID {}; MXF {} has \
                     MGASoundfieldGroupLabelSubDescriptor MCALinkIDs {}; ST 2067-203:2023 §6.3.5.3: \
                     each value \"shall be the MCALinkID of one MGA Soundfield Group Label \
                     SubDescriptor present in the MGA S-ADM Track File\".",
                    u.resource_id,
                    unknown.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "),
                    file_name(path),
                    if link_ids.is_empty() {
                        "(none)".to_string()
                    } else {
                        let mut v: Vec<&String> = link_ids.iter().collect();
                        v.sort();
                        v.iter().map(|s| format!("urn:uuid:{s}")).collect::<Vec<_>>().join(", ")
                    }
                ))
                .with_location(loc.clone()),
            );
        }
        // §7.2.2 Table 8.
        if u.modes.iter().any(|m| m == SADM_MODE_A) && mode_a_done.insert(u.track_file_id) {
            out.extend(check_sadm_mode_a(h, path));
        }
        // ST 2067-2 §6.8.
        let Some(enc) = u.source_encoding else {
            not_compared.push(format!(
                "Resource {}: it has no SourceEncoding",
                u.resource_id
            ));
            continue;
        };
        let key = norm_uuid(&enc.to_string());
        if !compared.insert((key.clone(), u.track_file_id)) {
            continue;
        }
        let Some(cpl_d) = descriptors.as_ref().and_then(|d| d.get(&key)) else {
            not_compared.push(format!("EssenceDescriptor {enc}: not read from the CPL"));
            continue;
        };
        let Comparison {
            diffs,
            not_compared: skipped,
        } = descriptor_differences(cpl_d, &h.top);
        not_compared.extend(
            skipped
                .iter()
                .map(|s| format!("EssenceDescriptor {enc}: {s}")),
        );
        if !diffs.is_empty() {
            let also = if skipped.is_empty() {
                String::new()
            } else {
                format!("; not compared: {}", skipped.join("; "))
            };
            out.push(
                ValidationIssue::from_rule(
                    &st2067_2::EssenceDescriptorDiffersFromTrackFile,
                    core_ed,
                    format!(
                        "The CPL's description of an S-ADM track file differs from the file in {} places.",
                        diffs.len()
                    ),
                )
                .with_suggestion("Copy the track file's descriptor into the CPL EssenceDescriptor.")
                .with_detail(format!(
                    "EssenceDescriptor {enc} (SourceEncoding of Resource {}) against MXF {}: {}{also}; \
                     ST 2067-2 §6.8: \"The entire File Descriptor structure (including Sub \
                     Descriptors) ... shall be mapped\" to the EssenceDescriptor.",
                    u.resource_id,
                    file_name(path),
                    diffs.join("; ")
                ))
                .with_location(loc),
            );
        }
    }
    (out, not_compared)
}

/// The Track File checks of one CPL's ADM Audio Virtual Tracks that need
/// the CPL: §6.3.2 and §6.3.3.
pub(crate) fn check_composition_adm(
    cpl: &CompositionPlaylist,
    uses: &[TrackFileUse],
    files: &HashMap<ImfUuid, (PathBuf, TrackFileHeader)>,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    check_rates(cpl, uses, files, &ADM_RULES, &mut out);
    out
}

#[cfg(test)]
#[path = "sadm_track_file_tests.rs"]
mod tests;
