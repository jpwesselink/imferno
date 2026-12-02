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

use std::path::Path;

use quick_xml::events::Event;

use crate::catalogue::st2067_5::{self, St2067_5Edition};
use crate::diagnostics::rule::Rule;
use crate::diagnostics::{Location, ValidationIssue};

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
            _ => {}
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
                                "AudioSampleRate" => d.audio_sample_rate = Some(value),
                                _ => d.container = Some(value),
                            }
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

/// Byte 15 of a Generic Container essence container label: 01h frame
/// wrapped, 02h clip wrapped; `None` for the encrypted and multiple
/// wrappings labels and for other values.
pub(crate) fn wrapping(container: &str) -> Option<u8> {
    let ul = crate::mxf::audio_mca::parse_ul_bytes(container)?;
    let gc = ul[..4] == [0x06, 0x0e, 0x2b, 0x34] && ul[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02];
    (gc && !matches!(ul[13], 0x0b | 0x7f) && matches!(ul[14], 0x01 | 0x02)).then_some(ul[14])
}

/// The Broadcast Wave (0206) or AES3 (0207) Generic Container mapping:
/// uncompressed PCM audio.
fn is_pcm(container: &str) -> bool {
    crate::mxf::audio_mca::parse_ul_bytes(container).is_some_and(|ul| {
        ul[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02] && matches!(ul[13], 0x06 | 0x07)
    })
}

/// Apply the header metadata rules of ST 2067-5 `ed` to the RegXML of the
/// Track File at `path`.
pub fn check_header_metadata(
    regxml: &str,
    path: &Path,
    ed: St2067_5Edition,
) -> Vec<ValidationIssue> {
    check(&analyse(regxml), path, ed)
}

fn check(facts: &HeaderFacts, path: &Path, ed: St2067_5Edition) -> Vec<ValidationIssue> {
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
            if t.kind() == Kind::Picture && wrap == Some(0x02) {
                add(
                    &st2067_5::PictureNotFrameWrapped,
                    "The picture essence of this MXF file is clip wrapped; IMF requires frame wrapping.".into(),
                    format!("the File Descriptor's Essence Container is {}", container.unwrap_or("")),
                );
            }
            // §5.3 Track (Timeline).
            let d = p.descriptor.as_ref();
            let (expected, what) = match wrap {
                Some(0x01) => (d.and_then(|d| d.sample_rate.as_deref()), "Sample Rate"),
                Some(0x02) if t.kind() == Kind::Sound && container.is_some_and(is_pcm) => (
                    d.and_then(|d| d.audio_sample_rate.as_deref()),
                    "Audio Sampling Rate",
                ),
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

    fn track(def: &str, rate: &str) -> String {
        format!(
            "<r0:TimelineTrack><r1:TrackID>2</r1:TrackID><r1:TrackSegment><r0:Sequence>\
             <r1:ComponentDataDefinition>{def}</r1:ComponentDataDefinition>\
             <r1:ComponentObjects><r0:SourceClip><r1:ComponentDataDefinition>{def}</r1:ComponentDataDefinition>\
             <r1:SourcePackageID>{FP}</r1:SourcePackageID></r0:SourceClip></r1:ComponentObjects>\
             </r0:Sequence></r1:TrackSegment><r1:EditRate>{rate}</r1:EditRate></r0:TimelineTrack>"
        )
    }

    struct Doc {
        primary: String,
        mp_tracks: String,
        fp_tracks: String,
        descriptor: String,
        essence_data: String,
    }

    impl Default for Doc {
        fn default() -> Self {
            Doc {
                primary: FP.into(),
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
                "<r0:Preface><r1:PrimaryPackage>{}</r1:PrimaryPackage><r1:ContentStorageObject><r0:ContentStorage>\
                 <r1:Packages><r0:MaterialPackage><r1:PackageID>{MP}</r1:PackageID><r1:PackageTracks>{}</r1:PackageTracks></r0:MaterialPackage>\
                 <r0:SourcePackage><r1:PackageID>{FP}</r1:PackageID><r1:PackageTracks>{}</r1:PackageTracks>\
                 <r1:EssenceDescription>{}</r1:EssenceDescription></r0:SourcePackage></r1:Packages>\
                 <r1:EssenceDataObjects>{}</r1:EssenceDataObjects></r0:ContentStorage></r1:ContentStorageObject></r0:Preface>",
                self.primary, self.mp_tracks, self.fp_tracks, self.descriptor, self.essence_data
            )
        }

        fn codes(&self) -> Vec<String> {
            check_header_metadata(&self.xml(), Path::new("a.mxf"), ED)
                .into_iter()
                .map(|i| i.code)
                .collect()
        }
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

    #[test]
    fn rationals_compare_reduced() {
        assert_eq!(rational("48000/1"), rational("96000/2"));
        assert_eq!(rational("x"), None);
        assert_eq!(rational("1/0"), None);
    }
}
